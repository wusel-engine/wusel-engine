// SPDX-License-Identifier: GPL-3.0-or-later

//! Players of another game: their land, their buildings, fights for them.

use super::war::{War, plus, show, world};
use super::*;
use crate::data::{Job, RANKS, SOLDIERS};
use crate::ground::Foreign;
use crate::object::Blocking;
use crate::settings::Control;

const GUEST: u8 = 1;

/// Player 0 has a headquarters in the west of a wide land, player 1 comes from another game.
fn with_guest() -> (War, Pt) {
    let players = [Control::Human, Control::Guest]
        .map(|control| PlayerSetup { control, ..PlayerSetup::human(Nation::Romans) });
    let mut land = S2Ground::flat(Size { w: 48, h: 32 }, Surface::MEADOW);
    land.share();
    let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
    let hq = Pt::new(12, 16);
    empty_headquarters(&mut state, 0, hq);
    state.command(0, &Command::Military { values: crate::data::MILITARY_SCALE }).unwrap();
    let place = plus(&state, hq, 16, 0);
    (War { state, hq: vec![hq], tower: Vec::new() }, place)
}

fn circle(state: &State, center: Pt, radius: u32, owner: u8) -> Vec<(Pt, Foreign)> {
    std::iter::once(center).chain(state.world.size().around(center, radius)).map(|p| (p, Foreign::held(owner))).collect()
}

fn guest_tower(war: &mut War, typ: BuildingType, at: Pt, troops: [u32; RANKS]) -> ObjId {
    let state = &mut war.state;
    state.set_foreign_land(&circle(state, at, 5, GUEST + 1));
    let place = state.place_for_guest(at).unwrap();
    let id = state.add_guest_building(typ, place, GUEST);
    state.set_guest_troops(id, troops);
    show(state, place);
    id
}

#[test]
fn land_of_guests_is_theirs() {
    let (mut war, place) = with_guest();
    let hq = war.hq[0];
    let id = guest_tower(&mut war, BuildingType::Watchtower, place, [2, 0, 1, 0, 0]);
    let state = &mut war.state;
    let owned = |state: &State, player: u8| state.world.size().points().filter(|&p| state.world.owner(p) == player + 1).count();
    let circle_5 = state.world.size().around(place, 5).count() + 1;
    assert_eq!(owned(state, GUEST), circle_5);
    let own = owned(state, 0);

    // A tower of the player reaches into it and gets nothing.
    let near = plus(state, hq, 7, 0);
    let tower = put(state, 0, BuildingType::Fortress, near);
    war.station(tower, 1, 0);
    let state = &mut war.state;
    assert_eq!(owned(state, GUEST), circle_5);
    let more = owned(state, 0);
    assert!(more > own);

    // When the guest loses his, the player's building has it at once, and what nobody
    // reaches stays the guest's as long as his game says so.
    state.set_guest_troops(id, [0; RANKS]);
    let left: Vec<_> =
        circle(state, place, 5, 0).into_iter().map(|(p, _)| (p, Foreign { owner: GUEST + 1, held: false })).collect();
    state.set_foreign_land(&left);
    let rest = owned(state, GUEST);
    assert!((1..circle_5).contains(&rest) && owned(state, 0) > more, "{rest} left");
    state.set_foreign_land(&circle(state, place, 5, 0));
    assert_eq!(owned(state, GUEST), 0);
    assert!(owned(state, 0) > more);
    state.remove_guest_building(id);
    assert!(state.world.size().points().all(|p| state.object_at(p).is_none() || state.world.owner(p) == 1));
    run(state, 500);
}

#[test]
fn guests_get_no_people_and_no_orders() {
    let (mut war, place) = with_guest();
    let id = guest_tower(&mut war, BuildingType::Fortress, place, [3, 0, 0, 0, 1]);
    let state = &mut war.state;
    assert_eq!(state.troops_by_rank(id), [3, 0, 0, 0, 1]);
    assert_eq!(state.player(GUEST).stock.people[SOLDIERS[0]], 3);
    run(state, 2000);
    assert_eq!(state.troops_by_rank(id), [3, 0, 0, 0, 1]);
    state.set_guest_troops(id, [1, 0, 2, 0, 1]);
    assert_eq!(state.troops_by_rank(id), [1, 0, 2, 0, 1]);
    assert_eq!(state.command(GUEST, &Command::DestroyBuilding { at: state.pos(id) }), Err(Refused::Player));
    assert!(!state.player(GUEST).defeated);
    state.remove_guest_building(id);
    assert_eq!(state.player(GUEST).stock.people[SOLDIERS[0]], 0);
    assert!(!state.player(GUEST).defeated, "only the other game knows");
    state.guest_is_defeated(GUEST);
    assert!(state.player(GUEST).defeated);
}

#[test]
fn obstacles_of_the_other_game() {
    let (mut war, _) = with_guest();
    let state = &mut war.state;
    let p = plus(state, war.hq[0], 4, 0);
    let before = state.quality(p, 0);
    assert_ne!(before, Quality::Nothing);
    state.set_obstacles(&[(p, Blocking::Single)]);
    assert_eq!(state.quality(p, 0), Quality::Nothing);
    assert!(!state.person_node(p));
    state.set_obstacles(&[(p, Blocking::None)]);
    assert_eq!(state.quality(p, 0), before);
}

/// The player attacks the fortress of a guest, who gets a new man in the middle of it, and
/// takes it.
#[test]
fn attack_on_a_guest() {
    let (mut war, place) = with_guest();
    let goal = guest_tower(&mut war, BuildingType::Fortress, place, [2, 0, 0, 0, 0]);
    let near = plus(&war.state, war.hq[0], 8, 0);
    let tower = war.build(0, BuildingType::Fortress, near);
    war.station(tower, 9, 4);
    assert!(war.state.military(tower).is_near_border());
    let at = war.state.pos(goal);
    show(&mut war.state, at);
    war.attack(0, goal, 8, true).unwrap();
    run_until(&mut war.state, 20_000, |s| s.troops_by_rank(goal)[0] < 2);
    war.state.set_guest_troops(goal, [2, 0, 0, 0, 0]);
    run_until(&mut war.state, 60_000, |s| s.node(goal).player == 0);
    let state = &mut war.state;
    // It has the room a fortress of this game needs.
    let wing = state.world.next(state.pos(goal), Dir::NW);
    assert!(matches!(state.get(state.object_at(wing).unwrap()).kind, crate::object::Kind::Extension(of) if of == goal));
    state.set_foreign_land(&circle(state, place, 5, 0));
    run(state, 3000);
    assert_eq!(state.world.owner(state.pos(goal)), 1);
    assert!(state.troops_by_rank(goal).iter().sum::<u32>() > 1);
    assert_eq!(state.player(GUEST).stock.people[SOLDIERS[0]], 0, "who was outside has not survived it");
}

/// The guest pulls his building down while soldiers fight for it.
#[test]
fn guest_building_disappears_under_attack() {
    let (mut war, place) = with_guest();
    let goal = guest_tower(&mut war, BuildingType::Watchtower, place, [0, 0, 6, 0, 0]);
    let near = plus(&war.state, war.hq[0], 8, 0);
    let tower = war.build(0, BuildingType::Fortress, near);
    war.station(tower, 9, 1);
    war.attack(0, goal, 8, true).unwrap();
    run_until(&mut war.state, 20_000, |s| s.building(goal).garrison.defender.is_some());
    run(&mut war.state, 60);
    war.state.remove_guest_building(goal);
    assert!(!war.state.exists(goal));
    run(&mut war.state, 5000);
    assert_eq!(war.state.troops_by_rank(tower).iter().sum::<u32>(), war.people(0, SOLDIERS[1]));
}

#[test]
fn a_guest_takes_a_building() {
    let (mut war, place) = with_guest();
    guest_tower(&mut war, BuildingType::Guardhouse, place, [1, 0, 0, 0, 0]);
    let near = plus(&war.state, war.hq[0], 9, 0);
    let tower = war.build(0, BuildingType::Watchtower, near);
    war.station(tower, 3, 0);
    let state = &mut war.state;
    let far = plus(state, near, 0, -4);
    assert_eq!(state.world.owner(far), 1);
    assert!(state.defender_falls(tower, [1, 0]));
    assert!(state.defender_falls(tower, 0..RANKS));
    assert_eq!(state.troops_by_rank(tower), [1, 0, 0, 0, 0]);
    state.guest_takes(tower, GUEST);
    assert_eq!(state.node(tower).player, GUEST);
    assert_eq!(state.world.owner(far), 0, "his land comes from the other game");
    assert_eq!(state.player(0).stock.people[SOLDIERS[0]], 0);
    state.set_guest_troops(tower, [0, 0, 2, 0, 0]);
    state.set_foreign_land(&circle(state, near, 6, GUEST + 1));
    assert_eq!(state.world.owner(far), GUEST + 1);
    run(state, 1000);
}

#[test]
fn a_guest_takes_the_headquarters() {
    let (mut war, _) = with_guest();
    let state = &mut war.state;
    let hq = state.building_at(war.hq[0]).unwrap();
    state.warehouse_mut(hq).change_people(Job::Private, 3);
    state.player_mut(0).change_people(Job::Private, 3);
    assert_eq!(state.troops_by_rank(hq)[0], 3);
    assert!(state.defender_falls(hq, [0]));
    run(state, 10);
    assert_eq!(state.player(0).stock.people[Job::Private], 2);
    state.guest_takes(hq, GUEST);
    assert!(!state.exists(hq));
    assert!(state.player(0).defeated);
    run(state, 1000);
}

/// Without guests nothing of all this is there.
#[test]
fn nobody_is_a_guest_by_himself() {
    let war = world(20, 12, 2);
    assert!((0..2).all(|p| !war.state.is_guest(p)));
}
