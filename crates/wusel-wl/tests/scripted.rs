// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script of the engine can do to a match, with the original data and tribes.

use crate::common;
use common::*;
use wusel_wl::ground::Dir;
use wusel_wl::scripted::Deed;
use wusel_wl::state::Note;
use wusel_wl::{Order, State};

const TRIBES: [&str; 5] = ["barbarians", "empire", "atlanteans", "frisians", "amazons"];

/// What a script hears now.
fn told(s: &mut State) -> Vec<Deed> {
    s.take_notes().into_iter().filter_map(|n| if let Note::Deed(d) = n { Some(d) } else { None }).collect()
}

/// The same after so many seconds more.
fn deeds(s: &mut State, seconds: u32) -> Vec<Deed> {
    let mut all = Vec::new();
    for _ in 0..seconds * 1000 / wusel_wl::STEP_MS {
        s.step();
        all.extend(told(s));
    }
    all
}

#[test]
fn wares_and_people_come_and_go() {
    for tribe in TRIBES {
        let Some(mut s) = begin("Crater.wmf", &[tribe], 1) else { return };
        let (log, soldier) = (s.data.ware("log").unwrap(), s.tribe(1).soldier);
        let before = s.count_wares(1, &[log], None);
        assert_eq!(s.script_give(1, log, 7, None), 7);
        assert_eq!(s.count_wares(1, &[log], None), before + 7, "{tribe}");
        assert_eq!((s.script_take(1, log, 3), s.count_wares(1, &[log], None)), (3, before + 4), "{tribe}");
        assert_eq!((s.script_take(1, log, 10_000), s.count_wares(1, &[log], None)), (before + 4, 0), "{tribe}");
        let soldiers = s.count_people(1, &[soldier], None);
        assert_eq!(s.script_people(1, soldier, 5, 4, None), 4);
        assert_eq!(s.count_people(1, &[soldier], None), soldiers + 4, "{tribe}");
        // the second player has nothing of it
        assert_eq!(s.count_people(2, &[soldier], None), soldiers, "{tribe}");
        // and it all goes on, also after loading
        let mut b = State::load(&s.save(), s.data.clone()).unwrap();
        minutes(&mut s, 2);
        minutes(&mut b, 2);
        assert_eq!(s.hash(), b.hash(), "{tribe}");
    }
}

#[test]
fn houses_stand_at_once_and_change_their_owner() {
    for tribe in TRIBES {
        let Some(mut s) = begin("Crater.wmf", &[tribe], 1) else { return };
        // (whoever gets a tower gets the ground around its walls as well: right beside the
        // headquarters that would burn, as after a fight)
        let home = (0..14).fold(s.as_building(headquarters(&s, 1)).unwrap().at, |p, _| s.ground.next(p, Dir::W));
        // the smallest one that holds land, and one that is only made out of another
        let mut kinds: Vec<_> = s.tribe(1).buildings.iter().map(|b| b.0).filter(|b| s.data.buildings[b.index()].conquers() > 0).collect();
        kinds.retain(|b| !s.data.buildings[b.index()].object.name.contains("headquarters") && !s.data.buildings[b.index()].object.name.contains("port"));
        kinds.sort_by_key(|b| s.data.buildings[b.index()].conquers());
        let (mut built, mut without) = (0, Vec::new());
        for kind in kinds {
            let name = s.data.buildings[kind.index()].object.name.clone();
            told(&mut s);
            // (some need a place at the water)
            let Some(tower) = s.script_building(1, kind, home, 40, true) else {
                let land = |o: u8, size: u8| s.ground.region(home, 40).filter(|p| s.ground[*p].owner == o && s.ground[*p].caps & wusel_wl::ground::caps::SIZE >= size).count();
                without.push(format!("{name}: out {}, land {:?}", s.is_out(1), [0, 1, 2].map(|o| [0, 1, 2, 3].map(|size| land(o, size)))));
                continue;
            };
            built += 1;
            assert_eq!((s.owner(tower), s.stationed_soldiers(tower).len()), (1, 1), "{name}");
            assert!(s.script_man(tower, 3) || s.stationed_soldiers(tower).len() == 1, "{name}");
            let inside = s.stationed_soldiers(tower).len();
            let at = s.as_building(tower).unwrap().at;
            assert!(s.script_give_tower(tower, 2), "{name}");
            let new = s.ground[at].standing.unwrap().id;
            assert_eq!((s.first_name(new), s.by_first_name(tower)), (tower, new), "{name}: a script knows it as before");
            assert_eq!((s.owner(new), s.stationed_soldiers(new).len(), s.ground[at].owner), (2, inside, 2), "{name}");
            assert_eq!(told(&mut s), [Deed::Finished { player: 1, at, kind }, Deed::Taken { player: 2, from: 1, at, kind }], "{name}");
            s.script_remove_building(new);
            assert!(s.as_building(s.by_first_name(tower)).is_none(), "{name}");
            minutes(&mut s, 1);
        }
        assert!(built >= 4, "{tribe}: {built}, no place for {without:#?}");
        let mut b = State::load(&s.save(), s.data.clone()).unwrap();
        minutes(&mut s, 2);
        minutes(&mut b, 2);
        assert_eq!(s.hash(), b.hash(), "{tribe}");
    }
}

#[test]
fn a_script_hears_of_a_house() {
    let Some(mut s) = begin("Crater.wmf", &["barbarians"], 1) else { return };
    let at = build(&mut s, 1, "barbarians_lumberjacks_hut").unwrap();
    let kind = s.data.building("barbarians_lumberjacks_hut").unwrap();
    let site = s.ground[at].standing.unwrap().id;
    let heard = deeds(&mut s, 20 * 60);
    assert!(heard.contains(&Deed::Finished { player: 1, at, kind }), "{heard:?}");
    let house = s.ground[at].standing.unwrap().id;
    assert!(house != site && s.first_name(house) == site && s.by_first_name(site) == house);
    assert!(s.obey(1, &Order::Remove { id: house, all: false }));
    assert!(deeds(&mut s, 60).contains(&Deed::Gone { player: 1, at, kind, by: 0 }));
}

#[test]
fn what_is_forbidden() {
    let Some(mut s) = begin("Crater.wmf", &["empire"], 1) else { return };
    let hut = s.data.building("empire_lumberjacks_house").unwrap();
    let there = |s: &State| s.ground.size.points().filter(|&p| s.can_build(1, hut, p)).count();
    let before = there(&s);
    s.script_forbid(1, &[hut], true);
    assert!(before > 0 && there(&s) == 0);
    s.script_forbid(1, &[hut], false);
    assert_eq!(there(&s), before);
}

#[test]
fn a_script_decides() {
    let Some(mut s) = begin("Crater.wmf", &["barbarians", "empire"], 1) else { return };
    s.set_usual_end(false);
    let all = s.warehouses(2);
    all.into_iter().for_each(|id| s.script_remove_building(id));
    minutes(&mut s, 1);
    assert!(!s.is_out(2) && !s.is_decided(), "nothing is left, but the script decides");
    s.script_lose(2);
    assert!(s.is_out(2) && !s.is_out(1) && !s.is_decided());
    s.decide(&[1]);
    assert!(s.is_decided() && !s.is_out(1));
    // whoever has lost gets nothing any more
    let log = s.data.ware("log").unwrap();
    assert_eq!((s.script_give(2, log, 5, None), s.script_give(1, log, 5, None)), (0, 5));
    // friends win together
    let mut s = begin("Crater.wmf", &["barbarians", "empire"], 1).unwrap();
    s.script_allies(1, 2);
    assert!(s.is_friend(1, 2) && s.is_friend(2, 1) && s.is_friend(1, 1));
}

#[test]
fn land_can_be_shown_for_a_while() {
    let Some(mut s) = begin("Crater.wmf", &["barbarians"], 1) else { return };
    let far = s.as_building(headquarters(&s, 2)).unwrap().at;
    assert!(!s.sees(1, far));
    s.script_reveal(1, far, 5, Some(10_000));
    assert!(s.sees(1, far));
    deeds(&mut s, 9);
    assert!(s.sees(1, far));
    deeds(&mut s, 2);
    assert!(!s.sees(1, far));
    // large circles do not meet themselves
    let nodes = s.ground.size.count();
    assert_eq!(s.circle(far, 1000).len(), nodes);
    assert!(s.connects(far, far));
}
