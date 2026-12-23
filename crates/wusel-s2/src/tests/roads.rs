// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Flags, roads and sites as players order them.

use super::*;
use crate::data::{Good, Job, Quality};
use crate::figures::carrier::CarrierState;
use crate::figures::{Phase, Role};
use crate::flags::FlagLook;
use crate::nature::{Decoration, Picture};
use crate::object::Kind;
use crate::roads::RoadKind;
use crate::settings::{Options, StartWares};
use crate::world::RoadLook;

fn quality(state: &State, p: Pt) -> Quality {
    state.world.quality[state.world.index(p)]
}

fn looks(state: &State, from: Pt, count: u16) -> Vec<RoadLook> {
    (0..count).map(|i| state.world.road(right(from, i), Dir::E)).collect()
}

#[test]
fn flags_go_where_there_is_room() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let p = right(hq, 4);
    assert_eq!(state.command(1, &Command::SetFlag { at: p }), Err(Refused::Place));
    order(&mut state, Command::SetFlag { at: p }).unwrap();
    let flag = state.flag_at(p).unwrap();
    assert_eq!(state.node(flag).player, 0);
    for (dir, wanted) in [
        (Dir::W, Quality::Nothing),
        (Dir::NE, Quality::Nothing),
        (Dir::NW, Quality::Castle),
        (Dir::E, Quality::House),
        (Dir::SE, Quality::House),
        (Dir::SW, Quality::House),
    ] {
        assert_eq!(quality(&state, state.world.next(p, dir)), wanted, "{dir:?}");
    }
    // Once more changes nothing.
    let _ = order(&mut state, Command::SetFlag { at: p });
    assert_eq!(state.flag_at(p), Some(flag));
    for n in state.world.size().neighbours(p) {
        assert_eq!(order(&mut state, Command::SetFlag { at: n }), Err(Refused::Place));
    }
    let count = state.objects().count();
    order(&mut state, Command::DestroyFlag { at: p }).unwrap();
    assert!(state.object_at(p).is_none());
    assert_eq!(state.objects().count(), count - 1);
    for n in state.world.size().neighbours(p) {
        assert_eq!(quality(&state, n), Quality::Castle);
    }
}

#[test]
fn roads_go_from_flag_to_flag() {
    use RoadLook::{None, Normal};
    let (mut state, [hq, _]) = two_players(40, 20);
    let from = Pt::new(hq.x - 5, hq.y + 4);
    order(&mut state, Command::SetFlag { at: from }).unwrap();
    order(&mut state, Command::SetFlag { at: right(from, 4) }).unwrap();
    // From a place without a flag, and by the wrong player.
    assert_eq!(road(&mut state, right(from, 2), Dir::E, 4), Err(Refused::NothingThere));
    let wrong = Command::BuildRoad { from, route: vec![Dir::E; 4], boats: false };
    assert_eq!(state.command(1, &wrong), Err(Refused::NotYours));
    assert_eq!(looks(&state, from, 6), [None; 6]);

    road(&mut state, from, Dir::E, 4).unwrap();
    assert_eq!(looks(&state, from, 5), [Normal, Normal, Normal, Normal, None]);
    assert_eq!(state.world.road(right(from, 4), Dir::W), Normal);
    let on_road: Vec<_> = (1..5).map(|i| quality(&state, right(from, i))).collect();
    assert_eq!(on_road, [Quality::Nothing, Quality::Flag, Quality::Nothing, Quality::Nothing]);
    let middle = right(from, 2);
    for (dir, wanted) in [
        (Dir::NW, Quality::Castle),
        (Dir::NE, Quality::Flag),
        (Dir::SE, Quality::House),
        (Dir::SW, Quality::House),
    ] {
        assert_eq!(quality(&state, state.world.next(middle, dir)), wanted, "{dir:?}");
    }
    // The same road again is refused, but it does no harm.
    assert_eq!(road(&mut state, from, Dir::E, 4), Err(Refused::Exists));

    assert_eq!(order(&mut state, Command::SetFlag { at: right(from, 1) }), Err(Refused::Place));
    order(&mut state, Command::SetFlag { at: middle }).unwrap();
    assert_eq!(state.players[0].roads.len(), 2);
    assert_eq!(quality(&state, state.world.next(middle, Dir::NW)), Quality::Castle);
    assert_eq!(quality(&state, state.world.next(middle, Dir::NE)), Quality::Nothing);
    order(&mut state, Command::DestroyFlag { at: middle }).unwrap();
    assert_eq!(looks(&state, from, 4), [None; 4]);
    order(&mut state, Command::DestroyFlag { at: right(from, 4) }).unwrap();

    // The end gets a flag, if one fits there.
    order(&mut state, Command::SetFlag { at: right(from, 3) }).unwrap();
    assert!(road(&mut state, from, Dir::E, 2).is_err());
    assert_eq!(looks(&state, from, 3), [None; 3]);
    order(&mut state, Command::DestroyFlag { at: right(from, 3) }).unwrap();
    order(&mut state, Command::Build { building: BuildingType::Farm, at: right(from, 3) }).unwrap();
    assert!(road(&mut state, from, Dir::E, 2).is_err());
    let farm_flag = state.world.next(right(from, 3), Dir::SE);
    order(&mut state, Command::DestroyFlag { at: farm_flag }).unwrap();
    road(&mut state, from, Dir::E, 2).unwrap();
    assert!(state.flag_at(middle).is_some());

    // Small things on the ground give way.
    let picture = Picture { archive: 0, index: 512 };
    state.place(right(from, 3), Kind::Decoration(Decoration { picture, size: 0 }));
    road(&mut state, middle, Dir::E, 2).unwrap();
    assert!(state.object_at(right(from, 3)).is_none());
    assert_eq!(looks(&state, from, 4), [Normal; 4]);
    order(&mut state, Command::DestroyFlag { at: middle }).unwrap();
    order(&mut state, Command::DestroyFlag { at: right(from, 4) }).unwrap();

    // Not to the border and not across it.
    for steps in [14, 15] {
        assert!(road(&mut state, from, Dir::E, steps).is_err());
        assert_eq!(looks(&state, from, 9), [None; 9]);
    }
    // Nor back to where it began.
    let ring = Dir::ALL.to_vec();
    assert!(order(&mut state, Command::BuildRoad { from, route: ring, boats: false }).is_err());
}

#[test]
fn roads_are_torn_down_one_by_one() {
    use RoadLook::{None, Normal};
    let (mut state, [hq, _]) = two_players(40, 20);
    let first = right(hq, 4);
    let second = right(hq, 6);
    order(&mut state, Command::SetFlag { at: first }).unwrap();
    road(&mut state, first, Dir::E, 2).unwrap();
    road(&mut state, second, Dir::E, 2).unwrap();
    for (player, flag, dir) in [(0, right(second, 1), Dir::E), (1, second, Dir::E), (0, second, Dir::SE)] {
        assert!(state.command(player, &Command::DestroyRoad { flag, dir }).is_err());
        assert_eq!(looks(&state, first, 4), [Normal; 4]);
    }
    order(&mut state, Command::DestroyRoad { flag: second, dir: Dir::E }).unwrap();
    assert_eq!(looks(&state, first, 4), [Normal, Normal, None, None]);
    road(&mut state, second, Dir::E, 2).unwrap();
    order(&mut state, Command::DestroyRoad { flag: second, dir: Dir::W }).unwrap();
    assert_eq!(looks(&state, first, 4), [None, None, Normal, Normal]);
    order(&mut state, Command::DestroyRoad { flag: second, dir: Dir::E }).unwrap();
    assert_eq!(looks(&state, first, 4), [None; 4]);
    for p in [first, second, right(second, 2)] {
        assert!(state.flag_at(p).is_some());
    }
}

#[test]
fn donkey_roads_can_be_ordered() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let home = state.world.next(hq, Dir::SE);
    for i in 0..3 {
        road(&mut state, right(home, 2 * i), Dir::E, 2).unwrap();
    }
    let middle = right(home, 2);
    let look = |state: &State, p| state.flag(state.flag_at(p).unwrap()).look;
    let upgrade = |dir| Command::UpgradeRoad { flag: middle, dir };
    assert_eq!(order(&mut state, upgrade(Dir::E)), Err(Refused::Forbidden));
    state.settings.options.manual_donkey_roads = true;
    assert!(order(&mut state, Command::UpgradeRoad { flag: right(home, 1), dir: Dir::E }).is_err());
    assert!(order(&mut state, upgrade(Dir::SE)).is_err());
    assert_eq!(look(&state, middle), FlagLook::Normal);

    order(&mut state, upgrade(Dir::E)).unwrap();
    assert!(order(&mut state, upgrade(Dir::E)).is_err());
    use RoadLook::{Donkey, Normal};
    assert_eq!(looks(&state, home, 6), [Normal, Normal, Donkey, Donkey, Normal, Normal]);
    let flags = [home, middle, right(middle, 2)].map(|p| look(&state, p));
    assert_eq!(flags, [FlagLook::Normal, FlagLook::Large, FlagLook::Large]);
    order(&mut state, upgrade(Dir::W)).unwrap();
    assert_eq!(looks(&state, home, 6), [Donkey, Donkey, Donkey, Donkey, Normal, Normal]);
    assert_eq!(look(&state, home), FlagLook::Large);
}

#[test]
fn a_donkey_comes_after_a_late_carrier() {
    let (mut state, hq) = one_player(24, 20);
    state.settings.options.manual_donkey_roads = true;
    let warehouse = state.building_at(hq).unwrap();
    let flag = state.world.next(hq, Dir::SE);
    road(&mut state, flag, Dir::E, 4).unwrap();
    // Nobody is there to carry when the road is made wide, but a donkey waits.
    state.add_to_stock(warehouse, &[], &[(Job::PackDonkey, 1)]);
    order(&mut state, Command::UpgradeRoad { flag, dir: Dir::E }).unwrap();
    let id = state.node(state.flag_at(flag).unwrap()).routes[Dir::E as usize].unwrap();
    assert_eq!(state.road(id).kind, RoadKind::Donkey);
    assert_eq!(state.road(id).carriers, [None, None]);
    state.add_to_stock(warehouse, &[], &[(Job::Helper, 1)]);
    run_until(&mut state, 400, |s| s.road(id).carriers.iter().all(Option::is_some));
}

#[test]
fn buildings_are_ordered_and_torn_down() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Boards, 20), (Good::Stones, 20)], &[(Job::Helper, 10), (Job::Builder, 2)]);
    let (close, farm) = (right(hq, 2), right(hq, 6));
    let build = |building, at| Command::Build { building, at };
    assert_eq!(order(&mut state, build(BuildingType::Farm, close)), Err(Refused::Place));
    order(&mut state, build(BuildingType::Woodcutter, close)).unwrap();
    order(&mut state, build(BuildingType::Farm, farm)).unwrap();
    assert!(state.site_at(close).is_some() && state.site_at(farm).is_some());
    let too_close = Pt::new(hq.x - 4, hq.y);
    assert_eq!(order(&mut state, build(BuildingType::Barracks, too_close)), Err(Refused::MilitaryNear));
    let barracks = Pt::new(hq.x - 5, hq.y);
    order(&mut state, build(BuildingType::Barracks, barracks)).unwrap();
    assert_eq!(order(&mut state, build(BuildingType::Headquarters, farm)), Err(Refused::Forbidden));
    assert_eq!(order(&mut state, build(BuildingType::Winery, farm)), Err(Refused::Forbidden));

    order(&mut state, Command::DestroyBuilding { at: farm }).unwrap();
    assert!(state.object_at(farm).is_none());
    assert!(state.flag_at(state.world.next(farm, Dir::SE)).is_some());
    let flag = state.world.next(barracks, Dir::SE);
    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    assert!(state.object_at(barracks).is_none() && state.object_at(flag).is_none());

    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 2).unwrap();
    let frames = run_until(&mut state, 1200, |s| s.building_at(close).is_some());
    assert!(frames > 800, "a hut cannot be done after {frames} frames");

    order(&mut state, Command::DestroyBuilding { at: close }).unwrap();
    let burning = |s: &State| matches!(s.object_at(close).map(|id| &s.get(id).kind), Some(Kind::Fire(_)));
    assert!(burning(&state));
    assert_eq!(order(&mut state, Command::DestroyBuilding { at: close }), Err(Refused::NothingThere));
    assert_eq!(order(&mut state, build(BuildingType::Woodcutter, close)), Err(Refused::Place));
    let frames = run_until(&mut state, 4000, |s| !burning(s));
    assert_eq!(frames, 3700);
}

/// Everything a carrier does with a ware, step by step.
#[test]
fn a_carrier_brings_a_ware() {
    let (mut state, hq) = one_player(32, 32);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Boards, 5)], &[(Job::Helper, 5)]);
    let home = state.world.next(hq, Dir::SE);
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 4));
    road(&mut state, home, Dir::E, 4).unwrap();
    let road = state.players[0].roads[0];
    let carrier = state.road(road).carriers[0].unwrap();
    let carrier_state = move |s: &State| match &s.fig(carrier).role {
        Role::Carrier(c) => c.state,
        _ => panic!("no carrier"),
    };
    assert_eq!(carrier_state(&state), CarrierState::OnTheWay);
    // Out of the door after at most 30 frames, then one step to the flag, two to the middle.
    let frames = run_until(&mut state, 100, |s| carrier_state(s) == CarrierState::WaitForWare);
    assert!((20 + 3 * 20..=30 + 3 * 20).contains(&frames), "{frames}");
    assert_eq!(state.pos(carrier), right(home, 2));

    let orders = crate::buildings::warehouse::Orders { collect: true, ..Default::default() };
    let item = crate::buildings::warehouse::Item::Good(Good::Boards);
    order(&mut state, Command::Inventory { at: right(hq, 4), item, orders }).unwrap();
    run_until(&mut state, 200, |s| !s.players[0].wares.is_empty());
    let ware = state.players[0].wares[0];
    assert_eq!(state.warehouse(id).goods(Good::Boards), 4);
    assert_eq!(state.ware(ware).goal, Some(store));
    run_until(&mut state, 100, |s| s.goods_at_flag(s.flag_at(home).unwrap()).count() == 1);
    assert_eq!(carrier_state(&state), CarrierState::Fetch);
    // Two steps to the flag, four back, one more into the building.
    let frames = run_until(&mut state, 400, |s| s.warehouse(store).goods(Good::Boards) == 1);
    assert!((7 * 20 - 25..=7 * 20 + 25).contains(&frames), "{frames}");
    run_until(&mut state, 1000, |s| s.warehouse(store).goods(Good::Boards) == 5);
    assert_eq!(state.players[0].stock.goods[Good::Boards], 5);
    run(&mut state, 200);
    assert_eq!(carrier_state(&state), CarrierState::WaitForWare);
    assert_eq!(state.fig(carrier).phase, Phase::Job);

    // Without his road he goes home.
    order(&mut state, Command::DestroyRoad { flag: home, dir: Dir::E }).unwrap();
    assert_eq!(state.fig(carrier).phase, Phase::Wander);
    run_until(&mut state, 6000, |s| !s.exists(carrier));
}

#[test]
fn a_flag_divides_a_road_in_use() {
    let settings = Settings { start_wares: StartWares::Alot, ..Settings::default() };
    let land = Land::S2(S2Ground::flat(Size::new(40, 40), Surface::MEADOW));
    let mut state = State::new(land, &[PlayerSetup::human(Nation::Vikings)], settings).unwrap();
    let hq = Pt::new(20, 20);
    state.start(&[Some(hq)]).unwrap();
    let home = state.world.next(hq, Dir::SE);
    let site = right(hq, 6);
    order(&mut state, Command::Build { building: BuildingType::Storehouse, at: site }).unwrap();
    road(&mut state, home, Dir::E, 6).unwrap();
    // The flags come while the carrier is on every part of his way.
    for (wait, at) in [(410, 2), (333, 4)] {
        run(&mut state, wait);
        order(&mut state, Command::SetFlag { at: right(home, at) }).unwrap();
        assert!(state.check().is_empty(), "{:?}", state.check());
    }
    assert_eq!(state.players[0].roads.len(), 3);
    run_until(&mut state, 8000, |s| s.building_at(site).is_some());
    for &road in &state.players[0].roads {
        assert!(state.road(road).carriers[0].is_some());
    }
    // And away with the one in the middle.
    order(&mut state, Command::DestroyFlag { at: right(home, 2) }).unwrap();
    run(&mut state, 1000);
}

#[test]
fn busy_roads_get_a_donkey() {
    let (mut state, hq) = one_player(32, 32);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Stones, 200)], &[(Job::Helper, 5), (Job::PackDonkey, 2)]);
    let home = state.world.next(hq, Dir::SE);
    put(&mut state, 0, BuildingType::Storehouse, right(hq, 5));
    road(&mut state, home, Dir::E, 5).unwrap();
    let orders = crate::buildings::warehouse::Orders { collect: true, ..Default::default() };
    let item = crate::buildings::warehouse::Item::Good(Good::Stones);
    order(&mut state, Command::Inventory { at: right(hq, 5), item, orders }).unwrap();
    let road = state.players[0].roads[0];
    // The first full period of 6000 frames counts.
    let frames = run_until(&mut state, 13_000, |s| s.road(road).kind == RoadKind::Donkey);
    assert!(frames >= 6000);
    let donkey = state.road(road).carriers[1].expect("a donkey is on its way");
    assert_eq!(state.fig(donkey).job, Job::PackDonkey);
    let carries = |s: &State| matches!(&s.fig(donkey).role, Role::Carrier(c) if c.ware.is_some());
    run_until(&mut state, 2000, carries);
    assert_eq!(state.flag(state.flag_at(home).unwrap()).look, FlagLook::Large);
}

/// Eight wares fit at a flag; the next carrier waits one step before it.
#[test]
fn full_flags_hold_up_carriers() {
    let (mut state, hq) = one_player(40, 32);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Wood, 60)], &[(Job::Helper, 2)]);
    let home = state.world.next(hq, Dir::SE);
    put(&mut state, 0, BuildingType::Storehouse, right(hq, 7));
    road(&mut state, home, Dir::E, 2).unwrap();
    road(&mut state, right(home, 2), Dir::E, 5).unwrap();
    // The short road brings more than the long one can take away.
    let long = *state.players[0].roads.last().unwrap();
    let orders = crate::buildings::warehouse::Orders { collect: true, ..Default::default() };
    let item = crate::buildings::warehouse::Item::Good(Good::Wood);
    order(&mut state, Command::Inventory { at: right(hq, 7), item, orders }).unwrap();
    let full = state.flag_at(right(home, 2)).unwrap();
    let frames = run_until(&mut state, 6000, |s| s.goods_at_flag(full).count() == 8);
    assert!(state.road(long).carriers[0].is_some(), "after {frames} frames");
    run(&mut state, 3000);
    assert!(state.goods_at_flag(full).count() <= 8);
    let store = state.warehouse_at(right(hq, 7)).unwrap();
    run_until(&mut state, 12_000, |s| s.warehouse(store).goods(Good::Wood) == 60);
}

#[test]
fn new_roads_get_flags_by_themselves() {
    let mut state = meadow(32, 32, 1);
    state.settings.options = Options { auto_flags: true, ..Options::default() };
    let hq = Pt::new(16, 16);
    empty_headquarters(&mut state, 0, hq);
    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 6).unwrap();
    for i in [0, 2, 4, 6] {
        assert!(state.flag_at(right(home, i)).is_some(), "{i}");
    }
    assert_eq!(state.players[0].roads.len(), 3);
}
