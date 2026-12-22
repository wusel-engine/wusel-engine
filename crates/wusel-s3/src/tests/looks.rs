// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules keep for those who look at a game: fights that are told
//! once.

use super::*;
use crate::notify::FIGHT_ENDS;
use MovableKind::Swordsman1;

fn told(s: &mut State) -> Vec<(u8, u8)> {
    let attack = |n: Notice| match n {
        Notice::Attacked { player, by, .. } => Some((player, by)),
        _ => None,
    };
    let mut all: Vec<_> = s.take_notices().into_iter().filter_map(attack).collect();
    all.sort();
    all
}

#[test]
fn a_fight_is_told_once() {
    let mut s = meadow(|_| Tile::default());
    s.with(|w| {
        people(w, 0, Swordsman1, 10, at(60, 60));
        people(w, 1, Swordsman1, 10, at(80, 64));
    });
    let is_over = |s: &State| (0..2).any(|p| s.movables.iter().all(|m| m.player != p));
    assert!(run_until(&mut s, 180, is_over));
    assert_eq!(told(&mut s), [(0, 1), (1, 0)], "each of them was attacked in one fight");
    let hit = |s: &mut State, at| s.with(|w| w.notify_hit(0, 1, at)).unwrap();
    // the same fight goes on, elsewhere is another one
    run(&mut s, FIGHT_ENDS / 1000 + 1);
    hit(&mut s, at(60, 60));
    hit(&mut s, at(75, 60));
    hit(&mut s, at(100, 60));
    hit(&mut s, at(160, 60));
    assert_eq!(told(&mut s), [(0, 1), (0, 1)]);
    run(&mut s, FIGHT_ENDS / 1000 - 1);
    hit(&mut s, at(100, 60));
    let mut copy = State::load(&s.save()).unwrap();
    for s in [&mut s, &mut copy] {
        s.take_notices();
        run(s, FIGHT_ENDS / 1000 - 1);
        hit(s, at(100, 60));
        assert_eq!(told(s), []);
        run(s, FIGHT_ENDS / 1000);
        hit(s, at(100, 60));
        assert_eq!(told(s), [(0, 1)], "after half a minute of peace it is a new one");
    }
}
