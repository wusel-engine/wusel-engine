// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match played twice, with one thread and with many, there also with ticks begun in the
//! background ([`Live`]): the same orders in every tick, the same state. Without a game's files its
//! test is skipped.
//!
//! `WUSEL_LONG=<n>` plays that many times as long.

mod common;

use common::crowd;
use wusel_match::ai::Crew;
use wusel_match::live::Live;
use wusel_match::{GameId, Order};
use wusel_threads::pool;

/// How many threads the second match has; it changes while it goes on, as people may do it.
const THREADS: [usize; 4] = [8, 2, 32, 5];

fn compare(game: GameId, players: usize, size: u16, ticks: u32) {
    let Some(crowd) = crowd(game, players, size) else { return };
    let long = std::env::var("WUSEL_LONG").ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(1);
    let (mut one, mut crew) = (crowd.begin(11), Crew::default());
    let mut many = Live::from(crowd.begin(11));
    many.think();
    let mut count = 0;
    for tick in 0..ticks * long {
        let threads = THREADS[(tick / 200) as usize % THREADS.len()];
        let orders = pool::with(1, || {
            let orders = crew.think(&one);
            one.step(&orders);
            orders
        });
        let same = pool::with(threads, || turn(&mut many, tick));
        assert_eq!(orders, same, "{game:?}: the orders in tick {tick} with {threads} threads");
        count += orders.len();
        assert_eq!(one.quick_hash(), many.quick_hash(), "{game:?}: tick {tick} with {threads} threads");
        if tick % 250 == 249 {
            assert_eq!(one.state_hash(), many.state_hash(), "{game:?}: tick {tick} with {threads} threads");
        }
    }
    assert_eq!(one.to_bytes(), many.to_bytes(), "{game:?}");
    assert_eq!(crew.think(&one), many.orders(), "{game:?}: the last orders");
    assert_eq!(crew.to_bytes(), many.crew_memory(), "{game:?}: what the computer players have noted down");
    println!("{game:?}: {players} players, {} ticks, {count} orders", one.tick());
}

/// One tick, in every way that a match goes on.
fn turn(m: &mut Live, tick: u32) -> Vec<(u8, Order)> {
    let orders = m.orders();
    match tick % 8 {
        0 => {}
        // somebody changes the match, or orders something else: it was begun for nothing
        1 => {
            m.begin(&orders);
            m.get_mut();
        }
        2 => m.begin(&[]),
        _ => m.begin(&orders),
    }
    // (somebody who saves the match keeps it for longer)
    let kept = (tick % 8 == 4).then(|| (m.shared(), m.quick_hash()));
    m.step(&orders);
    m.think();
    if let Some((kept, hash)) = kept {
        assert_eq!(kept.quick_hash(), hash, "nobody changes what is shown");
    }
    // (what the computer players remember, for a savegame: maybe they still think)
    if tick % 200 == 7 {
        let memory = m.crew_memory_later().recv().unwrap();
        assert!(memory == m.crew_memory(), "tick {tick}: nothing is added to it");
    }
    orders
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

/// Whoever draws can tell when going on would mean to wait for another thread.
#[test]
fn it_is_known_what_would_take_long() {
    let crowd = crowd(GameId::S1, 4, 128).unwrap();
    let mut m = Live::from(crowd.begin(11));
    let from = m.tick();
    // alone, nobody else is ever at it
    pool::with(1, || {
        m.think();
        m.begin(&[]);
        assert!(!m.is_busy() && !m.is_ready());
        let _ = m.orders();
        m.step(&[]);
    });
    pool::with(4, || {
        for _ in 0..50 {
            m.think();
            m.begin(&[]);
            // sooner or later somebody comes to it, and is done with it
            while !m.is_ready() || !m.has_thought() {
                std::thread::yield_now();
            }
            assert!(!m.is_busy());
            let _ = m.orders();
            m.step(&[]);
        }
    });
    assert_eq!(m.tick(), from + 51);
}
