// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules keep for those who look at a game: fights that are told
//! once, the history, and what is new on the land and in the fog.

use super::*;
use crate::fog::View;
use crate::ground::Ground;
use crate::history::{PERIOD, Sample};
use crate::notify::FIGHT_ENDS;
use MovableKind::{Swordsman1, Swordsman3};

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

#[test]
fn the_history_has_a_sample_every_minute() {
    let mut s = village();
    s.with(|w| people(w, 0, Swordsman3, 4, at(60, 60)));
    let begin = s.read().unwrap().sample(0);
    run(&mut s, 3 * PERIOD / 1000 - 1);
    assert_eq!(s.history(0).len(), 3);
    assert_eq!(s.history(0)[0], begin);
    assert!(begin.soldiers >= 4 && begin.land > 100 && begin.buildings == 1);
    s.step();
    let now = s.read().unwrap().sample(0);
    run(&mut s, 1);
    assert_eq!((s.history(0).len(), s.history(9).len()), (4, 0));
    assert_eq!(State::load(&s.save()).unwrap().history(0), s.history(0));
    assert_ne!(now, Sample::default());
}

/// A view that looks only at what the counters tell has the same picture as
/// one that looks at everything.
#[test]
fn nothing_new_is_missed() {
    let mut s = varied_land(3, &Default::default());
    turmoil(&mut s, 3, 60);
    let (width, height) = s.size();
    type Look = (u8, Landscape, Option<u8>, View);
    let look = |s: &State, x: i32, y: i32| -> Look {
        let (land, p) = (s.land().unwrap(), at(x, y));
        (land.height(p), land.landscape(p), land.owner(p), s.read().unwrap().view(0, p))
    };
    let row = |s: &State, y: usize| (0..width).map(|x| look(s, x, y as i32)).collect::<Vec<_>>();
    let mut picture: Vec<Vec<Look>> = (0..height as usize).map(|y| row(&s, y)).collect();
    let news = |s: &State| (s.land().unwrap().changed().last(), s.read().unwrap().view_changed(0).last());
    let (mut seen, mut looked, mut changed) = (news(&s), 0, 0);
    for second in 0..240 {
        run(&mut s, 1);
        let mut rows: Vec<usize> = s.land().unwrap().changed().since(seen.0).collect();
        rows.extend(s.read().unwrap().view_changed(0).since(seen.1));
        rows.sort();
        rows.dedup();
        looked += rows.len();
        for y in rows {
            let new = row(&s, y);
            changed += (new != picture[y]) as usize;
            picture[y] = new;
        }
        seen = news(&s);
        if second % 20 == 19 {
            assert!((0..height as usize).all(|y| picture[y] == row(&s, y)), "after {second} s");
        }
    }
    assert!(changed > 100 && looked < 240 * height as usize / 2, "{changed} of {looked} rows have changed");
    // another state counts anew
    let copy = State::load(&s.save()).unwrap();
    assert_eq!(copy.land().unwrap().changed().last(), 0);
    // the winner sees everything
    let before = s.read().unwrap().view_changed(0).last();
    s.players.iter_mut().for_each(|p| p.sees_all = false);
    s.with(|w| w.lift_fog(0));
    assert_eq!(s.read().unwrap().view_changed(0).since(before).count(), height as usize);
}
