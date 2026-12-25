// SPDX-License-Identifier: GPL-3.0-or-later

//! The same matches over a network that is slow, jumps about and breaks: machines leave and come
//! back, the host goes and another one takes over, the match is saved and resumed, somebody sends
//! nonsense. In the end everybody has to be in the same match, without ever having differed.

use crate::dice::{Hints, Rng, random};
use crate::{Monkeys, TICK, phase};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use wusel_match::{Match, Rulebook};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::msg::{Joiner, Msg, encode};
use wusel_net::transport::{MAX_DATAGRAM, NetEvent, PeerId, Transport};

/// What is on its way: when it arrives, from whom, to whom.
type Packet = (u64, PeerId, PeerId, NetEvent);

#[derive(Default)]
struct Wires {
    now: u64,
    packets: Vec<Packet>,
    /// When the last reliable packet from one to the other arrives: they keep their order.
    last: BTreeMap<(PeerId, PeerId), u64>,
    names: BTreeMap<PeerId, String>,
    latency: u64,
    jitter: u64,
    /// Of the unreliable ones, in percent.
    loss: usize,
    rng: Option<Rng>,
}

impl Wires {
    fn chance(&mut self, n: u64) -> u64 {
        self.rng.get_or_insert(Rng(1)).below(n as usize + 1) as u64
    }

    fn put(&mut self, from: PeerId, to: PeerId, reliable: bool, e: NetEvent) {
        let mut due = self.now + self.latency + self.chance(self.jitter);
        if reliable {
            let last = self.last.entry((from, to)).or_default();
            due = due.max(*last);
            *last = due;
        } else if self.chance(99) < self.loss as u64 {
            return;
        }
        self.packets.push((due, from, to, e));
    }

    /// Both ends learn that the other one is there.
    fn connect(&mut self, a: PeerId, b: PeerId) {
        // (a machine hears of the end of one connection before it makes another)
        for (from, to) in [(a, b), (b, a)] {
            let ended = self.packets.iter().filter(|p| p.2 == to && matches!(p.3, NetEvent::PeerLeft(_))).map(|p| p.0).max();
            let last = self.last.entry((from, to)).or_default();
            *last = (*last).max(ended.map_or(0, |t| t + 1));
        }
        self.put(a, b, true, NetEvent::PeerJoined(a));
        self.put(b, a, true, NetEvent::PeerJoined(b));
    }

    fn cut(&mut self, a: PeerId, b: PeerId) {
        self.packets.retain(|p| (p.1, p.2) != (a, b) && (p.1, p.2) != (b, a));
        self.put(a, b, true, NetEvent::PeerLeft(a));
        self.put(b, a, true, NetEvent::PeerLeft(b));
    }
}

struct End {
    id: PeerId,
    wires: Rc<RefCell<Wires>>,
}

impl Transport for End {
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        assert!(data.len() <= MAX_DATAGRAM, "a datagram of {} bytes", data.len());
        self.wires.borrow_mut().put(self.id, peer, reliable, NetEvent::Data { peer: self.id, data: data.to_vec() });
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        let mut w = self.wires.borrow_mut();
        let (now, me) = (w.now, self.id);
        let (mut mine, rest): (Vec<Packet>, Vec<Packet>) = w.packets.drain(..).partition(|p| p.2 == me && p.0 <= now);
        w.packets = rest;
        mine.sort_by_key(|p| p.0);
        mine.into_iter().map(|p| p.3).collect()
    }

    fn rtt_ms(&self, _: PeerId) -> Option<u32> {
        let w = self.wires.borrow();
        Some((2 * w.latency + w.jitter) as u32)
    }

    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        self.wires.borrow().names.get(&peer).cloned()
    }

    fn chat_allowed(&self) -> bool {
        true
    }

    fn real_time(&self) -> bool {
        packs_beside()
    }
}

/// A guest's state is packed beside the match, as in a real one, and is on its way whenever it is
/// ready; otherwise at once, so that a seed always plays the same match.
fn packs_beside() -> bool {
    static BESIDE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("MONKEY_PACKS_BESIDE").is_some());
    *BESIDE
}

/// A machine: whose it is, and since when it has been away.
struct Machine {
    name: String,
    session: Option<GuestSession<End>>,
    back_at: Option<u64>,
}

pub fn play(rng: &mut Rng, m: Match, book: &Rulebook, people: Vec<u8>, monkeys: &mut Monkeys, seconds: u64, ticks: u32) -> Result<String, String> {
    let begin = Instant::now();
    let wires = Rc::new(RefCell::new(Wires {
        latency: [0, 20, 80, 300][rng.below(4)],
        jitter: [0, 30, 400][rng.below(3)],
        loss: [0, 5, 40][rng.below(3)],
        rng: Some(Rng(rng.next())),
        ..Default::default()
    }));
    let mut next_peer = 0;
    let mut peer = |name: &str| {
        next_peer += 1;
        wires.borrow_mut().names.insert(next_peer, name.to_owned());
        End { id: next_peer, wires: wires.clone() }
    };
    let ms = u64::from(m.tick_ms());
    let end = peer("host");
    let mut host_id = end.id;
    let mut host = Host::new(end, m, people[0], Vec::new());
    host.identity = Some("host".into());
    let mut others = Vec::new();
    for (i, chunk) in people[1..].chunks(1 + rng.below(2)).enumerate() {
        let name = format!("guest {i}");
        let end = peer(&name);
        let id = end.id;
        host.add_guest(id, chunk.to_vec());
        others.push(Machine { name, session: Some(GuestSession::new(end, host_id, "test", book.clone())), back_at: None });
    }
    let (mut owed, mut paused_until) = (0, 0u64);
    let (mut left, mut hosts, mut saved, mut nonsense) = (0, 0, 0, 0);
    // some networks are calm, on others something happens every few seconds
    let trouble = [0, 3_000, 800][rng.below(3)];
    let evil = rng.percent(25);
    let mut desyncs = 0;
    let talk = std::env::var_os("MONKEY_TALK").is_some();
    phase("in a network match");
    while host.game.tick() < ticks && begin.elapsed().as_secs() < seconds {
        TICK.store(host.game.tick(), Relaxed);
        let now = {
            let mut w = wires.borrow_mut();
            w.now += 10;
            w.now
        };
        host.poll();
        owed += 10;
        while owed >= ms {
            owed -= ms;
            if !host.can_tick() {
                continue;
            }
            let all = monkeys.orders(&host.game);
            for (p, o) in all {
                // everybody sees the same match, so one monkey can think for all
                let to = others.iter_mut().filter_map(|m| m.session.as_mut()).find(|g| g.players.contains(&p) && g.game.is_some());
                match to {
                    Some(g) => g.command_as(p, o),
                    None if p == 0 => host.system_command(o),
                    None if host.players.contains(&p) => host.command_as(p, o),
                    // somebody speaks for a stranger: the host must not listen
                    None => {
                        if let Some(g) = others.iter_mut().filter_map(|m| m.session.as_mut()).next() {
                            g.command_as(p, o);
                        }
                    }
                }
            }
            host.tick();
            monkeys.listen(&host.last_step);
        }
        for m in &mut others {
            if let Some(g) = &mut m.session {
                g.poll();
                if let Some(why) = g.kicked.take() {
                    return Err(format!("CHECK {} was sent away: {why} ~ tick {}", m.name, host.game.tick()));
                }
                // a slow machine does not run every tick at once
                for _ in 0..4 {
                    if !g.try_tick() {
                        break;
                    }
                }
                if evil && rng.below(300) == 0 {
                    let h = Hints::default();
                    let b = random::<Msg>(rng, &h).map(|m| encode(&m)).unwrap_or_default();
                    let b = &b[..b.len().min(MAX_DATAGRAM)];
                    // (a part of nothing is a greeting, too: from a release that nobody can play with)
                    let is_heard = matches!(Joiner::default().push(host_id, b), Some(Msg::Pause { .. } | Msg::Hello { .. }));
                    if !b.is_empty() && !is_heard {
                        nonsense += 1;
                        g.transport.send(host_id, true, b);
                    }
                }
            } else if m.back_at.is_some_and(|t| t <= now) {
                // the program was started again, or the connection is back
                let end = peer(&m.name);
                wires.borrow_mut().connect(end.id, host_id);
                m.session = Some(GuestSession::new(end, host_id, "test", book.clone()));
                m.back_at = None;
            }
        }
        if host.paused != 0 && !host.waiting_for_seats && now >= paused_until {
            host.set_paused(false, 1);
        }
        if trouble == 0 || rng.below(trouble / 10) != 0 || others.is_empty() {
            continue;
        }
        let who = rng.below(others.len());
        let what = rng.below(6);
        if talk {
            let of = |m: &Machine| format!("{} {:?} {:?}", m.name, m.session.as_ref().map(|g| (g.players.clone(), g.game.as_ref().map(|g| g.tick()))), m.back_at);
            println!("{now}: tick {} what {what} who {who}; host {:?} {:?}; {:?}", host.game.tick(), host.identity, host.players, others.iter().map(of).collect::<Vec<_>>());
            println!("    {:?}", host.roster());
        }
        match what {
            0 | 1 => {
                if let Some(g) = others[who].session.take() {
                    wires.borrow_mut().cut(g.transport.id, host_id);
                    others[who].back_at = Some(now + rng.below(8_000) as u64);
                    left += 1;
                }
            }
            2 => {
                if let Some(g) = &mut others[who].session {
                    g.request_pause(rng.percent(50));
                    paused_until = now + 500;
                }
            }
            3 => {
                wires.borrow_mut().latency = [0, 20, 80, 300][rng.below(4)];
            }
            4 => {
                // the host is gone; whose turn it is goes on
                let turn = |m: &Machine| m.session.as_ref().filter(|g| g.game.is_some()).map_or(usize::MAX, |g| g.migration_turn());
                let Some(next) = (0..others.len()).filter(|&i| turn(&others[i]) != usize::MAX).min_by_key(|&i| turn(&others[i])) else { continue };
                phase("while the host changes");
                hosts += 1;
                desyncs += host.desyncs;
                let old = host_id;
                {
                    let mut w = wires.borrow_mut();
                    for m in &others {
                        if let Some(g) = &m.session {
                            w.cut(g.transport.id, old);
                        }
                    }
                }
                let new = others[next].session.take().ok_or("nobody there")?;
                let (new_id, new_name) = (new.transport.id, others[next].name.clone());
                let old_name = host.identity.clone().unwrap_or_default();
                let token = host.token;
                host = Host::from_guest(new).ok_or("CHECK a guest in the match cannot be its host")?;
                if host.token != token {
                    return Err("CHECK the match has another token after the host changed".into());
                }
                host.identity = Some(new_name.clone());
                host_id = new_id;
                // (the others notice it, then find the new one)
                for m in &mut others {
                    if let Some(g) = &m.session {
                        wires.borrow_mut().connect(g.transport.id, host_id);
                    }
                }
                others[next].name = old_name;
                others[next].back_at = Some(now + rng.below(8_000) as u64);
                phase("in a network match");
            }
            _ => {
                // saved, everybody goes home, and on with it the next day: at anybody's machine
                phase("while the match is resumed");
                saved += 1;
                desyncs += host.desyncs;
                let bytes = host.game.to_bytes();
                let crew = host.game.crew_memory();
                let roster = host.roster();
                let game = Match::from_bytes(&bytes, book).map_err(|e| format!("CHECK the state cannot be read: {e}"))?;
                if game.state_hash() != host.game.state_hash() {
                    return Err("CHECK the state differs after loading".into());
                }
                let mut names: Vec<String> = others.iter().map(|m| m.name.clone()).collect();
                names.push(host.identity.clone().unwrap_or_default());
                {
                    let mut w = wires.borrow_mut();
                    w.packets.clear();
                    w.last.clear();
                }
                // who has a seat may be the host
                let seated: Vec<&String> =
                    names.iter().filter(|n| roster.host_identity.as_ref() == Some(n) || roster.seats.iter().any(|s| s.1 == **n)).collect();
                let me = rng.pick(&seated).map(|n| n.to_string()).ok_or("CHECK a roster without anybody")?;
                let end = peer(&me);
                host_id = end.id;
                host = Host::resume(end, game, &roster, Some(&me));
                host.game.set_crew(wusel_match::ai::Crew::from_bytes(&crew));
                let keep = names.iter().filter(|n| **n != me).cloned().collect::<Vec<_>>();
                others = keep.into_iter().map(|name| Machine { name, session: None, back_at: Some(now + rng.below(4_000) as u64) }).collect();
                phase("in a network match");
            }
        }
    }
    // everybody comes to rest
    phase("while everybody catches up");
    for i in 0..6_000 {
        wires.borrow_mut().now += 10;
        TICK.store(host.game.tick(), Relaxed);
        if packs_beside() {
            // (that thread needs real time)
            std::thread::sleep(Duration::from_millis(1));
        }
        host.poll();
        if host.paused != 0 && (!host.waiting_for_seats || i > 2_000) {
            host.set_paused(false, 1);
        }
        for m in &mut others {
            if let Some(g) = &mut m.session {
                g.poll();
                while g.try_tick() {}
            } else if m.back_at.take().is_some() {
                let end = peer(&m.name);
                wires.borrow_mut().connect(end.id, host_id);
                m.session = Some(GuestSession::new(end, host_id, "test", book.clone()));
            }
        }
        if host.can_tick() && i % 5 == 0 && i < 2_500 {
            host.tick();
        }
        if i > 3_000 && begin.elapsed().as_secs() > seconds + 25 {
            break;
        }
    }
    let there: Vec<&GuestSession<End>> = others.iter().filter_map(|m| m.session.as_ref()).collect();
    let most = there.iter().filter_map(|g| Some(g.game.as_ref()?.tick())).max().unwrap_or(0);
    while host.game.tick() < most {
        host.set_paused(false, 1);
        host.tick();
    }
    desyncs += host.desyncs;
    if talk {
        for g in &there {
            println!("{:?} at {:?}, {} ticks ready, lost {}, {:?}", g.players, g.game.as_ref().map(|g| g.tick()), g.ready_ticks(), g.host_lost, g.roster);
        }
        println!("host at {}, paused {}, waits for {:?}, lagging {:?}", host.game.tick(), host.paused, host.waiting_for(), host.lagging());
    }
    let short = format!("{} ticks, {left} left, {hosts} new hosts, {saved} times resumed, {nonsense} times nonsense", host.game.tick());
    if desyncs > nonsense {
        return Err(format!("CHECK {:?} differ on the network ~ {desyncs} times, {:?}; {short}", host.game.games(), host.last_desync));
    }
    for m in &others {
        let Some(g) = m.session.as_ref().and_then(|g| g.game.as_ref()) else {
            return Err(format!("CHECK a machine did not get the match ~ {}; {short}", m.name));
        };
        if g.tick() + 40 < host.game.tick() {
            return Err(format!("CHECK a machine stays behind ~ {} at {}; {short}", m.name, g.tick()));
        }
        if g.tick() == host.game.tick() && g.state_hash() != host.game.state_hash() {
            return Err(format!("CHECK {:?} differ at the end ~ {}; {short}", host.game.games(), m.name));
        }
    }
    let _ = Duration::ZERO;
    Ok(short)
}
