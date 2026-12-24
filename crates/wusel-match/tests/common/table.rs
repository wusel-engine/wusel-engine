// SPDX-License-Identifier: GPL-3.0-or-later

//! What takes the time in a match with many players: one line of a table for each match.

use super::common::{Crowd, crowd};
use std::path::Path;
use std::time::{Duration, Instant};
use wusel_match::ai::Crew;
use wusel_match::{GameId, Match};

/// The time this thread has been at work: what else runs on the machine does not count (where the
/// system tells, else the time of the clock). With `WUSEL_CLOCK` it is the time of the clock: right
/// on a quiet machine, and the only one that knows of other threads.
pub fn worked() -> Duration {
    thread_local!(static BEGAN: Instant = Instant::now());
    let own = || std::fs::read_to_string("/proc/thread-self/schedstat").ok()?.split_whitespace().next()?.parse().ok();
    let ns = if std::env::var_os("WUSEL_CLOCK").is_some() { None } else { own() };
    ns.map_or_else(|| BEGAN.with(Instant::elapsed), Duration::from_nanos)
}

/// Everybody on the map who can walk (in Settlers II also those who wait in a warehouse).
pub fn settlers(m: &Match) -> usize {
    if let Some(g) = m.s4() {
        return g.entities.iter().filter(|e| e.alive && matches!(e.kind, wusel_game::entity::Kind::Settler(_))).count();
    }
    if let Some(g) = m.s2() {
        return g.players.iter().map(|p| p.stock.people.iter().sum::<u32>() as usize).sum();
    }
    if let Some(g) = m.s3() {
        return g.movables.iter().count();
    }
    m.wl().map_or(0, |g| g.things().filter(|(id, _)| g.as_worker(*id).is_some()).count())
}

/// A match and its computer players, from `file` if it is there; else played for `ticks` ticks and
/// kept in `file`.
pub fn warm(crowd: &Crowd, ticks: u32, file: Option<&Path>) -> (Match, Crew) {
    if let Some(bytes) = file.and_then(|f| std::fs::read(f).ok()) {
        let (m, crew): (Vec<u8>, Vec<u8>) = bincode::deserialize(&bytes).unwrap();
        return (Match::from_bytes(&m, &crowd.book).unwrap(), Crew::from_bytes(&crew));
    }
    let (mut m, mut crew) = (crowd.begin(1), Crew::default());
    for _ in 0..ticks {
        let orders = crew.think(&m);
        m.step(&orders);
    }
    if let Some(f) = file {
        std::fs::write(f, bincode::serialize(&(m.to_bytes(), crew.to_bytes())).unwrap()).unwrap();
    }
    (m, crew)
}

fn ms(d: Duration, of: u32) -> f64 {
    d.as_secs_f64() * 1000.0 / f64::from(of.max(1))
}

pub const HEAD: &str = "| Game | Players | Tick | Settlers | Rules ms | Thinking ms | Worst tick ms | Worst thinking ms | A tick lasts ms | Orders |\n|---|---|---|---|---|---|---|---|---|---|";

/// Plays on for `ticks` ticks and says what they took. The computer player of Settlers IV thinks
/// inside the rules; its share is taken out of them.
pub fn line(game: GameId, m: &mut Match, crew: &mut Crew, ticks: u32) -> String {
    if let Some(g) = m.s4_mut() {
        g.prof = Some(Box::default());
    }
    let (mut think, mut rules) = (Duration::ZERO, Duration::ZERO);
    let (mut worst, mut worst_thought, mut orders) = (Duration::ZERO, Duration::ZERO, 0);
    let mut t = worked();
    for _ in 0..ticks {
        let o = crew.think(m);
        let thought = worked();
        orders += o.len();
        let before = m.s4().and_then(|g| g.prof.as_deref()).copied();
        m.step(&o);
        let done = worked();
        // (the rules measure with the clock: only the share is right when much else is running)
        let after = m.s4().and_then(|g| g.prof.as_deref());
        let share = before.zip(after).map_or(0.0, |(a, b)| {
            let all: Duration = b.iter().zip(&a).map(|(b, a)| *b - *a).sum();
            (b[8] - a[8]).as_secs_f64() / all.as_secs_f64().max(1e-9)
        });
        let (all, thinking) = (done - t, thought - t + (done - thought).mul_f64(share));
        think += thinking;
        rules += all.saturating_sub(thinking);
        worst = worst.max(all);
        worst_thought = worst_thought.max(thinking);
        t = done;
    }
    format!(
        "| {} | {} | {} | {} | {:.2} | {:.2} | {:.1} | {:.1} | {} | {orders} |",
        game.title(),
        m.players(),
        m.tick(),
        settlers(m),
        ms(rules, ticks),
        ms(think, ticks),
        ms(worst, 1),
        ms(worst_thought, 1),
        m.tick_ms(),
    )
}

/// The parts of a tick of Settlers IV since the last line, the longest first.
pub fn parts(m: &Match, ticks: u32) -> Option<String> {
    let p = m.s4()?.prof.as_ref()?;
    let mut all: Vec<_> = wusel_game::game::PROF_PHASES.iter().zip(p.iter()).collect();
    all.sort_by_key(|x| std::cmp::Reverse(*x.1));
    Some(all.iter().take(6).map(|(n, d)| format!("{n} {:.2}", ms(**d, ticks))).collect::<Vec<_>>().join(", "))
}

/// `players` on land of `size` at the beginning and after playing for `seconds` of this machine.
#[allow(dead_code)]
pub fn early_and_late(game: GameId, players: usize, size: u16, seconds: u64, ticks: u32) -> Option<String> {
    let crowd = crowd(game, players, size)?;
    let (mut m, mut crew) = (crowd.begin(1), Crew::default());
    let first = line(game, &mut m, &mut crew, ticks);
    let begun = worked();
    while worked() - begun < Duration::from_secs(seconds) {
        for _ in 0..50 {
            let orders = crew.think(&m);
            m.step(&orders);
        }
    }
    Some(format!("{first}\n{}", line(game, &mut m, &mut crew, ticks)))
}

/// `players` on land of `size`, after `warm_up` ticks.
#[allow(dead_code)]
pub fn row(game: GameId, players: usize, size: u16, warm_up: u32, ticks: u32, file: Option<&Path>) -> Option<String> {
    let crowd = crowd(game, players, size)?;
    let (mut m, mut crew) = warm(&crowd, warm_up, file);
    let mut text = line(game, &mut m, &mut crew, ticks);
    if let Some(parts) = parts(&m, ticks) {
        text.push_str(&format!("\n  (ms of each tick: {parts})"));
    }
    Some(text)
}
