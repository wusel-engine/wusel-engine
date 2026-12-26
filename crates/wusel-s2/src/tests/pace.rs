// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules and times of the original game ([`Pace::Original`]).

use super::trades::{clear_flag, next_ware, produced, staff, supply, supply_all, workshop};
use super::war::{plus, world};
use super::*;
use crate::buildings::military::share_that_comes;
use crate::buildings::usual::approaches;
use crate::data::{Good, HIT_POINTS, Job, MILITARY_SCALE};
use crate::fights::Champion;
use crate::figures::Role;
use crate::figures::worker::WorkState;
use crate::nature::{Crop, FieldState};
use crate::object::Kind;
use crate::pace::{beats, clock};
use crate::roads::RoadKind;
use crate::statistics::Stat;
use crate::territory::Reason;
use crate::walking::on_a_hill;

/// From now on with the rules of the original.
pub(super) fn as_original(state: &mut State) {
    state.settings.options.pace = Pace::Original;
    state.take_pace();
}

fn original(typ: BuildingType) -> (State, ObjId) {
    let (mut state, id) = workshop(typ, Options { wine: true, leather: true, charburner: true, ..Options::default() });
    as_original(&mut state);
    (state, id)
}

/// A workshop with enough of everything brings one piece out every so many beats.
#[test]
fn workshops_keep_the_beat() {
    use BuildingType as B;
    let rounds = [
        (B::Sawmill, 8),
        (B::Slaughterhouse, 8),
        (B::Mill, 8),
        (B::Bakery, 8),
        (B::PigFarm, 8),
        (B::Tannery, 8),
        (B::Brewery, 9),
        (B::IronSmelter, 15),
        (B::Armory, 15),
        (B::Mint, 17),
        (B::Shipyard, 17),
    ];
    for (typ, round) in rounds {
        let (mut state, id) = original(typ);
        supply_all(&mut state, id, 5);
        staff(&mut state, id);
        let (first, _) = next_ware(&mut state, id, 2000);
        assert!(first < beats(round), "{typ:?}: the first piece after {first} frames");
        for _ in 0..3 {
            clear_flag(&mut state, id);
            let (frames, _) = next_ware(&mut state, id, 2000);
            assert!(frames.abs_diff(beats(round)) <= 1, "{typ:?}: {frames} instead of {}", beats(round));
        }
    }
}

/// Whoever has waited for goods begins at the next beat, not after a whole pause.
#[test]
fn goods_that_come_late_are_used_soon() {
    let (mut state, id) = original(BuildingType::Sawmill);
    let worker = staff(&mut state, id);
    run(&mut state, 500);
    supply_all(&mut state, id, 1);
    let start = run_until(&mut state, 200, |s| s.worker(worker).state == WorkState::Working);
    assert!(start <= beats(1), "{start}");
}

/// The time a woodcutter is on his way does not come on top of the pause. If he is home too
/// late, he misses beats.
#[test]
fn the_pause_runs_while_he_is_out() {
    for (far, least, most) in [(3, 15, 15), (6, 15, 15), (16, 16, 18)] {
        let (mut state, id) = original(BuildingType::Woodcutter);
        state.settings.options.woodcutter_radius = 20;
        let at = right(state.pos(id), 1);
        let place = Pt::new(at.x, at.y + far);
        for i in 0..4 {
            state.plant_tree(Pt::new(place.x + i, place.y), 0, 3);
        }
        let worker = staff(&mut state, id);
        let out = |s: &State| s.worker(worker).state == WorkState::ToWorkplace;
        let home = |s: &State| s.worker(worker).state == WorkState::Pause;
        let first = run_until(&mut state, 200, out);
        assert!(first <= beats(1), "the first round begins soon, not after {first}");
        for _ in 0..3 {
            let away = run_until(&mut state, 2000, home);
            let round = away + run_until(&mut state, 2000, out);
            let due = beats(least) - 1..=beats(most) + 2;
            assert!(due.contains(&round), "{far} fields: {round} frames, {away} of them away");
        }
        assert_eq!(produced(&state, Good::Wood), 3);
    }
}

/// Somebody without work looks at every beat.
#[test]
fn he_looks_again_soon() {
    let (mut state, id) = original(BuildingType::Woodcutter);
    let worker = staff(&mut state, id);
    run(&mut state, 1000);
    state.plant_tree(right(state.pos(id), 3), 0, 3);
    let wait = run_until(&mut state, 1000, |s| s.worker(worker).state == WorkState::ToWorkplace);
    assert!(wait <= beats(1), "{wait}");
}

// Growth

#[test]
fn trees_and_fields_keep_the_clock_of_the_original() {
    let (mut state, hq) = one_player(32, 32);
    as_original(&mut state);
    let (tree, field) = (right(hq, 5), Pt::new(hq.x, hq.y + 5));
    state.plant_tree(tree, 0, 0);
    state.sow_field(field, Crop::Corn);
    let tree_is = |s: &State, size: u8| s.object_at(tree).is_some_and(|o| matches!(&s.get(o).kind, Kind::Tree(t) if t.size == size));
    let first = run_until(&mut state, 600, |s| tree_is(s, 1));
    assert!(first <= clock(512) + 2, "{first}");
    let second = run_until(&mut state, 600, |s| tree_is(s, 2));
    assert!(second.abs_diff(clock(512)) <= 1, "{second}");
    // Four stages, the first one shorter; afterwards it waits for ever.
    let ripe = |s: &State| s.object_at(field).is_some_and(|o| matches!(&s.get(o).kind, Kind::Field(f) if f.state == FieldState::Ripe));
    run_until(&mut state, 3 * clock(768) + 10, ripe);
    run(&mut state, 8000);
    assert!(ripe(&state));
}

// Warehouses

/// One helper for 200 nodes of land every five beats, at least one and up to a hundred.
#[test]
fn much_land_brings_many_helpers() {
    let (mut state, hq) = one_player(32, 32);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    let helpers = |s: &State| s.warehouse(id).people(Job::Helper);
    let grows_by = |state: &mut State, land: i32, by: u32| {
        let now = state.players[0].statistics.current[Stat::Country];
        state.change_stat(0, Stat::Country, land - now);
        let before = helpers(state);
        run_until(state, beats(5) + 1, |s| helpers(s) != before);
        assert_eq!(helpers(state) - before, by, "{land} nodes");
    };
    run(&mut state, beats(5));
    grows_by(&mut state, 150, 1);
    grows_by(&mut state, 700, 3);
    grows_by(&mut state, 2100, 10);
    let missing = 100 - helpers(&state);
    state.add_to_stock(id, &[], &[(Job::Helper, missing + 20)]);
    run(&mut state, 3 * beats(5));
    assert_eq!(helpers(&state), 120, "nobody is sent away");
}

// Soldiers

#[test]
fn soldiers_recover_as_they_come_in() {
    let mut war = world(24, 16, 2);
    as_original(&mut war.state);
    let p = plus(&war.state, war.hq[0], 0, 6);
    let tower = war.build(0, BuildingType::Watchtower, p);
    let soldier = war.station(tower, 2, 3)[0];
    let inside = war.state.military(tower).troops[0];
    assert!(war.state.soldier(inside).hit_points > 1);
    let _ = soldier;
    // One who was outside and is hurt.
    war.weaken(inside);
    let back = war.state.soldier_rests(inside);
    assert_eq!(war.state.soldier(back).hit_points, HIT_POINTS[3]);
}

/// The bigger the building, the faster its soldiers learn.
#[test]
fn promotions_come_at_regular_times() {
    for (typ, round) in [(BuildingType::Guardhouse, 21), (BuildingType::Watchtower, 11), (BuildingType::Fortress, 6)] {
        let mut war = world(32, 24, 2);
        as_original(&mut war.state);
        let p = plus(&war.state, war.hq[0], 0, 8);
        let house = war.build(0, typ, p);
        war.station(house, 1, 0);
        war.state.military_mut(house).coins = 3;
        war.state.player_mut(0).change_goods(Good::Coins, 3);
        war.station(house, 1, 0);
        let ranks = |s: &State| s.military(house).troops.iter().map(|&t| s.soldier_rank(t)).sum::<usize>();
        let before = ranks(&war.state);
        war.until(beats(round) + 1, |s| ranks(s) > before);
        let before = ranks(&war.state);
        let next = war.until(beats(round) + 1, |s| ranks(s) > before);
        assert!(next.abs_diff(beats(round)) <= round, "{typ:?}: {next} instead of {}", beats(round));
    }
}

/// How often one hits: a private a private 3 times of 10, a general a private nearly every
/// other time, a private a general 1.7 times of 10.
#[test]
fn blows_hit_by_rank() {
    let mut war = world(24, 16, 2);
    as_original(&mut war.state);
    let p = plus(&war.state, war.hq[0], 0, 6);
    let tower = war.build(0, BuildingType::Fortress, p);
    war.station(tower, 1, 0);
    war.station(tower, 1, 4);
    let [private, general] = [0, 1].map(|i| Some(war.state.military(tower).troops[i]));
    for (striker, other, expected) in [(private, private, 303), (general, private, 476), (private, general, 168)] {
        let [striker, other] = [striker, other].map(|f| war.state.skill(f));
        let hits = (0..20_000).filter(|_| war.state.hits(striker, other)).count() / 20;
        assert!(hits.abs_diff(expected) < 25, "{hits} of 1000 instead of {expected}");
    }
}

/// Fights beside the map end as those on it: equal ones as often either way, a general nearly always
/// against a private.
#[test]
fn champions_fight_like_soldiers() {
    let mut war = world(24, 16, 2);
    for original in [false, true] {
        if original {
            as_original(&mut war.state);
        }
        let mut wins = |ranks: [usize; 2]| {
            let men = [0, 1].map(|i| Champion {
                player: i as u8,
                rank: ranks[i],
                hit_points: war.state.hit_points_of(i as u8, ranks[i]),
                morale: 100,
            });
            (0..2000).filter(|_| war.state.try_fight(men).0 == 0).count()
        };
        assert!(wins([2, 2]).abs_diff(1000) < 100);
        assert!(wins([4, 0]) > 1700);
        assert!(wins([0, 4]) < 300);
    }
}

/// Everybody comes from near, one fewer about every five nodes, nobody from beyond 42.
#[test]
fn fewer_attackers_come_from_far() {
    let send = |inside: u32, distance: u32| (inside - 1) * share_that_comes(distance, 13) / 42;
    assert_eq!([0, 13, 14, 18, 19, 24, 42, 43].map(|d| send(9, d)), [8, 8, 7, 7, 6, 5, 2, 0]);
    assert_eq!([13, 14, 34, 35].map(|d| send(3, d)), [2, 1, 1, 0]);

    let mut war = world(56, 38, 2);
    // Computer players look as far at either pace, and so far most of the soldiers come.
    assert_eq!(war.state.attack_range(0), 21);
    as_original(&mut war.state);
    assert_eq!(war.state.attack_range(0), 21);
    assert!(5 * share_that_comes(21, 13) >= 4 * 42);
    let [a, b] = [war.hq[0], war.hq[1]];
    let own = war.build(0, BuildingType::Fortress, right(a, 6));
    let near = war.build(1, BuildingType::Watchtower, Pt::new(a.x + 19, a.y));
    let far = war.build(1, BuildingType::Watchtower, Pt::new(b.x - 5, b.y));
    war.station(own, 9, 0);
    war.station(near, 1, 0);
    war.station(far, 1, 0);
    let [near, far] = [near, far].map(|id| war.state.pos(id));
    let away = war.state.world.size().straight(right(a, 6), far);
    assert_eq!(war.can_send(0, near), 8);
    assert_eq!(war.can_send(0, far), send(9, away));
}

/// The victors fill a house they take, whatever the settings say; as soon as a road leads to a
/// warehouse, those who are too many go home.
#[test]
fn a_captured_house_is_filled() {
    let mut war = world(40, 24, 2);
    as_original(&mut war.state);
    let mut values = MILITARY_SCALE;
    values[4..].fill(0);
    war.state.command(0, &Command::Military { values }).unwrap();
    let [a, b] = [war.hq[0], war.hq[1]];
    let own = war.build(0, BuildingType::Fortress, Pt::new(a.x + 5, a.y + 6));
    let goal = war.build(1, BuildingType::Guardhouse, Pt::new(b.x - 5, b.y + 6));
    war.station(own, 9, 4);
    war.station(goal, 1, 0);
    war.attack(0, goal, 8, true).unwrap();
    war.until(3000, |s| s.node(goal).player == 0);
    war.until(1500, |s| s.military(goal).troops.len() == s.max_troops(goal) as usize);
    assert_eq!(war.state.required_troops(goal), 1);
    let at = war.state.pos(goal);
    war.road_between(0, at, war.state.pos(own));
    war.road_between(0, war.state.pos(own), a);
    war.until(1500, |s| s.military(goal).troops.len() == 1);
}

/// Four beats from stone to stone, also at a house of the enemy who sees nothing.
#[test]
fn catapults_shoot_fast() {
    let mut war = world(40, 24, 2);
    as_original(&mut war.state);
    let [a, b] = [war.hq[0], war.hq[1]];
    let goal = war.build(1, BuildingType::Fortress, Pt::new(b.x - 7, b.y));
    war.station(goal, 9, 0);
    let id = put(&mut war.state, 0, BuildingType::Catapult, Pt::new(a.x + 5, a.y + 2));
    supply_all(&mut war.state, id, 4);
    let stones = |s: &State| s.usual(id).goods[0];
    staff(&mut war.state, id);
    war.until(beats(4) + 1, |s| stones(s) == 3);
    for left in [2, 1] {
        let next = war.until(beats(4) + 5, |s| stones(s) == left);
        assert!(next.abs_diff(beats(4)) <= 2, "{next}");
    }
    // Next to a house of his own he often draws that one, and does not shoot.
    let own = war.build(0, BuildingType::Guardhouse, Pt::new(a.x + 5, a.y + 6));
    war.station(own, 1, 0);
    supply_all(&mut war.state, id, 3);
    run(&mut war.state, 3 * beats(4));
    let mut shots = 0;
    for _ in 0..30 {
        let before = stones(&war.state);
        run(&mut war.state, beats(4));
        shots += u32::from(before - stones(&war.state));
        let used = 4 - stones(&war.state);
        supply_all(&mut war.state, id, used);
        // (He is not to run out of targets.)
        let gone = 9 - war.troops(goal);
        war.station(goal, gone, 0);
    }
    assert!((8..=22).contains(&shots), "{shots}");
}

// Land

#[test]
fn land_ends_at_the_edge_of_the_map() {
    let owned = |original: bool| {
        let mut state = meadow(40, 40, 1);
        if original {
            as_original(&mut state);
        }
        put(&mut state, 0, BuildingType::Headquarters, Pt::new(3, 20));
        state.world.size().points().filter(|&p| state.world.owner(p) == 1).map(|p| p.x).collect::<Vec<_>>()
    };
    assert!(owned(false).iter().any(|&x| x > 30));
    let land = owned(true);
    assert!(land.contains(&0) && land.iter().all(|&x| x <= 12));
}

/// Of two houses at the same distance the one keeps a node that was manned first, also after
/// a third one is gone.
#[test]
fn the_older_house_keeps_the_land() {
    for first in [0, 1] {
        let mut war = world(48, 32, 2);
        as_original(&mut war.state);
        let y = war.hq[0].y + 8;
        let places = [Pt::new(18, y), Pt::new(30, y)];
        let houses = [0, 1].map(|p| war.build(p as u8, BuildingType::Guardhouse, places[p]));
        war.station(houses[first], 1, 0);
        run(&mut war.state, 5);
        war.station(houses[1 - first], 1, 0);
        let middle = Pt::new(24, y);
        assert_eq!(war.state.world.owner(middle), first as u8 + 1);
        for house in houses {
            war.state.recalc_territory(house, Reason::Built);
            assert_eq!(war.state.world.owner(middle), first as u8 + 1);
        }
    }
}

/// Planners level to the flag.
#[test]
fn the_flag_gives_the_height() {
    for (pace, height) in [(Pace::Roots, 12), (Pace::Original, 10)] {
        let (mut state, hq) = one_player(32, 32);
        if pace == Pace::Original {
            as_original(&mut state);
        }
        let p = right(hq, 4);
        let flag = state.world.next(p, Dir::SE);
        state.change_height(flag, 10);
        state.change_height(p, 12);
        assert_eq!(state.levelled_height(p), height);
    }
}

/// Up a hill it takes nearly twice as long, down it is faster; one step of height is nothing.
#[test]
fn hills_slow_down() {
    assert_eq!([-5, -2, -1, 0, 1, 2, 5].map(|climb| on_a_hill(20, climb)), [13, 13, 20, 20, 20, 36, 36]);
}

// Roads

/// Much traffic makes a donkey road, little does not.
#[test]
fn a_road_with_much_traffic_gets_a_donkey() {
    for (every, busy) in [(100, true), (600, false)] {
        let (mut state, hq) = one_player(32, 32);
        as_original(&mut state);
        let home = state.world.next(hq, Dir::SE);
        road(&mut state, home, Dir::E, 4).unwrap();
        let id = state.node(state.flag_at(home).unwrap()).routes[Dir::E as usize].unwrap();
        for _ in 0..140 {
            run(&mut state, every);
            state.road_is_used(id);
        }
        assert_eq!(state.road(id).kind == RoadKind::Donkey, busy, "every {every} frames");
    }
}

// Houses

/// The numbers somebody has written down at a well of the original that begins to work and
/// then stops.
#[test]
fn productivity_follows_slowly() {
    let mut shown = 27;
    let mut row = Vec::new();
    for _ in 0..6 {
        shown = approaches(shown, 100);
        row.push(shown);
    }
    assert_eq!(row, [53, 70, 81, 89, 94, 100]);
    let mut shown = 81;
    let mut row = Vec::new();
    for _ in 0..10 {
        shown = approaches(shown, 0);
        row.push(shown);
    }
    assert_eq!(row, [54, 36, 24, 16, 10, 6, 4, 2, 1, 0]);
}

#[test]
fn miners_eat_fish_first() {
    let (mut state, id) = original(BuildingType::CoalMine);
    for (good, count) in [(Good::Fish, 1), (Good::Meat, 2), (Good::Bread, 2)] {
        supply(&mut state, id, good, count);
    }
    let goods = state.building(id).typ.info().goods;
    let mut eaten = Vec::new();
    for _ in 0..5 {
        let before = state.usual(id).goods;
        state.consume_goods(id);
        let i = (0..3).find(|&i| state.usual(id).goods[i] < before[i]).unwrap();
        eaten.push(goods[i]);
    }
    assert_eq!(eaten, [Good::Fish, Good::Bread, Good::Bread, Good::Meat, Good::Meat]);
}

/// Somebody lost goes to the nearest warehouse, if he can walk there.
#[test]
fn the_homeless_find_a_warehouse() {
    let (mut state, hq) = one_player(64, 64);
    as_original(&mut state);
    let id = state.warehouse_at(hq).unwrap();
    no_reserve(&mut state, hq);
    state.player_mut(0).change_people(Job::General, 1);
    let start = Pt::new(hq.x + 22, hq.y + 6);
    let lost = state.new_figure(Job::General, start, 0, None, Role::Passive);
    state.world.add_figure(start, lost);
    state.start_wandering(lost, None);
    state.wander(lost);
    run_until(&mut state, 900, |s| s.warehouse(id).people(Job::General) == 1);
}
