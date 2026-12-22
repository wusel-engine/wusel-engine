// SPDX-License-Identifier: GPL-3.0-or-later

//! A game on a map of the original: two ships are built, an expedition founds a harbour, and
//! ships bring everything for a woodcutter's hut there. No harbour place of any map lies in the land
//! of a headquarters, so the test puts up the first harbour; the rest are orders of a player.
//! `WUSEL_DATA_S2` names the folder of the game, or several as in `PATH`; without it this test
//! does nothing.

use super::*;
use crate::buildings::warehouse::{Item, Orders};
use crate::commands::ShipOrder;
use crate::data::{Good, Job};
use crate::opening::connect;
use crate::seas::ShipDir;
use crate::settings::{Exploration, StartWares};
use crate::ships::ShipState;
use wusel_formats_s2::Map;

const MAP: &str = "DATA/MAPS/MISS203.WLD";
const COLLECT: Orders = Orders { stop: false, send: false, collect: true };

/// The map from each folder; the files of the editions are not all the same.
fn the_maps() -> Vec<Map> {
    let folders = std::env::var_os("WUSEL_DATA_S2").unwrap_or_default();
    let files = std::env::split_paths(&folders).map(|root| wusel_formats_s2::resolve(&root, MAP));
    files.filter(|path| path.exists()).map(|path| Map::open(&path).expect("a map of the game")).collect()
}

/// Orders a building at the first place around a point that works, with a road to the flag of a house.
fn build_near(state: &mut State, building: BuildingType, near: Pt, house: Pt) -> Pt {
    for at in state.world.size().around(near, 9).collect::<Vec<_>>() {
        if order(state, Command::Build { building, at }).is_err() {
            continue;
        }
        let [from, to] = [at, house].map(|p| state.world.next(p, Dir::SE));
        if let Some(route) = state.way_for_road(from, to, false, 30)
            && order(state, Command::BuildRoad { from, route: route.clone(), boats: false }).is_ok()
        {
            let mut p = from;
            for dir in route {
                p = state.world.next(p, dir);
                let _ = order(state, Command::SetFlag { at: p });
            }
            return at;
        }
        order(state, Command::DestroyFlag { at: from }).unwrap();
    }
    panic!("no place for {building:?}");
}

/// As [`run_until`], but looks for faults only now and then: the game is long.
#[track_caller]
fn wait(state: &mut State, max: u32, done: impl Fn(&State) -> bool) {
    for frame in 0..max {
        if done(state) {
            return;
        }
        state.step();
        if frame % 100 == 0 {
            let faults = state.check();
            assert!(faults.is_empty(), "frame {}:\n{}", state.now(), faults.join("\n"));
        }
    }
    assert!(done(state), "not within {max} frames");
}

/// Some moments of the game: frame and hash.
type Moments = Vec<(u32, u64)>;

#[track_caller]
fn remember(state: &State, moments: &mut Moments) {
    let faults = state.check();
    assert!(faults.is_empty(), "frame {}:\n{}", state.now(), faults.join("\n"));
    moments.push((state.now(), state.hash()));
}

/// `saves`: the game is saved and loaded in the middle of a voyage.
fn play(map: &Map, saves: bool) -> Moments {
    let mut moments = Moments::new();
    let players = vec![PlayerSetup::human(Nation::Romans); map.start_positions().len()];
    let settings = Settings {
        start_wares: StartWares::Alot,
        exploration: Exploration::FogOfWar,
        seed: 3,
        ..Settings::default()
    };
    let mut state = State::from_map(map, &players, settings).unwrap();
    let hq = state.players[0].hq.unwrap();
    let size = state.world.size();
    let nearest = |&place: &usize| size.distance(hq, state.world.seas.harbors[place].pos);
    let first = (0..state.world.seas.harbors.len()).min_by_key(nearest).unwrap();
    let home_at = state.world.seas.harbors[first].pos;
    let home = put(&mut state, 0, BuildingType::HarborBuilding, home_at);
    assert!(connect(&mut state, 0, size.neighbour(home_at, Dir::SE)));

    let yard = build_near(&mut state, BuildingType::Shipyard, home_at, home_at);
    wait(&mut state, 10_000, |s| s.building_at(yard).is_some());
    order(&mut state, Command::ShipyardMode { at: yard, ships: true }).unwrap();
    order(&mut state, Command::Expedition { harbor: home_at, start: true }).unwrap();
    wait(&mut state, 40_000, |s| s.players[0].ships.len() == 2);
    remember(&state, &mut moments);
    order(&mut state, Command::DestroyBuilding { at: yard }).unwrap();

    // The first ship took the expedition long ago.
    let ship = state.players[0].ships[0];
    assert_eq!(state.ship(ship).state, ShipState::ExpeditionWaiting);
    let sail = ShipDir::ALL.into_iter().find(|&dir| {
        let order_of = Command::Ship { ship: 0, order: ShipOrder::Sail(dir) };
        order(&mut state, order_of).is_ok()
    });
    assert!(sail.is_some(), "nowhere to go");
    wait(&mut state, 10_000, |s| s.ship(ship).state == ShipState::ExpeditionWaiting);
    assert!(state.can_settle(ship));
    order(&mut state, Command::Ship { ship: 0, order: ShipOrder::Settle }).unwrap();
    wait(&mut state, 20_000, |s| s.players[0].harbors.len() == 2);
    remember(&state, &mut moments);

    let colony = state.players[0].harbors[1];
    let colony_at = state.pos(colony);
    assert_ne!(colony, home);
    let hut = build_near(&mut state, BuildingType::Woodcutter, colony_at, colony_at);
    for item in [Item::Good(Good::Stones), Item::Job(Job::Woodcutter)] {
        order(&mut state, Command::Inventory { at: colony_at, item, orders: COLLECT }).unwrap();
    }
    let on_the_way = |s: &State| {
        s.players[0].ships.iter().any(|&id| {
            let ship = s.ship(id);
            ship.state == ShipState::TransportSailing && !ship.wares.is_empty() && !ship.figures.is_empty()
        })
    };
    wait(&mut state, 20_000, on_the_way);
    let later = state.now() + 50;
    wait(&mut state, 50, |s| s.now() == later);
    assert!(on_the_way(&state));
    remember(&state, &mut moments);
    if saves {
        state = State::load(&state.save().unwrap()).unwrap();
        remember(&state, &mut moments);
        let loaded = moments.pop();
        assert_eq!(loaded.as_ref(), moments.last());
    }
    wait(&mut state, 20_000, |s| s.building_at(hut).is_some());
    remember(&state, &mut moments);
    wait(&mut state, 40_000, |s| {
        s.warehouse(home).goods(Good::Stones) == 0 && s.warehouse(colony).goods(Good::Stones) > 40
    });
    remember(&state, &mut moments);
    moments
}

#[test]
fn a_colony_on_a_map_of_the_game() {
    let maps = the_maps();
    if maps.is_empty() {
        eprintln!("skipped: WUSEL_DATA_S2 names no folder with {MAP}");
    }
    for map in &maps {
        let game = play(map, false);
        println!("{game:?}");
        assert_eq!(play(map, false), game);
        assert_eq!(play(map, true), game);
    }
}
