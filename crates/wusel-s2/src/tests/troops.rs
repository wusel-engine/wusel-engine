// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers in military buildings, the border, coins, armour, catapults, and how a player
//! loses. Several of these are not in Return to the Roots' tests.

use super::war::{War, plus, world};
use super::*;
use crate::buildings::military::Border;
use crate::data::{Good, Job, MILITARY_SCALE, RANKS, SOLDIERS};
use crate::figures::soldier::Act;
use crate::nature::{Decoration, Picture};
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::pacts::PactKind;
use crate::seas::HarborPlace;
use crate::settings::{DefenderSetting, DemolitionBan, Objective, RankStrength, SeaAttack};
use crate::statistics::Stat;

fn messages(state: &mut State, to: u8) -> Vec<Message> {
    let notes = state.take_notes().into_iter();
    notes.filter_map(|n| match n {
        Note::Message { player, message, .. } if player == to => Some(message),
        _ => None,
    }).collect()
}

/// A headquarters with soldiers of all ranks and none in reserve, and an empty building
/// next to it with a road.
fn garrison(typ: BuildingType, people: &[(Job, u32)]) -> (War, ObjId) {
    let mut war = world(40, 32, 2);
    let hq = war.hq[0];
    let building = war.state.building_at(hq).unwrap();
    for rank in 0..RANKS as u8 {
        order(&mut war.state, Command::Reserve { at: hq, rank, count: 0 }).unwrap();
    }
    war.state.add_to_stock(building, &[], people);
    let id = war.build(0, typ, right(hq, 4));
    let flag = war.state.flag_place(building);
    road(&mut war.state, flag, Dir::E, 4).unwrap();
    (war, id)
}

#[test]
fn soldiers_come_and_go_with_the_limits() {
    let people = [
        (Job::Private, 10),
        (Job::PrivateFirstClass, 1),
        (Job::Sergeant, 1),
        (Job::Officer, 1),
        (Job::General, 2),
    ];
    let (mut war, tower) = garrison(BuildingType::Watchtower, &people);
    let at = war.state.pos(tower);
    let limit = |war: &mut War, rank: usize, count: u32| {
        order(&mut war.state, Command::TroopLimit { at, rank: rank as u8, count }).unwrap();
    };
    // So long until everybody has walked over.
    let all_arrive = 30 * 6 + 20 * (4 + 2) + 30;
    run(&mut war.state, all_arrive);
    assert_eq!(war.ranks(tower), [0, 1, 2, 3, 4, 4]);
    for rank in (1..RANKS).rev() {
        limit(&mut war, rank, 0);
        assert_eq!(war.ranks(tower), (0..rank).collect::<Vec<_>>());
    }
    // The last one stays.
    limit(&mut war, 0, 0);
    assert_eq!(war.ranks(tower), [0]);
    limit(&mut war, 0, 6);
    run(&mut war.state, all_arrive);
    assert_eq!(war.ranks(tower), [0; 6]);

    limit(&mut war, 0, 1);
    assert_eq!(war.ranks(tower), [0]);
    for rank in 1..RANKS {
        limit(&mut war, rank, 6);
    }
    run(&mut war.state, 40);
    let hq = war.state.building_at(war.hq[0]).unwrap();
    for job in &SOLDIERS[1..] {
        assert_eq!(war.state.warehouse(hq).people(*job), 0, "all {job:?} are ordered");
    }
    run(&mut war.state, 40);
    // Generals turn back, privates come instead.
    limit(&mut war, 4, 0);
    limit(&mut war, 0, 6);
    run(&mut war.state, all_arrive);
    assert_eq!(war.ranks(tower), [0, 0, 0, 1, 2, 3]);
}

#[test]
fn every_military_building_fills() {
    for (typ, room, radius) in [
        (BuildingType::Barracks, 2, 8),
        (BuildingType::Guardhouse, 3, 9),
        (BuildingType::Watchtower, 6, 10),
        (BuildingType::Fortress, 9, 11),
    ] {
        let (mut war, id) = garrison(typ, &[(Job::Private, 20)]);
        assert!(war.state.building(id).door_is_open(), "it stands open until somebody comes");
        assert_eq!(war.state.land_radius(id), 0);
        assert_eq!(war.state.max_troops(id), room);
        war.state.take_notes();
        // The enemy is far from the headquarters, but in reach of the building.
        let wanted = war.state.required_troops(id);
        assert_eq!(wanted, room, "{typ:?} at {:?}", war.state.military(id).border);
        run_until(&mut war.state, 3000, |s| !s.military(id).troops.is_empty());
        assert!(messages(&mut war.state, 0).contains(&Message::Occupied(typ)));
        assert_eq!(war.state.land_radius(id), radius);
        run_until(&mut war.state, 3000, |s| s.military(id).troops.len() as u32 == room);
        run_until(&mut war.state, 200, |s| !s.building(id).door_is_open());
        assert_eq!(war.state.soldiers_inside(id), room);
        let hq = war.state.building_at(war.hq[0]).unwrap();
        assert_eq!(war.state.warehouse(hq).people(Job::Private), 20 - room);

        // Burned down: everybody finds the way home.
        let at = war.state.pos(id);
        order(&mut war.state, Command::DestroyBuilding { at }).unwrap();
        run_until(&mut war.state, 5000, |s| s.warehouse(hq).people(Job::Private) == 20);
    }
}

#[test]
fn few_soldiers_inland() {
    let (mut war, id) = garrison(BuildingType::Fortress, &[(Job::Private, 20)]);
    let mut values = MILITARY_SCALE;
    for value in &mut values[4..] {
        *value = 0;
    }
    order(&mut war.state, Command::Military { values }).unwrap();
    assert_eq!(war.state.required_troops(id), 1);
    run(&mut war.state, 1000);
    assert_eq!(war.troops(id), 1);
    order(&mut war.state, Command::Military { values: MILITARY_SCALE }).unwrap();
    run(&mut war.state, 1000);
    assert_eq!(war.troops(id), 9);
}

#[test]
fn coins_and_armor_can_be_refused() {
    let mut war = world(40, 32, 2);
    let at = right(war.hq[0], 3);
    let id = war.build(0, BuildingType::Watchtower, at);
    let state = |war: &War| (war.state.military(id).coins_allowed, war.state.military(id).armor_allowed);
    assert_eq!(state(&war), (true, true));
    for on in [true, false, true] {
        order(&mut war.state, Command::CoinsAllowed { at, on }).unwrap();
        assert_eq!(state(&war), (on, true));
    }
    for on in [true, false, true] {
        order(&mut war.state, Command::ArmorAllowed { at, on }).unwrap();
        assert_eq!(state(&war), (true, on));
        assert_eq!(order(&mut war.state, Command::Production { at, on }), Err(Refused::NothingThere));
        assert_eq!(state(&war), (true, on));
    }
    war.state.settings.options.no_coins_at_first = true;
    war.state.settings.options.no_armor_at_first = true;
    let other = war.build(0, BuildingType::Barracks, right(war.hq[0], 6));
    assert!(!war.state.military(other).coins_allowed && !war.state.military(other).armor_allowed);
}

/// Coins and armour come from the headquarters and make soldiers better.
#[test]
fn coins_and_armor_arrive() {
    let (mut war, id) = garrison(BuildingType::Barracks, &[(Job::Private, 2)]);
    war.state.settings.options.leather = true;
    war.state.settings.options.max_rank = 2;
    let hq = war.state.building_at(war.hq[0]).unwrap();
    war.state.add_to_stock(hq, &[(Good::Coins, 9), (Good::Armor, 9)], &[]);
    run_until(&mut war.state, 9000, |s| s.military(id).troops.iter().all(|&t| s.soldier_rank(t) == 2));
    // Nobody can learn any more; one coin still comes for later.
    run(&mut war.state, 3000);
    let military = war.state.military(id);
    assert_eq!((military.coins, military.armor), (1, 1));
    assert!(military.troops.iter().all(|&t| war.state.fig(t).armored));
    let stock = &war.state.player(0).stock;
    assert_eq!(stock.goods[Good::Armor], 7);
    assert_eq!(stock.armored, [0, 0, 2, 0, 0]);
    let points = 2 * 3;
    run(&mut war.state, 600);
    assert_eq!(war.state.player(0).statistics.current[Stat::Military], points);

    // What is on its way when coins are switched off turns back.
    let at = war.state.pos(id);
    war.state.military_mut(id).coins = 0;
    war.state.player_mut(0).change_goods(Good::Coins, -1);
    war.state.search_coins(id);
    let ordered = war.state.military(id).ordered_coins.len();
    assert_eq!(ordered, 1);
    let before = war.state.player(0).stock.goods[Good::Coins];
    order(&mut war.state, Command::CoinsAllowed { at, on: false }).unwrap();
    assert!(war.state.military(id).ordered_coins.is_empty());
    run(&mut war.state, 1000);
    assert_eq!(war.state.military(id).coins, 0);
    assert_eq!(war.state.warehouse(hq).goods(Good::Coins), before);
}

/// Two buildings and no headquarters.
fn border(w: u16) -> (State, [ObjId; 2]) {
    let (mut state, hq) = two_players(w, 20);
    let mut buildings = Vec::new();
    for (player, typ) in [BuildingType::Barracks, BuildingType::Watchtower].into_iter().enumerate() {
        state.destroy_at(hq[player]);
        let at = Pt::new(hq[player].x, hq[player].y - 2);
        buildings.push(put(&mut state, player as u8, typ, at));
    }
    (state, [buildings[0], buildings[1]])
}

fn borders(state: &mut State, buildings: [ObjId; 2]) -> Border {
    for id in buildings {
        state.look_for_enemies(id);
    }
    let [first, second] = buildings.map(|id| state.military(id).border);
    assert_eq!(first, second);
    first
}

#[test]
fn how_near_the_enemy_is() {
    for (w, expected) in [(34, Border::Near), (38, Border::Mid), (60, Border::Far)] {
        for surface in [Surface::WATER, Surface::LAVA] {
            let (mut state, buildings) = border(w);
            let places = buildings.map(|id| state.pos(id));
            let Land::S2(land) = &mut state.world.land;
            for p in (Size { w, h: 20 }).points().filter(|p| p.x > 0 && p.y > 0 && !places.contains(p)) {
                land.set_surfaces(p, surface, surface);
            }
            assert_eq!(borders(&mut state, buildings), expected);
            state.settings.options.border_must_be_reachable = true;
            assert_eq!(borders(&mut state, buildings), Border::Far);
        }
    }
}

/// Narrow water in between can be walked around.
#[test]
fn an_enemy_behind_a_pond() {
    let (mut state, buildings) = border(38);
    let Land::S2(land) = &mut state.world.land;
    for p in (Size { w: 38, h: 20 }).points().filter(|p| p.x > 0 && p.y > 0) {
        if p.x < 5 || p.x > 33 || p.y < 5 || p.y > 15 || (18..=19).contains(&p.x) {
            land.set_surfaces(p, Surface::WATER, Surface::WATER);
        }
    }
    for reachable in [false, true] {
        state.settings.options.border_must_be_reachable = reachable;
        assert_eq!(borders(&mut state, buildings), Border::Mid);
    }
}

#[test]
fn a_harbor_place_is_a_border() {
    let (mut state, [id, _]) = border(60);
    let pos = Pt::new(state.pos(id).x + 5, state.pos(id).y);
    state.world.seas.harbors.push(HarborPlace { pos, seas: [0; 6], routes: Default::default() });
    for (attacks, expected) in
        [(SeaAttack::Free, Border::Harbor), (SeaAttack::HarborsBlock, Border::Harbor), (SeaAttack::Off, Border::Far)]
    {
        state.settings.options.sea_attack = attacks;
        state.look_for_enemies(id);
        assert_eq!(state.military(id).border, expected);
    }
}

#[test]
fn a_treaty_makes_the_border_quiet() {
    let mut war = world(34, 20, 2);
    let mut towers = Vec::new();
    for player in 0..2 {
        let at = plus(&war.state, war.hq[player], 0, -2);
        towers.push(war.build(player as u8, BuildingType::Watchtower, at));
        war.station(towers[player], 6, 0);
    }
    let border = |war: &War| war.state.military(towers[0]).border;
    war.state.look_for_enemies(towers[0]);
    assert_eq!(border(&war), Border::Near);
    war.attack(0, towers[1], 3, true).unwrap();
    run(&mut war.state, 60);
    war.state.command(1, &Command::OfferPact { to: 0, kind: PactKind::NonAggression, frames: Some(2000) }).unwrap();
    let id = war.state.now();
    war.state.command(0, &Command::AcceptPact { by: 1, kind: PactKind::NonAggression, id }).unwrap();
    assert_eq!(border(&war), Border::Far);
    assert!(war.attack(0, towers[1], 1, true).is_err());
    // Those on their way still fight, as in Return to the Roots.
    run(&mut war.state, 1000);
    assert!(war.state.objects().any(|(_, o)| matches!(o.kind, Kind::Fight(_))) || war.troops(towers[1]) < 6);
    run(&mut war.state, 3000);
    assert_eq!(border(&war), Border::Near, "the treaty is over");
}

#[test]
fn the_last_building_decides() {
    let (mut state, hq) = two_players(40, 32);
    state.destroy_at(hq[1]);
    assert!(state.players[1].defeated && !state.players[0].defeated);
    let at = right(hq[0], 4);
    let mut war = War { state, hq: hq.to_vec(), tower: Vec::new() };
    let tower = war.build(0, BuildingType::Watchtower, at);
    war.station(tower, 1, 0);
    war.state.destroy_at(hq[0]);
    assert!(!war.state.players[0].defeated);
    war.state.destroy_at(at);
    assert!(war.state.players[0].defeated);
    let notes = war.state.take_notes();
    assert!(notes.contains(&Note::Defeated { player: 0 }) && notes.contains(&Note::Defeated { player: 1 }));
}

/// The headquarters cannot be captured, it burns down.
#[test]
fn a_headquarters_falls() {
    for objective in [Objective::None, Objective::TotalDomination] {
        let mut war = world(34, 20, 2);
        war.state.settings.objective = objective;
        let at = right(war.hq[0], 4);
        let own = war.build(0, BuildingType::Fortress, at);
        war.station(own, 9, 4);
        let goal = war.state.building_at(war.hq[1]).unwrap();
        war.state.add_to_stock(goal, &[], &[(Job::Private, 2)]);
        war.state.take_notes();
        war.attack(0, goal, 8, true).unwrap();
        run_until(&mut war.state, 4000, |s| !s.exists(goal));
        let notes = war.state.take_notes();
        let has = |note: &Note| notes.contains(note);
        // The other one owns all the land now.
        assert_eq!(has(&Note::Won { players: 1 }), objective == Objective::TotalDomination);
        let at = Some(war.hq[1]);
        assert!(has(&Note::Defeated { player: 1 }));
        assert!(has(&Note::Message { player: 1, message: Message::Destroyed(BuildingType::Headquarters), at }));
        assert!(has(&Note::Message { player: 1, message: Message::UnderAttack(BuildingType::Headquarters), at }));
        let fallen = war.state.player(0).statistics.current[Stat::Vanquished];
        assert!(fallen >= 1);
        // Those who are left go home.
        let alive = war.people(0, Job::General);
        run_until(&mut war.state, 3000, |s| s.military(own).troops.len() as u32 == alive);
        run(&mut war.state, 1200);
        // One may have gone out to meet the attackers; he has no home now.
        assert_eq!(war.people(1, Job::Private) as i32, 2 - fallen);
        let score = &war.state.player(0).statistics.current;
        assert_eq!(score[Stat::Tournament], 5 * alive as i32 + 3 * fallen);
    }
}

/// The attacked building burns down while the attackers stand around it.
#[test]
fn nothing_left_to_attack() {
    let mut war = world(34, 20, 2);
    let own = war.build(0, BuildingType::Fortress, right(war.hq[0], 4));
    war.station(own, 9, 0);
    let place = plus(&war.state, war.hq[1], -4, 0);
    let goal = war.build(1, BuildingType::Watchtower, place);
    war.station(goal, 6, 4);
    // Nobody comes out to meet them.
    let mut values = MILITARY_SCALE;
    values[2] = 0;
    war.state.command(1, &Command::Military { values }).unwrap();
    war.attack(0, goal, 8, true).unwrap();
    run_until(&mut war.state, 1500, |s| {
        let around = |&&a: &&ObjId| s.act(a) == Act::AroundBuilding;
        s.building(goal).garrison.attackers.iter().filter(around).count() >= 3
    });
    war.state.settings.options.demolition_ban = DemolitionBan::UnderAttack;
    assert_eq!(war.state.command(1, &Command::DestroyBuilding { at: place }), Err(Refused::Demolition));
    war.state.settings.options.demolition_ban = DemolitionBan::NearBorder;
    assert_eq!(war.state.command(1, &Command::DestroyBuilding { at: place }), Err(Refused::Demolition));
    war.state.settings.options.demolition_ban = DemolitionBan::Off;
    war.state.command(1, &Command::DestroyBuilding { at: place }).unwrap();
    let alive = war.people(0, Job::Private);
    // A fight at the flag goes on, so not all of them may come back.
    run(&mut war.state, 3000);
    let back = war.people(0, Job::Private);
    assert!(back + 1 >= alive);
    assert_eq!(war.troops(own) as u32, back);
}

/// Their own building goes while they are out: they look for another home.
#[test]
fn no_home_to_come_back_to() {
    let mut war = world(34, 20, 2);
    let place = right(war.hq[0], 4);
    let own = war.build(0, BuildingType::Watchtower, place);
    let flag = war.state.flag_place(war.state.building_at(war.hq[0]).unwrap());
    road(&mut war.state, flag, Dir::E, 4).unwrap();
    war.station(own, 6, 0);
    let at = plus(&war.state, war.hq[1], -4, 0);
    let goal = war.build(1, BuildingType::Watchtower, at);
    war.station(goal, 6, 4);
    war.attack(0, goal, 5, true).unwrap();
    run(&mut war.state, 200);
    order(&mut war.state, Command::DestroyBuilding { at: place }).unwrap();
    let hq = war.state.building_at(war.hq[0]).unwrap();
    run(&mut war.state, 4000);
    let alive = war.people(0, Job::Private);
    assert!(alive >= 1);
    let warehouse = war.state.warehouse(hq);
    assert_eq!(warehouse.people(Job::Private) + warehouse.reserve[0], alive);
}

#[test]
fn winners_are_promoted() {
    let mut war = world(34, 20, 2);
    war.state.settings.options.battlefield_promotion = true;
    war.state.settings.options.rank_strength = RankStrength::Maximum;
    war.state.settings.options.max_rank = 3;
    let own = war.build(0, BuildingType::Fortress, right(war.hq[0], 4));
    war.station(own, 9, 2);
    let at = plus(&war.state, war.hq[1], -4, 0);
    let goal = war.build(1, BuildingType::Watchtower, at);
    war.station(goal, 6, 0);
    let before = [war.people(0, Job::Sergeant), war.people(0, Job::Officer)];
    assert_eq!(before, [9, 0]);
    war.attack(0, goal, 8, true).unwrap();
    run_until(&mut war.state, 9000, |s| s.node(goal).player == 0);
    assert!(war.people(0, Job::Officer) > 0);
    assert_eq!(war.people(0, Job::General), 0, "not above the highest rank");
}

#[test]
fn fewer_move_in_during_an_attack() {
    let settle = |defenders: DefenderSetting| {
        let (mut war, id) = garrison(BuildingType::Watchtower, &[(Job::Private, 20)]);
        war.state.settings.options.defenders = defenders;
        let mut values = MILITARY_SCALE;
        values[2] = 0;
        let command = Command::Military { values };
        order(&mut war.state, command).unwrap();
        run(&mut war.state, 1000);
        assert_eq!(war.troops(id), 6);
        let enemy = war.build(1, BuildingType::Fortress, right(war.hq[1], 4));
        war.station(enemy, 9, 4);
        let at = plus(&war.state, war.hq[1], -4, 0);
        let near = war.build(1, BuildingType::Fortress, at);
        war.station(near, 9, 4);
        war.attack(1, id, 8, true).unwrap();
        let start = war.people(0, Job::Private);
        let fallen = |s: &State| start - s.player(0).stock.people[Job::Private];
        run_until(&mut war.state, 5000, |s| fallen(s) >= 2);
        let mut new = war.state.military(id).ordered.len();
        for _ in 0..200 {
            run(&mut war.state, 1);
            new = new.max(war.state.military(id).ordered.len());
        }
        new
    };
    assert!(settle(DefenderSetting::Free) > 0);
    assert_eq!(settle(DefenderSetting::LimitsReoccupation), 0);
}

#[test]
fn the_setting_for_defenders_can_be_fixed() {
    let mut war = world(34, 20, 2);
    war.state.settings.options.defenders = DefenderSetting::Fixed;
    let before = war.state.player(0).military_settings;
    assert_ne!(before[2], 1);
    order(&mut war.state, Command::Military { values: [1; MILITARY_SCALE.len()] }).unwrap();
    let mut expected = [1; MILITARY_SCALE.len()];
    expected[2] = before[2];
    assert_eq!(war.state.player(0).military_settings, expected);
}

/// A catapult with stones and a barracks of the enemy in its range.
fn bombardment(soldiers: usize, armored: bool) -> (War, ObjId, ObjId) {
    let mut war = world(34, 20, 2);
    let hq = war.state.building_at(war.hq[0]).unwrap();
    war.state.add_to_stock(hq, &[(Good::Boards, 60), (Good::Stones, 60)], &[(Job::Helper, 20)]);
    let catapult = war.build(0, BuildingType::Catapult, right(war.hq[0], 4));
    let flag = war.state.flag_place(hq);
    road(&mut war.state, flag, Dir::E, 4).unwrap();
    let at = plus(&war.state, war.hq[1], -4, 0);
    let goal = war.build(1, BuildingType::Watchtower, at);
    war.station_some(goal, soldiers, 0, armored);
    war.state.make_visible_around(at, 1, 0);
    war.state.take_notes();
    (war, catapult, goal)
}

#[test]
fn a_catapult_empties_a_building() {
    let (mut war, catapult, goal) = bombardment(3, false);
    let (mut shots, mut hits, mut flying) = (0, 0, 0);
    let place = war.state.pos(goal);
    run(&mut war.state, 3000);
    for _ in 0..60_000 {
        // Nothing else keeps the place in view.
        war.state.make_visible_around(place, 1, 0);
        let before = war.people(1, Job::Private);
        run(&mut war.state, 1);
        let stones = war.state.stones().filter(|s| !s.bursting).count();
        if stones > flying {
            shots += 1;
            let shooting = war.state.usual(catapult).shooting.unwrap();
            assert_eq!((shooting.target, shooting.steps, shooting.done), (place, -1, true));
        }
        flying = stones;
        if war.people(1, Job::Private) < before {
            hits += 1;
            assert_eq!(messages(&mut war.state, 1).last(), Some(&Message::CatapultFires));
        }
        if war.state.building_at(place).is_none() {
            break;
        }
    }
    let rubble = war.state.objects().filter(|(_, o)| matches!(o.kind, Kind::Decoration(_))).count();
    assert_eq!(hits, 3);
    assert!(!war.state.exists(goal), "nobody is left, so it burns");
    assert!(shots >= 3, "{shots} shots");
    assert!(shots == 3 || rubble > 0);
    // Without a target it rests.
    run(&mut war.state, 3000);
    assert_eq!(war.state.usual(catapult).shooting, None);
    assert_eq!(war.state.stones().count(), 0);
}

#[test]
fn armor_may_save_from_a_stone() {
    let (mut war, _, goal) = bombardment(3, true);
    let mut saved = 0;
    for _ in 0..200 {
        if war.troops(goal) < 2 {
            break;
        }
        let (people, armored) = (war.people(1, Job::Private), war.state.player(1).stock.armored[0]);
        war.state.hit_by_stone(goal);
        if war.people(1, Job::Private) == people {
            assert_eq!(war.state.player(1).stock.armored[0], armored - 1);
            saved += 1;
        }
        let faults = war.state.check();
        assert!(faults.is_empty(), "{faults:?}");
        // Give him new armour.
        for soldier in war.state.military(goal).troops.clone() {
            if !war.state.fig(soldier).armored {
                war.state.fig_mut(soldier).armored = true;
                war.state.player_mut(1).stock.armored[0] += 1;
            }
        }
        if war.troops(goal) == 2 && saved < 5 {
            war.station(goal, 1, 0);
            let new = war.state.military(goal).troops[0];
            if !war.state.fig(new).armored {
                war.state.fig_mut(new).armored = true;
                war.state.player_mut(1).stock.armored[0] += 1;
            }
        }
    }
    assert!(saved >= 1);
}

/// Who owns the land does not depend on the order in which the buildings were taken.
#[test]
fn land_of_five_buildings() {
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 1, 0], [2, 0, 1]] {
        let mut war = world(30, 10, 2);
        let first = right(war.hq[0], 2);
        let places = [first, plus(&war.state, first, 5, 4), plus(&war.state, first, 5, -4)];
        let mut built = [None; 3];
        for i in order {
            built[i] = Some(war.build(u8::from(i > 0), BuildingType::Barracks, places[i]));
        }
        // The first one last, or the others would burn.
        for id in built.into_iter().rev().flatten() {
            war.station(id, 1, 0);
        }
        let state = &war.state;
        let headquarters = war.hq.iter().map(|&p| state.building_at(p).unwrap());
        let all: Vec<ObjId> = built.into_iter().flatten().chain(headquarters).collect();
        assert!(all.iter().all(|&id| state.exists(id)));
        let size = state.world.size();
        for p in size.points() {
            let near = |&&id: &&ObjId| size.distance(p, state.pos(id)) <= state.land_radius(id);
            let owners: Vec<u8> = all.iter().filter(near).map(|&id| state.node(id).player + 1).collect();
            let owner = state.world.owner(p);
            assert!(if owners.is_empty() { owner == 0 } else { owners.contains(&owner) }, "{order:?} {p:?}: {owner}");
        }
    }
}

/// An enemy who can only be reached by a long way does not hide one who is close.
#[test]
fn a_far_enemy_does_not_hide_a_near_one() {
    let (mut state, _) = two_players(60, 60);
    state.settings.options.border_must_be_reachable = true;
    let size = state.world.size();
    let Land::S2(land) = &mut state.world.land;
    for p in size.points().filter(|p| p.x > 0 && p.y > 0) {
        let coast = p.x < 10 || p.x > 50 || p.y < 10 || p.y > 50;
        let wall = (28..=32).contains(&p.x) && p.y > 20;
        let moat = p.x > 12 && p.x < 48 && p.y > 20 && p.y < 25;
        if coast || wall || moat {
            land.set_surfaces(p, Surface::WATER, Surface::WATER);
        }
    }
    put(&mut state, 1, BuildingType::Watchtower, Pt::new(35, 30));
    let near = put(&mut state, 1, BuildingType::Watchtower, Pt::new(35, 15));
    let own = put(&mut state, 0, BuildingType::Watchtower, Pt::new(25, 15));
    assert_eq!([own, near].map(|id| state.military(id).border), [Border::Near; 2]);
}

/// Only things nobody can climb over separate two countries.
#[test]
fn rocks_in_a_pass() {
    let mut state = meadow(20, 12, 1);
    let (from, to) = (Pt::new(2, 6), Pt::new(10, 6));
    let size = state.world.size();
    let pass = |p: Pt| p.y == from.y && (from.x..=to.x).contains(&p.x);
    let Land::S2(land) = &mut state.world.land;
    for p in size.points().filter(|&p| !pass(p)) {
        land.set_surfaces(p, Surface::WATER, Surface::WATER);
    }
    assert!(state.land_connects(from, to, 8));
    for (rock, passes) in [(0, true), (1, false)] {
        for x in from.x + 1..to.x {
            let picture = Picture { archive: 0, index: 0 };
            state.destroy_at(Pt::new(x, from.y));
            state.place(Pt::new(x, from.y), Kind::Decoration(Decoration { picture, size: rock }));
        }
        assert_eq!(state.land_connects(from, to, 8), passes, "size {rock}");
    }
}

#[test]
fn an_armored_soldier_comes_into_a_warehouse() {
    const SERGEANT: usize = 2;
    for reserve in [0, 1] {
        let (mut state, hq) = one_player(20, 20);
        let id = state.building_at(hq).unwrap();
        for rank in 0..RANKS as u8 {
            order(&mut state, Command::Reserve { at: hq, rank, count: reserve }).unwrap();
        }
        let soldier = state.new_soldier(Job::Sergeant, hq, 0, id);
        state.fig_mut(soldier).armored = true;
        state.player_mut(0).change_people(Job::Sergeant, 1);
        state.player_mut(0).stock.armored[SERGEANT] += 1;
        state.warehouse_takes_figure(id, soldier, true);
        let counts = |state: &State| {
            let w = state.warehouse(id);
            let stock = [&w.real, &w.visual].map(|s| (s.people[Job::Sergeant], s.armored[SERGEANT]));
            assert_eq!([&w.real, &w.visual].map(|s| s.goods[Good::Armor]), [0; 2]);
            (stock, (w.reserve[SERGEANT], w.reserve_armored[SERGEANT]))
        };
        let (inside, kept) = if reserve == 0 { (1, 0) } else { (0, 1) };
        assert_eq!(counts(&state), ([(inside, inside); 2], (kept, kept)));
        // The reserve is given up.
        order(&mut state, Command::Reserve { at: hq, rank: SERGEANT as u8, count: 0 }).unwrap();
        assert_eq!(counts(&state), ([(1, 1); 2], (0, 0)));
    }
}

// Changed numbers

#[test]
fn a_stone_can_kill_more_than_one() {
    let (mut war, _, goal) = bombardment(3, false);
    let numbers = [("catapult.damage", 2), ("private.health", 9), ("fortress.garrison", 14), ("fortress.territory", 14)];
    let changes = numbers.map(|(name, value)| (name.to_owned(), value));
    war.state.set_numbers(&wusel_stats::Changes(changes.into()));
    let before = war.troops(goal);
    war.state.hit_by_stone(goal);
    assert_eq!(war.troops(goal), before - 2);
    let at = plus(&war.state, war.hq[0], -4, 0);
    let fortress = war.build(0, BuildingType::Fortress, at);
    assert_eq!(war.state.max_troops(fortress), 14);
    let soldier = war.state.new_soldier(Job::Private, war.hq[0], 0, fortress);
    assert_eq!(war.state.soldier(soldier).hit_points, 9);
}
