// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, people and goods put in by hand.

use super::*;
use crate::data::{Good, Job};

#[test]
fn houses_people_and_goods() {
    let (mut state, hq) = two_players(48, 32);
    let near = state.world.size().around(hq[0], 5);
    let at = near.into_iter().find(|&p| state.house_can_be_put(0, BuildingType::Sawmill, p, false)).expect("room");
    assert!(!state.put_house(1, BuildingType::Sawmill, at, false), "on somebody else's land");
    assert!(state.put_house(0, BuildingType::Sawmill, at, false));
    assert!(state.building_at(at).is_some());
    let store = state.warehouse_at(hq[0]).unwrap();
    let before = state.warehouse(store).goods(Good::Coins);
    assert!(state.put_goods(0, Good::Coins, at, 7));
    assert_eq!(state.warehouse(store).goods(Good::Coins), before + 7);
    assert!(state.take_away(at) && state.building_at(at).is_none());
}

/// A tower in nobody's land brings its own.
#[test]
fn a_tower_far_away() {
    let mut state = meadow(48, 32, 1);
    let (hq, far) = (Pt::new(10, 16), Pt::new(34, 16));
    assert!(state.put_house(0, BuildingType::Headquarters, hq, false));
    assert!(!state.put_house(0, BuildingType::Sawmill, far, false), "a sawmill holds no land");
    assert!(state.put_house(0, BuildingType::Watchtower, far, false));
    let tower = state.building_at(far).unwrap();
    assert_eq!((state.military(tower).troops.len(), state.world.owner(far)), (1, 1));
    assert!(state.put_people(0, Job::General, far, 200));
    assert_eq!(state.military(tower).troops.len() as u32, state.max_troops(tower));
    let store = state.warehouse_at(hq).unwrap();
    assert!(state.warehouse(store).people(Job::General) > 0, "the others are in the headquarters");
    assert!(state.take_away(far));
    assert_eq!(state.world.owner(far), 0);
}
