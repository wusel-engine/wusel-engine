// SPDX-License-Identifier: GPL-3.0-or-later

//! The options that no other test here uses: each against the original's behaviour.

use super::sea::{islands, place};
use super::trades::{next_ware, staff, supply_all, workshop};
use super::troops::bombardment;
use super::*;
use crate::contest::leads;
use crate::data::{Good, Job, SOLDIERS, Tool};
use crate::ground::{Ground, Resource, ResourceKind};
use crate::notes::Note;
use crate::object::Kind;
use crate::settings::{Comparison, Control, Exploration, GoldDeposits, MineBehavior, Objective, Options};

fn goods_at_flag(state: &State, building: ObjId) -> usize {
    state.flag(state.flag_of(building)).wares.len()
}

#[test]
fn material_comes_back() {
    // A slaughterhouse costs two boards and two stones.
    for (quarters, emergency, in_emergency, back) in
        [(0, false, false, 0), (0, true, false, 0), (0, true, true, 2), (1, true, true, 0), (2, false, false, 2), (4, false, false, 4)]
    {
        let options = Options { refund_quarters: quarters, refund_in_emergency: emergency, ..roots() };
        let (mut state, id) = workshop(BuildingType::Slaughterhouse, options);
        state.player_mut(0).emergency = in_emergency;
        let (at, flag) = (state.pos(id), state.flag_of(id));
        order(&mut state, Command::DestroyBuilding { at }).unwrap();
        assert_eq!(state.flag(flag).wares.len(), back, "{quarters} quarters, emergency {emergency} {in_emergency}");
    }
}

#[test]
fn gold_becomes_something_else() {
    let kinds = [
        (GoldDeposits::Keep, ResourceKind::Gold, 5),
        (GoldDeposits::Remove, ResourceKind::Nothing, 0),
        (GoldDeposits::ToIronOre, ResourceKind::Iron, 5),
        (GoldDeposits::ToCoal, ResourceKind::Coal, 5),
        (GoldDeposits::ToGranite, ResourceKind::Granite, 5),
    ];
    for (gold_deposits, kind, amount) in kinds {
        let mut state = meadow(20, 20, 1);
        state.settings.options.gold_deposits = gold_deposits;
        let (gold, coal) = (Pt::new(3, 3), Pt::new(5, 3));
        state.world.land.set_resource(gold, Resource::new(ResourceKind::Gold, 5));
        state.world.land.set_resource(coal, Resource::new(ResourceKind::Coal, 7));
        state.start(&[Some(Pt::new(10, 10))]).unwrap();
        let there = |p| state.world.land.resource(p);
        assert_eq!((there(gold).kind, there(coal)), (kind, Resource::new(ResourceKind::Coal, 7)));
        assert!(kind == ResourceKind::Nothing || there(gold).amount == amount);
    }
}

/// Mines last longer: the same goods, less out of the ground.
#[test]
fn mines_last_longer() {
    for (behavior, least, most) in [
        (MineBehavior::Default, 60, 60),
        (MineBehavior::LastsHalfLonger, 33, 47),
        (MineBehavior::Lasts2, 22, 38),
        (MineBehavior::Lasts3, 12, 28),
        (MineBehavior::Lasts4, 7, 23),
    ] {
        let (mut state, id) = workshop(BuildingType::IronMine, Options { mines: [behavior; 4], ..roots() });
        let near: Vec<Pt> = state.world.size().around(state.pos(id), 2).collect();
        for &p in &near {
            state.world.land.set_resource(p, Resource::new(ResourceKind::Iron, 15));
        }
        supply_all(&mut state, id, 30);
        staff(&mut state, id);
        for _ in 0..60 {
            assert_eq!(next_ware(&mut state, id, 1300).1, Good::IronOre);
            super::trades::clear_flag(&mut state, id);
        }
        // The next one has begun already or not.
        let left: u32 = near.iter().map(|&p| u32::from(state.world.land.resource(p).amount)).sum();
        let gone = near.len() as u32 * 15 - left;
        assert!((least..=most + 1).contains(&gone), "{behavior:?}: {gone}");
    }
}

#[test]
fn more_animals() {
    let herds = |trees_per_animal| {
        let mut state = meadow(60, 60, 1);
        state.settings.options.trees_per_animal = trees_per_animal;
        let trees: Vec<_> = state.world.size().points().map(|p| state.plant_tree(p, 0, 3)).collect();
        trees.iter().filter(|&&t| matches!(&state.get(t).kind, Kind::Tree(t) if t.animals.is_some())).count()
    };
    let (usual, many) = (herds(20), herds(2));
    assert!((120..240).contains(&usual) && (1600..2000).contains(&many), "{usual} and {many} of 3600");
}

#[test]
fn signs_and_fires_last_longer() {
    for (sign_durability, burn_percent) in [(1, 100), (4, 50)] {
        let mut state = meadow(20, 20, 1);
        state.settings.options.sign_durability = sign_durability;
        state.settings.options.burn_percent = burn_percent;
        let sign = state.put_sign(Pt::new(3, 3), Resource::NOTHING);
        let fire = state.start_fire(Pt::new(8, 8), true);
        let burning = run_until(&mut state, 10_000, |s| !s.exists(fire));
        assert_eq!(burning, 3700 * u32::from(burn_percent) / 100);
        let life = 8500 * u32::from(sign_durability);
        run(&mut state, life - burning - 1);
        assert!(matches!(&state.get(sign).kind, Kind::Sign(s, _) if !s.fading));
        run(&mut state, 501);
        assert!(!state.exists(sign) || matches!(&state.get(sign).kind, Kind::Sign(s, _) if s.fading));
    }
}

#[test]
fn where_foresters_plant() {
    let mut state = meadow(60, 60, 2);
    let hq = Pt::new(30, 30);
    empty_headquarters(&mut state, 0, hq);
    put(&mut state, 0, BuildingType::Farm, right(hq, 8));
    let stone = right(hq, 20);
    state.place_granite(stone, 0, 5);
    let harbor = Pt::new(5, 30);
    state.world.seas.harbors.push(crate::seas::HarborPlace { pos: harbor, seas: [0; 6], routes: Default::default() });
    let i = state.world.index(harbor);
    state.world.seas.harbor[i] = 1;

    let (field, beside_stone, beside_harbor) = (right(hq, 10), right(stone, 1), right(harbor, 1));
    let fits = |state: &State| [field, beside_stone, harbor, beside_harbor].map(|p| state.tree_fits(0, p));
    assert_eq!(fits(&state), [true; 4]);
    state.settings.options.foresters_avoid_farms = true;
    assert_eq!(fits(&state), [false, true, true, true]);
    assert!(state.tree_fits(1, field), "somebody else's farm");
    state.settings.options.foresters_avoid_granite = true;
    assert_eq!(fits(&state), [false, false, true, true]);
    assert!(state.tree_fits(0, right(stone, 2)));
    state.settings.options.foresters_avoid_harbors = true;
    assert_eq!(fits(&state), [false; 4]);
    assert!(state.tree_fits(0, right(harbor, 2)));
}

#[test]
fn how_far_people_go_to_work() {
    let reach = |far: u8| {
        let radius = Options { woodcutter_radius: far, ..roots() };
        let (mut state, id) = workshop(BuildingType::Woodcutter, radius);
        let tree = right(state.pos(id), 9);
        state.plant_tree(tree, 0, 3);
        staff(&mut state, id);
        run(&mut state, 6000);
        goods_at_flag(&state, id)
    };
    assert_eq!((reach(6), reach(10)), (0, 1));

    let (mut state, _) = one_player(40, 40);
    let options = &mut state.settings.options;
    (options.forester_radius, options.woodcutter_radius, options.stonemason_radius) = (3, 4, 5);
    let expected = [
        (BuildingType::Forester, 3),
        (BuildingType::Woodcutter, 4),
        (BuildingType::Quarry, 5),
        (BuildingType::Fishery, 7),
        (BuildingType::Farm, 2),
        (BuildingType::Fortress, 11),
        (BuildingType::Headquarters, 9),
        (BuildingType::HarborBuilding, 4),
        (BuildingType::LookoutTower, 20),
        (BuildingType::Catapult, 13),
        (BuildingType::CoalMine, 2),
        (BuildingType::Well, 2),
        (BuildingType::Sawmill, 0),
        (BuildingType::Temple, 0),
    ];
    for (typ, far) in expected {
        assert_eq!(state.reach(0, typ), far, "{typ:?}");
    }
}

#[test]
fn more_places_for_harbors() {
    let map = |more_harbors| {
        let mut state = islands(2);
        state.settings.options.more_harbors = more_harbors;
        // Only one of the eight is on the map.
        let first = place(&state, 1);
        state.world.find_seas(&[first]);
        (state, first)
    };
    let (state, first) = map(true);
    let found = state.more_harbors(&[first]);
    assert!((2..=4).contains(&found.len()), "{found:?}");
    let size = state.world.size();
    let all: Vec<Pt> = std::iter::once(first).chain(found.iter().copied()).collect();
    for (i, &p) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|&q| size.distance(p, q) >= 12));
    }
    assert_eq!(found, map(true).0.more_harbors(&[first]), "the same every time");
    let mut state = state;
    state.world.find_seas(&all);
    assert_eq!(state.world.seas.harbors.len(), all.len());
}

#[test]
fn long_waterways() {
    use crate::ground::{Land, S2Ground, Surface};
    for (waterway_length, longest) in [(5, 5), (3, 3), (0, 9)] {
        let mut land = S2Ground::flat(Size::new(30, 30), Surface::MEADOW);
        for p in Size::new(30, 30).points().filter(|p| (13..16).contains(&p.y) && (5..25).contains(&p.x)) {
            land.set_surfaces(p, Surface::WATER, Surface::WATER);
        }
        let options = Options { waterway_length, ..roots() };
        let settings = Settings { options, ..settings() };
        let mut state = State::new(Land::S2(land), &[PlayerSetup::human(Nation::Romans)], settings).unwrap();
        empty_headquarters(&mut state, 0, Pt::new(15, 10));
        let from = Pt::new(10, 13);
        order(&mut state, Command::SetFlag { at: from }).unwrap();
        let build = |state: &mut State, steps: usize| {
            // Down to the water, along it, and to the same shore again.
            let mut route = vec![Dir::E; steps];
            (route[0], route[steps - 1]) = (Dir::SE, Dir::NE);
            order(state, Command::BuildRoad { from, route, boats: true })
        };
        if longest < 9 {
            assert_eq!(build(&mut state, longest + 1), Err(Refused::Route));
        }
        assert_eq!(build(&mut state, longest), Ok(()), "{longest} of {waterway_length}");
    }
}

#[test]
fn catapults_against_allies() {
    for (hits_allies, shoots) in [(false, false), (true, true)] {
        let (mut war, catapult, goal) = bombardment(3, false);
        for player in &mut war.state.players {
            player.team = Some(1);
        }
        war.state.start_pacts();
        war.state.settings.options.catapults_hit_allies = hits_allies;
        let place = war.state.pos(goal);
        let mut shot = false;
        for _ in 0..12_000 {
            war.state.make_visible_around(place, 1, 0);
            run(&mut war.state, 1);
            shot |= war.state.usual(catapult).shooting.is_some();
        }
        assert_eq!(shot, shoots);
        // Soldiers never do.
        assert!(!war.state.exists(goal) || !war.state.is_attackable(goal, 0));
    }
}

/// Two allies next to each other: a new building takes land away, or it does not.
#[test]
fn allies_and_their_land() {
    for no_allied_push in [false, true] {
        let mut state = meadow(40, 40, 2);
        for player in &mut state.players {
            player.team = Some(1);
        }
        state.start_pacts();
        state.settings.options.no_allied_push = no_allied_push;
        let (hq, other) = (Pt::new(10, 20), Pt::new(23, 20));
        empty_headquarters(&mut state, 0, hq);
        empty_headquarters(&mut state, 1, other);
        let owned = |state: &State, by: u8| state.world.size().points().filter(|&p| state.world.owner(p) == by).count();
        let before = owned(&state, 1);
        let tower = put(&mut state, 1, BuildingType::Fortress, Pt::new(18, 20));
        state.military_mut(tower).never_occupied = false;
        state.recalc_territory(tower, crate::territory::Reason::Built);
        assert_eq!(owned(&state, 1) < before, !no_allied_push);
    }
}

/// A soldier without a home looks for a flag, farther with the option.
#[test]
fn stranded_soldiers() {
    let finds = |stranded_search_halves| {
        let (mut state, hq) = one_player(120, 20);
        state.settings.options.stranded_search_halves = stranded_search_halves;
        let start = Pt::new((hq.x + 45) % 120, hq.y);
        let home = state.building_at(hq).unwrap();
        let id = state.new_soldier(Job::Private, start, 0, home);
        state.world.add_figure(start, id);
        state.player_mut(0).change_people(Job::Private, 1);
        state.start_wandering(id, None);
        state.wander(id);
        for _ in 0..12_000 {
            state.step();
        }
        state.player(0).stock.people[Job::Private]
    };
    assert_eq!((finds(1), finds(8)), (0, 1));
}

#[test]
fn whose_statistics_are_shown() {
    let mut state = meadow(20, 20, 3);
    state.players[0].team = Some(1);
    state.players[1].team = Some(1);
    state.start_pacts();
    for (statistics, seen) in
        [(Comparison::Everybody, [true, true, true]), (Comparison::Allies, [true, true, false]), (Comparison::Nobody, [true, false, false])]
    {
        state.settings.options.statistics = statistics;
        assert_eq!([0, 1, 2].map(|of| state.shows_statistics(0, of)), seen);
    }
}

// Collecting goods

fn contest(minutes: u16, options: Options, seed: u64) -> State {
    let player = |team| PlayerSetup::new(Control::Human, Nation::Romans, team);
    let players = [player(Some(0)), player(None), player(Some(0)), PlayerSetup::new(Control::Nobody, Nation::Romans, None)];
    let settings = Settings { objective: Objective::Economy { minutes }, options, seed, ..settings() };
    let land = Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW));
    let mut state = State::new(land, &players, settings).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 16)), Some(Pt::new(16, 48)), None]).unwrap();
    state
}

#[test]
fn goods_of_a_contest() {
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let options = Options { wine: seed % 2 == 0, leather: seed % 3 == 0, ..roots() };
        let (wine, leather) = (options.wine, options.leather);
        let state = contest(30, options, seed);
        let contest = state.contest.as_ref().unwrap();
        assert_eq!((contest.goods.len(), contest.end), (7, Some(30 * 60 * 20)));
        assert_eq!(contest.teams.iter().map(|t| t.players.iter().collect()).collect::<Vec<Vec<_>>>(), [vec![0, 2], vec![1]]);
        let mut different = contest.goods.clone();
        different.sort_by_key(|&g| g as usize);
        different.dedup();
        assert_eq!(different.len(), 7);
        assert!(Tool::ALL.iter().any(|t| t.good() == contest.goods[6]));
        assert!(contest.goods.iter().all(|g| state.settings.options.has_good(*g)));
        drawn.extend(contest.goods.iter().map(|&g| g as usize).filter(|_| wine && leather));
    }
    assert!([Good::Wine, Good::Leather].iter().any(|&g| drawn.contains(&(g as usize))));
    let none = contest(30, Options { gold_deposits: GoldDeposits::Remove, ..roots() }, 1);
    assert!(!none.contest.unwrap().goods.contains(&Good::Gold));
    assert_eq!(one_player(20, 20).0.contest, None);
}

#[test]
fn what_counts_in_a_contest() {
    let mut state = contest(30, roots(), 7);
    let stock = &mut state.player_mut(1).stock;
    (stock.goods, stock.people) = Default::default();
    stock.goods[Good::Beer] = 3;
    stock.goods[Good::Axe] = 2;
    stock.people[Job::Woodcutter] = 4;
    stock.people[SOLDIERS[0]] = 5;
    stock.people[SOLDIERS[4]] = 1;
    let have = [Good::Beer, Good::Sword, Good::Axe, Good::Wood].map(|g| state.collected(1, g));
    assert_eq!(have, [9, 6, 6, 0]);
    // Friends are counted together.
    let goods = state.contest.clone().unwrap().goods;
    let amounts = state.contest_amounts();
    for (i, &good) in goods.iter().enumerate() {
        assert_eq!(amounts[0][i], state.collected(0, good) + state.collected(2, good));
    }
    assert_eq!(leads(&[vec![3, 0, 5], vec![3, 1, 4]]), [[true, false, true], [true, true, false]]);
}

#[test]
fn the_end_of_a_contest() {
    let mut state = contest(15, roots(), 3);
    let end = state.contest.clone().unwrap().end.unwrap();
    assert_eq!(state.settings.exploration, Exploration::FogOfWar);
    // Somebody alone against two, but with much more.
    for good in Good::ALL {
        state.player_mut(1).stock.goods[good] += 10_000;
    }
    for _ in 0..end - 1 {
        state.step();
    }
    assert!(!state.decided);
    state.step();
    assert!(state.decided);
    assert_eq!(state.winners, Players::one(1u8));
    assert!(state.take_notes().contains(&Note::Won { players: Players::one(1u8) }));
    assert!(state.world.size().points().all(|p| state.sees(p, 0)));
    // What they have later no longer counts.
    let result = state.contest_amounts();
    state.player_mut(1).stock.goods = Default::default();
    assert_eq!(state.contest_amounts(), result);
    for _ in 0..100 {
        state.step();
    }
    assert_eq!(state.winners, Players::one(1u8));

    let mut endless = contest(0, roots(), 3);
    for _ in 0..end + 100 {
        endless.step();
    }
    assert!(!endless.decided && endless.contest_amounts().len() == 2);
}

/// A match saved with any older layout goes on as if it had been saved today, without the options
/// that are newer.
#[test]
fn matches_of_older_layouts_load() {
    use crate::save_layout::HISTORY;
    let mut state = islands(2);
    // (older matches keep the times they began with)
    state.settings.options.first_pace = crate::settings::FirstPace::Quick;
    run(&mut state, 500);
    // what the players know was a list of all nodes before layout 3
    let mut then = state.clone();
    let nodes = state.world.size().points().count();
    then.world.fog = (0..2).map(|p| (0..nodes).map(|n| state.world.fog(n, p).clone()).collect()).collect();
    let (then, now) = (then.save().unwrap(), state.save().unwrap());
    let current = HISTORY.current().registry();
    for old in HISTORY.layouts.iter().filter(|l| l.format < HISTORY.current) {
        let saved = if old.format < 3 { &then } else { &now };
        let body = &saved[4..saved.len() - crate::CHECKSUM];
        let mut data = old.format.to_le_bytes().to_vec();
        data.extend(HISTORY.convert(body, &current, &old.registry()).unwrap());
        data.extend(crate::Hasher::of(&data).to_le_bytes());
        let mut loaded = State::load(&data).unwrap();
        assert!(loaded.contest.is_none());
        assert_eq!(loaded.settings.options.statistics, Comparison::Everybody);
        let mut state = state.clone();
        for state in [&mut state, &mut loaded] {
            run(state, 500);
        }
        assert_eq!(loaded.hash(), state.hash(), "layout {}", old.format);
    }
}
