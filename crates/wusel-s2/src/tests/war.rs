// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Attacks between two watchtowers and on headquarters.

use super::*;
use crate::buildings::warehouse::{Item, Orders};
use crate::data::{Good, HIT_POINTS, Job, MILITARY_SCALE, RANKS, SOLDIERS};
use crate::figures::Phase;
use crate::figures::carrier::CarrierKind;
use crate::figures::soldier::{Act, Task};
use crate::ground::Ground;
use crate::object::Kind;
use crate::path::Finder;
use crate::settings::OnCapture;
use crate::visibility::Fog;
use crate::walking::STEP;

/// Every player has an empty headquarters and, except where the test does it differently, a
/// watchtower nobody has moved into yet.
pub(super) struct War {
    pub state: State,
    pub hq: Vec<Pt>,
    pub tower: Vec<ObjId>,
}

fn at(state: &State, id: ObjId) -> Pt {
    state.pos(id)
}

pub(super) fn plus(state: &State, p: Pt, x: i32, y: i32) -> Pt {
    let size = state.world.size();
    Pt::new(
        (i32::from(p.x) + x).rem_euclid(i32::from(size.w)) as u16,
        (i32::from(p.y) + y).rem_euclid(i32::from(size.h)) as u16,
    )
}

pub(super) fn show(state: &mut State, p: Pt) {
    for player in 0..state.players.len() as u8 {
        state.make_visible_around(p, 1, player);
    }
}

/// Headquarters in rows, spread evenly.
pub(super) fn world(w: u16, h: u16, players: usize) -> War {
    let mut state = meadow(w, h, players);
    let columns = (1..).find(|c| c * c >= players).unwrap();
    let rows = players.div_ceil(columns);
    let mut hq = Vec::new();
    for row in 0..rows {
        let here = columns.min(players - row * columns);
        for column in 0..here {
            let (dx, dy) = (w / here as u16, h / rows as u16);
            hq.push(Pt::new(dx / 2 + column as u16 * dx, dy / 2 + row as u16 * dy));
        }
    }
    for (player, &p) in hq.iter().enumerate() {
        empty_headquarters(&mut state, player as u8, p);
        show(&mut state, p);
        state.command(player as u8, &Command::Military { values: MILITARY_SCALE }).unwrap();
    }
    War { state, hq, tower: Vec::new() }
}

fn war_of(w: u16, h: u16, players: usize) -> War {
    let mut war = world(w, h, players);
    for player in 0..2 {
        let p = plus(&war.state, war.hq[player], 0, 6);
        war.build(player as u8, BuildingType::Watchtower, p);
    }
    war
}

fn war() -> War {
    war_of(20, 12, 2)
}

impl War {
    pub fn build(&mut self, player: u8, typ: BuildingType, p: Pt) -> ObjId {
        let id = put(&mut self.state, player, typ, p);
        show(&mut self.state, p);
        self.tower.push(id);
        id
    }

    /// Soldiers who are in the building at once.
    pub fn station(&mut self, building: ObjId, count: usize, rank: usize) -> Vec<ObjId> {
        self.station_some(building, count, rank, false)
    }

    pub fn station_some(&mut self, building: ObjId, count: usize, rank: usize, armored: bool) -> Vec<ObjId> {
        let state = &mut self.state;
        let (p, player) = (state.pos(building), state.node(building).player);
        let before = state.military(building).troops.len();
        let mut all = Vec::new();
        for _ in 0..count {
            let soldier = state.new_soldier(SOLDIERS[rank], p, player, building);
            state.world.add_figure(p, soldier);
            state.player_mut(player).change_people(SOLDIERS[rank], 1);
            if armored {
                state.fig_mut(soldier).armored = true;
                state.player_mut(player).stock.armored[rank] += 1;
            }
            state.walk_to_goal(soldier);
            all.push(soldier);
        }
        assert_eq!(state.military(building).troops.len(), before + count);
        all
    }

    pub fn attack(&mut self, player: u8, goal: ObjId, soldiers: u32, strong: bool) -> Result<(), Refused> {
        let at = self.state.pos(goal);
        self.state.command(player, &Command::Attack { at, soldiers, strong })
    }

    pub fn can_send(&self, player: u8, at: Pt) -> u32 {
        self.state.attackers_for(&mut Finder::default(), player, at)
    }

    pub fn troops(&self, building: ObjId) -> usize {
        self.state.military(building).troops.len()
    }

    pub fn ranks(&self, building: ObjId) -> Vec<usize> {
        self.state.military(building).troops.iter().map(|&s| self.state.soldier_rank(s)).collect()
    }

    /// Soldiers by rank.
    fn counts(&self, building: ObjId) -> [u32; RANKS] {
        let mut counts = [0; RANKS];
        for rank in self.ranks(building) {
            counts[rank] += 1;
        }
        counts
    }

    pub fn leaving(&self, building: ObjId) -> Vec<ObjId> {
        self.state.building(building).garrison.leaving.iter().copied().collect()
    }

    fn defender(&self, building: ObjId) -> Option<ObjId> {
        self.state.building(building).garrison.defender
    }

    fn owner(&self, building: ObjId) -> u8 {
        self.state.node(building).player
    }

    pub fn people(&self, player: u8, job: Job) -> u32 {
        self.state.player(player).stock.people[job]
    }

    pub fn road_between(&mut self, player: u8, from: Pt, to: Pt) {
        let ends = [from, to].map(|p| self.state.world.next(p, Dir::SE));
        let route = self.state.way_for_road(ends[0], ends[1], false, 100).expect("no way for a road");
        self.state.command(player, &Command::BuildRoad { from: ends[0], route, boats: false }).unwrap();
    }

    #[track_caller]
    pub fn until(&mut self, max: u32, done: impl Fn(&State) -> bool) -> u32 {
        run_until(&mut self.state, max, done)
    }

    /// His step ends in so many frames.
    fn step_ends_in(&mut self, id: ObjId, frames: u32) {
        let state = &mut self.state;
        assert!(state.walk(id).timer.is_some(), "{id:?} does not walk");
        state.stop_walk_timer(id);
        let timer = state.events.add(id, frames, STEP);
        state.walk_mut(id).timer = Some(timer);
    }

    /// Puts somebody so that his current or next step leads to `p`.
    fn move_to(&mut self, id: ObjId, p: Pt) {
        let state = &mut self.state;
        let from = state.pos(id);
        if let Some(building) = state.building_at(from)
            && state.walk(id).moving
        {
            state.close_door(building);
        }
        let west = state.world.next(p, Dir::W);
        state.world.remove_figure(from, id);
        state.get_mut(id).pos = west;
        state.world.add_figure(west, id);
        if state.walk(id).moving {
            state.walk_mut(id).dir = Dir::E;
        } else {
            state.start_walking(id, Dir::E);
        }
    }

    /// The next hit is the last one.
    pub fn weaken(&mut self, soldier: ObjId) {
        self.state.soldier_mut(soldier).hit_points = 1;
    }
}

fn fight_at(state: &State, p: Pt) -> bool {
    match state.world.figures(p) {
        [only] => matches!(state.get(*only).kind, Kind::Fight(_)),
        _ => false,
    }
}

fn stand_together(state: &mut State) {
    state.start_pacts();
}

#[test]
fn soldiers_for_an_attack() {
    let mut war = world(56, 38, 3);
    for &p in &war.hq.clone() {
        let hq = war.state.building_at(p).unwrap();
        war.state.add_to_stock(hq, &[], &[(Job::General, 5)]);
    }
    let hq = war.hq.clone();
    let p = right(hq[0], 7);
    let own = war.build(0, BuildingType::Watchtower, p);
    let p = Pt::new(hq[1].x - 7, hq[1].y);
    let near = war.build(1, BuildingType::Watchtower, p);
    let p = Pt::new(hq[1].x + 3, hq[1].y + 1);
    let far = war.build(1, BuildingType::Watchtower, p);
    war.station(own, 5, 4);
    war.station(own, 1, 2);
    war.station(near, 6, 4);
    war.station(far, 6, 0);
    let [own, near, far] = [own, near, far].map(|id| at(&war.state, id));

    // Nobody to attack with.
    for p in [hq[0], hq[1], own, near, far] {
        assert_eq!(war.can_send(2, p), 0);
    }
    for p in [hq[1], near, far] {
        assert_eq!(war.can_send(1, p), 0, "an own building");
    }
    assert_eq!(war.can_send(1, hq[0]), 5);
    assert_eq!(war.can_send(1, hq[2]), 5);
    // Two of the building farther away reach this one.
    assert_eq!(war.can_send(1, own), 7);
    for p in [hq[0], own] {
        assert_eq!(war.can_send(0, p), 0, "an own building");
    }
    assert_eq!(war.can_send(0, hq[1]), 5);
    assert_eq!(war.can_send(0, hq[2]), 5);
    assert_eq!(war.can_send(0, near), 5);
    assert_eq!(war.can_send(0, far), 2);

    war.state.settings.options.peaceful = true;
    for player in [0, 1] {
        for p in [hq[0], hq[1], hq[2], own, near] {
            assert_eq!(war.can_send(player, p), 0);
        }
    }
}

#[test]
fn who_goes_to_an_attack() {
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 3, 0);
    war.station(own, 3, 4);
    let hq = war.hq[1];
    let hut = put(&mut war.state, 1, BuildingType::Woodcutter, Pt::new(hq.x - 2, hq.y - 3));
    let store = put(&mut war.state, 1, BuildingType::Storehouse, Pt::new(hq.x - 2, hq.y));
    for id in [hut, store] {
        let p = at(&war.state, id);
        show(&mut war.state, p);
    }
    let goal_at = at(&war.state, goal);
    let refused = |war: &mut War, goal: ObjId, left: usize| {
        assert_eq!(war.can_send(0, at(&war.state, goal)), 0);
        assert!(war.attack(0, goal, 1, true).is_err());
        assert_eq!(war.troops(own), left);
    };

    // A friend.
    for player in &mut war.state.players {
        player.team = Some(1);
    }
    stand_together(&mut war.state);
    refused(&mut war, goal, 6);
    war.state.players[1].team = Some(2);
    stand_together(&mut war.state);

    refused(&mut war, hut, 6);
    refused(&mut war, store, 6);
    // Nobody has moved in yet.
    assert!(war.state.sees(goal_at, 0));
    refused(&mut war, goal, 6);
    war.station(goal, 1, 0);
    // Not to be seen.
    let i = war.state.world.index(goal_at);
    war.state.world.set_fog(i, 0, Fog::Unseen);
    refused(&mut war, goal, 6);
    war.state.world.set_fog(i, 0, Fog::Visible);

    assert_eq!(war.ranks(own), [0, 0, 0, 4, 4, 4]);
    war.attack(0, goal, 1, true).unwrap();
    assert_eq!(war.ranks(own), [0, 0, 0, 4, 4]);
    war.attack(0, goal, 1, false).unwrap();
    assert_eq!(war.ranks(own), [0, 0, 4, 4]);
    // One stays, whatever is ordered.
    war.attack(0, goal, 3, false).unwrap();
    assert_eq!(war.ranks(own), [4]);
    refused(&mut war, goal, 1);
}

#[test]
fn limits_for_troops() {
    let mut war = war();
    let tower = war.tower[0];
    let place = at(&war.state, tower);
    let limits = [3, 5, 7, 9, 11];
    for (rank, count) in limits.into_iter().enumerate() {
        order(&mut war.state, Command::TroopLimit { at: place, rank: rank as u8, count }).unwrap();
    }
    assert_eq!(war.state.military(tower).limits, limits);
    let refused = order(&mut war.state, Command::TroopLimit { at: place, rank: RANKS as u8, count: 13 });
    assert_eq!(refused, Err(Refused::Value));
    assert_eq!(war.state.military(tower).limits, limits);
}

#[test]
fn a_watchtower_is_taken() {
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 1, 0);
    war.station(own, 5, 4);
    war.station(goal, 1, 0);
    war.station(goal, 1, 1);
    let hq = war.state.building_at(war.hq[0]).unwrap();
    war.state.add_to_stock(hq, &[], &[(Job::Sergeant, 10)]);
    let ends = [at(&war.state, own), war.hq[0]];
    war.road_between(0, ends[0], ends[1]);

    war.attack(0, goal, 1, false).unwrap();
    war.attack(0, goal, 5, false).unwrap();
    assert_eq!((war.troops(own), war.troops(goal)), (1, 2));
    let goal_at = at(&war.state, goal);
    let distance = war.state.world.size().distance(ends[0], goal_at);
    // One goes out to meet them.
    war.until(distance * 20 + 30, |s| s.military(goal).troops.len() == 1);
    assert_eq!(war.troops(goal) + war.leaving(goal).len(), 2);
    let (weak, stronger) = (war.people(1, Job::Private), war.people(1, Job::PrivateFirstClass));
    let generals = war.people(0, Job::General);

    // The other one waits until somebody is at the flag.
    assert_eq!(war.defender(goal), None);
    war.until(300, |s| s.military(goal).troops.is_empty());
    assert!(war.defender(goal).is_some());
    let flag = war.state.flag_place(goal);
    let there = war.state.world.figures(flag).to_vec();
    assert_eq!(there.len(), 1);
    assert_eq!(war.state.fig(there[0]).player, 0);
    assert!(matches!(war.state.mission(there[0]).unwrap().task, Task::Attack(_)));

    war.until(1000, |s| s.military(goal).capturing);
    war.until(200, |s| !s.military(goal).capturing);
    assert_eq!(war.owner(goal), 0);
    assert!(war.troops(goal) > 1);
    assert_eq!(war.people(1, Job::Private), weak - 1);
    // The headquarters sends others.
    war.until(800, |s| s.military(own).troops.len() == 6);
    assert!(war.people(0, Job::General) <= generals);
    assert!((stronger - 1..=stronger).contains(&war.people(1, Job::PrivateFirstClass)));
    assert!(war.troops(goal) > 2);
    // (three steps away some land is as near to the enemy's headquarters: it stays his)
    for p in war.state.world.size().around(goal_at, 2).collect::<Vec<_>>() {
        assert_eq!(war.state.world.owner(p), 1, "{p:?}");
    }
    let notes: Vec<_> = war.state.take_notes().into_iter().map(|n| format!("{n:?}")).collect();
    for message in ["UnderAttack", "Lost", "Captured"] {
        assert!(notes.iter().any(|n| n.contains(message)), "{message} not in {notes:?}");
    }
}

#[test]
fn armor_goes_before_a_hit_point() {
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station_some(own, 2, 4, true);
    war.station(own, 1, 4);
    war.station_some(goal, 1, 0, true);
    let armored = |s: &State| {
        let troops = &s.military(own).troops;
        let with = troops.iter().filter(|&&t| s.fig(t).armored).count();
        (with, troops.len() - with)
    };
    // Strong ones wear armour, weak ones do not.
    war.attack(0, goal, 1, true).unwrap();
    assert_eq!(armored(&war.state), (1, 1));
    war.attack(0, goal, 1, false).unwrap();
    assert_eq!(armored(&war.state), (1, 0));
    let (weak, with) = (war.people(1, Job::Private), war.state.player(1).stock.armored[0]);

    let distance = war.state.world.size().distance(at(&war.state, own), at(&war.state, goal));
    war.until(distance * 20 + 60, |s| s.building(goal).garrison.defender.is_some());
    let defender = war.defender(goal).unwrap();
    let flag = war.state.flag_place(goal);
    assert_eq!(war.state.world.figures(flag).len(), 1);
    war.until(1000, |s| !s.fig(defender).armored);
    assert_eq!(war.state.player(1).stock.armored[0], with - 1);
    assert_eq!(war.people(1, Job::Private), weak);
    assert_eq!(war.state.soldier(defender).hit_points, HIT_POINTS[0]);
}

#[test]
fn a_soldier_on_his_way_stays_if_he_cannot_go_home() {
    let mut war = war();
    let tower = war.tower[0];
    let mut values = MILITARY_SCALE;
    values[4] = 0;
    order(&mut war.state, Command::Military { values }).unwrap();
    let hq_at = war.hq[0];
    let hq = war.state.building_at(hq_at).unwrap();
    war.state.add_to_stock(hq, &[], &[(Job::Private, 2)]);
    let before = war.state.warehouse(hq).people(Job::Private);
    assert!(before > 0);
    let place = at(&war.state, tower);
    war.road_between(0, place, hq_at);
    war.state.regulate_troops(tower);
    let one_leaves = |war: &War| {
        assert_eq!(war.troops(tower), 0);
        assert_eq!(war.leaving(hq).len(), 1);
        assert_eq!(war.state.warehouse(hq).people(Job::Private) + 1, before);
    };
    one_leaves(&war);
    let stop = Orders { stop: true, ..Orders::default() };
    order(&mut war.state, Command::Inventory { at: hq_at, item: Item::Job(Job::Private), orders: stop }).unwrap();
    order(&mut war.state, Command::TroopLimit { at: place, rank: 0, count: 0 }).unwrap();
    one_leaves(&war);
    war.until(500, |s| s.military(tower).troops.len() == 1);
    assert_eq!(war.state.warehouse(hq).people(Job::Private) + 1, before);
    assert!(war.leaving(tower).is_empty());
}

fn trained(single: bool) -> [u32; RANKS] {
    let mut war = war();
    war.state.settings.options.train_single_soldier = single;
    let tower = war.tower[0];
    for rank in 0..3 {
        war.station(tower, 1, rank);
    }
    let hq_at = war.hq[0];
    let place = at(&war.state, tower);
    war.road_between(0, place, hq_at);
    let hq = war.state.building_at(hq_at).unwrap();
    war.state.add_to_stock(hq, &[(Good::Coins, 1)], &[]);
    war.state.search_coins(tower);
    let coins = war.state.player(0).stock.goods[Good::Coins];
    war.until(5000, |s| s.player(0).stock.goods[Good::Coins] < coins);
    war.counts(tower)
}

#[test]
fn a_coin_promotes_one_of_each_rank() {
    assert_eq!(trained(false), [0, 1, 1, 1, 0]);
}

#[test]
fn a_coin_promotes_only_one() {
    assert_eq!(trained(true), [0, 2, 1, 0, 0]);
}

#[test]
fn coins_and_armor_after_a_conquest() {
    use OnCapture::{Disable, Enable, Keep};
    for (option, before, after) in
        [(Enable, false, true), (Disable, true, false), (Keep, true, true), (Keep, false, false)]
    {
        let mut war = war();
        war.state.settings.options.coins_on_capture = option;
        war.state.settings.options.armor_on_capture = option;
        let [own, goal] = [war.tower[0], war.tower[1]];
        war.station(own, 1, 0);
        war.station(own, 5, 4);
        war.station(goal, 1, 0);
        let place = at(&war.state, goal);
        war.state.command(1, &Command::CoinsAllowed { at: place, on: before }).unwrap();
        war.state.command(1, &Command::ArmorAllowed { at: place, on: before }).unwrap();
        war.attack(0, goal, 6, false).unwrap();
        assert_eq!(war.troops(own), 1);
        war.until(2000, |s| s.node(goal).player == 0);
        let military = war.state.military(goal);
        assert_eq!((military.coins_allowed, military.armor_allowed), (after, after), "{option:?}");
    }
}

/// Several soldiers of all sides are on their way when a building changes hands.
#[test]
fn many_walk_into_a_building() {
    let mut war = war_of(32, 34, 4);
    for (player, team) in [Some(1), None, Some(1), Some(2)].into_iter().enumerate() {
        war.state.players[player].team = team;
    }
    stand_together(&mut war.state);
    let mut values = MILITARY_SCALE;
    values[2] = 0;
    order(&mut war.state, Command::Military { values }).unwrap();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 6, 4);
    war.station(goal, 1, 0);
    let flag = war.state.flag_place(goal);
    let goal_at = at(&war.state, goal);

    // While the winner goes in, others move in before him. He has to fight on.
    war.attack(0, goal, 1, true).unwrap();
    let attacker = war.leaving(own)[0];
    war.until(70, |s| s.building(own).garrison.leaving.is_empty());
    war.move_to(attacker, flag);
    assert!(!war.state.building(goal).door_is_open());
    war.until(70, |s| fight_at(s, flag));
    assert!(!war.state.building(goal).door_is_open());
    let defender = war.defender(goal).unwrap();
    war.weaken(defender);
    war.until(500, |s| s.building(goal).garrison.defender.is_none());
    assert!(war.state.walk(attacker).moving);
    assert_eq!(war.state.walk(attacker).dir, Dir::NW);
    assert!(war.state.building(goal).door_is_open());
    war.station(goal, 4, 0);
    war.until(20, |s| s.pos(attacker) == goal_at);
    war.until(20, |s| s.pos(attacker) == flag);
    war.until(70, |s| fight_at(s, flag));
    assert!(!war.state.building(goal).door_is_open());

    // An attacker from the building itself.
    war.attack(1, own, 1, false).unwrap();
    let from_goal = war.leaving(goal)[0];
    // A second one against it, with a helper from it after him.
    war.attack(0, goal, 1, true).unwrap();
    let second = war.leaving(own)[0];
    war.until(70, |s| s.building(own).garrison.leaving.is_empty());
    let place = plus(&war.state, flag, -15, 0);
    war.move_to(second, place);
    let helper = war.state.send_helper(goal, second).unwrap();
    let data = war.state.attack_data_mut(second);
    data.hunter = Some(helper);
    data.may_be_hunted = false;
    // Attackers of a friend and of an enemy.
    let mut others = Vec::new();
    for player in [2, 3] {
        let p = right(war.hq[player], 3);
        let house = war.build(player as u8, BuildingType::Guardhouse, p);
        war.station(house, 2, 0);
        war.attack(player as u8, goal, 1, false).unwrap();
        others.push((house, war.leaving(house)[0]));
    }
    let [(friends_house, friend), (_, enemy)] = [others[0], others[1]];

    run(&mut war.state, 60);
    for id in [from_goal, second, friend, enemy] {
        war.step_ends_in(id, 10_000);
    }
    run(&mut war.state, 30);
    war.step_ends_in(helper, 10_000);
    // Two defenders die.
    let defender = war.defender(goal).unwrap();
    war.weaken(defender);
    war.until(500, |s| s.military(goal).troops.is_empty());
    let defender = war.defender(goal).unwrap();
    war.weaken(defender);
    war.until(500, |s| s.building(goal).garrison.defender.is_none());
    assert!(war.state.walk(attacker).moving);
    assert_eq!(war.state.walk(attacker).dir, Dir::NW);
    assert!(war.state.building(goal).door_is_open());
    run(&mut war.state, 1);
    // Somebody wants to move in right behind him.
    let state = &mut war.state;
    let late = state.new_soldier(Job::Private, flag, 1, goal);
    state.world.add_figure(flag, late);
    state.player_mut(1).change_people(Job::Private, 1);
    state.building_gets_worker(goal, late);
    state.act_at_first(late);
    war.until(30, |s| s.node(goal).player == 0);
    war.until(10, |s| s.fig(late).phase == Phase::Wander);
    war.until(40, |s| !s.building(goal).door_is_open());

    // 1. The attacker from the building has no home any more.
    assert_eq!(war.state.soldier(from_goal).home, None);
    war.step_ends_in(from_goal, 1);
    war.until(2, |s| s.fig(from_goal).phase == Phase::Wander);
    // 2. The helper gives up, his attacker goes on and moves in.
    war.step_ends_in(second, 1);
    war.step_ends_in(helper, 2);
    run(&mut war.state, 2);
    assert_eq!(war.state.attack_data(second).hunter, None);
    assert_eq!(war.state.fig(helper).phase, Phase::Wander);
    war.until(270, |s| s.military(goal).troops.len() == 2);
    // 3. The friend goes home.
    war.step_ends_in(friend, 1);
    war.until(1, |s| s.attack_data(friend).goal.is_none());
    war.until(90, |s| s.military(friends_house).troops.len() == 2);
    // 4. The enemy goes on.
    war.step_ends_in(enemy, 1);
    assert_eq!(war.state.attack_data(enemy).goal, Some(goal));
    war.until(220, |s| s.pos(enemy) == flag);
    war.until(50, |s| fight_at(s, flag));
}

#[test]
fn carriers_at_a_building_that_is_taken() {
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 6, 4);
    war.station(goal, 1, 0);
    let flag = war.state.flag_place(goal);
    let coin = |state: &mut State, from: ObjId| {
        let ware = state.new_ware(Good::Coins, Some(goal), from);
        state.player_mut(1).change_goods(Good::Coins, 1);
        state.ware_waits_at_flag(ware, from);
        state.recalc_ware_route(ware);
        state.add_ware_to_flag(from, ware);
        ware
    };
    let carrier = |state: &mut State, road: ObjId, place: ObjId, kind: CarrierKind, slot: usize| {
        let p = state.pos(place);
        let id = state.new_carrier(kind, p, 1, Some(road), place);
        state.world.add_figure(p, id);
        let job = state.fig(id).job;
        state.player_mut(1).change_people(job, 1);
        state.road_mut(road).carriers[slot] = Some(id);
        id
    };
    let place = |state: &mut State, x: i32, dir: Dir| {
        state.command(1, &Command::BuildRoad { from: flag, route: vec![dir; 2], boats: false }).unwrap();
        let p = plus(state, flag, x, 0);
        let end = state.flag_at(p).unwrap();
        let road = state.node(end).routes[dir.opposite() as usize].unwrap();
        (end, road)
    };

    let (west, road) = place(&mut war.state, -2, Dir::W);
    let goes_in = carrier(&mut war.state, road, west, CarrierKind::Normal, 0);
    let goes_out = carrier(&mut war.state, road, west, CarrierKind::Donkey, 1);
    for _ in 0..2 {
        coin(&mut war.state, west);
    }
    war.state.act_at_first(goes_in);
    war.state.act_at_first(goes_out);
    assert_eq!(war.state.flag(west).wares.len(), 0, "both have taken one");
    for _ in 0..2 {
        war.step_ends_in(goes_in, 1);
        war.step_ends_in(goes_out, 1);
        run(&mut war.state, 1);
    }
    war.step_ends_in(goes_in, 10_000);
    war.step_ends_in(goes_out, 1);
    run(&mut war.state, 1);
    war.step_ends_in(goes_out, 10_000);
    assert_eq!(war.state.walk(goes_in).dir, Dir::NW);
    assert_eq!(war.state.walk(goes_out).dir, Dir::SE);

    let (east, road) = place(&mut war.state, 2, Dir::E);
    let from_east = carrier(&mut war.state, road, east, CarrierKind::Normal, 0);
    coin(&mut war.state, east);
    war.state.act_at_first(from_east);
    assert_eq!(war.state.flag(east).wares.len(), 0);
    war.step_ends_in(from_east, 10_000);

    war.attack(0, goal, 1, true).unwrap();
    let attacker = war.leaving(own)[0];
    war.until(70, |s| s.building(own).garrison.leaving.is_empty());
    war.move_to(attacker, flag);
    war.until(20, |s| s.pos(attacker) == flag);
    // They are sent away as soon as the soldier is there.
    war.step_ends_in(goes_in, 1);
    war.step_ends_in(goes_out, 1);
    run(&mut war.state, 1);
    for id in [goes_in, goes_out] {
        assert_eq!(war.state.fig(id).phase, Phase::Wander);
    }
    war.step_ends_in(from_east, 1);
    war.until(200, |s| fight_at(s, flag));
    assert!(!war.state.walk(from_east).moving, "he has to wait");
    war.until(20, |s| !s.building(goal).door_is_open());

    let defender = war.defender(goal).unwrap();
    war.weaken(defender);
    war.until(500, |s| s.building(goal).garrison.defender.is_none());
    assert!(war.state.walk(attacker).moving);
    assert_eq!(war.state.walk(attacker).dir, Dir::NW);
    assert!(war.state.building(goal).door_is_open());
    assert!(war.state.walk(from_east).moving);
    war.until(20, |s| s.node(goal).player == 0);
    war.until(20, |s| s.fig(from_east).phase == Phase::Wander);
    assert_eq!(war.state.military(goal).coins, 1);
    war.until(40, |s| !s.building(goal).door_is_open());
}

pub(super) fn surfaces(state: &mut State, p: Pt, below: Option<Surface>, lower_right: Option<Surface>) {
    let Land::S2(land) = &mut state.world.land;
    let old = [land.below(p), land.lower_right(p)];
    land.set_surfaces(p, below.unwrap_or(old[0]), lower_right.unwrap_or(old[1]));
}

/// The flag can only be reached by a road over water, and the road goes while three attack.
#[test]
fn the_way_to_the_flag_is_cut() {
    const WATER: Option<Surface> = Some(Surface::WATER);
    let mut war = war();
    // From right to left.
    let [goal, own] = [war.tower[0], war.tower[1]];
    war.station(goal, 1, 4);
    war.station(own, 6, 0);
    let (goal_at, flag) = (at(&war.state, goal), war.state.flag_place(goal));
    for dx in -2..1 {
        for dy in -2..3 {
            let p = plus(&war.state, flag, dx, dy);
            surfaces(&mut war.state, p, WATER, WATER);
        }
    }
    let p = right(goal_at, 1);
    surfaces(&mut war.state, p, WATER, None);
    surfaces(&mut war.state, goal_at, Some(Surface::MEADOW), None);
    assert_eq!(war.can_send(1, goal_at), 0);
    let shore = right(flag, 2);
    order(&mut war.state, Command::BuildRoad { from: flag, route: vec![Dir::E; 2], boats: false }).unwrap();
    assert!(war.state.flag_at(shore).is_some());
    assert!(war.can_send(1, goal_at) >= 3);
    war.attack(1, goal, 3, true).unwrap();
    let attackers = war.leaving(own);
    assert_eq!(attackers.len(), 3);
    war.until(200, |s| s.building(own).garrison.leaving.is_empty());
    war.move_to(attackers[0], right(flag, 1));
    war.move_to(attackers[1], right(shore, 1));
    let west = war.state.world.next(flag, Dir::W);
    war.move_to(attackers[2], west);
    war.until(200, |s| !s.building(goal).garrison.leaving.is_empty());
    let defender = war.leaving(goal)[0];
    war.until(200, |s| s.act(defender) == Act::Fighting);
    war.until(10, |s| attackers[1..].iter().all(|&a| s.act(a) == Act::AroundBuilding));
    assert_eq!(war.state.act(attackers[0]), Act::FightingDefender);

    order(&mut war.state, Command::DestroyRoad { flag, dir: Dir::E }).unwrap();
    assert_eq!(war.can_send(1, goal_at), 0);
    war.until(500, |s| s.act(defender) != Act::Fighting);
    // The second one cannot get there any more and goes home, the third one is next.
    let [_, second, third] = attackers[..] else { unreachable!() };
    assert_eq!(war.state.act(second), Act::WalkingHome);
    assert_eq!(war.state.attack_data(second).goal, None);
    assert!(!war.state.building(goal).garrison.attackers.contains(&second));
    assert!(war.state.walk(second).moving);
    assert_ne!(war.state.act(third), Act::AroundBuilding);
    assert_eq!(war.state.attack_data(third).goal, Some(goal));
    assert!(war.state.walk(third).moving);
    war.until(100, |s| s.act(defender) == Act::Fighting);
    assert_eq!(war.state.act(third), Act::FightingDefender);
}

/// Soldiers of a headquarters by rank: in stock and to be seen.
fn in_stock(state: &State, hq: ObjId) -> [[u32; RANKS]; 2] {
    let warehouse = state.warehouse(hq);
    [SOLDIERS.map(|job| warehouse.real.people[job]), SOLDIERS.map(|job| warehouse.visual.people[job])]
}

fn sum(counts: [u32; RANKS]) -> u32 {
    counts.iter().sum()
}

/// Helpers who are about to go out are needed as defenders at home.
#[test]
fn helpers_at_the_door_stay() {
    for (headquarters, all) in [(true, false), (true, true), (false, false), (false, true)] {
        for (generals, privates) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            helpers_stay(headquarters, all, generals, privates);
        }
    }
}

fn helpers_stay(headquarters: bool, all: bool, generals: u32, privates: u32) {
    let mut war = war();
    let own = war.tower[0];
    war.station(own, 6, 4);
    let hq = war.state.building_at(war.hq[1]).unwrap();
    let goal = if headquarters { hq } else { war.tower[1] };
    if headquarters {
        for rank in [0, 4] {
            war.state.set_reserve(hq, rank, 0);
        }
        war.state.add_to_stock(hq, &[], &[(Job::General, generals), (Job::Private, privates)]);
    } else {
        war.station(goal, generals as usize, 4);
        war.station(goal, privates as usize, 0);
    }
    let total = |s: &State| SOLDIERS.map(|job| s.player(1).stock.people[job]);
    let (total_before, before) = (total(&war.state), in_stock(&war.state, hq));
    let count = if all { 5 } else { 1 };
    war.attack(0, goal, count, true).unwrap();
    let attackers = war.leaving(own);
    assert_eq!(attackers.len(), count as usize);
    war.until(50, |s| s.building(own).garrison.leaving.len() < count as usize);
    for &attacker in &attackers {
        if war.state.attack_data(attacker).hunter.is_none()
            && let Some(helper) = war.state.send_helper(goal, attacker)
        {
            let data = war.state.attack_data_mut(attacker);
            data.hunter = Some(helper);
            data.may_be_hunted = false;
        }
    }
    let there = generals + privates;
    if all {
        // In a military building one stays.
        assert_eq!(war.leaving(goal).len() as u32, if headquarters { there } else { there - 1 });
    } else {
        assert!(!war.leaving(goal).is_empty());
    }
    if headquarters {
        let [real, visual] = in_stock(&war.state, hq);
        assert_eq!(visual, before[1]);
        assert_eq!(sum(real), if all { 0 } else { sum(before[0]) - count });
    }
    assert_eq!(total(&war.state), total_before);

    // One is at the flag.
    let flag = war.state.flag_place(goal);
    war.move_to(attackers[0], flag);
    war.step_ends_in(attackers[0], 1);
    run(&mut war.state, 1);
    assert_eq!(war.state.act(attackers[0]), Act::WaitingForDefender);
    let leaving = war.leaving(goal);
    let task = |s: &State, id: ObjId| s.mission(id).map(|m| m.task.clone());
    assert!(!leaving.iter().any(|&f| matches!(task(&war.state, f), Some(Task::Help { .. }))));
    assert!(matches!(task(&war.state, leaving[0]), Some(Task::Defend { .. })));
    let rank = war.state.soldier_rank(leaving[0]);
    if headquarters {
        let [real, visual] = in_stock(&war.state, hq);
        assert_eq!(sum(real), sum(before[0]) - 1);
        assert_eq!(visual, before[1]);
    }
    assert_eq!(total(&war.state), total_before);
    war.until(70, |s| s.building(goal).garrison.leaving.is_empty());
    if headquarters {
        let mut expected = before;
        expected[0][rank] -= 1;
        expected[1][rank] = expected[0][rank];
        assert_eq!(in_stock(&war.state, hq), expected);
    }
    assert_eq!(total(&war.state), total_before);
}

/// The only soldier is on his way to a building when the headquarters is attacked.
#[test]
fn somebody_about_to_leave_defends() {
    for rank in 0..RANKS {
        let mut war = war();
        let [own, empty] = [war.tower[0], war.tower[1]];
        war.station(own, 2, 4);
        let hq_at = war.hq[1];
        let hq = war.state.building_at(hq_at).unwrap();
        war.state.set_reserve(hq, rank, 0);
        war.state.add_to_stock(hq, &[], &[(SOLDIERS[rank], 1)]);
        let total = |s: &State| SOLDIERS.map(|job| s.player(1).stock.people[job]);
        let (total_before, before) = (total(&war.state), in_stock(&war.state, hq));
        war.attack(0, hq, 1, true).unwrap();
        let attacker = war.leaving(own)[0];
        war.until(50, |s| s.building(own).garrison.leaving.is_empty());
        let place = at(&war.state, empty);
        war.road_between(1, place, hq_at);
        let leaving = war.leaving(hq);
        assert!(!leaving.is_empty());
        assert_eq!(war.state.fig(leaving[0]).goal, Some(empty));
        let now = in_stock(&war.state, hq);
        assert_eq!((now[1], sum(now[0])), (before[1], 0));
        assert_eq!(total(&war.state), total_before);
        let flag = war.state.flag_place(hq);
        war.move_to(attacker, flag);
        war.step_ends_in(attacker, 1);
        run(&mut war.state, 1);
        let leaving = war.leaving(hq);
        assert_eq!(leaving.len(), 1);
        assert!(matches!(war.state.mission(leaving[0]).unwrap().task, Task::Defend { .. }));
        assert_eq!(in_stock(&war.state, hq), now);
        assert_eq!(total(&war.state), total_before);
        war.until(70, |s| s.building(hq).garrison.leaving.is_empty());
        assert_eq!(in_stock(&war.state, hq), [[0; RANKS]; 2]);
        assert_eq!(total(&war.state), total_before);
    }
}

#[test]
fn roads_go_with_the_land() {
    let mut war = war_of(24, 12, 2);
    let [own, goal] = [war.tower[0], war.tower[1]];
    let goal_at = at(&war.state, goal);
    let sides = [-5, 5].map(|dx| {
        let p = plus(&war.state, goal_at, dx, 2);
        let id = war.build(1, BuildingType::Barracks, p);
        war.station(id, 1, 0);
        p
    });
    war.station(goal, 1, 0);
    war.station(own, 6, 4);
    let flag = war.state.flag_place(goal);
    war.state.command(1, &Command::BuildRoad { from: flag, route: vec![Dir::E; 2], boats: false }).unwrap();
    let west = plus(&war.state, flag, -2, 0);
    war.state.command(1, &Command::SetFlag { at: west }).unwrap();
    war.state.command(1, &Command::BuildRoad { from: west, route: vec![Dir::E; 2], boats: false }).unwrap();
    // A long one without any flag in between.
    war.road_between(1, sides[0], sides[1]);
    let left = war.state.building_at(sides[0]).map(|b| war.state.flag_of(b)).unwrap();
    let long = war.state.node(left).routes[Dir::E as usize].unwrap();
    assert!(war.state.road(long).len() >= 10);

    war.attack(0, goal, 5, true).unwrap();
    war.until(2000, |s| s.node(goal).player == 0);
    for p in [sides[0], sides[1], goal_at] {
        let flag = war.state.flag_at(war.state.world.next(p, Dir::SE)).unwrap();
        for dir in Dir::ALL.into_iter().filter(|&d| d != Dir::NW) {
            assert_eq!(war.state.node(flag).routes[dir as usize], None, "{p:?} {dir:?}");
            assert_eq!(war.state.world.road(war.state.pos(flag), dir), crate::world::RoadLook::None);
        }
    }
}

/// What is to be drawn of a fight at the flag, from the first step to the last breath.
#[test]
fn a_fight_can_be_drawn() {
    use crate::appearance::FightAct;
    use crate::fights::{BLOW, DYING};
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 2, 4);
    war.station_some(goal, 1, 0, true);
    let building = war.state.building_look(goal).unwrap();
    assert_eq!((building.soldiers, building.stopped, building.no_armor), (1, false, false));
    assert_eq!(building.border, Some(crate::buildings::military::Border::Near));
    war.attack(0, goal, 1, true).unwrap();
    let attacker = war.leaving(own)[0];
    assert!(war.state.figure_look(attacker).unwrap().inside);
    let flag = war.state.flag_place(goal);
    war.until(500, |s| fight_at(s, flag));
    assert_eq!(war.state.building_look(goal).unwrap().soldiers, 0);
    let fight = war.state.world.figures(flag)[0];
    let first = war.state.fight_look(fight).unwrap();
    let [left, right] = first.fighters.map(Option::unwrap);
    assert_eq!((first.since, first.length), (war.state.now(), BLOW));
    assert_eq!((left.act, left.player, left.job, left.armored), (FightAct::StepApart, 0, Job::General, false));
    assert_eq!((right.act, right.player, right.job, right.armored), (FightAct::StepApart, 1, Job::Private, true));
    let defender = war.defender(goal).unwrap();
    for soldier in [attacker, defender] {
        assert!(war.state.figure_look(soldier).unwrap().inside, "the fight is drawn instead");
    }
    let (mut parried, mut hits) = (0, 0);
    let mut last = first.since;
    loop {
        run(&mut war.state, 1);
        let look = war.state.fight_look(fight).unwrap();
        if look.since == last {
            continue;
        }
        assert_eq!(look.since, last + BLOW);
        last = look.since;
        match look.fighters {
            [Some(left), Some(right)] => {
                let (rank, other) = if left.act == FightAct::Attack { (4, right.act) } else { (0, left.act) };
                match other {
                    FightAct::Parry(way) => {
                        assert!(way < 3);
                        parried += 1;
                    }
                    FightAct::Hit { by } => {
                        assert_eq!(by, rank);
                        hits += 1;
                    }
                    other => panic!("{other:?}"),
                }
            }
            [left, right] => {
                assert_eq!(left.or(right).unwrap().act, FightAct::Die);
                assert_eq!(look.length, DYING);
                break;
            }
        }
    }
    assert!(hits > u32::from(HIT_POINTS[0]) && parried > 0, "{hits} hits, {parried} parried");
    run(&mut war.state, DYING);
    assert!(war.state.fight_look(fight).is_none());
}

/// An attacker and a helper from the attacked building are about to meet.
struct Meeting {
    war: War,
    attacker: ObjId,
    helper: ObjId,
    spot: Pt,
}

fn meeting() -> Meeting {
    let mut war = war();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 6, 0);
    war.station(goal, 6, 0);
    war.attack(0, goal, 1, true).unwrap();
    let attacker = war.leaving(own)[0];
    war.until(70, |s| s.building(own).garrison.leaving.is_empty());
    let helper = war.state.send_helper(goal, attacker).unwrap();
    let data = war.state.attack_data_mut(attacker);
    data.hunter = Some(helper);
    data.may_be_hunted = false;
    war.until(70, |s| s.building(goal).garrison.leaving.is_empty());
    let spot = plus(&war.state, at(&war.state, goal), -3, 0);
    war.move_to(attacker, plus(&war.state, spot, -1, 0));
    war.move_to(helper, right(spot, 1));
    war.step_ends_in(attacker, 1);
    run(&mut war.state, 1);
    assert_eq!(war.state.act(helper), Act::MeetEnemy);
    assert_eq!(war.state.act(attacker), Act::MeetEnemy);
    Meeting { war, attacker, helper, spot }
}

impl Meeting {
    /// Nobody gets to the attacked building any more, from the column `x` on.
    fn cut_off(&mut self, x: u16) {
        const LAVA: Option<Surface> = Some(Surface::LAVA);
        let state = &mut self.war.state;
        let goal = state.pos(self.war.tower[1]);
        for y in 0..state.world.size().h {
            surfaces(state, Pt::new(x, y), LAVA, LAVA);
            surfaces(state, Pt::new(goal.x + 1, y), LAVA, LAVA);
        }
        let (top, bottom) = (plus(state, goal, 0, -3).y, plus(state, goal, 0, 3).y);
        for x in x..goal.x {
            surfaces(state, Pt::new(x, top), LAVA, LAVA);
            surfaces(state, Pt::new(x, bottom), LAVA, LAVA);
        }
    }

    fn both_go_home(&mut self) {
        let [own, goal] = [self.war.tower[0], self.war.tower[1]];
        assert!(self.war.state.walk(self.helper).moving && self.war.state.walk(self.attacker).moving);
        assert_eq!((self.war.troops(own), self.war.troops(goal)), (5, 5));
        self.war.until(100, |s| s.military(goal).troops.len() == 6);
        self.war.until(100, |s| s.military(own).troops.len() == 6);
    }
}

#[test]
fn a_helper_cannot_get_to_the_attacker() {
    let mut meeting = meeting();
    let (attacker, helper, spot) = (meeting.attacker, meeting.helper, meeting.spot);
    meeting.war.move_to(attacker, spot);
    meeting.war.step_ends_in(attacker, 1);
    run(&mut meeting.war.state, 1);
    assert_eq!(meeting.war.state.act(helper), Act::MeetEnemy);
    assert_eq!(meeting.war.state.act(attacker), Act::WaitingForFight);
    assert_eq!(at(&meeting.war.state, attacker), spot);
    meeting.cut_off(spot.x);
    meeting.war.step_ends_in(helper, 1);
    run(&mut meeting.war.state, 1);
    assert_ne!(meeting.war.state.act(helper), Act::MeetEnemy);
    assert_ne!(meeting.war.state.act(attacker), Act::WaitingForFight);
    meeting.both_go_home();
}

#[test]
fn an_attacker_cannot_get_to_the_helper() {
    let mut meeting = meeting();
    let (attacker, helper, spot) = (meeting.attacker, meeting.helper, meeting.spot);
    meeting.war.move_to(helper, spot);
    meeting.war.step_ends_in(helper, 1);
    run(&mut meeting.war.state, 1);
    assert_eq!(meeting.war.state.act(helper), Act::WaitingForFight);
    assert_eq!(meeting.war.state.act(attacker), Act::MeetEnemy);
    assert_eq!(at(&meeting.war.state, helper), spot);
    meeting.cut_off(spot.x - 1);
    let place = plus(&meeting.war.state, spot, -1, 0);
    meeting.war.move_to(attacker, place);
    meeting.war.step_ends_in(attacker, 1);
    run(&mut meeting.war.state, 1);
    assert_ne!(meeting.war.state.act(helper), Act::WaitingForFight);
    assert_ne!(meeting.war.state.act(attacker), Act::MeetEnemy);
    meeting.both_go_home();
}
