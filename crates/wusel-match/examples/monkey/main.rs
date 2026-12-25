// SPDX-License-Identifier: GPL-3.0-or-later

//! Monkeys play matches without a window: any game, map, tribes, options and changed numbers,
//! next to computer players of every kind, with orders that are sensible, copied, damaged or
//! plain nonsense. Nothing of it may make the rules panic, hang or grow slow; the same orders
//! must lead to the same match again, also through a saved state in the middle.
//!
//! ```text
//! monkey [from [to]] [--ticks n] [--seconds n] [--jobs n] [--total n] [--game s1|s2|s3|s4|mixed|wl|wl-on-s2]
//! monkey --net …                   the same over a bad network (MONKEY_PACKS_BESIDE=1: states for
//!                                  guests are packed on another thread, a seed is not repeatable then)
//! monkey --files …                 damaged maps, codes, savegames and messages
//! monkey --one <seed> …            this one here, with everything it says (with --files: --case <n>)
//! ```
//!
//! A seed always plays the same match on a machine with the same games. Build it with
//! `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true` to find numbers that run over.

mod broken;
mod dice;
mod net;
mod plan;

use dice::{Hints, Rng, random};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use wusel_match::ai::Crew;
use wusel_match::{GameId, Match, Order};

#[global_allocator]
static MEMORY: broken::Watched = broken::Watched;

#[derive(Clone)]
struct Args {
    ticks: Option<u32>,
    seconds: u64,
    game: Option<String>,
    jobs: usize,
    net: bool,
    files: bool,
    /// Only this damaged file.
    case: Option<u32>,
    /// No new match begins after so many seconds.
    total: u64,
}

/// For whoever waits: where the match is.
static TICK: AtomicU32 = AtomicU32::new(0);
static PHASE: Mutex<&str> = Mutex::new("beginning");

fn phase(p: &'static str) {
    *PHASE.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

fn main() {
    let mut a = Args { ticks: None, seconds: 20, game: None, jobs: 4, net: false, files: false, case: None, total: 45 };
    let (mut one, mut seeds) = (None, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|n| n.parse::<u64>().ok()).expect("a number");
        match arg.as_str() {
            "--ticks" => a.ticks = Some(number() as u32),
            "--seconds" => a.seconds = number(),
            "--total" => a.total = number(),
            "--jobs" => a.jobs = number() as usize,
            "--net" => a.net = true,
            "--files" => a.files = true,
            "--case" => a.case = Some(number() as u32),
            "--one" => one = Some(number()),
            "--game" => a.game = args.next(),
            n => seeds.push(n.parse::<u64>().expect("a seed")),
        }
    }
    match one {
        Some(seed) => std::process::exit(play(seed, &a)),
        None => {
            let from = seeds.first().copied().unwrap_or(1);
            batch(from, seeds.get(1).copied().unwrap_or(from + 9), &a);
        }
    }
}

/// Every match is a process of its own: one that dies or hangs is only a line in the list.
fn batch(from: u64, to: u64, a: &Args) {
    let begin = Instant::now();
    let program = std::env::current_exe().expect("this program");
    let (next, faults) = (AtomicU64::new(from), Mutex::new(BTreeMap::<String, Vec<u64>>::new()));
    let (played, not) = (AtomicU64::new(0), AtomicU64::new(0));
    std::thread::scope(|scope| {
        for _ in 0..a.jobs {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Relaxed);
                    if seed > to || begin.elapsed().as_secs() >= a.total {
                        return;
                    }
                    let mut c = std::process::Command::new(&program);
                    c.args(["--one", &seed.to_string(), "--seconds", &a.seconds.to_string()]);
                    if let Some(t) = a.ticks {
                        c.args(["--ticks", &t.to_string()]);
                    }
                    if a.net {
                        c.arg("--net");
                    }
                    if a.files {
                        c.arg("--files");
                    }
                    if let Some(g) = &a.game {
                        c.args(["--game", g]);
                    }
                    let mut child = c.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().expect("a match");
                    let mut text = Vec::new();
                    let _ = child.stdout.take().expect("its words").read_to_end(&mut text);
                    let text = String::from_utf8_lossy(&text);
                    let end = child.wait().expect("its end");
                    let last = text.lines().rev().find(|l| l.starts_with("FAULT")).map(str::to_owned);
                    match end.code() {
                        Some(0) => {
                            played.fetch_add(1, Relaxed);
                            println!("{seed}: {}", text.lines().last().unwrap_or(""));
                        }
                        Some(2) => {
                            not.fetch_add(1, Relaxed);
                        }
                        code => {
                            let fault = last.unwrap_or_else(|| format!("FAULT died: {code:?} {end}"));
                            println!("{seed}: {fault}");
                            // (what differs from match to match is behind the second colon)
                            let kind = fault.split(" ~ ").next().unwrap_or("").to_owned();
                            faults.lock().unwrap().entry(kind).or_default().push(seed);
                        }
                    }
                }
            });
        }
    });
    println!("\n{} matches, {} could not be played", played.load(Relaxed), not.load(Relaxed));
    for (what, seeds) in faults.into_inner().unwrap() {
        println!("{:4} x {what}  seeds {:?}", seeds.len(), &seeds[..seeds.len().min(8)]);
    }
}

fn watch() {
    std::thread::spawn(|| {
        let mut before = (0, 0);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = TICK.load(Relaxed);
            before = if before.0 == now { (now, before.1 + 1) } else { (now, 0) };
            if before.1 > 40 {
                let phase = *PHASE.lock().unwrap_or_else(|e| e.into_inner());
                println!("FAULT hangs {phase} ~ tick {now}");
                std::process::exit(3);
            }
        }
    });
}

fn play(seed: u64, a: &Args) -> i32 {
    std::panic::set_hook(Box::new(|p| {
        let text = p.payload().downcast_ref::<String>().cloned().or_else(|| p.payload().downcast_ref::<&str>().map(|s| s.to_string()));
        let at = p.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let phase = *PHASE.lock().unwrap_or_else(|e| e.into_inner());
        println!("{}", std::backtrace::Backtrace::force_capture());
        let text = text.unwrap_or_default().replace('\n', " ");
        println!("FAULT panic at {at} ~ {phase}, tick {}: {text}", TICK.load(Relaxed));
    }));
    watch();
    wusel_mind::play::install();
    wusel_ai_s3::register();
    wusel_ai_wl::register();
    let folder = std::env::temp_dir().join(format!("wusel-monkey-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let done = std::panic::catch_unwind(|| match a.files {
        true => broken::run(seed, a.game.as_deref(), a.seconds, a.case, &folder),
        false => game(seed, a, &folder),
    });
    let _ = std::fs::remove_dir_all(&folder);
    match done {
        Ok(Ok(text)) => {
            println!("{text}");
            0
        }
        Ok(Err(e)) => {
            let fault = e.contains("CHECK");
            println!("{}{e}", if fault { "FAULT " } else { "not playable: " });
            if fault { 1 } else { 2 }
        }
        Err(_) => 101,
    }
}

/// What a player could name in an order.
fn hints(m: &Match, player: u8, rng: &mut Rng) -> Hints {
    let mut h = Hints::default();
    let at = usize::from(player).saturating_sub(1);
    if let Some(g) = m.s2() {
        let size = g.world.size();
        let mut places: Vec<Vec<i64>> = Vec::new();
        let mut near = |x: i64, y: i64, rng: &mut Rng| {
            places.push(vec![x, y]);
            places.push(vec![x + rng.below(9) as i64 - 4, y + rng.below(9) as i64 - 4]);
        };
        // (what somebody owns can only be asked for place by place)
        let own = |q: wusel_s2::geometry::Pt| {
            let of = |id| g.building(id).node.player == at as u8;
            g.building_at(q).is_some_and(of) || g.site_at(q).is_some_and(|id| g.site(id).node.player == at as u8)
        };
        for q in size.points().filter(|q| own(*q)).take(300) {
            near(q.x.into(), q.y.into(), rng);
            let f = g.world.next(q, wusel_s2::geometry::Dir::SE);
            near(f.x.into(), f.y.into(), rng);
        }
        for p in &g.players {
            if let Some(q) = p.hq {
                near(q.x.into(), q.y.into(), rng);
            }
        }
        near(rng.below(size.w.into()) as i64, rng.below(size.h.into()) as i64, rng);
        h.known.insert("Pt", places.iter().map(|p| vec![p[0].rem_euclid(size.w.into()), p[1].rem_euclid(size.h.into())]).collect());
        use wusel_s2::data::*;
        h.lengths = vec![("shares", DISTRIBUTION.len()), ("orders", GOODS), ("orders", JOBS), ("order", BUILDINGS)];
    }
    if let Some(g) = m.s4() {
        let mut places: Vec<Vec<i64>> = Vec::new();
        let mut ids = Vec::new();
        for e in g.entities.iter().filter(|e| e.owner == player || (e.owner > 0 && e.id % 16 == 0)) {
            ids.push(vec![i64::from(e.id)]);
            let (x, y) = (i64::from(e.pos.x), i64::from(e.pos.y));
            places.push(vec![x + rng.below(21) as i64 - 10, y + rng.below(21) as i64 - 10]);
        }
        for field in ["id", "ids", "priest", "ferry", "kopter", "shaman", "target"] {
            h.known.insert(field, ids.clone());
        }
        let kinds: Vec<Vec<i64>> = (0..85).map(|n| vec![n]).collect();
        h.known.insert("btype", kinds);
        h.known.insert("stype", (0..70).map(|n| vec![n]).collect());
        h.known.insert("delta", [-10, -1, 1, 1, 10, 100].map(|n| vec![n]).to_vec());
        h.known.insert("Pos", places);
    }
    if let Some(g) = m.s3() {
        let own = player.wrapping_sub(1);
        let movables: Vec<_> = g.movables.iter().filter(|m| m.player == own || m.id.0 % 16 == 0).collect();
        h.known.insert("MovableId", movables.iter().map(|m| vec![i64::from(m.id.0)]).collect());
        let mut at: Vec<Vec<i64>> = movables.iter().map(|m| vec![i64::from(m.pos.x), i64::from(m.pos.y)]).collect();
        let buildings: Vec<_> = g.buildings.iter().filter(|b| b.player == own || b.id.0 % 16 == 0).collect();
        h.known.insert("BuildingId", buildings.iter().map(|b| vec![i64::from(b.id.0)]).collect());
        at.extend(buildings.iter().map(|b| vec![i64::from(b.pos.x), i64::from(b.pos.y)]));
        for p in at.clone() {
            at.push(vec![p[0] + rng.below(21) as i64 - 10, p[1] + rng.below(21) as i64 - 10]);
        }
        h.known.insert("Pos", at);
        h.lengths = vec![("order", wusel_s3::kinds::Good::ALL.len())];
    }
    if let Some(g) = m.wl() {
        let own: Vec<_> = g.things().filter(|(id, t)| t.owner == player || id.number % 32 == 0).collect();
        // (an id has parts that only it knows)
        let numbers = |id: &wusel_wl::arena::Id| {
            let b = bincode::serialize(id).unwrap_or_default();
            b.chunks_exact(4).map(|c| i64::from(u32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect::<Vec<_>>()
        };
        h.known.insert("Id", own.iter().map(|(id, _)| numbers(id)).collect());
        let mut at = Vec::new();
        for (id, _) in &own {
            if let Some(b) = g.as_building(*id) {
                at.push(vec![i64::from(b.at.x), i64::from(b.at.y)]);
            }
            if let Some(f) = g.as_flag(*id) {
                at.extend([vec![i64::from(f.at.x), i64::from(f.at.y)], vec![i64::from(f.at.x), i64::from(f.at.y)]]);
            }
        }
        for p in at.clone() {
            for _ in 0..4 {
                at.push(vec![p[0] + rng.below(11) as i64 - 5, p[1] + rng.below(11) as i64 - 5]);
            }
        }
        h.known.insert("Pt", at);
        for (name, n) in [("BuildingId", g.data.buildings.len()), ("WareId", g.data.wares.len()), ("WorkerId", g.data.workers.len())] {
            h.known.insert(name, (0..n as i64).map(|n| vec![n]).collect());
        }
    }
    let players: Vec<Vec<i64>> = std::iter::repeat_n(player, 12).chain(0..=m.players()).map(|p| vec![i64::from(p)]).collect();
    h.known.insert("player", players);
    h
}

fn nonsense(m: &Match, game: GameId, h: &Hints, rng: &mut Rng) -> Option<Order> {
    let _ = m;
    match game {
        _ if rng.percent(3) => random::<Order>(rng, h).ok(),
        GameId::S1 | GameId::S2 => random::<wusel_s2::commands::Command>(rng, h).ok().map(Order::S2),
        GameId::S3 => random::<wusel_s3::command::Command>(rng, h).ok().map(Order::S3),
        GameId::S4 => random::<wusel_game::game::Command>(rng, h).ok().map(Order::S4),
        GameId::Wl => random::<wusel_wl::Order>(rng, h).ok().map(Order::Wl),
    }
}

/// An order somebody gave, with a few bits changed.
fn damaged(order: &[u8], rng: &mut Rng) -> Option<Order> {
    let mut b = order.to_vec();
    for _ in 0..rng.below(3) {
        let at = 4 + rng.below(b.len().saturating_sub(4));
        if let Some(x) = b.get_mut(at) {
            *x = match rng.below(3) {
                0 => *x ^ (1 << rng.below(8)),
                1 => x.wrapping_add(rng.below(3) as u8).wrapping_sub(1),
                _ => rng.next() as u8,
            };
        }
    }
    bincode::deserialize(&b).ok()
}

struct Monkeys {
    rng: Rng,
    people: Vec<u8>,
    hints: BTreeMap<u8, Hints>,
    /// In percent of the ticks.
    often: usize,
    /// They also have a say for computer players.
    meddle: bool,
    heard: Vec<Vec<u8>>,
    counts: BTreeMap<String, u32>,
}

impl Monkeys {
    fn orders(&mut self, m: &Match) -> Vec<(u8, Order)> {
        let mut out = Vec::new();
        if m.tick() == 0 {
            for &p in &self.people {
                if m.game_of(p) == GameId::S1
                    && self.rng.percent(80)
                    && let Some(at) = m.s2().and_then(|g| g.best_castle())
                {
                    out.push((p, wusel_s2::commands::Command::PlaceCastle { at }.into()));
                }
            }
        }
        if m.tick() % 64 == 0 {
            self.hints.clear();
        }
        let mut seats = self.people.clone();
        if self.meddle {
            seats.extend(1..=m.players());
        }
        for p in seats {
            if !self.rng.percent(self.often) {
                continue;
            }
            let rng = &mut self.rng;
            let h = self.hints.entry(p).or_insert_with(|| hints(m, p, rng));
            for _ in 0..1 + rng.below(4) {
                let order = match rng.pick(&self.heard) {
                    Some(b) if rng.percent(30) => damaged(&b.clone(), rng),
                    _ => nonsense(m, m.game_of(p), h, rng),
                };
                out.extend(order.map(|o| (p, o)));
            }
        }
        // the host's own: a computer player comes or goes
        if self.meddle && self.rng.below(2000) == 0 {
            let p = 1 + self.rng.below(m.players().into()) as u8;
            out.push((0, if self.rng.percent(50) { m.computer_takes(p) } else { Match::people_take(p) }));
        }
        out
    }

    /// What computer players order is worth repeating.
    fn listen(&mut self, orders: &[(u8, Order)]) {
        for (_, o) in orders {
            if let Ok(b) = bincode::serialize(o) {
                let at = self.rng.below(200);
                if self.heard.len() < 200 { self.heard.push(b) } else { self.heard[at] = b }
            }
            let text = format!("{o:?}");
            let name = text.split_once('(').map_or("", |t| t.1);
            let name = name.split([' ', '(', ')', '{']).next().unwrap_or("");
            *self.counts.entry(name.into()).or_default() += 1;
        }
    }
}

/// The time this thread has worked, whatever else the machine does; where nobody knows it, the
/// time of the clock.
fn worked(begin: Instant) -> Duration {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    text.split(' ').next().and_then(|n| n.parse().ok()).map_or_else(|| begin.elapsed(), Duration::from_nanos)
}

const QUICK: u32 = 10;
const WHOLE: u32 = 200;

/// The hashes of a match on its way.
#[derive(Default)]
struct Track(Vec<(u32, u64)>);

impl Track {
    fn add(&mut self, n: u32, m: &Match) {
        if n % QUICK == 0 {
            self.0.push((n, m.quick_hash()));
        }
        if n % WHOLE == 0 {
            self.0.push((n, m.state_hash()));
        }
    }

    /// The first tick at which they differ.
    fn differs(&self, other: &Track) -> Option<u32> {
        self.0.iter().zip(&other.0).find(|(a, b)| a != b).map(|(a, _)| a.0)
    }
}

/// The same orders again, from the same beginning; `reload`: the match is saved and loaded there.
fn again(start: &[u8], record: &[Vec<u8>], book: &wusel_match::Rulebook, reload: Option<u32>, until: u32) -> Result<(Track, Match), String> {
    let mut m = Match::from_bytes(start, book).map_err(|e| format!("CHECK the first state cannot be read: {e}"))?;
    let mut track = Track::default();
    for (n, orders) in (0..until).zip(record) {
        TICK.store(n + 1_000_000, Relaxed);
        if Some(n) == reload {
            let bytes = m.to_bytes();
            let new = Match::from_bytes(&bytes, book).map_err(|e| format!("CHECK the state cannot be read ~ tick {n}: {e}"))?;
            if new.to_bytes() != bytes {
                return Err(format!("CHECK the state changes by loading ~ tick {n}"));
            }
            m = new;
        }
        let orders: Vec<(u8, Order)> = bincode::deserialize(orders).map_err(|e| format!("CHECK orders: {e}"))?;
        m.step(&orders);
        track.add(n, &m);
    }
    Ok((track, m))
}

fn game(seed: u64, a: &Args, folder: &std::path::Path) -> Result<String, String> {
    let mut rng = Rng(seed);
    let plan::Plan { text, game: mut m, book, people } = plan::plan(&mut rng, a.game.as_deref(), a.net, folder)?;
    let ticks = a.ticks.unwrap_or(match rng.below(10) {
        0..=2 => 500,
        3..=6 => 5_000,
        7 | 8 => 20_000,
        _ => 100_000,
    });
    let mut monkeys = Monkeys {
        often: [0, 1, 5, 40][rng.below(4)],
        meddle: rng.percent(30),
        rng: Rng(rng.next()),
        people,
        hints: BTreeMap::new(),
        heard: Vec::new(),
        counts: BTreeMap::new(),
    };
    if a.net {
        let short: String = text.chars().take(90).collect();
        let people = monkeys.people.clone();
        return net::play(&mut rng, m, &book, people, &mut monkeys, a.seconds, ticks).map(|t| format!("{t}; {short}"));
    }
    let start = m.to_bytes();
    let (mut crew, mut orders) = (Crew::default(), Vec::<(u8, Order)>::new());
    let (mut record, mut track) = (Vec::new(), Track::default());
    let begin = Instant::now();
    // time per tick, by hundredths of a second of the match
    let (mut slowest, mut spent) = ((Duration::ZERO, 0), Vec::new());
    let mut thinking = (Duration::ZERO, 0, Duration::ZERO);
    let mut n = 0;
    while n < ticks && begin.elapsed().as_secs() < a.seconds {
        TICK.store(n, Relaxed);
        phase("before a tick");
        orders.extend(monkeys.orders(&m));
        let bytes = bincode::serialize(&orders).map_err(|e| format!("CHECK orders: {e}"))?;
        let sent: Vec<(u8, Order)> = bincode::deserialize(&bytes).map_err(|e| format!("CHECK orders: {e} ~ {orders:?}"))?;
        if sent != orders {
            return Err(format!("CHECK orders change on the way ~ {orders:?}"));
        }
        monkeys.listen(&orders);
        if std::env::var_os("MONKEY_TALK").is_some() && !orders.is_empty() {
            println!("{n}: {orders:?}");
        }
        record.push(bytes);
        phase("in a tick");
        let at = worked(begin);
        m.step(&orders);
        let took = worked(begin) - at;
        slowest = slowest.max((took, n));
        spent.push(took);
        track.add(n, &m);
        phase("thinking");
        let at = worked(begin);
        orders = crew.think(&m);
        let took = worked(begin) - at;
        thinking = if took > thinking.0 { (took, n, thinking.2 + took) } else { (thinking.0, thinking.1, thinking.2 + took) };
        n += 1;
    }
    // a savegame goes on with its computer players
    phase("going on from a savegame");
    let bytes = m.to_bytes();
    let mut loaded = Match::from_bytes(&bytes, &book).map_err(|e| format!("CHECK the state cannot be read ~ tick {n}: {e}"))?;
    let mut again_crew = Crew::from_bytes(&crew.to_bytes());
    for i in 0..20 {
        TICK.store(2_000_000 + i, Relaxed);
        let orders = again_crew.think(&loaded);
        loaded.step(&orders);
    }
    phase("playing it again");
    let reload = rng.below(n as usize) as u32;
    let (second, end) = again(&start, &record, &book, Some(reload), n)?;
    if let Some(at) = track.differs(&second) {
        phase("comparing");
        let (third, _) = again(&start, &record, &book, None, n)?;
        let replay = track.differs(&third);
        let (what, at) = match replay {
            Some(at) => ("a replay differs", at),
            None => ("a loaded match differs", at),
        };
        return Err(format!("CHECK {what} [{:?}] ~ tick {at}, saved at {reload}", m.games()));
    }
    let differ: Vec<_> = m.part_hashes().into_iter().zip(end.part_hashes()).filter(|(a, b)| a != b).map(|(a, _)| a.0).collect();
    if !differ.is_empty() {
        return Err(format!("CHECK the end differs in {differ:?} ~ saved at {reload}"));
    }
    let mean = |part: &[Duration]| part.iter().sum::<Duration>() / part.len().max(1) as u32;
    let quarter = spent.len() / 4;
    let (first, last) = (mean(&spent[..quarter]), mean(&spent[spent.len() - quarter..]));
    let short: String = text.chars().take(90).collect();
    let limit = Duration::from_millis(m.tick_ms().into());
    let think = thinking.2 / n.max(1);
    if last + think > limit / 2 || slowest.0 > Duration::from_millis(400) || thinking.0 > Duration::from_millis(400) {
        return Err(format!(
            "CHECK slow: {:?} ~ {n} ticks, {first:?} then {last:?}, most {:?} at {}, thinking {think:?}, most {:?} at {}; {short}",
            m.games(), slowest.0, slowest.1, thinking.0, thinking.1
        ));
    }
    if std::env::var_os("MONKEY_COUNTS").is_some() {
        println!("{:?}", monkeys.counts);
    }
    Ok(format!("{n} ticks, {first:?} then {last:?}, most {:?}, thinking {think:?} most {:?}, {} KB; {short}", slowest.0, thinking.0, bytes.len() / 1024))
}
