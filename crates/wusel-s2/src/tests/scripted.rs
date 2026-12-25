// SPDX-License-Identifier: GPL-3.0-or-later

//! What scripts can do, and what they hear of.

use super::war::{plus, world};
use super::*;
use crate::data::{Good, Job, SOLDIERS};
use crate::notes::Note;
use crate::object::Kind;

const MINUTE: u32 = 1200;

/// After saving and loading the match goes on in the same way.
#[track_caller]
fn same_after_loading(state: &State, frames: u32) {
    let (mut one, mut other) = (state.clone(), State::load(&state.save().unwrap()).unwrap());
    run(&mut one, frames);
    run(&mut other, frames);
    assert_eq!(one.hash(), other.hash());
}

#[test]
fn goods_come_and_go() {
    let (mut state, hq) = one_player(20, 16);
    assert_eq!(state.script_give(0, Good::Boards, 12, None), 12);
    assert_eq!(state.count_goods(0, Good::Boards, None), 12);
    assert_eq!(state.count_goods(0, Good::Boards, Some((right(hq, 4), 2))), 0, "none are near this place");
    assert_eq!(state.count_goods(0, Good::Boards, Some((right(hq, 2), 2))), 12);
    assert_eq!(state.script_take(0, Good::Boards, 5), 5);
    assert_eq!(state.script_take(0, Good::Boards, 50), 7, "there are no more");
    assert_eq!(state.players[0].stock.goods[Good::Boards], 0);
    assert_eq!(state.script_give(3, Good::Boards, 1, None), 0, "nobody is there");
    same_after_loading(&state, 100);
}

/// Shields of all nations are the same good.
#[test]
fn shields_count_as_one_good() {
    let (mut state, _) = one_player(20, 16);
    state.script_give(0, Good::ShieldVikings, 3, None);
    assert_eq!(state.count_goods(0, Good::ShieldJapanese, None), 3);
    assert_eq!(state.script_take(0, Good::ShieldRomans, 9), 3);
}

#[test]
fn people_come_into_a_storehouse() {
    let (mut state, hq) = one_player(20, 16);
    assert_eq!(state.script_people(0, Job::Geologist, 2, None), 2);
    assert_eq!(state.count_people(0, Job::Geologist, None), 2);
    assert_eq!(state.count_people(0, Job::Geologist, Some((hq, 0))), 2);
    assert_eq!(state.count_people(0, Job::Geologist, Some((right(hq, 5), 1))), 0);
}

#[test]
fn soldiers_come_into_a_tower_until_it_is_full() {
    let war = &mut world(20, 12, 2);
    let at = plus(&war.state, war.hq[0], 0, 6);
    let tower = war.build(0, BuildingType::Guardhouse, at);
    let room = war.state.max_troops(tower);
    for _ in 0..room {
        assert!(war.state.script_man(tower, 2));
    }
    assert!(!war.state.script_man(tower, 2), "full");
    assert_eq!(war.ranks(tower), vec![2; room as usize]);
    assert_eq!(war.state.count_people(0, SOLDIERS[2], Some((at, 0))), room);
}

#[test]
fn buildings_stand_at_once_or_are_built() {
    let (mut state, hq) = one_player(30, 24);
    state.take_notes();
    let near = right(hq, 4);
    let hut = state.script_building(0, BuildingType::Woodcutter, near, 4, true).unwrap();
    assert!(matches!(state.obj(hut).unwrap().kind, Kind::Building(_)));
    let at = state.pos(hut);
    assert!(state.take_notes().contains(&Note::BuildingFinished { player: 0, at, building: BuildingType::Woodcutter }));
    let site = state.script_building(0, BuildingType::Sawmill, Pt::new(hq.x - 4, hq.y), 4, false).unwrap();
    assert!(matches!(state.obj(site).unwrap().kind, Kind::Site(_)));
    let at = state.pos(site);
    assert!(state.take_notes().contains(&Note::SitePlaced { player: 0, at, building: BuildingType::Sawmill }));
    // A mine needs a mountain; land of nobody is no place for a sawmill.
    assert_eq!(state.script_building(0, BuildingType::CoalMine, near, 4, true), None);
    assert_eq!(state.script_building(0, BuildingType::Sawmill, Pt::new(0, 0), 1, true), None);
    state.script_remove_building(hut);
    assert!(state.obj(hut).is_none());
    same_after_loading(&state, 500);
}

/// A tower for somebody where nobody is: a soldier is inside, and the land is his.
#[test]
fn towers_can_stand_on_land_of_nobody() {
    let (mut state, _) = one_player(60, 40);
    let at = Pt::new(4, 4);
    assert_eq!(state.world.owner(at), 0);
    let tower = state.script_building(0, BuildingType::Watchtower, at, 2, true).unwrap();
    assert_eq!(state.military(tower).troops.len(), 1);
    assert_eq!(state.world.owner(state.pos(tower)), 1);
}

#[test]
fn a_tower_is_given_to_somebody_else_with_all_in_it() {
    let mut war = world(40, 24, 2);
    let at = plus(&war.state, war.hq[0], 0, 7);
    let tower = war.build(0, BuildingType::Watchtower, at);
    assert!(!war.state.script_give_tower(tower, 1), "nobody has ever been inside");
    war.station(tower, 3, 1);
    let before = war.state.world.owner(at);
    assert!(war.state.script_give_tower(tower, 1));
    assert_eq!((before, war.state.world.owner(at)), (1, 2));
    assert_eq!(war.ranks(tower), [1, 1, 1]);
    assert_eq!(war.state.count_people(0, SOLDIERS[1], None), 0);
    assert_eq!(war.state.count_people(1, SOLDIERS[1], None), 3);
    assert!(!war.state.players[0].defeated);
    let hq = war.state.object_at(war.hq[0]).unwrap();
    assert!(!war.state.script_give_tower(hq, 1), "a headquarters belongs to whoever has it");
    same_after_loading(&war.state, 500);
}

#[test]
fn treaties_begin_and_end_at_once() {
    let mut war = world(20, 12, 2);
    let can = |state: &State| [state.can_attack(0, 1), state.can_attack(1, 0)];
    assert_eq!(can(&war.state), [true; 2]);
    war.state.script_treaty(0, 1, true);
    assert_eq!(can(&war.state), [false; 2]);
    assert!(!war.state.is_ally(0, 1));
    run(&mut war.state, MINUTE);
    assert_eq!(can(&war.state), [false; 2], "it lasts");
    war.state.script_treaty(0, 1, false);
    assert_eq!(can(&war.state), [true; 2]);
    war.state.script_allies(0, 1);
    assert!(war.state.is_ally(0, 1) && war.state.is_ally(1, 0));
    war.state.script_peace(true);
    assert!(war.state.is_peace());
    war.state.script_peace(false);
    assert!(!war.state.is_peace());
}

#[test]
fn a_lookout_shows_a_part_of_the_map_for_a_while() {
    let (mut state, _) = one_player(60, 40);
    let at = Pt::new(4, 4);
    assert!(!state.sees(at, 0));
    state.script_reveal(0, at, 3, Some(100));
    let edge = Pt::new(7, 4);
    assert!(state.sees(at, 0) && state.sees(edge, 0) && !state.sees(Pt::new(9, 4), 0));
    same_after_loading(&state, 200);
    run(&mut state, 90);
    assert!(state.sees(edge, 0));
    run(&mut state, 20);
    assert!(!state.sees(at, 0) && !state.sees(edge, 0));
    assert_eq!(state.circle(at, 100).len(), 60 * 40, "every place once");
    state.script_reveal(0, at, 1, None);
    run(&mut state, 2 * MINUTE);
    assert!(state.sees(at, 0), "for ever");
}

/// Without a warehouse a player is out, unless a script says who wins.
#[test]
fn the_script_says_who_is_out() {
    for usual in [true, false] {
        let mut war = world(20, 12, 2);
        war.state.settings.objective = crate::settings::Objective::TotalDomination;
        war.state.set_usual_end(usual);
        let hq = war.state.object_at(war.hq[1]).unwrap();
        assert!(war.state.holds_on(1));
        war.state.script_remove_building(hq);
        run(&mut war.state, 10);
        assert!(!war.state.holds_on(1));
        assert_eq!(war.state.players[1].defeated, usual);
        assert_eq!(war.state.decided, usual);
        war.state.script_lose(1);
        assert!(war.state.players[1].defeated);
        assert_eq!(war.state.decided, usual);
        same_after_loading(&war.state, 100);
    }
}

#[test]
fn a_script_forbids_buildings() {
    let (mut state, hq) = one_player(30, 24);
    let huts = [BuildingType::Woodcutter, BuildingType::Fishery];
    let at = right(hq, 4);
    let build = |state: &mut State| order(state, Command::Build { building: BuildingType::Woodcutter, at });
    state.script_forbid(0, &huts, true);
    state.script_forbid(0, &huts, true);
    assert_eq!(state.players[0].forbidden.len(), 2);
    assert!(build(&mut state).is_err());
    state.script_forbid(0, &huts, false);
    assert!(build(&mut state).is_ok());
}

/// Water parts the land; whatever is built on it does not.
#[test]
fn places_that_people_can_walk_between() {
    let size = Size::new(40, 20);
    let mut land = S2Ground::flat(size, Surface::MEADOW);
    for p in size.points().filter(|p| p.x % 20 < 4) {
        land.set_surfaces(p, Surface::WATER, Surface::WATER);
    }
    let players = [PlayerSetup::human(Nation::Romans)];
    let mut state = State::new(Land::S2(land), &players, settings()).unwrap();
    for p in size.points() {
        state.update_quality(p);
    }
    let (west, east) = (Pt::new(10, 10), Pt::new(30, 10));
    assert!(state.connects(west, Pt::new(14, 3)));
    assert!(!state.connects(west, east));
    assert!(!state.connects(Pt::new(1, 10), Pt::new(1, 10)), "nobody stands in the water");
    assert!(!state.connects(west, Pt::new(100, 10)), "not on the map");
    let other = State::load(&state.save().unwrap()).unwrap();
    assert!(other.connects(west, Pt::new(14, 3)) && !other.connects(west, east));
}

#[test]
fn fights_and_recruits_are_news() {
    let mut war = world(20, 12, 2);
    let towers = [0, 1].map(|player| {
        let at = plus(&war.state, war.hq[usize::from(player)], 0, 6);
        war.build(player, BuildingType::Watchtower, at)
    });
    war.station(towers[0], 6, 4);
    war.station(towers[1], 1, 0);
    let goal = war.state.pos(towers[1]);
    war.state.make_visible_around(goal, 1, 0);
    war.attack(0, towers[1], 5, true).unwrap();
    war.state.take_notes();
    let mut attacked = false;
    let mut died = Vec::new();
    for _ in 0..20_000 {
        run(&mut war.state, 1);
        attacked |= war.state.obj(towers[1]).is_some() && war.state.attackers_of(towers[1]).contains(0usize);
        died.extend(war.state.take_notes().into_iter().filter(|n| matches!(n, Note::SoldierDied { .. })));
        // (whoever has won goes in while the other one still falls)
        if war.state.node(towers[1]).player == 0 && !died.is_empty() {
            break;
        }
    }
    assert!(attacked);
    assert!(died.iter().any(|n| matches!(n, Note::SoldierDied { player: 1, by: Some(0), rank: 0, .. })), "{died:?}");

    let (mut state, hq) = one_player(20, 16);
    order(&mut state, Command::Military { values: crate::data::MILITARY_SCALE }).unwrap();
    for good in [Good::Beer, Good::Sword, Good::ShieldRomans] {
        state.script_give(0, good, 3, None);
    }
    state.script_people(0, Job::Helper, 5, None);
    state.script_forbid_soldiers(0, true);
    run(&mut state, 3_000);
    assert_eq!(state.count_people(0, Job::Private, None), 0, "nobody may");
    state.script_forbid_soldiers(0, false);
    state.take_notes();
    let mut recruits = 0;
    for _ in 0..5_000 {
        run(&mut state, 1);
        for note in state.take_notes() {
            if let Note::Recruited { player, at, count } = note {
                assert_eq!((player, at), (0, hq));
                recruits += count;
            }
        }
    }
    assert_eq!(recruits, 3);
    assert_eq!(state.count_people(0, Job::Private, None), 3);
}
