// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole matches with the original data and maps.

use crate::common;
use common::*;
use wusel_wl::State;

const TRIBES: [&str; 5] = ["barbarians", "empire", "atlanteans", "frisians", "amazons"];

#[test]
fn everybody_starts_with_a_headquarters() {
    for tribe in TRIBES {
        let Some(s) = begin("Crater.wmf", &[tribe], 1) else { return };
        for player in 1..=2 {
            let all = buildings(&s, player);
            assert_eq!(all.len(), 1, "{tribe}: {all:?}");
            let land = s.ground.size.points().filter(|p| s.ground[*p].owner == player).count();
            assert!((200..=400).contains(&land), "{tribe}: {land} nodes");
        }
        assert!(stock(&s, 1, "log") > 5 || tribe == "amazons", "{tribe}");
    }
}

#[test]
fn a_house_is_built() {
    let houses = ["barbarians_lumberjacks_hut", "empire_lumberjacks_house", "atlanteans_woodcutters_house", "frisians_woodcutters_house", "amazons_woodcutters_hut"];
    for (tribe, house) in TRIBES.iter().zip(houses) {
        let Some(mut s) = begin("Crater.wmf", &[tribe], 1) else { return };
        assert!(build(&mut s, 1, house).is_some(), "{house}: no place");
        let mut n = 0;
        while !buildings(&s, 1).iter().any(|b| b.1 == house) {
            minutes(&mut s, 1);
            n += 1;
            assert!(n < 20, "{house} is not finished after {n} minutes: {:?}", buildings(&s, 1));
        }
        println!("{house}: {n} minutes");
        let before = stock(&s, 1, "log");
        minutes(&mut s, 20);
        println!("{} logs, {} after 20 minutes", before, stock(&s, 1, "log"));
    }
}

#[test]
fn same_start_same_end() {
    let Some(mut a) = begin("Crater.wmf", &["barbarians", "empire"], 5) else { return };
    let mut b = begin("Crater.wmf", &["barbarians", "empire"], 5).unwrap();
    for s in [&mut a, &mut b] {
        build(s, 1, "barbarians_lumberjacks_hut").unwrap();
        build(s, 2, "empire_sentry").unwrap();
        minutes(s, 3);
    }
    assert_eq!(a.hash(), b.hash());
    let mut c = State::load(&a.save(), a.data.clone()).unwrap();
    assert_eq!(a.hash(), c.hash());
    for s in [&mut a, &mut b, &mut c] {
        minutes(s, 5);
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.hash(), c.hash());
}
