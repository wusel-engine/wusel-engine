// SPDX-License-Identifier: GPL-3.0-or-later

//! Mistakes of the original game that this engine is not to have. They are about people,
//! goods and land that get lost or are counted wrong; `check` counts all of it after every
//! frame of these tests.

use super::pace::as_original;
use super::war::{War, world};
use super::*;
use crate::buildings::warehouse::{Item, Orders};
use crate::data::{Good, Job, MILITARY_SCALE};
use crate::figures::carrier::CarrierState;
use crate::figures::{Phase, Role};
use crate::object::Kind;
use crate::statistics::Stat;

/// Two watchtowers of two players at the pace of the original.
fn towers() -> War {
    let mut war = world(40, 24, 2);
    as_original(&mut war.state);
    let [a, b] = [war.hq[0], war.hq[1]];
    war.build(0, BuildingType::Watchtower, Pt::new(a.x + 5, a.y + 6));
    war.build(1, BuildingType::Watchtower, Pt::new(b.x - 5, b.y + 6));
    war
}

fn collects(state: &mut State, at: Pt, item: Item) {
    let orders = Orders { collect: true, ..Default::default() };
    order(state, Command::Inventory { at, item, orders }).unwrap();
}

/// Everybody has his turn, however many come into the world meanwhile; and everybody is
/// counted as what he is where he goes in, without any effect on the orders for goods.
#[test]
fn everybody_arrives_and_is_counted() {
    let (mut state, hq) = one_player(32, 32);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 4));
    no_reserve(&mut state, hq);
    state.add_to_stock(id, &[], &[(Job::Helper, 1)]);
    let home = state.world.next(hq, Dir::SE);
    road(&mut state, home, Dir::E, 4).unwrap();
    // Those with a boat are counted as helpers, and helpers are born meanwhile.
    let jobs: Vec<Job> = Job::ALL.into_iter().filter(|j| !matches!(j, Job::BoatCarrier | Job::Helper)).collect();
    let before = jobs.iter().map(|&j| state.players[0].stock.people[j]).collect::<Vec<_>>();
    for &job in &jobs {
        state.add_to_stock(id, &[], &[(job, 3)]);
        collects(&mut state, right(hq, 4), Item::Job(job));
    }
    // A donkey may stay at the road.
    let there = |s: &State, job| s.warehouse(store).people(job);
    let donkeys = Job::PackDonkey;
    run_until(&mut state, 20_000, |s| jobs.iter().all(|&j| there(s, j) + u32::from(j == donkeys) >= 3));
    for (&job, before) in jobs.iter().zip(before) {
        assert_eq!(state.players[0].stock.people[job], before + 3, "{job:?}");
    }
    for good in Good::ALL {
        assert_eq!(state.warehouse(store).good_orders(good), Orders::default(), "{good:?}");
    }
}

/// A road goes at every moment in the life of its carrier: nobody disappears, nobody turns
/// into somebody else, and no tool goes with him.
#[test]
fn a_road_takes_nobody_with_it() {
    let (mut state, hq) = one_player(24, 20);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Scythe, 3)], &[(Job::Helper, 5), (Job::Metalworker, 2)]);
    let home = state.world.next(hq, Dir::SE);
    for wait in [0, 1, 15, 30, 60, 110, 200] {
        road(&mut state, home, Dir::E, 4).unwrap();
        run(&mut state, wait);
        order(&mut state, Command::DestroyRoad { flag: home, dir: Dir::E }).unwrap();
        run(&mut state, 37);
    }
    let all = |s: &State| s.players[0].stock.people[Job::Helper];
    run_until(&mut state, 8000, |s| s.warehouse(id).people(Job::Helper) == all(s));
    assert!(all(&state) >= 5);
    assert_eq!(state.players[0].stock.people[Job::Metalworker], 2);
    assert_eq!(state.players[0].stock.goods[Good::Scythe], 3);
}

/// A donkey whose road goes while it brings a ware through a door is a donkey ever after.
#[test]
fn a_donkey_in_a_doorway_stays_a_donkey() {
    let (mut state, hq) = one_player(32, 32);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[(Good::Stones, 100)], &[(Job::Helper, 5), (Job::PackDonkey, 1)]);
    let home = state.world.next(hq, Dir::SE);
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 5));
    road(&mut state, home, Dir::E, 5).unwrap();
    let road = state.players[0].roads[0];
    state.upgrade_road(road);
    collects(&mut state, right(hq, 5), Item::Good(Good::Stones));
    run_until(&mut state, 2000, |s| s.road(road).carriers[1].is_some());
    let donkey = state.road(road).carriers[1].unwrap();
    let flag = state.flag_place(store);
    let in_door = |s: &State| {
        let brings = matches!(&s.fig(donkey).role, Role::Carrier(c) if c.state == CarrierState::CarryToBuilding);
        brings && s.pos(donkey) == flag && s.walk(donkey).moving && s.walk(donkey).dir == Dir::NW
    };
    run_until(&mut state, 6000, in_door);
    order(&mut state, Command::DestroyRoad { flag: home, dir: Dir::E }).unwrap();
    assert_eq!(state.fig(donkey).job, Job::PackDonkey);
    run_until(&mut state, 8000, |s| !s.exists(donkey));
    let donkeys = |w: ObjId| state.warehouse(w).people(Job::PackDonkey);
    assert_eq!(donkeys(id) + donkeys(store), 1);
}

/// After a conquest the land in the statistics is the land on the map, for both.
#[test]
fn conquered_land_is_counted() {
    let mut war = towers();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 6, 4);
    war.station(goal, 1, 0);
    war.attack(0, goal, 5, true).unwrap();
    war.until(3000, |s| s.node(goal).player == 0 && !s.military(goal).capturing);
    let state = &war.state;
    for player in 0..2 {
        let land = state.world.size().points().filter(|&p| state.world.owner(p) == player + 1).count();
        assert_eq!(state.players[usize::from(player)].statistics.current[Stat::Country], land as i32, "{player}");
    }
}

/// Somebody who wins before his own door goes in through it.
#[test]
fn the_victor_at_his_own_flag_goes_in() {
    let mut war = towers();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 2, 0);
    war.station(goal, 2, 4);
    // Nobody goes to meet him.
    let mut values = MILITARY_SCALE;
    values[2] = 0;
    war.state.command(1, &Command::Military { values }).unwrap();
    war.attack(0, goal, 1, true).unwrap();
    let attackers = war.people(0, Job::Private);
    let flag = war.state.flag_place(goal);
    let fights = |s: &State| s.world.figures(flag).iter().any(|&id| matches!(s.get(id).kind, Kind::Fight(_)));
    war.until(2000, fights);
    war.until(3000, |s| s.player(0).stock.people[Job::Private] < attackers);
    war.until(200, |s| s.military(goal).troops.len() == 2);
    assert_eq!(war.people(1, Job::General), 2);
}

/// When somebody dies, only those who were after him forget about him.
#[test]
fn a_death_leaves_the_others_their_goal() {
    let mut war = towers();
    let [own, goal] = [war.tower[0], war.tower[1]];
    war.station(own, 5, 0);
    war.station(goal, 2, 4);
    war.attack(0, goal, 4, true).unwrap();
    let attackers = war.leaving(own);
    assert_eq!(attackers.len(), 4);
    war.weaken(attackers[0]);
    let alive = |s: &State| attackers.iter().copied().filter(|&a| s.exists(a)).collect::<Vec<_>>();
    war.until(3000, |s| alive(s).len() < 4);
    for soldier in alive(&war.state) {
        assert_eq!(war.state.attack_data(soldier).goal, Some(goal));
    }
}

/// The attacked building is gone before the attackers are: they go back in and are at home.
#[test]
fn attackers_without_a_goal_are_at_home_again() {
    for wait in [0, 5, 20, 30, 45, 60, 90, 130] {
        let mut war = towers();
        let [own, goal] = [war.tower[0], war.tower[1]];
        war.station(own, 6, 1);
        war.station(goal, 1, 0);
        war.attack(0, goal, 5, true).unwrap();
        run(&mut war.state, wait);
        let at = war.state.pos(goal);
        war.state.command(1, &Command::DestroyBuilding { at }).unwrap();
        war.until(3000, |s| s.military(own).troops.len() == 6);
    }
}

/// Buildings that are torn down disturb nobody on his way home who has nothing to do with them.
#[test]
fn whoever_goes_home_is_left_alone() {
    let (mut state, hq) = one_player(32, 32);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    state.add_to_stock(id, &[], &[(Job::Helper, 4)]);
    let home = state.world.next(hq, Dir::SE);
    let huts: Vec<Pt> = (0..5).map(|i| Pt::new(hq.x - 6 + 3 * i, hq.y - 4)).collect();
    for &p in &huts {
        put(&mut state, 0, BuildingType::Woodcutter, p);
    }
    road(&mut state, home, Dir::W, 3).unwrap();
    let mut flag = Pt::new(home.x - 3, home.y);
    road(&mut state, flag, Dir::W, 3).unwrap();
    flag = Pt::new(flag.x - 3, flag.y);
    let last = state.node(state.flag_at(flag).unwrap()).routes[Dir::E as usize].unwrap();
    let carrier = state.road(last).carriers[0].unwrap();
    run_until(&mut state, 400, |s| s.pos(carrier) == Pt::new(home.x - 2, home.y));
    order(&mut state, Command::DestroyRoad { flag, dir: Dir::E }).unwrap();
    for at in huts {
        order(&mut state, Command::DestroyBuilding { at }).unwrap();
        assert_eq!((state.fig(carrier).phase, state.fig(carrier).goal), (Phase::GoHome, Some(id)));
        run(&mut state, 5);
    }
    run_until(&mut state, 200, |s| !s.exists(carrier));
}

/// The house a ware is for goes while it is anywhere on its way: it comes back to the stock.
#[test]
fn a_ware_without_a_house_comes_back() {
    let mut times = 0;
    for wait in (0..).map(|i| 5 + 25 * i) {
        let (mut state, hq) = one_player(40, 32);
        as_original(&mut state);
        let id = state.warehouse_at(hq).unwrap();
        state.add_to_stock(id, &[(Good::Wood, 1)], &[(Job::Helper, 4)]);
        let home = state.world.next(hq, Dir::SE);
        let at = right(hq, 8);
        let store = put(&mut state, 0, BuildingType::Storehouse, at);
        road(&mut state, home, Dir::E, 4).unwrap();
        road(&mut state, right(home, 4), Dir::E, 4).unwrap();
        state.send_ware(id, Good::Wood, store).unwrap();
        run(&mut state, wait);
        // Once it is in the door it goes with the house.
        let brought = |id| matches!(&state.fig(id).role, Role::Carrier(c) if c.state == CarrierState::CarryToBuilding);
        if state.players[0].roads.iter().any(|&road| state.road(road).carriers[0].is_some_and(brought)) {
            break;
        }
        order(&mut state, Command::DestroyBuilding { at }).unwrap();
        run_until(&mut state, 3000, |s| s.warehouse(id).goods(Good::Wood) == 1);
        assert_eq!(state.players[0].stock.goods[Good::Wood], 1);
        times += 1;
    }
    assert!(times >= 10, "{times}");
}
