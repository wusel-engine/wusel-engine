// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast matches with many computer players run:
//! `crowd <s1|s2|s3|s4|wl> [players, e.g. 8,32,64] [ticks] [size of the land]`.
//! Prints how many ticks one core of this machine does in a second (and how many the game needs), what the
//! computer players take of it, how large the match is and how long saving and copying it take.
//!
//! `crowd table <game> <players> <ticks before> <ticks measured> <size> [file]` prints what a tick
//! takes in one line of a table; `file` keeps the match as it is before that, for the next time.
//!
//! `crowd full <s3|s4> <players> <settlers> <ticks> <size>`: few players with so many settlers
//! together, half of them soldiers, who then all get one order.

#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/common/table.rs"]
mod table;

use std::time::{Duration, Instant};
use table::worked;
use wusel_match::ai::Crew;
use wusel_match::{GameId, Match, Order};

/// The most memory this program has had so far, in MB (where the system tells).
fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// So many more people around a player's first house, every other one a soldier: the order that sends
/// the soldiers to a place.
fn more_people(m: &mut Match, player: u8, amount: usize, to: (u16, u16)) -> Option<Order> {
    let (x, y) = common::first_house(m, player)?;
    if let Some(g) = m.s4_mut() {
        use wusel_game::{game::Command, grid};
        (g.tweaks.settler_limit, g.tweaks.big_selection) = (3, true);
        let home = grid::Pos::new(x.into(), y.into());
        let near = grid::Spiral::get().entries.iter().map(|e| home.offset(e.dx.into(), e.dy.into()));
        let free: Vec<_> = near.filter(|&p| g.world.inside(p) && g.world.free(p)).step_by(2).take(amount).collect();
        let (mut ids, to) = (Vec::new(), grid::Pos::new(to.0.into(), to.1.into()));
        for (n, p) in free.into_iter().enumerate() {
            let id = g.spawn_settler(player, if n % 2 == 0 { 1 } else { 31 }, p)?;
            if n % 2 == 1 {
                g.make_unit(id);
                ids.push(id);
            }
        }
        return Some(Order::S4(Command::MoveUnits { player, ids, to, flags: 0 }));
    }
    use wusel_s3::{command::Command, geo, kinds::MovableKind};
    let mut g = m.s3()?.clone();
    let (mut movables, mut left) = (Vec::new(), amount);
    for home in geo::rings(geo::at(x.into(), y.into()), 0, 100).step_by(499) {
        for kind in [MovableKind::Bearer, MovableKind::Swordsman1] {
            let some = g.spawn_for_test(player - 1, kind, left.min(200), home);
            left -= some.len();
            movables.extend(some.into_iter().filter(|_| kind == MovableKind::Swordsman1));
        }
    }
    *m = g.into();
    Some(Order::S3(Command::Move { movables, to: geo::at(to.0.into(), to.1.into()) }))
}

fn full(game: GameId, players: usize, settlers: usize, ticks: u32, size: u16) {
    let Some(crowd) = common::crowd(game, players, size) else { return };
    let (mut m, mut crew) = table::warm(&crowd, 300, None);
    let each = settlers.saturating_sub(table::settlers(&m)).div_ceil(players);
    let orders: Vec<_> = (1..=players as u8).filter_map(|p| Some((p, more_people(&mut m, p, each, (size / 2, size / 2))?))).collect();
    println!("{}\n{}", table::HEAD, table::line(game, &mut m, &mut crew, ticks));
    let begun = worked();
    m.step(&orders);
    println!("the tick with an order to all soldiers of every player: {:.1} ms", (worked() - begun).as_secs_f64() * 1000.0);
    println!("{}", table::line(game, &mut m, &mut crew, ticks));
    println!("match {:.1} MB, memory {} MB", m.to_bytes().len() as f64 / 1e6, memory());
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "full") {
        let number = |n: usize| args.get(n).and_then(|a| a.parse::<u32>().ok()).expect("a number");
        let game = if args.get(1).is_some_and(|a| a == "s3") { GameId::S3 } else { GameId::S4 };
        return full(game, number(2) as usize, number(3) as usize, number(4), number(5) as u16);
    }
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
