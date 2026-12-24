// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Attacks across the sea. The first tests are on the ring of [`sea`](super::sea), where
//! rocks keep everybody from going round on foot, the others between two islands.

use super::sea::{far, islands, place, ring};
use super::war::{War, surfaces};
use super::*;
use crate::data::{Job, MILITARY_SCALE, Quality, SOLDIERS};
use crate::figures::Phase;
use crate::figures::soldier::{Act, Task};
use crate::nature::Granite;
use crate::object::Kind;
use crate::path::Finder;
use crate::queries::Force;
use crate::settings::SeaAttack;
use crate::ships::ShipState;
use crate::visibility::{Fog, Memory};

const SERGEANT: usize = 2;
const GENERAL: usize = 4;

/// Three of the four sides of the ring belong to players, 0 above, 1 left and 2 right. The
/// last two have a harbour and a ship. The attacks come from player 2.
struct Shores {
    war: War,
    hq: [Pt; 3],
    harbor: [Pt; 3],
    /// Watchtowers of player 1: one near his harbour, which is empty, and one far away.
    near: ObjId,
    far: ObjId,
    /// The watchtower of player 2 with three privates and three generals.
    own: ObjId,
}

fn see_everything(state: &mut State, player: usize) {
    state.world.sight[player].see_everything();
}

fn hide(state: &mut State, player: usize, p: Pt) {
    let node = state.world.index(p);
    state.world.set_fog(node, player, Fog::Remembered(Box::new(Memory::default())));
}

/// The coast at a harbour place.
fn coast_at(state: &State, harbor: Pt) -> Pt {
    let place = state.world.seas.harbor_at(state.world.index(harbor)).unwrap();
    state.world.seas.coast(state.world.size(), place, 1).unwrap()
}

fn road_to(state: &mut State, player: u8, from: Pt, to: Pt) {
    let ends = [from, to].map(|house| state.world.next(house, Dir::SE));
    let route = state.way_for_road(ends[0], ends[1], false, 100).expect("a way for the road");
    state.command(player, &Command::BuildRoad { from: ends[0], route, boats: false }).unwrap();
}

fn site(state: &State, player: u8, near: Pt) -> Pt {
    let fits = |&p: &Pt| state.quality(p, player) >= Quality::House;
    let size = state.world.size();
    std::iter::once(near).chain(size.around(near, 2)).find(fits).expect("a place for a building")
}

fn shores() -> Shores {
    let mut state = ring(62, 64, 3);
    let size = state.world.size();
    see_everything(&mut state, 2);
    for i in 1..size.w.min(size.h) {
        for p in [Pt::new(i, i), Pt::new(size.h - i - 1, i)] {
            if p.x >= size.w || state.calc_quality(p) == Quality::Nothing {
                continue;
            }
            for p in [p, Pt::new(p.x + 1, p.y)] {
                if p.x < size.w {
                    state.place(p, Kind::Granite(Granite { kind: 0, size: 5 }));
                }
            }
            state.update_quality_around(p);
        }
    }
    let hq = [0, 1, 2].map(|player: usize| state.players[player].hq.unwrap());
    for (player, &at) in hq.iter().enumerate() {
        let id = state.building_at(at).unwrap();
        state.add_to_stock(id, &[], &[(Job::General, 3)]);
        state.command(player as u8, &Command::Military { values: MILITARY_SCALE }).unwrap();
    }
    let harbor = [1, 3, 6].map(|number| place(&state, number));
    for player in [1, 2] {
        let at = harbor[player];
        assert_eq!(state.quality(at, player as u8), Quality::Harbor);
        put(&mut state, player as u8, BuildingType::HarborBuilding, at);
        road_to(&mut state, player as u8, at, hq[player]);
        let coast = coast_at(&state, at);
        let out = |coast: u16, at: u16| i32::from(coast) + (i32::from(coast) - i32::from(at)) * 8;
        let water = size.wrap(out(coast.x, at.x), out(coast.y, at.y));
        state.launch_ship(player as u8, water).expect("a ship");
    }
    let mut war = War { state, hq: hq.to_vec(), tower: Vec::new() };
    let by = |p: Pt, x: i32, y: i32| Pt::new((i32::from(p.x) + x) as u16, (i32::from(p.y) + y) as u16);
    let mut tower = |player, number, x, y| {
        let at = site(&war.state, player, by(place(&war.state, number), x, y));
        let id = put(&mut war.state, player, BuildingType::Watchtower, at);
        war.tower.push(id);
        id
    };
    let near = tower(1, 3, 3, 2);
    let far = tower(1, 4, -1, -4);
    let own = tower(2, 6, -2, -2);
    war.station(own, 3, 0);
    war.station(own, 3, GENERAL);
    war.station(far, 6, 0);
    war.state.settings.options.sea_attack = SeaAttack::Free;
    Shores { war, hq, harbor, near, far, own }
}

impl Shores {
    fn state(&mut self) -> &mut State {
        &mut self.war.state
    }

    fn at(&self, id: ObjId) -> Pt {
        self.war.state.pos(id)
    }

    /// How many can attack over land and over sea.
    fn can_send(&self, at: Pt) -> (u32, u32) {
        let (state, mut finder) = (&self.war.state, Finder::default());
        (state.attackers_for(&mut finder, 2, at), state.sea_attackers_for(&mut finder, 2, at))
    }

    fn attack(&mut self, at: Pt, soldiers: u32) -> Result<(), Refused> {
        self.war.state.command(2, &Command::SeaAttack { at, soldiers, strong: true })
    }

    /// Nobody can attack this place.
    #[track_caller]
    fn refused(&mut self, at: Pt, why: Refused) {
        let before = self.war.troops(self.own);
        assert_eq!(self.can_send(at), (0, 0));
        assert_eq!(self.attack(at, 1), Err(why));
        assert_eq!(self.war.troops(self.own), before);
    }

    /// The order takes so many soldiers out of the watchtower.
    #[track_caller]
    fn sends(&mut self, at: Pt, soldiers: u32) {
        let before = self.war.troops(self.own);
        self.attack(at, soldiers).unwrap();
        assert_eq!(self.war.troops(self.own), before - soldiers as usize);
    }

    fn all_places(&self) -> [Pt; 6] {
        [self.hq[0], self.hq[1], self.harbor[0], self.harbor[1], self.at(self.near), self.at(self.far)]
    }

    #[track_caller]
    fn not_by_land(&self) {
        for at in self.all_places() {
            assert_eq!(self.can_send(at).0, 0, "{at:?}");
        }
    }
}

#[test]
fn no_sea_attacks_when_the_options_forbid_them() {
    for peaceful in [false, true] {
        let mut shores = shores();
        shores.war.station(shores.near, 6, 0);
        let options = &mut shores.state().settings.options;
        if peaceful {
            options.peaceful = true;
        } else {
            options.sea_attack = SeaAttack::Off;
        }
        shores.not_by_land();
        let [hq0, hq1, _, harbor, near, far] = shores.all_places();
        for at in [hq0, hq1, harbor, near, far] {
            shores.refused(at, Refused::Forbidden);
        }
    }
}

#[test]
fn what_can_be_attacked_across_the_sea() {
    let mut shores = shores();
    shores.not_by_land();
    let [hq0, hq1, empty, harbor, near, far] = shores.all_places();
    shores.refused(empty, Refused::NothingThere);
    // Not a building for soldiers.
    assert!(shores.war.state.quality(empty, 0) > Quality::Flag);
    put(shores.state(), 0, BuildingType::Woodcutter, empty);
    shores.refused(empty, Refused::Forbidden);
    // Too far from the coast.
    shores.refused(far, Refused::NobodyFree);
    // Nobody has moved in yet.
    shores.refused(near, Refused::Forbidden);
    shores.war.station(shores.near, 6, 0);
    for at in [hq0, hq1, near, harbor] {
        assert_eq!(shores.can_send(at), (0, 5), "{at:?}");
    }
    // What a computer player is told: three generals and two privates can go.
    let (state, mut finder) = (&shores.war.state, Finder::default());
    let force = Force { soldiers: 5, strength: 3 * 7 + 2 * 3 };
    let targets = state.attack_targets(&mut finder, 2);
    assert_eq!(targets.len(), 4);
    assert!(targets.iter().all(|t| (t.by_land, t.by_sea) == (Force::default(), force)));
    assert_eq!(state.sea_force(&mut finder, 2, 1), force);
    assert_eq!(state.sea_force(&mut finder, 0, 1), Force::default(), "no harbour");
    shores.sends(hq0, 1);
    shores.sends(hq1, 1);
    shores.sends(near, 1);
    shores.sends(harbor, 2);
    // One stays.
    assert_eq!(shores.war.troops(shores.own), 1);
    shores.refused(harbor, Refused::NobodyFree);
}

/// With the stricter option nobody lands where an enemy harbour stands.
#[test]
fn harbors_block_a_landing() {
    let mut shores = shores();
    shores.war.station(shores.near, 6, 0);
    shores.state().settings.options.sea_attack = SeaAttack::HarborsBlock;
    shores.not_by_land();
    let [hq0, hq1, empty, harbor, near, remote] = shores.all_places();
    for at in [hq1, near, remote] {
        shores.refused(at, Refused::NobodyFree);
    }
    shores.refused(empty, Refused::NothingThere);
    put(shores.state(), 0, BuildingType::Woodcutter, empty);
    shores.refused(empty, Refused::Forbidden);
    // Another building on a harbour place does not matter, and a harbour itself can always
    // be attacked.
    assert_eq!((shores.can_send(hq0), shores.can_send(harbor)), ((0, 5), (0, 5)));
    shores.sends(hq0, 1);
    shores.sends(harbor, 1);

    // Near harbour places that belong to nobody.
    let free = [7, 8].map(|number| place(&shores.war.state, number));
    let owner = |s: &Shores, p| s.war.state.world.owner(p);
    assert_eq!(free.map(|p| owner(&shores, p)), [0, 0]);
    let at = Pt::new((free[0].x + free[1].x) / 2 + 6, (free[0].y + free[1].y) / 2);
    let distance = far(&shores.war.state, at, free[1]);
    assert!((9..=12).contains(&distance), "{distance}");
    let size = shores.war.state.world.size();
    for p in std::iter::once(at).chain(size.around(at, 3)).collect::<Vec<_>>() {
        shores.state().world.set_owner(p, 2);
    }
    let barracks = put(shores.state(), 1, BuildingType::Barracks, at);
    shores.war.station(barracks, 2, 0);
    see_everything(shores.state(), 2);
    assert_eq!(free.map(|p| owner(&shores, p)), [0, 0]);
    assert_eq!(shores.can_send(at), (0, 3));
    shores.sends(at, 1);
}

#[test]
fn no_sea_attacks_on_friends() {
    let mut shores = shores();
    shores.war.station(shores.near, 6, 0);
    shores.state().settings.options.sea_attack = SeaAttack::HarborsBlock;
    let [hq0, hq1, empty, harbor, ..] = shores.all_places();
    put(shores.state(), 1, BuildingType::HarborBuilding, empty);
    shores.refused(hq1, Refused::NobodyFree);
    for (player, team) in [2, 1, 1].into_iter().enumerate() {
        shores.state().players[player].team = Some(team);
    }
    shores.state().start_pacts();
    shores.refused(harbor, Refused::Forbidden);
    shores.refused(hq1, Refused::Forbidden);
    // Out of sight, for the friend too.
    for player in [1, 2] {
        hide(shores.state(), player, hq0);
    }
    shores.refused(hq0, Refused::Forbidden);
    let node = shores.war.state.world.index(hq0);
    shores.state().world.set_fog(node, 1, Fog::Visible);
    // The friend's harbour does not stand in the way.
    assert_eq!(shores.can_send(hq0), (0, 5));
    shores.sends(hq0, 1);
}

/// Soldiers of a rank seen in a warehouse.
fn seen(state: &State, warehouse: ObjId, rank: usize) -> u32 {
    state.warehouse(warehouse).visual.people[SOLDIERS[rank]]
}

fn attackers(state: &State) -> Vec<ObjId> {
    let attacks = |id: &ObjId| state.mission(*id).is_some_and(|m| matches!(m.task, Task::Attack(_)));
    state.objects().map(|(id, _)| id).filter(attacks).collect()
}

#[test]
fn a_harbor_is_attacked_from_the_sea() {
    let mut shores = shores();
    let [target, home] = [shores.harbor[1], shores.harbor[2]];
    let (own, own_at, hq) = (shores.own, shores.at(shores.own), shores.hq[2]);
    let state = shores.state();
    road_to(state, 2, own_at, home);
    road_to(state, 2, own_at, hq);
    // One defender.
    let [there, here] = [target, home].map(|p| state.building_at(p).unwrap());
    state.add_to_stock(there, &[], &[(SOLDIERS[SERGEANT], 1)]);
    state.command(1, &Command::Reserve { at: target, rank: SERGEANT as u8, count: 0 }).unwrap();
    assert_eq!(seen(state, there, SERGEANT), 1);

    // They walk to the harbour, the ship does nothing yet.
    shores.sends(target, 1);
    shores.sends(target, 4);
    assert_eq!(shores.war.ranks(own), [0]);
    let ship = shores.war.state.players[2].ships[0];
    let state = shores.state();
    let on_board = |s: &State| s.ship(ship).figures.len();
    let moves = |s: &State| s.ship(ship).walk.moving;
    assert!(state.ship(ship).is_idle());
    assert_eq!(seen(state, here, GENERAL), 0);
    let way = 2 * far(state, own_at, home);
    run_until(state, way * 20 + 30, |s| !s.ship(ship).is_idle());
    assert_eq!(state.ship(ship).state, ShipState::ToHarbor);
    assert_eq!(seen(state, here, GENERAL), 1);

    // It takes everybody aboard who is there.
    let waiting = |s: &State| seen(s, here, 0) + seen(s, here, GENERAL);
    let mut count = 0;
    for _ in 0..60 {
        count = waiting(state) as usize;
        run(state, 1);
        if state.ship(ship).state == ShipState::AttackLoading {
            break;
        }
    }
    assert_eq!(state.ship(ship).state, ShipState::AttackLoading);
    assert_eq!(waiting(state), 0);
    assert!(count >= 2, "only {count} soldiers, the harbour would not fall");
    assert_eq!(on_board(state), count);
    let party = state.ship(ship).figures.clone();
    assert!(party.iter().all(|&s| state.act(s) == Act::Aboard));

    run_until(state, 200, moves);
    assert_eq!((state.ship(ship).state, on_board(state)), (ShipState::AttackSailing, count));
    let coast = coast_at(state, target);
    let way = far(state, state.pos(ship), coast);
    assert!(way > 2);
    run_until(state, way * 20 + 20, |s| !moves(s));
    assert_eq!((state.ship(ship).state, on_board(state)), (ShipState::AttackWaiting, count));
    assert_eq!(state.pos(ship), coast);
    // They get out one by one.
    for left in (0..count).rev() {
        run_until(state, 40, |s| on_board(s) <= left);
        assert_eq!(on_board(state), left);
    }
    run_until(state, 100, |s| !s.exists(there) || s.building(there).garrison.defender.is_some());
    assert!(state.exists(there), "the harbour has fallen without a fight");

    run_until(state, 1000, |s| s.building_at(target).is_none());
    assert!(matches!(state.get(state.object_at(target).unwrap()).kind, Kind::Fire(_)));
    let near = |s: &State, id: ObjId| s.exists(id) && far(s, s.pos(id), target) <= 5;
    let survivors: Vec<ObjId> = party.iter().copied().filter(|&s| near(state, s)).collect();
    assert!((1..=count).contains(&survivors.len()));

    // The ship waits for all of them.
    run_until(state, 100, moves);
    assert_eq!(state.ship(ship).state, ShipState::AttackReturning);
    assert_eq!(on_board(state), survivors.len());
    assert!(survivors.iter().all(|&s| state.act(s) == Act::TravelsHome));
    run_until(state, way * 20 + 20, |s| !moves(s));
    assert_eq!((state.ship(ship).state, state.pos(ship)), (ShipState::AttackUnloading, coast_at(state, home)));
    run_until(state, 200, |s| s.ship(ship).is_idle());

    // They go home, and others come for those who are dead.
    run_until(state, 1000, |s| s.military(own).troops.len() == 6);
    assert_eq!(waiting(state), 0);
    assert!(attackers(state).is_empty());
    let generals = state.military(own).troops.iter().filter(|&&s| state.soldier_rank(s) == GENERAL).count();
    assert!(generals >= 3, "{generals}");
}

/// The coast on the north-west of a harbour lies behind it; ships land somewhere else then.
#[test]
fn a_harbor_with_its_coast_behind_it() {
    let mut shores = shores();
    let target = shores.harbor[1];
    assert_eq!(shores.can_send(target).1, 5);
    let state = shores.state();
    let next = |p: Pt, dir| Size::new(62, 64).neighbour(p, dir);
    let (water, land) = (Some(Surface::WATER), Some(Surface::MEADOW));
    for y in target.y - 3..target.y + 3 {
        for x in target.x - 3..=target.x {
            if far(state, Pt::new(x, y), target) >= 2 {
                surfaces(state, Pt::new(x, y), water, water);
            }
        }
    }
    let west = next(target, Dir::W);
    surfaces(state, next(west, Dir::W), None, land);
    surfaces(state, next(west, Dir::NW), land, None);
    let north = next(next(target, Dir::NE), Dir::NW);
    surfaces(state, north, water, water);
    assert!(state.world.is_water(next(next(target, Dir::NW), Dir::NW)) && state.world.is_water(north));
    let places: Vec<Pt> = state.world.seas.harbors.iter().map(|h| h.pos).collect();
    state.set_harbors(&places);
    let coasts = Dir::ALL.map(|dir| state.world.sea_from_coast(next(target, dir)));
    let harbor = state.world.seas.harbor_at(state.world.index(target)).unwrap();
    assert_eq!(coast_at(state, target), next(target, Dir::NE), "{coasts:?} {:?}", state.world.seas.harbors[harbor]);

    assert_eq!(shores.can_send(target).1, 5);
    shores.sends(target, 5);
    let ship = shores.war.state.players[2].ships[0];
    let state = shores.state();
    run_until(state, 3000, |s| s.ship(ship).state == ShipState::AttackWaiting);
    assert!(far(state, state.pos(ship), target) <= 2);
    run_until(state, 1000, |s| s.ship(ship).state == ShipState::AttackReturning);
    assert!(matches!(state.get(state.object_at(target).unwrap()).kind, Kind::Fire(_)));
}

// Between two islands. Not in Return to the Roots' tests.

/// Player 0 has a harbour and a watchtower with five generals, player 1 only a headquarters
/// without soldiers.
struct Crossing {
    war: War,
    harbor: ObjId,
    tower: ObjId,
}

const CREW: u32 = 3;

fn crossing(ship: bool) -> Crossing {
    let mut state = islands(2);
    state.settings.options.sea_attack = SeaAttack::Free;
    see_everything(&mut state, 0);
    order(&mut state, Command::Military { values: MILITARY_SCALE }).unwrap();
    let hq = [0, 1].map(|player: usize| state.players[player].hq.unwrap());
    let at = place(&state, 3);
    let harbor = put(&mut state, 0, BuildingType::HarborBuilding, at);
    if ship {
        let coast = coast_at(&state, place(&state, 4));
        state.launch_ship(0, coast).unwrap();
    }
    let mut war = War { state, hq: hq.to_vec(), tower: Vec::new() };
    let tower_at = Pt::new(10, 6);
    let tower = war.build(0, BuildingType::Watchtower, tower_at);
    war.station(tower, 5, GENERAL);
    road_to(&mut war.state, 0, tower_at, at);
    Crossing { war, harbor, tower }
}

impl Crossing {
    fn attack(&mut self, at: Pt) {
        order(&mut self.war.state, Command::SeaAttack { at, soldiers: CREW, strong: true }).unwrap();
    }

    fn stage(&self) -> ShipState {
        self.war.state.ship(self.war.state.players[0].ships[0]).state
    }

    /// Until the ship has done its work and nobody is on the way any more, unless there is
    /// no harbour to go to.
    #[track_caller]
    fn finish(&mut self) {
        let ship = self.war.state.players[0].ships[0];
        run_until(&mut self.war.state, 9000, |s| {
            let there = |id: &ObjId| !s.events.kill.contains(id) && !s.ship(ship).figures.contains(id);
            (s.ship(ship).is_idle() || s.ship(ship).lost) && !attackers(s).iter().any(there)
        });
    }
}

#[test]
fn an_attack_across_the_sea_and_back() {
    let mut crossing = crossing(true);
    let (goal, tower) = (crossing.war.hq[1], crossing.tower);
    crossing.attack(goal);
    assert_eq!(crossing.war.troops(tower), 2);
    crossing.finish();
    assert!(crossing.war.state.building_at(goal).is_none());
    assert_eq!(crossing.war.troops(tower), 5);
    assert_eq!(crossing.war.people(0, Job::General), 5);
}

/// What the attack depends on goes at every stage of it.
#[test]
fn an_attack_across_the_sea_goes_wrong() {
    let stages = [
        ShipState::Idle,
        ShipState::ToHarbor,
        ShipState::AttackLoading,
        ShipState::AttackSailing,
        ShipState::AttackWaiting,
        ShipState::AttackReturning,
        ShipState::AttackUnloading,
    ];
    let one = |stage: ShipState, gone: [bool; 3], other_harbor: bool| {
        let mut crossing = crossing(true);
        let (goal, tower) = (crossing.war.hq[1], crossing.tower);
        let tower_at = crossing.war.state.pos(tower);
        if other_harbor {
            let at = place(&crossing.war.state, 1);
            put(&mut crossing.war.state, 0, BuildingType::HarborBuilding, at);
            road_to(&mut crossing.war.state, 0, tower_at, at);
        }
        crossing.attack(goal);
        let first = attackers(&crossing.war.state)[0];
        let harbor_at = crossing.war.state.attack_data(first).harbor.unwrap();
        let mut frames = 0;
        while crossing.stage() != stage {
            run(&mut crossing.war.state, 1);
            frames += 1;
            assert!(frames < 5000, "{stage:?} does not come, but {:?}", crossing.stage());
        }
        // Some are at the door and some outside.
        run(&mut crossing.war.state, 25);
        for (at, _) in [harbor_at, tower_at, goal].into_iter().zip(gone).filter(|&(_, gone)| gone) {
            if crossing.war.state.building_at(at).is_some() {
                crossing.war.state.destroy_at(at);
            }
            let faults = crossing.war.state.check();
            assert!(faults.is_empty(), "{stage:?} {gone:?}: {faults:#?}");
        }
        crossing.finish();
        let state = &crossing.war.state;
        let [no_harbor, no_tower, _] = gone;
        let lost = state.ship(state.players[0].ships[0]).lost;
        assert!(!lost || (no_harbor && !other_harbor), "{stage:?} {gone:?}: the ship is lost");
        if !no_harbor && !no_tower {
            assert_eq!(crossing.war.troops(tower), 5, "{stage:?} {gone:?}");
        }
    };
    let one = &one;
    std::thread::scope(|scope| {
        for stage in stages {
            scope.spawn(move || {
                for gone in 1..8 {
                    for other_harbor in [false, true] {
                        one(stage, [gone & 1 > 0, gone & 2 > 0, gone & 4 > 0], other_harbor);
                    }
                }
            });
        }
    });
}

#[test]
fn a_building_across_the_sea_is_taken() {
    let mut crossing = crossing(true);
    let at = Pt::new(30, 27);
    let goal = crossing.war.build(1, BuildingType::Barracks, at);
    let guard = crossing.war.station(goal, 1, 0)[0];
    crossing.war.weaken(guard);
    crossing.attack(at);
    crossing.finish();
    let war = &crossing.war;
    assert_eq!(war.state.node(goal).player, 0);
    // Two have room there, the third went home with the ship.
    let homes = war.troops(goal) + war.troops(crossing.tower);
    assert_eq!((war.troops(goal), homes), (2, 5));
}

/// Somebody who waits for a ship defends the harbour when nobody else is there.
#[test]
fn soldiers_who_wait_for_a_ship_defend_the_harbor() {
    let mut crossing = crossing(false);
    let harbor = crossing.harbor;
    let goal = crossing.war.hq[1];
    crossing.attack(goal);
    run_until(&mut crossing.war.state, 1000, |s| s.harbor(harbor).soldiers.len() == CREW as usize);
    // The enemy has a building on this island.
    let near = Pt::new(13, 13);
    let enemy = crossing.war.build(1, BuildingType::Watchtower, near);
    crossing.war.station(enemy, 6, GENERAL);
    let state = &mut crossing.war.state;
    see_everything(state, 1);
    state.command(1, &Command::Military { values: MILITARY_SCALE }).unwrap();
    let at = state.pos(harbor);
    state.command(1, &Command::Attack { at, soldiers: 5, strong: true }).unwrap();
    run_until(state, 1000, |s| s.building(harbor).garrison.defender.is_some());
    assert_eq!(state.harbor(harbor).soldiers.len(), 2);
    assert_eq!(state.soldiers_inside(harbor), 3);
    run_until(state, 9000, |s| !s.exists(harbor) || s.building(harbor).garrison.attackers.is_empty());
    let left = if state.exists(harbor) { state.harbor(harbor).soldiers.len() } else { 0 };
    assert!(left < 2, "nobody else has defended the harbour");
}

/// Nobody can walk from the building they have taken back to the ship: it leaves without him,
/// his old home does not count on him any more, and he looks for a way until he dies.
#[test]
fn the_way_back_to_the_ship_is_cut() {
    let mut crossing = crossing(true);
    let at = Pt::new(30, 27);
    let goal = crossing.war.build(1, BuildingType::Barracks, at);
    let guard = crossing.war.station(goal, 1, 0)[0];
    crossing.war.weaken(guard);
    crossing.attack(at);
    let goes_back = |s: &State| attackers(s).into_iter().find(|&id| s.act(id) == Act::ToShip);
    run_until(&mut crossing.war.state, 9000, |s| goes_back(s).is_some());
    let state = &mut crossing.war.state;
    let last = goes_back(state).unwrap();
    let generals = state.players[0].stock.people[Job::General];
    let center = state.pos(last);
    let size = state.world.size();
    for p in size.points().filter(|&p| size.distance(center, p) == 3).collect::<Vec<_>>() {
        surfaces(state, p, Some(Surface::LAVA), Some(Surface::LAVA));
    }
    run_until(state, 100, |s| s.fig(last).phase == Phase::Wander);
    assert_eq!(state.soldier(last).home, None);
    crossing.finish();
    assert_eq!((crossing.war.troops(goal), crossing.war.troops(crossing.tower)), (2, 2));
    run_until(&mut crossing.war.state, 9000, |s| !s.exists(last));
    assert_eq!(crossing.war.people(0, Job::General), generals - 1);
}
