// SPDX-License-Identifier: GPL-3.0-or-later

//! Going back in a match and playing on from there. (No files of any game are needed: it is
//! played on a made-up map of Settlers II.)

use std::sync::Once;
use std::time::{Duration, Instant};
use wusel_match::ai::{self, About, Ai, Brain, Computer, Crew, Seat};
use wusel_match::live::Live;
use wusel_match::setup::Tribe;
use wusel_match::{GameId, Match, Order};
use wusel_net::show::{Past, Present};
use wusel_s2::commands::Command;
use wusel_s2::data::{MILITARY_SCALE, Nation};
use wusel_s2::geometry::Size;
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

/// Changes what its soldiers shall do again and again. What comes next depends on all it did
/// before.
struct Restless(About);
struct RestlessBrain(u32);

impl Ai for Restless {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, _: Seat, _: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        let known = memory.and_then(|m| m.try_into().ok()).map(u32::from_le_bytes);
        Box::new(RestlessBrain(known.unwrap_or(1)))
    }
}

impl Brain for RestlessBrain {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345 + m.tick());
        if self.0 >> 16 & 7 == 0 { vec![order(self.0 >> 20, self.0 >> 8)] } else { Vec::new() }
    }
    fn memory(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
}

/// (one that nobody ever refuses)
fn order(x: u32, y: u32) -> Order {
    let value = |i: usize| ((x.rotate_left(3 * i as u32) ^ y) % (u32::from(MILITARY_SCALE[i]) + 1)) as u8;
    Order::S2(Command::Military { values: std::array::from_fn(value) })
}

/// Somebody plays against that.
struct Table {
    game: Live,
    pending: Vec<(u8, Order)>,
    begun: Option<usize>,
    past: Past,
}

impl Table {
    fn new() -> Table {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            ai::register(Restless(About {
                id: "restless".into(),
                name: "Restless".into(),
                author: "Test".into(),
                text: String::new(),
                tribes: (0..3).map(|number| Tribe { game: GameId::S2, number }).collect(),
                levels: vec!["normal".into()],
                cheats: Vec::new(),
                choices: Vec::new(),
                original: false,
            }))
        });
        let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
        let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
        let mut game: Match = wusel_s2::State::new(Land::S2(land), &players, Settings::default()).unwrap().into();
        game.set_computer(2, Some(Computer::new("restless", 1)));
        let game = Live::new(game, Crew::default());
        let past = Past::new(&game, 4 << 20);
        Table { game, pending: Vec::new(), begun: None, past }
    }

    fn play(&mut self, ticks: u32, orders: impl Fn(u32) -> Option<Order>) {
        for _ in 0..ticks {
            self.pending.extend(orders(self.game.tick() + 1).map(|o| (1, o)));
            // (every other tick is begun before its time, as in a match with long ones)
            let mut cmds = self.game.orders();
            cmds.append(&mut self.pending);
            if self.game.tick() % 2 == 0 {
                self.game.begin(&cmds);
            }
            self.game.step(&cmds);
            self.game.think();
            self.past.played(&self.game, &cmds);
        }
    }

    fn live(&mut self) -> (&mut Past, Present<'_>) {
        (&mut self.past, Present { game: &mut self.game, pending: &mut self.pending, begun: &mut self.begun })
    }

    fn advance(&mut self, ms: f32, on_tick: impl FnMut(&Match)) -> f32 {
        let (past, live) = self.live();
        past.advance(live, ms, Duration::from_secs(5), on_tick)
    }

    /// Until the picture is where it is wanted.
    fn look(&mut self, tick: u32) -> u64 {
        let (past, live) = self.live();
        past.go(live, tick);
        let begin = Instant::now();
        while !self.past.is_there() {
            assert!(begin.elapsed().as_secs() < 60, "it never gets there");
            self.advance(0.0, |_| {});
            std::thread::sleep(Duration::from_millis(1));
        }
        let shown = self.past.shown().unwrap_or(&self.game);
        assert_eq!(shown.tick(), tick);
        hash(shown)
    }

    fn resume(&mut self) -> bool {
        let (past, live) = self.live();
        past.resume(live)
    }

    fn choose(&mut self, number: usize) -> bool {
        let (past, live) = self.live();
        past.choose(live, number)
    }
}

/// Without what only says whether it still counts.
fn hash(m: &Match) -> u64 {
    m.s2().expect("one of The Settlers II").hash()
}

fn mine(tick: u32) -> Option<Order> {
    (tick % 90 == 5).then(|| order(tick / 3, tick / 7))
}

/// What the match is like after every tick, if it is never turned back.
fn played(ticks: u32, orders: impl Fn(u32) -> Option<Order>) -> Vec<u64> {
    let mut t = Table::new();
    let mut hashes = vec![hash(&t.game)];
    for _ in 0..ticks {
        t.play(1, &orders);
        hashes.push(hash(&t.game));
    }
    hashes
}

#[test]
fn back_and_forth() {
    let hashes = played(2600, mine);
    let mut t = Table::new();
    t.play(2500, mine);
    assert!(!t.past.is_back());
    for tick in [1234, 1235, 1233, 0, 2499, 300] {
        assert_eq!(t.look(tick), hashes[tick as usize], "tick {tick}");
        assert!(t.past.is_back());
    }
    // it goes on from there by itself, and nothing is done to the match that is played
    let mut seen = Vec::new();
    let part = t.advance(105.0 * t.game.tick_ms() as f32 / 10.0, |m| seen.push((m.tick(), hash(m))));
    assert_eq!(seen, (301..=310).map(|n| (n, hashes[n as usize])).collect::<Vec<_>>());
    assert!((part - 0.5 * t.game.tick_ms() as f32).abs() < 0.1, "{part}");
    assert_eq!((t.game.tick(), hash(&t.game)), (2500, hashes[2500]));
    // to the end: the match itself is there again, and goes on as if nothing had been
    t.look(2500);
    t.advance(0.0, |_| {});
    assert!(!t.past.is_back());
    t.play(100, mine);
    assert_eq!(hash(&t.game), hashes[2600]);
    assert_eq!(t.past.lines().len(), 1);
}

#[test]
fn another_way() {
    // (once in the middle between two states, once at one of them, once right after it)
    let stride = 10_000 / Table::new().game.tick_ms();
    for turn in [1500, 8 * stride, 8 * stride + 1] {
        let (then, after) = (turn + 1000, turn + 600);
        let first = played(then + 50, mine);
        let other = |t: u32| if t <= turn { mine(t) } else { (t % 50 == 0).then(|| order(t, t / 5)) };
        let second = played(after + 50, other);
        assert_ne!(first[after as usize], second[after as usize]);
        let mut t = Table::new();
        t.play(then, mine);
        t.look(turn);
        assert!(t.resume());
        assert_eq!((t.game.tick(), t.past.is_back()), (turn, false));
        t.play(after - turn, other);
        assert_eq!(hash(&t.game), second[after as usize], "turned back at {turn}");
        let ways: Vec<_> = t.past.lines().iter().map(|w| (w.number, w.parted, w.end, w.now)).collect();
        assert_eq!(ways, [(0, 0, then, false), (1, turn, after, true)]);
        // both lines are whole: each can be looked at, and goes on as if it were the only one
        assert_eq!(t.look(turn + 77), second[turn as usize + 77]);
        assert!(t.choose(0));
        assert_eq!(hash(&t.game), first[then as usize]);
        assert_eq!(t.look(turn + 77), first[turn as usize + 77]);
        let (past, live) = t.live();
        past.leave(live);
        t.play(50, mine);
        assert_eq!(hash(&t.game), first[then as usize + 50]);
        assert_eq!(t.past.take_turned(), Some(turn));
        assert!(t.choose(1) && t.past.take_turned() == Some(turn));
        t.play(50, other);
        assert_eq!(hash(&t.game), second[after as usize + 50]);
        assert!(!t.choose(1) && !t.choose(7) && t.past.take_turned().is_none());
    }
}

/// The same start twice: one line goes on by hand, the other one beside it.
#[test]
fn two_ways_side_by_side() {
    let (parted, end) = (700, 1200);
    let mut t = Table::new();
    t.play(parted, mine);
    let (past, live) = t.live();
    assert!(past.part(live));
    t.play(end - parted, mine);
    assert_eq!(hash(&t.game), played(end, mine)[end as usize]);
    // (the one that is played goes on by itself, and nothing is calculated that is there)
    assert!(!t.past.grow(1, 5000) && !t.past.grow(0, parted) && !t.past.grow(9, end));
    assert!(t.past.grow(0, end) && !t.past.grow(0, end));
    let begin = Instant::now();
    while t.past.growing().is_some() {
        assert!(begin.elapsed().as_secs() < 60, "it never gets there");
        std::thread::sleep(std::time::Duration::from_millis(2));
        t.past.tend();
    }
    let ways: Vec<_> = t.past.lines().iter().map(|w| (w.number, w.parted, w.end, w.now)).collect();
    assert_eq!(ways, [(0, 0, end, false), (1, parted, end, true)]);
    // nobody has done anything there
    let alone = played(end, |t| mine(t).filter(|_| t <= parted));
    let there = t.past.ending(0).expect("it is still there")().expect("it can be calculated");
    assert_eq!((there.tick(), hash(&there)), (end, alone[end as usize]));
    assert!(t.choose(0));
    assert_eq!(hash(&t.game), alone[end as usize]);
    assert_eq!(t.look(end - 77), alone[end as usize - 77]);
}

#[test]
fn many_ways_have_an_end() {
    let mut t = Table::new();
    t.play(400, mine);
    for n in 0..20 {
        t.look(100 + n);
        assert!(t.resume());
        t.play(30, mine);
    }
    let lines = t.past.lines();
    assert_eq!((lines.len(), lines.last().unwrap().number, lines.last().unwrap().now), (12, 20, true));
    // where nobody looks back there is nothing to resume
    assert!(!t.resume());
}

#[test]
fn an_order_goes_where_one_looks() {
    let mut t = Table::new();
    t.play(900, mine);
    assert!(!t.game.cheats().used());
    t.look(500);
    // (what is ordered at once waits until the picture is there)
    let (past, live) = t.live();
    past.go(live, 260);
    t.pending.push((1, order(9, 9)));
    let begin = Instant::now();
    while t.past.is_back() {
        assert!(begin.elapsed().as_secs() < 60, "it never gets there");
        t.advance(100.0, |_| {});
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!((t.game.tick(), t.past.span(), t.past.take_turned()), (260, (0, 260), Some(260)));
    assert!(t.pending.contains(&(1, order(9, 9))));
    t.play(1, |_| None);
    // from now on it counts for nothing, and the other line knows nothing of it
    assert!(t.game.cheats().used());
    assert!(t.choose(0) && t.game.tick() == 900 && !t.game.cheats().used());
}
