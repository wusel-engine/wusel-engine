// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Warehouses, building sites and the emergency programme.

use super::*;
use crate::buildings::warehouse::{Item, Orders};
use crate::data::{GOODS, Good, JOBS, Job, MILITARY_SCALE, SOLDIERS};
use crate::ground::{Ground, LEVEL};
use crate::object::Kind;
use crate::settings::StartWares;

const COLLECT: Orders = Orders { stop: false, send: false, collect: true };
const SEND: Orders = Orders { stop: false, send: true, collect: false };
const STOP: Orders = Orders { stop: true, send: false, collect: false };

fn jobs() -> impl Iterator<Item = Job> {
    Job::ALL.into_iter().filter(|&j| j != Job::BoatCarrier)
}

fn goods() -> impl Iterator<Item = Good> {
    Good::ALL.into_iter().filter(|&g| g.counted() == g)
}

#[test]
fn people_go_out_as_long_as_there_are_any() {
    let (mut state, hq) = one_player(32, 32);
    let id = state.warehouse_at(hq).unwrap();
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 4));
    state.add_to_stock(id, &[(Good::Hammer, 5)], &[(Job::Builder, 3), (Job::Helper, 9)]);
    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 4).unwrap();
    for left in (0..3).rev() {
        assert!(state.send_worker(id, Job::Builder, store, false));
        assert_eq!(state.warehouse(id).people(Job::Builder), left);
    }
    assert!(!state.send_worker(id, Job::Builder, store, false));
    for left in (0..5).rev() {
        assert!(state.send_worker(id, Job::Builder, store, true));
        assert_eq!(state.warehouse(id).goods(Good::Hammer), left);
    }
    assert!(!state.send_worker(id, Job::Builder, store, true));
    run_until(&mut state, 2000, |s| s.warehouse(store).people(Job::Builder) == 8);
}

/// A warehouse that collects gets everything from the other one.
#[test]
fn everything_can_be_collected() {
    let (mut state, hq) = one_player(32, 32);
    let first = put(&mut state, 0, BuildingType::Storehouse, right(hq, 2));
    let second_at = right(hq, 4);
    let second = put(&mut state, 0, BuildingType::Storehouse, second_at);
    let flag = state.world.next(right(hq, 2), Dir::SE);
    road(&mut state, flag, Dir::E, 2).unwrap();
    let mut values = MILITARY_SCALE;
    values[0] = 0; // No recruits.
    order(&mut state, Command::Military { values }).unwrap();
    let (all_goods, all_jobs): (Vec<_>, Vec<_>) = (goods().map(|g| (g, 1)).collect(), jobs().map(|j| (j, 1)).collect());
    state.add_to_stock(first, &all_goods, &all_jobs);
    for item in jobs().map(Item::Job).chain(goods().map(Item::Good)) {
        order(&mut state, Command::Inventory { at: second_at, item, orders: COLLECT }).unwrap();
    }
    run_until(&mut state, 500, |s| s.warehouse(second).people(Job::Helper) > 2);
    let helpers = Item::Job(Job::Helper);
    order(&mut state, Command::Inventory { at: second_at, item: helpers, orders: STOP }).unwrap();
    let here = |s: &State| {
        let w = s.warehouse(second);
        goods().all(|g| w.visual.goods[g] == 1 && w.goods(g) == 1)
            && jobs().filter(|&j| j != Job::Helper).all(|j| w.visual.people[j] == 1 && w.people(j) == 1)
    };
    run_until(&mut state, 10_000, here);
    assert!(state.warehouse(second).people(Job::Helper) > 10);
}

#[test]
fn soldiers_stay_in_reserve() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[], &SOLDIERS.map(|job| (job, 50)));
    let reserve = |state: &mut State, rank: usize, count| {
        order(state, Command::Reserve { at: hq, rank: rank as u8, count }).unwrap();
        let w = state.warehouse(id);
        assert_eq!((w.reserve[rank], w.reserve_wanted[rank]), (count, count));
        assert_eq!(w.people(SOLDIERS[rank]), 50 - count);
        assert_eq!(w.visual.people[SOLDIERS[rank]], 50 - count);
    };
    for rank in 0..SOLDIERS.len() {
        // One of each rank stays from the start.
        assert_eq!(state.warehouse(id).reserve[rank], 1);
        reserve(&mut state, rank, rank as u32 * 5 + 2);
        reserve(&mut state, rank, rank as u32 * 3 + 1);
    }
    assert!(state.check().is_empty());
    assert_eq!(order(&mut state, Command::Reserve { at: hq, rank: 5, count: 1 }), Err(Refused::Value));
}

#[test]
fn goods_and_people_are_sent_away() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Boards, 30)], &[(Job::Woodcutter, 8), (Job::Helper, 5)]);
    let set = |state: &mut State, item, orders| order(state, Command::Inventory { at: hq, item, orders });
    let (boards, woodcutters) = (Item::Good(Good::Boards), Item::Job(Job::Woodcutter));
    // Collecting excludes the rest.
    set(&mut state, boards, Orders { stop: true, send: true, collect: true }).unwrap();
    assert_eq!(state.warehouse(id).good_orders(Good::Boards), Orders::default());

    // Nowhere to send the goods; people leave all the same.
    set(&mut state, boards, SEND).unwrap();
    run(&mut state, 100);
    assert_eq!(state.warehouse(id).goods(Good::Boards), 30);
    set(&mut state, boards, Orders::default()).unwrap();
    set(&mut state, woodcutters, SEND).unwrap();
    run(&mut state, 100);
    let left = state.warehouse(id).people(Job::Woodcutter);
    assert!(left < 8);
    set(&mut state, woodcutters, Orders::default()).unwrap();

    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 3));
    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 3).unwrap();
    set(&mut state, boards, SEND).unwrap();
    run(&mut state, 100);
    assert!(state.warehouse(id).goods(Good::Boards) < 30);
    set(&mut state, boards, Orders::default()).unwrap();
    let orders = vec![SEND; JOBS];
    order(&mut state, Command::AllPeople { at: hq, orders }).unwrap();
    run_until(&mut state, 4000, |s| s.warehouse(store).people(Job::Woodcutter) > 4);
    assert_eq!(order(&mut state, Command::AllGoods { at: hq, orders: vec![SEND; 3] }), Err(Refused::Value));
    order(&mut state, Command::AllGoods { at: hq, orders: vec![STOP; GOODS] }).unwrap();
    assert!(state.warehouse(id).good_orders(Good::Beer).stop);
}

/// Neither goods nor people wait for the others at the door.
#[test]
fn goods_and_people_leave_side_by_side() {
    let (mut state, hq) = one_player(32, 32);
    let id = state.warehouse_at(hq).unwrap();
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 4));
    state.add_to_stock(id, &[(Good::Wood, 5)], &[(Job::Helper, 1), (Job::Woodcutter, 40)]);
    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 4).unwrap();
    for _ in 0..40 {
        assert!(state.send_worker(id, Job::Woodcutter, store, false));
    }
    for _ in 0..5 {
        state.send_ware(id, Good::Wood, store).unwrap();
    }
    // One of each kind every 20 to 30 frames. (An emergency would hold boards back.)
    run_until(&mut state, 5 * 30, |s| s.warehouse(id).waiting.is_empty());
    let queue = state.building(id).garrison.leaving.len();
    assert!((33..=37).contains(&queue), "{queue} people still inside");
}

/// People waiting at the door go back in when nobody needs them, or out when it burns.
#[test]
fn a_warehouse_burns_with_people_at_the_door() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[], &[(Job::Helper, 10)]);
    let home = state.world.next(hq, Dir::SE);
    let store = put(&mut state, 0, BuildingType::Storehouse, right(home, 5));
    state.add_to_stock(store, &[], &[(Job::Helper, 1)]);
    let helpers = state.players[0].stock.people[Job::Helper];
    let flag = state.world.next(right(home, 5), Dir::SE);
    road(&mut state, flag, Dir::W, 2).unwrap();
    assert_eq!(state.warehouse(store).people(Job::Helper), 0);
    assert_eq!(state.building(store).garrison.leaving.len(), 1);
    order(&mut state, Command::DestroyFlag { at: Pt::new(flag.x - 2, flag.y) }).unwrap();
    assert_eq!(state.warehouse(store).people(Job::Helper), 1);
    assert_eq!(state.building(store).garrison.leaving.len(), 0);

    road(&mut state, flag, Dir::W, 2).unwrap();
    let helper = state.building(store).garrison.leaving[0];
    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    assert_eq!(state.players[0].stock.people[Job::Helper], helpers);
    assert_eq!(state.pos(helper), right(home, 5));
    assert_eq!(state.fig(helper).phase, crate::figures::Phase::Wander);

    road(&mut state, home, Dir::W, 2).unwrap();
    assert_eq!(state.building(id).garrison.leaving.len(), 1);
    order(&mut state, Command::DestroyFlag { at: home }).unwrap();
    assert_eq!(state.players[0].stock.people[Job::Helper], helpers);
    assert!(state.check().is_empty(), "{:?}", state.check());
    // Everybody runs out and is lost in the end, because there is no home any more.
    run_until(&mut state, 8000, |s| s.players[0].stock.people.iter().sum::<u32>() == 0);
}

#[test]
fn a_warehouse_burns_with_goods_on_the_way() {
    let mut state = meadow(40, 20, 1);
    let hq = Pt::new(10, 10);
    state.new_headquarters(hq, 0, StartWares::Normal);
    let home = state.world.next(hq, Dir::SE);
    let flag = right(home, 5);
    let store = state.world.next(flag, Dir::NW);
    put(&mut state, 0, BuildingType::Storehouse, store);
    road(&mut state, flag, Dir::W, 5).unwrap();
    for item in [Item::Good(Good::Wood), Item::Job(Job::Woodcutter)] {
        order(&mut state, Command::Inventory { at: store, item, orders: COLLECT }).unwrap();
    }
    run_until(&mut state, 200, |s| s.goods_at_flag(s.flag_at(home).unwrap()).count() > 0);
    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    assert!(state.check().is_empty(), "{:?}", state.check());
    run(&mut state, 3000);
    assert!(state.players[0].wares.is_empty());
}

/// Without a woodcutter and a sawmill, the last boards and stones are kept for these two.
#[test]
fn emergency_keeps_the_last_boards() {
    for helps in [true, false] {
        let mut state = meadow(24, 24, 1);
        let hq = Pt::new(12, 12);
        let id = state.new_headquarters(hq, 0, StartWares::VeryLow);
        let home = state.world.next(hq, Dir::SE);
        let build = |state: &mut State, building, dx: i32, dy: i32| {
            let at = Pt::new((i32::from(hq.x) + dx) as u16, (i32::from(hq.y) + dy) as u16);
            order(state, Command::Build { building, at }).unwrap();
            let flag = state.world.next(at, Dir::SE);
            // Six roads are all that the headquarters' flag has room for: the last goes to a farm's.
            let farm = state.world.next(Pt::new(hq.x + 3, hq.y), Dir::SE);
            let mut route = |to| state.way_for_road(flag, to, false, 20);
            let route = route(home).or_else(|| route(farm)).unwrap();
            order(state, Command::BuildRoad { from: flag, route, boats: false }).unwrap();
            at
        };
        let boards = move |s: &State| s.warehouse(id).goods(Good::Boards);
        assert_eq!(boards(&state), 11);
        build(&mut state, BuildingType::Farm, 3, 0);
        build(&mut state, BuildingType::Farm, -3, 0);
        run(&mut state, 300);
        assert_eq!(boards(&state), 5);
        assert!(!state.players[0].emergency);
        // Only what is needed is taken back.
        let last = build(&mut state, BuildingType::Farm, 0, -5);
        assert_eq!(boards(&state), 2);
        run(&mut state, 1);
        assert!(state.players[0].emergency);
        assert_eq!(boards(&state), 4);
        run(&mut state, 200);
        assert_eq!(boards(&state), 4);
        if helps {
            let sites = [
                build(&mut state, BuildingType::Woodcutter, -1, 2),
                build(&mut state, BuildingType::Sawmill, -2, 4),
            ];
            run(&mut state, 1);
            assert_eq!(boards(&state), 0);
            run_until(&mut state, 4000, |s| sites.iter().all(|&p| s.building_at(p).is_some()));
            // Everybody gets something again, but it is over only when there is plenty.
            assert!(state.players[0].emergency);
            state.add_to_stock(id, &[(Good::Boards, 4)], &[]);
            order(&mut state, Command::DestroyBuilding { at: last }).unwrap();
            build(&mut state, BuildingType::Quarry, 3, 4);
            assert_eq!(boards(&state), 2);
            state.add_to_stock(id, &[(Good::Boards, 9), (Good::Stones, 9)], &[]);
            run(&mut state, 1);
            assert!(!state.players[0].emergency);
        } else {
            build(&mut state, BuildingType::Quarry, -1, 4);
            run(&mut state, 500);
            assert_eq!(boards(&state), 4);
        }
    }
}

/// Whoever has begun a woodcutter and a sawmill may use up the rest.
#[test]
fn no_emergency_while_the_sawmill_is_built() {
    let mut state = meadow(24, 24, 1);
    let hq = Pt::new(12, 12);
    let id = state.new_headquarters(hq, 0, StartWares::VeryLow);
    let home = state.world.next(hq, Dir::SE);
    use BuildingType::{Farm, Quarry, Sawmill, Woodcutter};
    for (building, x, y) in [(Woodcutter, 11, 14), (Sawmill, 10, 16), (Farm, 15, 12), (Quarry, 9, 12), (Quarry, 15, 16)] {
        let at = Pt::new(x, y);
        order(&mut state, Command::Build { building, at }).unwrap();
        let from = state.world.next(at, Dir::SE);
        let route = state.way_for_road(from, home, false, 20).unwrap();
        order(&mut state, Command::BuildRoad { from, route, boats: false }).unwrap();
    }
    assert_eq!(state.warehouse(id).goods(Good::Boards), 0);
    for _ in 0..500 {
        run(&mut state, 1);
        assert!(!state.players[0].emergency);
    }
}

/// Larger buildings need a planner on uneven land; he makes it level.
#[test]
fn a_planner_levels_the_land() {
    let mut state = meadow(24, 24, 1);
    let hq = Pt::new(12, 12);
    let at = right(hq, 5);
    let uneven = [(Dir::E, 1), (Dir::NW, 2)];
    for (dir, more) in uneven {
        let p = state.world.next(at, dir);
        state.world.land.set_height(p, LEVEL + more);
    }
    state.new_headquarters(hq, 0, StartWares::Normal);
    for p in state.world.size().points() {
        state.update_quality(p);
    }
    let home = state.world.next(hq, Dir::SE);
    order(&mut state, Command::Build { building: BuildingType::Sawmill, at }).unwrap();
    let site = state.site_at(at).unwrap();
    assert!(state.site(site).planing);
    road(&mut state, home, Dir::E, 5).unwrap();
    assert_eq!(state.site(site).known_boards(), 0);
    run_until(&mut state, 3000, |s| !s.site(site).planing);
    for dir in Dir::ALL {
        assert_eq!(state.world.height(state.world.next(at, dir)), LEVEL, "{dir:?}");
    }
    assert_eq!(state.site(site).known_boards(), 2);
    run_until(&mut state, 5000, |s| s.building_at(at).is_some());
    // The planner is home again.
    run(&mut state, 300);
    let planner = |s: &State| s.objects().any(|(_, o)| matches!(&o.kind, Kind::Figure(f) if f.job == Job::Planner));
    assert!(!planner(&state));
}

#[test]
fn production_can_be_stopped() {
    let (mut state, [hq, _]) = two_players(40, 20);
    let at = right(hq, 3);
    let forester = put(&mut state, 0, BuildingType::Forester, at);
    for on in [true, false, true] {
        order(&mut state, Command::Production { at, on }).unwrap();
        assert_eq!(state.usual(forester).stopped, !on);
    }
    assert_eq!(state.command(1, &Command::Production { at, on: false }), Err(Refused::NotYours));
    assert_eq!(order(&mut state, Command::Production { at: hq, on: false }), Err(Refused::NothingThere));
    assert_eq!(order(&mut state, Command::CoinsAllowed { at, on: false }), Err(Refused::NothingThere));
}

#[test]
fn settings_belong_to_one_player() {
    use crate::data::{DISTRIBUTION, TRANSPORT_GROUP};
    let (mut state, _) = two_players(40, 20);
    let shares: Vec<u8> = (0..DISTRIBUTION.len() as u8).map(|i| i % 11).collect();
    let mut order_list = state.players[0].build_order.clone();
    order_list.reverse();
    let places = std::array::from_fn(|i| 14 - i as u8);
    let tools = std::array::from_fn(|i| i as u8 % 11);
    for command in [
        Command::Distribution { shares: shares.clone() },
        Command::BuildOrder { custom: true, order: order_list.clone() },
        Command::Transport { places },
        Command::Military { values: [20; 8] },
        Command::Tools { priorities: tools, orders: [5; 12] },
    ] {
        order(&mut state, command).unwrap();
    }
    let own = &state.players[0];
    for ((good, building, standard), share) in DISTRIBUTION.into_iter().zip(shares) {
        assert_eq!(own.distribution[good].percent[building], share);
        assert_eq!(state.players[1].distribution[good].percent[building], standard);
    }
    assert!(own.custom_build_order && own.build_order == order_list);
    for good in Good::ALL {
        assert_eq!(state.transport_priority(0, good), 14 - TRANSPORT_GROUP[good as usize]);
        assert_eq!(state.transport_priority(1, good), TRANSPORT_GROUP[good as usize]);
    }
    assert_eq!(own.military_settings, MILITARY_SCALE);
    assert_eq!(own.tools, tools);
    assert_eq!(own.tools_ordered, [0; 12], "only with the option");

    for command in [
        Command::Distribution { shares: vec![1; 3] },
        Command::Distribution { shares: vec![11; DISTRIBUTION.len()] },
        Command::BuildOrder { custom: true, order: vec![BuildingType::Farm; order_list.len()] },
        Command::Transport { places: [15; 15] },
        Command::Tools { priorities: [11; 12], orders: [0; 12] },
        Command::SetFlag { at: Pt::new(40, 3) },
    ] {
        assert_eq!(order(&mut state, command), Err(Refused::Value));
    }
}

#[test]
fn treaties() {
    use crate::pacts::PactKind::{Alliance, NonAggression};
    let (mut state, _) = two_players(40, 20);
    assert!(state.can_attack(0, 1) && !state.is_ally(0, 1));
    state.command(0, &Command::OfferPact { to: 1, kind: Alliance, frames: Some(50) }).unwrap();
    let id = state.now();
    state.command(1, &Command::AcceptPact { by: 0, kind: NonAggression, id }).unwrap();
    assert!(!state.is_ally(0, 1));
    run(&mut state, 5);
    state.command(1, &Command::AcceptPact { by: 0, kind: Alliance, id }).unwrap();
    assert!(state.is_ally(0, 1) && state.is_ally(1, 0) && !state.can_attack(1, 0));
    run(&mut state, 49);
    assert!(state.is_ally(0, 1));
    run(&mut state, 1);
    assert!(!state.is_ally(0, 1) && !state.is_ally(1, 0));
}
