// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast matches with many computer players run:
//! `crowd <s1|s2|s3|s4|wl> [players, e.g. 8,32,64] [ticks] [size of the land]`.
//! Prints how many ticks one core of this machine does in a second (and how many the game needs), what the
//! computer players take of it, how large the match is and how long saving and copying it take.
//!
//! `crowd table <game> <players> <ticks before> <ticks measured> <size> [file]` prints what a tick
//! takes in one line of a table; `file` keeps the match as it is before that, for the next time.

#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/common/table.rs"]
mod table;

use std::time::{Duration, Instant};
use table::worked;
use wusel_match::GameId;
use wusel_match::ai::Crew;

/// The most memory this program has had so far, in MB (where the system tells).
fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let as_table = args.first().is_some_and(|a| a == "table");
    args.drain(..usize::from(as_table));
    let word = |n: usize, usual: &str| args.get(n).cloned().unwrap_or_else(|| usual.to_owned());
    let game = match word(0, "s2").as_str() {
        "s1" => GameId::S1,
        "s3" => GameId::S3,
        "s4" => GameId::S4,
        "wl" => GameId::Wl,
        _ => GameId::S2,
    };
    if as_table {
        let number = |n: usize, usual: &str| word(n, usual).parse::<u32>().expect("a number");
        let file = args.get(5).map(std::path::PathBuf::from);
        let row = table::row(game, number(1, "40") as usize, number(4, "512") as u16, number(2, "2000"), number(3, "200"), file.as_deref());
        println!("{}\n{}", table::HEAD, row.unwrap_or_default());
        return;
    }
    let ticks: u32 = word(2, "3000").parse().expect("ticks");
    let size: u16 = word(3, if matches!(game, GameId::S3 | GameId::S4) { "1024" } else { "512" }).parse().expect("size");
    println!("this device: {} %", wusel_match::load::speed());
    for players in word(1, "8,32,64").split(',').map(|n| n.parse::<usize>().expect("players")) {
        let clock = Instant::now();
        let Some(crowd) = common::crowd(game, players, size) else { return };
        let made = clock.elapsed();
        let mut m = crowd.begin(1);
        println!("{} with {players} players on {size} nodes: land {} ms, begin {} ms", game.title(), made.as_millis(), (clock.elapsed() - made).as_millis());
        let mut crew = Crew::default();
        let parts = 5;
        for part in 1..=parts {
            let (mut thinking, mut slowest, begun, mut orders) = (Duration::ZERO, Duration::ZERO, worked(), 0);
            let mut t = begun;
            for _ in 0..ticks / parts {
                let o = crew.think(&m);
                let thought = worked();
                thinking += thought - t;
                orders += o.len();
                m.step(&o);
                let done = worked();
                slowest = slowest.max(done - t);
                t = done;
            }
            let all = worked() - begun;
            let per_second = f64::from(ticks / parts) / all.as_secs_f64();
            let needed = 1000.0 / f64::from(m.tick_ms());
            println!(
                "  tick {:>6}: {per_second:>7.0} ticks/s ({:>5.1} times the usual speed), computer players {:>2.0} %, slowest tick {:>4} ms, {orders} orders, {} have lost",
                ticks / parts * part,
                per_second / needed,
                100.0 * thinking.as_secs_f64() / all.as_secs_f64(),
                slowest.as_millis(),
                (1..=m.players()).filter(|&n| m.defeated(n)).count(),
            );
        }
        let clock = Instant::now();
        let bytes = m.to_bytes();
        let saved = clock.elapsed();
        let t = Instant::now();
        let _ = m.quick_hash();
        let summed = t.elapsed();
        // (whoever can turn a match back keeps a copy every ten seconds)
        let mut copied: Vec<Duration> = Vec::new();
        for _ in 0..5 {
            let t = Instant::now();
            let copy = m.clone();
            copied.push(t.elapsed());
            drop(copy);
        }
        copied.sort();
        println!(
            "  match {:.1} MB, saved in {} ms, sum in {} ms, copied in {:.1} ms, memory {} MB",
            bytes.len() as f64 / 1e6,
            saved.as_millis(),
            summed.as_millis(),
            copied[2].as_secs_f64() * 1000.0,
            memory()
        );
        let t = worked();
        let small = wusel_net::msg::compress(&bytes);
        let packed = worked() - t;
        let notes = crew.to_bytes();
        let noted = worked() - t - packed;
        println!("  packed {:.1} MB in {} ms; what the computer players remember {:.1} MB in {} ms", small.len() as f64 / 1e6, packed.as_millis(), notes.len() as f64 / 1e6, noted.as_millis());
    }
}
