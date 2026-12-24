// SPDX-License-Identifier: GPL-3.0-or-later

//! A match on a map that is repeated, with a computer player on every place:
//! `tiles <s1|s2|s3|s4|wl> <map> <2x2, 3x1m, …> [minutes of the game] [file]`.
//! Prints how fast it runs, how many are still there, what it takes of memory, and a sum that
//! has to be the same on every machine; at the end it is saved, loaded and played on.
//! The file gets a match of Widelands as `wl-view` draws it.

use std::path::Path;
use std::time::Instant;
use wusel_match::ai::{self, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

/// The memory this program has now and has had at most, in MB (where the system tells).
fn memory() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = |key: &str| status.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    (line("VmRSS"), line("VmHWM"))
}

/// Seconds this thread has been at work: what else runs on the machine does not count (where
/// the system tells).
fn worked(clock: Instant) -> f64 {
    let ns = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok());
    ns.map_or_else(|| clock.elapsed().as_secs_f64(), |n| n as f64 / 1e9)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, path, times, rest @ ..] = &args[..] else { return Err("which game, map, and how many times?".into()) };
    let game = match game.as_str() {
        "s1" => GameId::S1,
        "s2" => GameId::S2,
        "s3" => GameId::S3,
        "s4" => GameId::S4,
        _ => GameId::Wl,
    };
    let mirrored = times.ends_with('m');
    let (across, down) = times.trim_end_matches('m').split_once('x').ok_or("how many times?")?;
    let side = |n: &str| n.parse::<u16>().map_err(|e| e.to_string());
    let minutes: u32 = rest.first().and_then(|n| n.parse().ok()).unwrap_or(30);
    wusel_ai_s2::register();
    wusel_ai_s3::register();
    wusel_ai_wl::register();
    let s4 = files::folder(GameId::S4).and_then(|f| wusel_game::rules::Rules::load(&f, true).ok()).map(std::sync::Arc::new);
    let book = Rulebook { s4, wl: None };
    let path = Path::new(path);
    let map = MapData::open(game, path)?;
    let mut s = Setup::for_map(&map, path.file_stem().and_then(|n| n.to_str()).unwrap_or("?"), "Host", files::installed())?;
    let once = across == "1" && down == "1";
    if !s.set_repeat(side(across)?, side(down)?, mirrored) && !once {
        let large = wusel_match::repeat::Repeat { across: side(across)?, down: side(down)?, ..s.repeat.clone() };
        return Err(format!("not that often here: {:?}, {} MB", s.too_large(&large), s.memory_for(&large)));
    }
    for p in s.places.iter_mut().filter(|p| !p.closed) {
        let tribe = p.tribe.filter(|_| p.fixed).unwrap_or(Tribe { game, number: game.tribes()[0] });
        (p.tribe, p.computer) = (Some(tribe), ai::stand_in(tribe));
    }
    s.people.iter_mut().for_each(|p| p.place = None);
    let empty = memory().0;
    let clock = Instant::now();
    let large = map.repeated(&s.repeat)?;
    let (made, land, most) = (clock.elapsed(), memory().0.saturating_sub(empty), memory().1.saturating_sub(empty));
    let mut m = s.begin(&large, Some(path), &book, 1)?;
    let (w, h) = large.sides();
    println!(
        "{}: {w} × {h}, {} players; land {} ms, {land} MB and at most {most} MB for it; begun after {} ms, {} MB with the match, {:016x}",
        s.title(), s.players().len(), made.as_millis(), clock.elapsed().as_millis(), memory().0.saturating_sub(empty), m.state_hash()
    );
    drop(large);
    let mut crew = Crew::default();
    let each = 1000 * 60 / m.tick_ms().max(1);
    let clock = Instant::now();
    for minute in 1..=minutes {
        let (begun, mut thinking, mut slowest) = (worked(clock), 0.0, 0.0f64);
        for _ in 0..each {
            let a = worked(clock);
            let orders = crew.think(&m);
            let b = worked(clock);
            m.step(&orders);
            thinking += b - a;
            slowest = slowest.max(worked(clock) - a);
        }
        if minute % 5 == 0 || minute == minutes {
            let all = worked(clock) - begun;
            println!(
                "  minute {minute:>3}: {:>5.1} % of a core ({:.0} % of it computer players), slowest tick {:.0} ms, {} of {} have lost, {} MB, {:016x}",
                all / 60.0 * 100.0, thinking / all * 100.0, slowest * 1000.0,
                (1..=m.players()).filter(|n| m.defeated(*n)).count(), m.players(), memory().0, m.state_hash()
            );
        }
    }
    if let (Some(file), Some(state)) = (rest.get(1), m.wl()) {
        std::fs::write(file, state.save()).map_err(|e| e.to_string())?;
    }
    let clock = Instant::now();
    let bytes = m.to_bytes();
    let saved = clock.elapsed();
    let mut again = Match::from_bytes(&bytes, &book).map_err(|e| e.to_string())?;
    if again.state_hash() != m.state_hash() {
        return Err("loaded, it is another match".into());
    }
    for _ in 0..200 {
        let orders = crew.think(&m);
        m.step(&orders);
        again.step(&orders);
    }
    if again.state_hash() != m.state_hash() {
        return Err("played on, it is another match".into());
    }
    println!("  {:.1} MB, saved in {} ms and loaded again: the same. At most {} MB", bytes.len() as f64 / 1e6, saved.as_millis(), memory().1);
    Ok(())
}
