// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match with one thread and with many: the same orders in every tick, the same state.
//! Without a game's files its test is skipped.
//!
//! `WUSEL_LONG=<n>` plays that many times as long.

mod common;

use common::crowd;
use wusel_match::ai::Crew;
use wusel_match::{GameId, Match};
use wusel_threads::pool;

/// How many threads the second match has; it changes while it goes on, as people may do it.
const THREADS: [usize; 4] = [8, 2, 32, 5];

fn compare(game: GameId, players: usize, size: u16, ticks: u32) {
    let Some(crowd) = crowd(game, players, size) else { return };
    let long = std::env::var("WUSEL_LONG").ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(1);
    let mut one = (crowd.begin(11), Crew::default());
    let mut many = (crowd.begin(11), Crew::default());
    let mut orders = 0;
    for tick in 0..ticks * long {
        let threads = THREADS[(tick / 200) as usize % THREADS.len()];
        let a = pool::with(1, || turn(&mut one));
        let b = pool::with(threads, || turn(&mut many));
        assert_eq!(a, b, "{game:?}: the orders in tick {tick} with {threads} threads");
        orders += a;
        assert_eq!(one.0.quick_hash(), many.0.quick_hash(), "{game:?}: tick {tick} with {threads} threads");
        if tick % 250 == 249 {
            assert_eq!(one.0.state_hash(), many.0.state_hash(), "{game:?}: tick {tick} with {threads} threads");
        }
    }
    assert_eq!(one.0.to_bytes(), many.0.to_bytes(), "{game:?}");
    assert_eq!(one.1.to_bytes(), many.1.to_bytes(), "{game:?}: what the computer players have noted down");
    println!("{game:?}: {players} players, {} ticks, {orders} orders", one.0.tick());
}

/// One tick; how many orders there were. (What they are shows in the state.)
fn turn((m, crew): &mut (Match, Crew)) -> usize {
    let orders = crew.think(m);
    m.step(&orders);
    orders.len()
}

#[test]
fn settlers_1() {
    compare(GameId::S1, 40, 512, 2000);
}

#[test]
fn settlers_2() {
    compare(GameId::S2, 40, 512, 2000);
}

#[test]
fn settlers_3() {
    compare(GameId::S3, 40, 768, 2000);
}

#[test]
fn settlers_4() {
    compare(GameId::S4, 40, 768, 3000);
}

#[test]
fn widelands() {
    compare(GameId::Wl, 40, 512, 2000);
}
