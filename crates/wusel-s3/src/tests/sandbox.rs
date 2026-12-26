// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, people, goods and land put in by hand.

use super::*;

#[test]
fn houses_people_and_goods() {
    let mut s = village();
    s.with(|w| {
        let near = crate::geo::rings(at(56, 60), 0, 8).find(|&p| w.house_can_be_put(0, BuildingKind::Sawmill, p)).expect("room for a sawmill");
        assert!(!w.put_house(1, BuildingKind::Sawmill, near, false), "on somebody else's land");
        assert!(w.put_house(0, BuildingKind::Sawmill, near, false));
        let id = w.building_at(near).expect("a sawmill");
        assert!(w.s.buildings.get(id).unwrap().is_finished());
        assert!(w.put_people(0, MovableKind::Bearer, at(40, 50), 5));
        assert_eq!(w.count_movables(0, MovableKind::Bearer), 5);
        assert!(w.put_goods(Good::Plank, at(44, 60), 20));
        let there = || crate::geo::rings(at(44, 60), 0, 5).map(|p| u32::from(w.stack_size(p, Good::Plank))).sum::<u32>();
        assert_eq!(there(), 20);
        assert!(w.take_away(at(44, 60)));
        assert_eq!(w.stack_size(at(44, 60), Good::Plank), 0);
        assert!(w.take_away(near) && w.building_at(near).is_none());
    });
    check(&mut s);
    run(&mut s, 5);
    check(&mut s);
}

/// In nobody's land everything brings its own.
#[test]
fn a_tower_far_away() {
    let mut s = village();
    s.with(|w| {
        let far = at(120, 120);
        assert!(w.put_house(1, BuildingKind::Tower, far, false));
        let id = w.building_at(far).expect("a tower");
        let Part::Tower(tower) = &w.s.buildings.get(id).unwrap().part else { panic!("no tower") };
        assert!(tower.is_manned());
        assert_eq!(w.owner(at(130, 120)), Some(1));
        assert!(!w.put_land(0, at(130, 120), 3), "the tower holds it");
        assert!(w.put_land(0, at(50, 100), 12));
        assert_eq!((w.owner(at(50, 100)), w.owner(at(50, 111))), (Some(0), Some(0)));
        assert!(w.put_house(0, BuildingKind::Sawmill, at(20, 130), true));
        assert_eq!(w.owner(at(20, 130)), Some(0));
    });
    check(&mut s);
    run(&mut s, 5);
    check(&mut s);
}
