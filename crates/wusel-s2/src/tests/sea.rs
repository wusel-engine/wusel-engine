// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Harbours, ships and expeditions, in two worlds:
//!
//! ```text
//! ring (harbour places by number, counted from 1)        island
//!
//!   ~~~~~~~~~ 1 ~~~~~~~~~                                 ~~~~ 2 ~~~~
//!   ~~###################~~                                ~~#######~~
//!   ~~######  2  ########~~                                ~#########~
//!   ~~###~~~~~~~~~~~~####~~                                1#### H ###3
//!   3#H# 4 ~~~~~~~~ 5 #H#6                                 ~#########~
//!   ~~###~~~~~~~~~~~~####~~                                ~~#######~~
//!   ~~######  7  ########~~                                ~~~~ 4 ~~~~
//!   ~~###################~~
//!   ~~~~~~~~~ 8 ~~~~~~~~~
//! ```

use super::*;
use crate::buildings::warehouse::{self, Item, Orders};
use crate::commands::ShipOrder;
use crate::data::{Good, HQ_RADIUS, Job, Quality};
use crate::figures::{Phase, Role};
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::seas::ShipDir;
use crate::settings::{Exploration, Options, SeaAttack, StartWares};
use crate::ships::{Ship, ShipState};
use crate::visibility::{Fog, Memory};
use crate::wares::{Next, WareState};

const COLLECT: Orders = Orders { stop: false, send: false, collect: true };
const STOP: Orders = Orders { stop: true, send: false, collect: false };

// The worlds

fn water(w: u16, h: u16, players: usize) -> State {
    let players = vec![PlayerSetup::human(Nation::Romans); players];
    let options = Options { ship_speed: 4, ..Options::default() };
    let settings = Settings { exploration: Exploration::Classic, options, ..Settings::default() };
    State::new(Land::S2(S2Ground::flat(Size { w, h }, Surface::WATER)), &players, settings).unwrap()
}

fn make_land(state: &mut State, p: Pt) {
    let Land::S2(land) = &mut state.world.land;
    land.set_surfaces(p, Surface::MEADOW, Surface::MEADOW);
}

/// The next place for a harbour within three nodes.
fn harbor_place(state: &State, near: Pt) -> Pt {
    let world = &state.world;
    let size = world.size();
    let coast = |&p: &Pt| {
        let beside = |n: Pt| !world.is_water(n) && size.neighbours(n).into_iter().any(|m| world.is_sea(m));
        state.calc_quality(p) == Quality::Castle && size.neighbours(p).into_iter().any(beside)
    };
    std::iter::once(near).chain(size.around(near, 3)).find(coast).expect("a place for a harbour")
}

fn by(p: Pt, x: i32, y: i32) -> Pt {
    Pt::new((i32::from(p.x) + x) as u16, (i32::from(p.y) + y) as u16)
}

/// Finishes a world: harbour places and headquarters.
fn settle(state: &mut State, harbors: &[Pt], hqs: &[Pt]) {
    state.set_harbors(harbors);
    assert_eq!(state.world.seas.harbors.len(), harbors.len());
    for (player, &hq) in hqs.iter().enumerate().take(state.players.len()) {
        put(state, player as u8, BuildingType::Headquarters, hq);
    }
    for p in state.world.size().points() {
        state.update_quality(p);
    }
}

/// A square of land with water around and inside, up to four headquarters without goods.
fn ring(w: u16, h: u16, players: usize) -> State {
    let mut state = water(w, h, players);
    let (offset, land) = if w.min(h) < 3 * 15 + 2 * 7 { (3, 7) } else { (7, 15) };
    for p in state.world.size().points() {
        let inside = |v: u16, size: u16| (offset..size - offset).contains(&v);
        let edge = |v: u16, size: u16| v < offset + land || v >= size - offset - land;
        if inside(p.x, w) && inside(p.y, h) && (edge(p.x, w) || edge(p.y, h)) {
            make_land(&mut state, p);
        }
    }
    let half = land / 2;
    let hqs = [
        Pt::new(w / 2, offset + half),
        Pt::new(offset + half, h / 2),
        Pt::new(w - offset - half, h / 2),
        Pt::new(w / 2, h - offset - half),
    ];
    let half = i32::from(half);
    let mut harbors = Vec::new();
    for (hq, (x, y)) in hqs.into_iter().zip([(0, half), (half, 0), (half, 0), (0, half)]) {
        harbors.push(harbor_place(&state, by(hq, -x, -y)));
        harbors.push(harbor_place(&state, by(hq, x, y)));
    }
    settle(&mut state, &harbors, &hqs);
    state
}

/// One island for each player.
fn islands(players: usize) -> State {
    let (w, h) = if players == 1 { (20, 22) } else { (40, 42) };
    let mut state = water(w, h, players);
    let hqs: Vec<Pt> = [Pt::new(10, 10), Pt::new(10 + w / 2, 10 + h / 2)].into_iter().take(players).collect();
    for &hq in &hqs {
        for p in std::iter::once(hq).chain(state.world.size().around(hq, 8)).collect::<Vec<_>>() {
            make_land(&mut state, p);
        }
    }
    let mut harbors = Vec::new();
    for &hq in &hqs {
        for (x, y) in [(-8, 0), (0, -8), (8, 0), (0, 8)] {
            let near = state.world.size().wrap(i32::from(hq.x) + x, i32::from(hq.y) + y);
            harbors.push(harbor_place(&state, near));
        }
    }
    settle(&mut state, &harbors, &hqs);
    state
}

/// Harbour places are counted from 1 in these tests.
fn place(state: &State, number: usize) -> Pt {
    state.world.seas.harbors[number - 1].pos
}

fn build_harbor(state: &mut State, number: usize) -> ObjId {
    let at = place(state, number);
    put(state, 0, BuildingType::HarborBuilding, at)
}

fn start_stock(state: &mut State) {
    let hq = state.warehouse_at(state.players[0].hq.unwrap()).unwrap();
    let (goods, people) = warehouse::start_stock(StartWares::Normal);
    state.add_to_stock(hq, goods, people);
}

/// A road with as many flags as possible.
fn road_between(state: &mut State, from: Pt, to: Pt) {
    let size = state.world.size();
    let [from, to] = [from, to].map(|house| size.neighbour(house, Dir::SE));
    let route = state.way_for_road(from, to, false, 100).expect("a way for the road");
    order(state, Command::BuildRoad { from, route: route.clone(), boats: false }).unwrap();
    let mut p = from;
    for dir in route {
        p = size.neighbour(p, dir);
        let _ = order(state, Command::SetFlag { at: p });
    }
}

// Looking at it

fn the_ship(state: &State) -> &Ship {
    state.ship(state.players[0].ships[0])
}

fn ship_at(state: &State) -> Pt {
    state.pos(state.players[0].ships[0])
}

fn moves(state: &State) -> bool {
    the_ship(state).walk.moving
}

fn idles(state: &State) -> bool {
    the_ship(state).is_idle()
}

fn waits_for_orders(state: &State) -> bool {
    the_ship(state).state == ShipState::ExpeditionWaiting
}

/// Where the ship comes from and where it goes to.
fn voyage(state: &State) -> (Option<usize>, Option<usize>) {
    let number = |place: Option<usize>| place.map(|p| p + 1);
    (number(the_ship(state).home), number(the_ship(state).goal))
}

fn coast(state: &State, number: usize) -> Pt {
    let sea = the_ship(state).sea;
    state.world.seas.coast(state.world.size(), number - 1, sea).unwrap()
}

fn news(state: &mut State) -> Vec<(Message, Option<Pt>)> {
    let notes = state.take_notes().into_iter();
    notes
        .filter_map(|note| match note {
            Note::Message { player: 0, message, at } => Some((message, at)),
            _ => None,
        })
        .collect()
}

fn see(state: &mut State, player: usize, number: usize, visible: bool) {
    let node = state.world.index(place(state, number));
    state.world.fog[player][node] = if visible { Fog::Visible } else { Fog::Remembered(Box::new(Memory::default())) };
}

fn ally(state: &mut State) {
    state.players[0].team = Some(1);
    state.players[1].team = Some(1);
    state.start_pacts();
}

fn far(state: &State, a: Pt, b: Pt) -> u32 {
    state.world.size().distance(a, b)
}

/// The people in the ruins at a node are gone at once.
fn empty_ruins(state: &mut State, at: Pt) {
    for id in state.world.figures(at).to_vec() {
        if let Kind::BurnedWarehouse(ruins) = &mut state.get_mut(id).kind {
            let (player, people) = (ruins.player, std::mem::take(&mut ruins.people));
            for job in Job::ALL {
                state.player_mut(player).change_people(job, -(people[job] as i32));
            }
        }
    }
}

/// Destroys a harbour, clears the fire away and loses the people from inside.
fn raze(state: &mut State, number: usize) {
    let at = place(state, number);
    state.destroy_at(at);
    state.destroy_at(at);
    empty_ruins(state, at);
    let faults = state.check();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

// The land

#[test]
fn directions_of_voyages() {
    use ShipDir as D;
    let size = Size { w: 202, h: 350 };
    let (w, h) = (size.w, size.h);
    let middle = (w / 2, h / 2);
    for (x, y) in [middle, (0, h / 2), (w - 1, h / 2), (w / 2, 0), (w / 2, h - 1), (0, 0), (w - 1, h - 1)] {
        for (dx, dy, dir) in [
            (0, -10, D::North),
            (10, -1, D::NorthEast),
            (10, 1, D::SouthEast),
            (0, 10, D::South),
            (-10, 1, D::SouthWest),
            (-10, -1, D::NorthWest),
            // On one line: southwards.
            (-10, 0, D::SouthWest),
            (10, 0, D::SouthEast),
            (1, 0, D::SouthEast),
            (-1, 0, D::SouthWest),
            // Every direction covers 60 degrees.
            (100, 173, D::SouthEast),
            (100, 174, D::South),
            (-100, 173, D::SouthWest),
            (-100, 174, D::South),
            (-100, -173, D::NorthWest),
            (-100, -174, D::North),
            (100, -173, D::NorthEast),
            (100, -174, D::North),
        ] {
            let from = Pt::new(x, y);
            let to = size.wrap(i32::from(x) + dx, i32::from(y) + dy);
            assert_eq!(size.ship_dir(from, to), dir, "{from:?} by {dx}, {dy}");
        }
    }
}

#[test]
fn harbor_places_lie_at_their_seas() {
    let state = ring(60, 62, 4);
    let world = &state.world;
    let seas = &world.seas;
    let origin = world.index(Pt::new(0, 0));
    assert!(world.is_water(Pt::new(0, 0)) && world.is_sea(Pt::new(0, 0)));
    assert_eq!((seas.count(), seas.harbors.len(), seas.sea_at(origin)), (2, 8, 1));
    for (i, harbor) in seas.harbors.iter().enumerate() {
        assert_eq!(seas.harbor_at(world.index(harbor.pos)), Some(i));
        let sea = [1, 2].into_iter().find(|&sea| seas.lies_at(i, sea)).expect("a sea");
        let coast = seas.coast(world.size(), i, sea).unwrap();
        assert_eq!(world.sea_from_coast(coast), sea);
        assert!(Dir::ALL.into_iter().any(|d| world.next(harbor.pos, d) == coast && harbor.seas[d as usize] == sea));
        assert_eq!(world.quality[world.index(harbor.pos)], Quality::Harbor);
    }
    // 1, 3, 6 and 8 are outside.
    let outside = |number: usize| seas.lies_at(number - 1, 1);
    assert_eq!([1, 2, 3, 4, 5, 6, 7, 8].map(outside), [true, false, true, false, false, true, false, true]);
}

#[test]
fn routes_between_harbor_places() {
    let state = ring(60, 62, 4);
    let routes = |from: usize, dir: ShipDir| -> Vec<usize> {
        let place = &state.world.seas.harbors[from - 1];
        place.routes[dir as usize].iter().map(|route| usize::from(route.to) + 1).collect()
    };
    use ShipDir as D;
    let all = [D::North, D::NorthEast, D::SouthEast, D::South, D::SouthWest, D::NorthWest];
    assert_eq!(all.map(|dir| routes(1, dir)), [vec![8], vec![], vec![6], vec![], vec![3], vec![]]);
    assert_eq!(all.map(|dir| routes(7, dir)), [vec![2], vec![5], vec![], vec![], vec![], vec![4]]);
}

#[test]
fn a_harbor_is_a_warehouse_too() {
    let mut state = ring(60, 62, 3);
    let hq = state.players[0].hq.unwrap();
    let harbor = build_harbor(&mut state, 1);
    assert!(far(&state, hq, place(&state, 1)) < HQ_RADIUS);
    assert_eq!(state.players[0].harbors, [harbor]);
    assert_eq!(state.players[0].warehouses.len(), 2);
    assert_eq!(state.world.seas.harbors[0].seas[Dir::NE as usize], 1);
    let harbor_at = place(&state, 1);
    road_between(&mut state, hq, harbor_at);
    run(&mut state, 100);
}

#[test]
fn harbors_of_one_sea_are_connected() {
    let mut state = islands(2);
    let mut harbors = Vec::new();
    let mut connections = |state: &mut State, number: usize| -> Vec<Vec<usize>> {
        harbors.push((build_harbor(state, number), number));
        let to = |harbor: ObjId| {
            let mut to: Vec<usize> = state
                .ship_connections(harbor)
                .iter()
                .map(|&(other, _)| harbors.iter().find(|&&(h, _)| h == other).unwrap().1)
                .collect();
            to.sort();
            to
        };
        harbors.iter().map(|&(harbor, _)| to(harbor)).collect()
    };
    assert_eq!(connections(&mut state, 1), [vec![]; 1]);
    assert_eq!(connections(&mut state, 2), [vec![2], vec![1]]);
    assert_eq!(connections(&mut state, 3), [vec![2, 3], vec![1, 3], vec![1, 2]]);

    // Here there are two seas.
    let mut state = ring(40, 42, 2);
    let mut harbors = Vec::new();
    for (number, expected) in [
        (1, &[(1, &[][..])][..]),
        (2, &[(1, &[]), (2, &[])]),
        (3, &[(1, &[3]), (2, &[]), (3, &[1])]),
        (4, &[(1, &[3]), (2, &[4]), (3, &[1]), (4, &[2])]),
        (5, &[(1, &[3]), (2, &[4, 5]), (3, &[1]), (4, &[2, 5]), (5, &[2, 4])]),
    ] {
        harbors.push(build_harbor(&mut state, number));
        for &(from, to) in expected {
            let mut found: Vec<usize> = Vec::new();
            for (other, _) in state.ship_connections(harbors[from - 1]) {
                found.push(1 + harbors.iter().position(|&h| h == other).unwrap());
            }
            found.sort();
            assert_eq!(found, to, "{from}, with {number} harbours");
        }
    }
}

// Building ships

#[test]
fn a_shipyard_builds_a_ship() {
    let mut state = ring(60, 62, 3);
    start_stock(&mut state);
    let hq = state.players[0].hq.unwrap();
    build_harbor(&mut state, 1);
    let harbor_at = place(&state, 1);
    road_between(&mut state, hq, harbor_at);
    let at = by(hq, 3, -5);
    assert_eq!(state.world.quality[state.world.index(at)], Quality::Castle);
    let yard = put(&mut state, 0, BuildingType::Shipyard, at);
    road_between(&mut state, hq, at);
    for ships in [false, false, true, true, false, true] {
        order(&mut state, Command::ShipyardMode { at, ships }).unwrap();
        assert_eq!(state.usual(yard).ships, ships);
    }
    news(&mut state);
    // Ten steps of about 500 frames, and 600 until people and goods are there.
    let site = |s: &State| {
        s.objects().find_map(|(_, o)| match &o.kind {
            Kind::ShipSite(site) => Some(site.progress),
            _ => None,
        })
    };
    let mut steps = Vec::new();
    for _ in 0..5600 {
        run(&mut state, 1);
        if let Some(progress) = site(&state)
            && steps.last() != Some(&progress)
        {
            steps.push(progress);
        }
        if !state.players[0].ships.is_empty() {
            break;
        }
    }
    assert_eq!(steps, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(state.players[0].ships.len(), 1);
    let ship = state.players[0].ships[0];
    let news = news(&mut state);
    let about_ships: Vec<_> = news.iter().filter(|(m, _)| matches!(m, Message::ShipReady { .. })).collect();
    assert_eq!(about_ships, [&(Message::ShipReady { ship }, Some(state.pos(ship)))]);
    assert!(!state.ship_name(ship).is_empty());
    assert_eq!(site(&state), None);
    // The next one.
    run_until(&mut state, 1500, |s| site(s) == Some(1));
    // Without the yard nobody goes on with it.
    order(&mut state, Command::DestroyBuilding { at }).unwrap();
    run(&mut state, 1000);
}

// A ship and a harbour

/// A harbour with a road to the headquarters and an idle ship nearby.
fn ship_ready(mut state: State, number: usize, stock: bool) -> (State, ObjId) {
    if stock {
        start_stock(&mut state);
    }
    let harbor = build_harbor(&mut state, number);
    let at = place(&state, number);
    let hq = state.players[0].hq.unwrap();
    road_between(&mut state, hq, at);
    let water = [by(at, 0, -3), by(at, 0, 3)].into_iter().find(|&p| state.world.is_sea(p)).expect("water");
    state.launch_ship(0, water).expect("a ship");
    news(&mut state);
    assert!(idles(&state));
    (state, harbor)
}

fn explore(state: &mut State, harbor: ObjId, start: bool) -> Result<(), Refused> {
    let harbor = state.pos(harbor);
    order(state, Command::Exploration { harbor, start })
}

fn expedition(state: &mut State, harbor: ObjId, start: bool) -> Result<(), Refused> {
    let harbor = state.pos(harbor);
    order(state, Command::Expedition { harbor, start })
}

fn sail(state: &mut State, dir: ShipDir) -> Result<(), Refused> {
    order(state, Command::Ship { ship: 0, order: ShipOrder::Sail(dir) })
}

#[test]
fn a_ship_explores_unknown_harbor_places() {
    let (mut state, harbor) = ship_ready(ring(60, 62, 3), 1, true);
    explore(&mut state, harbor, true).unwrap();
    assert!(state.harbor(harbor).exploration.is_some() && idles(&state));
    // The scouts have to come first.
    run_until(&mut state, 380, |s| !idles(s));
    assert_eq!((the_ship(&state).state, voyage(&state).1), (ShipState::ToHarbor, Some(1)));
    assert_eq!((state.ships_to(harbor), state.warehouse(harbor).people(Job::Scout)), (1, 0));
    assert_eq!(explore(&mut state, harbor, true), Err(Refused::Exists));
    assert!(state.harbor(harbor).exploration.is_some());
    explore(&mut state, harbor, false).unwrap();
    assert_eq!(explore(&mut state, harbor, false), Err(Refused::NothingThere));
    assert_eq!(state.warehouse(harbor).people(Job::Scout), 3);
    run_until(&mut state, 180, idles);
    assert_eq!((state.ships_to(harbor), voyage(&state)), (0, (None, None)));

    // Only one is left to see: another is in sight, the third is seen by the ally.
    see(&mut state, 0, 6, true);
    ally(&mut state);
    see(&mut state, 1, 3, true);
    explore(&mut state, harbor, true).unwrap();
    assert!(the_ship(&state).explores());
    run(&mut state, 202);
    assert_eq!(voyage(&state), (Some(1), Some(8)));
    let (from, to) = (place(&state, 1), place(&state, 8));
    let distance = far(&state, from, to);
    run_until(&mut state, distance * 2 * 20, |s| !moves(s));
    assert!(the_ship(&state).explores());
    assert!(far(&state, ship_at(&state), to) <= 2);
    // Another one.
    see(&mut state, 0, 6, false);
    run_until(&mut state, 350, moves);
    assert_eq!(voyage(&state), (Some(1), Some(6)));
    let to = place(&state, 6);
    let distance = far(&state, ship_at(&state), to);
    run_until(&mut state, distance * 2 * 20, |s| !moves(s));
    assert!(the_ship(&state).explores() && far(&state, ship_at(&state), to) <= 2);
    // Nothing left: home.
    see(&mut state, 0, 8, true);
    run_until(&mut state, 350, moves);
    assert_eq!(voyage(&state), (Some(1), Some(1)));
    let distance = far(&state, ship_at(&state), from);
    run_until(&mut state, distance * 2 * 20 + 200, idles);
    assert_eq!((the_ship(&state).sea, ship_at(&state)), (1, coast(&state, 1)));

    // There is nothing to explore at all: load, unload, done.
    see(&mut state, 0, 6, true);
    explore(&mut state, harbor, true).unwrap();
    assert!(the_ship(&state).explores());
    run_until(&mut state, 405, idles);
}

#[test]
fn an_exploration_loses_its_harbor() {
    let (mut state, _) = ship_ready(ring(60, 62, 2), 1, true);
    let harbor = state.players[0].harbors[0];
    let scouts = |s: &State| s.players[0].stock.people[Job::Scout];
    let mut before = scouts(&state);
    ally(&mut state);
    see(&mut state, 1, 6, true);
    see(&mut state, 1, 3, true);
    explore(&mut state, harbor, true).unwrap();
    run_until(&mut state, 600, |s| the_ship(s).explores() && moves(s));
    // Some may have learned it.
    assert!(scouts(&state) >= before);
    before = scouts(&state);
    assert_eq!(voyage(&state), (Some(1), Some(8)));
    run_until(&mut state, 1000, |s| voyage(s).1 == Some(1));
    see(&mut state, 1, 8, true);
    let home = place(&state, 1);
    state.destroy_at(home);
    run_until(&mut state, 2000, |s| the_ship(s).lost);
    assert!(!moves(&state));
    assert!(the_ship(&state).look().loaded && !the_ship(&state).look().sailing);

    let new = build_harbor(&mut state, 6);
    assert!(!the_ship(&state).lost && moves(&state));
    run_until(&mut state, 1200, idles);
    assert_eq!(scouts(&state), before);
    let harbor = state.warehouse(new);
    assert_eq!(harbor.people(Job::Scout), harbor.visual.people[Job::Scout]);
    let hq = state.warehouse_at(state.players[0].hq.unwrap()).unwrap();
    assert_eq!(harbor.people(Job::Scout) + state.warehouse(hq).people(Job::Scout), before);
}

#[test]
fn an_expedition_founds_a_harbor() {
    let (mut state, harbor) = ship_ready(ring(60, 62, 3), 1, true);
    let ship = state.players[0].ships[0];
    expedition(&mut state, harbor, true).unwrap();
    assert!(state.harbor(harbor).expedition.is_some() && idles(&state));
    run_until(&mut state, 3400, |s| !idles(s));
    assert_eq!((the_ship(&state).state, voyage(&state).1), (ShipState::ToHarbor, Some(1)));
    assert_eq!((state.ships_to(harbor), state.warehouse(harbor).goods(Good::Boards)), (1, 0));
    assert!(state.building_look(harbor).unwrap().expedition.unwrap().is_ready());
    assert_eq!(expedition(&mut state, harbor, true), Err(Refused::Exists));
    expedition(&mut state, harbor, false).unwrap();
    assert_eq!(expedition(&mut state, harbor, false), Err(Refused::NothingThere));
    assert!(state.warehouse(harbor).goods(Good::Boards) > 0);
    run_until(&mut state, 180, idles);
    assert_eq!(state.ships_to(harbor), 0);

    // Everything is there, so it begins at once.
    news(&mut state);
    expedition(&mut state, harbor, true).unwrap();
    assert!(the_ship(&state).on_expedition());
    run_until(&mut state, 200, waits_for_orders);
    assert_eq!(voyage(&state), (Some(1), Some(1)));
    assert_eq!(news(&mut state), [(Message::ExpeditionReady { ship }, Some(ship_at(&state)))]);
    assert!(state.ship_look(ship).unwrap().expedition);

    // Somebody lives there already.
    assert_eq!(sail(&mut state, ShipDir::SouthEast), Err(Refused::Route));
    assert!(waits_for_orders(&state));
    // Far in the south, but that is nearer over the north.
    assert_eq!(state.next_harbor_place(ship, ShipDir::North), Some(7));
    sail(&mut state, ShipDir::North).unwrap();
    assert!(!waits_for_orders(&state) && moves(&state));
    let way = run_until(&mut state, 1000, waits_for_orders);
    assert_eq!(voyage(&state).1, Some(8));
    assert_eq!(far(&state, ship_at(&state), place(&state, 8)), 1);
    assert_eq!(news(&mut state), [(Message::ExpeditionArrived { ship }, Some(ship_at(&state)))]);

    order(&mut state, Command::Ship { ship: 0, order: ShipOrder::Cancel }).unwrap();
    assert!(moves(&state));
    run_until(&mut state, way + 300, idles);
    expedition(&mut state, harbor, true).unwrap();
    assert!(the_ship(&state).on_expedition());
    run_until(&mut state, 200, waits_for_orders);
    assert_eq!(voyage(&state).1, Some(1));
    // There is a harbour here.
    let found = Command::Ship { ship: 0, order: ShipOrder::Settle };
    assert!(!state.can_settle(ship));
    assert_eq!(order(&mut state, found.clone()), Err(Refused::Place));
    assert!(waits_for_orders(&state));
    sail(&mut state, ShipDir::North).unwrap();
    // Nobody listens on a voyage.
    for _ in 0..2 {
        assert_eq!(order(&mut state, found.clone()), Err(Refused::NothingThere));
        assert_eq!(sail(&mut state, ShipDir::South), Err(Refused::NothingThere));
        let cancel = Command::Ship { ship: 0, order: ShipOrder::Cancel };
        assert_eq!(order(&mut state, cancel), Err(Refused::NothingThere));
        assert!(moves(&state));
        run(&mut state, 1);
    }
    news(&mut state);
    run(&mut state, way);
    assert!(waits_for_orders(&state));
    assert_eq!(news(&mut state), [(Message::ExpeditionArrived { ship }, Some(ship_at(&state)))]);
    assert!(state.can_settle(ship));
    order(&mut state, found).unwrap();
    assert!(idles(&state));
    let site = state.site_at(place(&state, 8)).expect("a building site");
    assert!(state.harbor_sites_from_sea.contains(&site));
    assert!(state.check().is_empty(), "{:?}", state.check());
    run_until(&mut state, 5000, |s| s.players[0].harbors.len() > 1);
    assert_eq!(state.players[0].harbors.len(), 2);
    assert!(state.harbor_sites_from_sea.is_empty());
}

#[test]
fn voyages_may_be_very_long() {
    let (mut state, harbor) = ship_ready(ring(64, 800, 1), 2, false);
    let sea = the_ship(&state).sea;
    assert!(state.world.seas.distance(1, 6, sea).unwrap() > 600);
    state.add_to_stock(harbor, &[], &[(Job::Scout, 20)]);
    for number in 1..=8 {
        see(&mut state, 0, number, number != 7);
    }
    explore(&mut state, harbor, true).unwrap();
    run_until(&mut state, 100, |s| the_ship(s).explores());
    run_until(&mut state, 200, moves);
    assert_eq!(voyage(&state).1, Some(7));
}

// Transport

fn stocked_harbor(state: &mut State, number: usize) -> ObjId {
    let harbor = build_harbor(state, number);
    state.add_to_stock(harbor, &[(Good::Wood, 10)], &[(Job::Woodcutter, 10)]);
    harbor
}

/// An island with two harbours that are only connected by a ship.
fn two_harbors() -> (State, [ObjId; 2]) {
    let mut state = islands(1);
    let harbors = [stocked_harbor(&mut state, 1), stocked_harbor(&mut state, 2)];
    let at = by(place(&state, 1), -2, 0);
    assert!(state.world.is_sea(at));
    state.launch_ship(0, at).unwrap();
    (state, harbors)
}

fn collect(state: &mut State, number: usize) {
    let at = place(state, number);
    for item in [Item::Good(Good::Wood), Item::Job(Job::Woodcutter)] {
        order(state, Command::Inventory { at, item, orders: COLLECT }).unwrap();
    }
}

#[test]
fn harbors_are_destroyed_at_every_moment_of_a_voyage() {
    let (mut state, _) = two_harbors();
    let is = |wanted: ShipState| move |s: &State| the_ship(s).state == wanted;
    let (loads, unloads) = (is(ShipState::TransportLoading), is(ShipState::TransportUnloading));
    collect(&mut state, 2);

    // The home before anything is loaded: there is nothing to do.
    run_until(&mut state, 90, moves);
    raze(&mut state, 1);
    run_until(&mut state, 10, |s| !moves(s));
    assert!(idles(&state));

    // The home while the ship loads: it goes all the same.
    stocked_harbor(&mut state, 1);
    run_until(&mut state, 90, loads);
    raze(&mut state, 1);
    assert!(loads(&state));
    assert_eq!(voyage(&state).0, None);
    run_until(&mut state, 300, unloads);
    assert_eq!(ship_at(&state), coast(&state, 2));
    run_until(&mut state, 200, idles);

    // The goal before anything is loaded.
    stocked_harbor(&mut state, 1);
    run_until(&mut state, 90, moves);
    raze(&mut state, 2);
    run_until(&mut state, 200, |s| !moves(s));
    assert!(idles(&state));

    // The goal while the ship loads: everything goes back.
    stocked_harbor(&mut state, 2);
    collect(&mut state, 2);
    run_until(&mut state, 300, loads);
    raze(&mut state, 2);
    assert!(unloads(&state));
    run_until(&mut state, 200, idles);

    // The goal while the ship is on its way: it turns.
    stocked_harbor(&mut state, 2);
    collect(&mut state, 2);
    run_until(&mut state, 300, loads);
    run_until(&mut state, 200, moves);
    assert_eq!(voyage(&state), (Some(1), Some(2)));
    raze(&mut state, 2);
    run_until(&mut state, 10, |s| voyage(s).1 == Some(1));
    run_until(&mut state, 20, unloads);
    assert_eq!(ship_at(&state), coast(&state, 1));
    run_until(&mut state, 200, idles);

    // The goal while the ship unloads there: back with everything.
    stocked_harbor(&mut state, 2);
    collect(&mut state, 2);
    run_until(&mut state, 700, unloads);
    assert_eq!(voyage(&state), (Some(1), Some(2)));
    raze(&mut state, 2);
    run_until(&mut state, 10, |s| voyage(s).1 == Some(1));
    run_until(&mut state, 200, unloads);
    assert_eq!(ship_at(&state), coast(&state, 1));
    run_until(&mut state, 200, idles);

    // Both: to a third one. And when that is gone too, the ship is lost.
    stocked_harbor(&mut state, 2);
    stocked_harbor(&mut state, 3);
    collect(&mut state, 2);
    run_until(&mut state, 700, unloads);
    assert_eq!(voyage(&state), (Some(1), Some(2)));
    raze(&mut state, 1);
    raze(&mut state, 2);
    run_until(&mut state, 10, |s| voyage(s).1 == Some(3));
    raze(&mut state, 3);
    run_until(&mut state, 10, |s| the_ship(s).lost);
    assert_eq!(voyage(&state), (None, None));
    run(&mut state, 300);
    stocked_harbor(&mut state, 1);
    assert!(moves(&state));
    assert_eq!(voyage(&state), (Some(1), Some(1)));
    run_until(&mut state, 400, idles);
}

/// A lost ship takes a harbour although the way there is longer than any between two harbours.
#[test]
fn a_lost_ship_finds_a_new_harbor_far_away() {
    const NEAR: u32 = 16;
    let (mut state, top) = ship_ready(ring(90, 260, 1), 2, false);
    let [top_at, left, right, bottom] = [2, 4, 5, 7].map(|number| place(&state, number));
    assert!(left.x < right.x && left.y == right.y && top_at.y < left.y && left.y < bottom.y);
    let high = left.y - top_at.y;
    for y in left.y - high * 3 / 4..left.y + high / 2 {
        make_land(&mut state, Pt::new(top_at.x, y));
    }
    for y in left.y - 2..left.y + 2 {
        for x in left.x + 4..right.x - 4 {
            make_land(&mut state, Pt::new(x, y));
        }
    }
    let places: Vec<Pt> = state.world.seas.harbors.iter().map(|h| h.pos).collect();
    state.world.find_seas(&places);
    assert_eq!(state.world.seas.harbors.iter().map(|h| h.pos).collect::<Vec<_>>(), places);
    let sea = the_ship(&state).sea;
    assert!([2, 4, 5, 7].into_iter().all(|number| state.world.seas.lies_at(number - 1, sea)));

    build_harbor(&mut state, 4);
    state.add_to_stock(top, &[(Good::Wood, 10)], &[]);
    let wood = Item::Good(Good::Wood);
    order(&mut state, Command::Inventory { at: left, item: wood, orders: COLLECT }).unwrap();
    run_until(&mut state, 90, |s| the_ship(s).state == ShipState::TransportLoading);
    assert_eq!(ship_at(&state), coast(&state, 2));
    run_until(&mut state, 400, moves);
    assert_eq!(voyage(&state).1, Some(4));
    let shore = coast(&state, 4);
    run_until(&mut state, 2000, |s| far(s, ship_at(s), shore) < NEAR * 2);
    raze(&mut state, 2);
    raze(&mut state, 4);
    run_until(&mut state, 10, |s| the_ship(s).lost);
    assert_eq!(voyage(&state), (None, None));

    let from = ship_at(&state);
    let way = state.voyage(from, 4, sea).unwrap().len() as u32;
    let distance = |a: usize, b: usize| state.world.seas.distance(a - 1, b - 1, sea).unwrap();
    let direct = distance(4, 5);
    assert!(way > direct + NEAR && direct > distance(5, 2) && direct > distance(5, 7), "{way}, {direct}");
    build_harbor(&mut state, 5);
    assert!(moves(&state));
    assert_eq!(voyage(&state), (Some(5), Some(5)));
    run_until(&mut state, way * 5 + 200, idles);
}

/// A ware on its way into the harbour loses its goal behind the sea.
#[test]
fn a_ware_for_a_ship_loses_its_goal() {
    let (mut state, [first, second]) = two_harbors();
    let store_at = right(place(&state, 2), 2);
    let store = put(&mut state, 0, BuildingType::Storehouse, store_at);
    let harbor_at = place(&state, 2);
    road_between(&mut state, harbor_at, store_at);
    let count = |s: &State| (s.warehouse(first).visual.goods[Good::Wood], s.warehouse(first).goods(Good::Wood));
    // Carried in, as by a carrier.
    let bring = |s: &mut State| {
        let before = count(s);
        s.player_mut(0).change_goods(Good::Wood, 1);
        let ware = s.new_ware(Good::Wood, Some(store), first);
        s.ware_mut(ware).state = WareState::Carried;
        s.building_gets_ware(first, ware);
        assert!(s.check().is_empty(), "{:?}", s.check());
        (ware, before)
    };
    let (ware, (seen, there)) = bring(&mut state);
    // Those that wait to go out are to be seen only.
    assert_eq!(count(&state), (seen + 1, there));
    assert_eq!((state.ware(ware).goal, state.ware(ware).next), (Some(store), Next::Ship));

    // No road to the storehouse any more: into the stock.
    let flag = state.world.next(place(&state, 2), Dir::SE);
    for dir in Dir::ALL.into_iter().filter(|&d| d != Dir::NW) {
        let _ = order(&mut state, Command::DestroyRoad { flag, dir });
    }
    let (ware, (seen, there)) = bring(&mut state);
    assert_eq!(count(&state), (seen + 1, there + 1));
    assert!(!state.exists(ware));

    // The harbour does not want it: to the other one.
    let wood = Item::Good(Good::Wood);
    let at = place(&state, 1);
    order(&mut state, Command::Inventory { at, item: wood, orders: STOP }).unwrap();
    let (ware, (seen, there)) = bring(&mut state);
    assert_eq!(count(&state), (seen + 1, there));
    assert_eq!(state.ware(ware).goal, Some(second));

    // Nobody wants it.
    let at = place(&state, 2);
    order(&mut state, Command::Inventory { at, item: wood, orders: STOP }).unwrap();
    let (ware, (seen, there)) = bring(&mut state);
    assert_eq!(count(&state), (seen + 1, there + 1));
    assert!(!state.exists(ware));
    run(&mut state, 1000);
}

/// Two harbour places share a node of the coast, so that there is no way between them.
#[test]
fn a_ship_goes_to_the_place_next_door() {
    let (mut state, harbor) = ship_ready(ring(60, 62, 1), 1, false);
    let info = BuildingType::HarborBuilding.info();
    assert_eq!((info.boards, info.stones), (4, 6));
    state.add_to_stock(harbor, &[(Good::Boards, 20), (Good::Stones, 20)], &[(Job::Builder, 1)]);
    let home = place(&state, 1);
    let size = state.world.size();
    let next = |p: Pt, dirs: &[Dir]| size.follow(p, dirs);
    let new = by(home, 7, -3);
    let [neighbour, other] = [next(new, &[Dir::SE]), by(home, -3, 0)];
    for p in [new, neighbour, other] {
        let node = state.world.index(p);
        state.world.quality[node] = Quality::Harbor;
    }
    for p in [next(new, &[Dir::NE, Dir::NE]), next(new, &[Dir::NW]), new, neighbour] {
        make_land(&mut state, p);
        make_land(&mut state, next(p, &[Dir::W]));
    }
    let shore = next(new, &[Dir::E]);
    let node = next(shore, &[Dir::NW]);
    let Land::S2(land) = &mut state.world.land;
    land.set_surfaces(node, Surface::MEADOW, Surface::WATER);
    let mut places: Vec<Pt> = state.world.seas.harbors.iter().map(|h| h.pos).collect();
    places.extend([new, neighbour, other]);
    state.world.find_seas(&places);
    let number = |s: &State, p: Pt| s.world.seas.harbor_at(s.world.index(p)).expect("a harbour place");
    let [new, neighbour, other] = [new, neighbour, other].map(|p| number(&state, p));
    let sea = the_ship(&state).sea;
    for place in [new, neighbour] {
        assert_eq!(state.world.seas.coast(size, place, sea), Some(shore));
    }

    let ship = state.players[0].ships[0];
    let dir_to = |s: &State, to: usize| {
        let all = [ShipDir::North, ShipDir::NorthEast, ShipDir::SouthEast, ShipDir::South, ShipDir::SouthWest, ShipDir::NorthWest];
        all.into_iter().find(|&dir| s.next_harbor_place(ship, dir) == Some(to)).expect("a direction")
    };
    expedition(&mut state, harbor, true).unwrap();
    run_until(&mut state, 500, waits_for_orders);
    let dir = dir_to(&state, new);
    sail(&mut state, dir).unwrap();
    assert!(moves(&state) && the_ship(&state).goal == Some(new));
    run_until(&mut state, 500, waits_for_orders);
    assert_eq!(ship_at(&state), shore);
    // It is there already.
    let dir = dir_to(&state, neighbour);
    sail(&mut state, dir).unwrap();
    assert!(waits_for_orders(&state) && the_ship(&state).goal == Some(neighbour));
    assert_eq!(ship_at(&state), shore);
    let dir = dir_to(&state, other);
    sail(&mut state, dir).unwrap();
    assert!(moves(&state) && the_ship(&state).goal == Some(other));
}

/// The builder of an expedition is on his way when it is called off. The harbour stands on no
/// place for one, as a script can do it.
#[test]
fn an_expedition_is_called_off() {
    for destroy in [false, true] {
        let mut state = meadow(32, 32, 1);
        let hq = Pt::new(16, 16);
        let id = state.new_headquarters(hq, 0, StartWares::Normal);
        let harbor = put(&mut state, 0, BuildingType::HarborBuilding, right(hq, 4));
        let flag = state.world.next(hq, Dir::SE);
        road(&mut state, flag, Dir::E, 4).unwrap();
        assert!(state.warehouse(id).people(Job::Builder) >= 1);
        let builders = |s: &State| {
            let leaving = &s.building(id).garrison.leaving;
            leaving.iter().filter(|&&f| s.fig(f).job == Job::Builder).count()
        };
        assert_eq!(builders(&state), 0);
        expedition(&mut state, harbor, true).unwrap();
        assert_eq!(builders(&state), 1);
        if destroy {
            order(&mut state, Command::DestroyBuilding { at: right(hq, 4) }).unwrap();
            assert_eq!(builders(&state), 0);
        } else {
            expedition(&mut state, harbor, false).unwrap();
            assert_eq!(builders(&state), 1);
        }
        assert!(state.check().is_empty(), "{:?}", state.check());
        run(&mut state, 1500);
        if !destroy {
            assert_eq!(state.warehouse(harbor).people(Job::Builder), 1);
        }
    }
}

// Own cases

/// Two harbours outside of the ring, on both sides of the water, and two ships. The second one has
/// nothing but its land.
fn overseas() -> (State, [ObjId; 2]) {
    let (mut state, home) = ship_ready(ring(60, 62, 1), 1, true);
    let colony = build_harbor(&mut state, 8);
    let at = by(coast(&state, 8), 0, 2);
    state.launch_ship(0, at).unwrap();
    for p in state.world.size().points() {
        state.update_quality(p);
    }
    (state, [home, colony])
}

/// Everything for a building comes over the sea.
#[test]
fn a_colony_lives_from_ships() {
    let (mut state, [home, colony]) = overseas();
    let at = state.pos(colony);
    let near: Vec<Pt> = state.world.size().around(at, 7).collect();
    let site = near
        .into_iter()
        .find(|&p| order(&mut state, Command::Build { building: BuildingType::Storehouse, at: p }).is_ok())
        .expect("room for a storehouse");
    road_between(&mut state, at, site);
    order(&mut state, Command::Inventory { at, item: Item::Good(Good::Stones), orders: COLLECT }).unwrap();
    // Saved in the middle of a voyage.
    let sails = |s: &State| s.players[0].ships.iter().any(|&ship| s.ship(ship).state == ShipState::TransportSailing);
    run_until(&mut state, 2000, sails);
    let mut twin = State::load(&state.save().unwrap()).unwrap();
    run_until(&mut state, 6000, |s| s.building_at(site).is_some());
    run_until(&mut state, 6000, |s| s.warehouse(colony).goods(Good::Stones) > 40);
    assert_eq!(state.warehouse(home).goods(Good::Stones), 0);
    while twin.now() < state.now() {
        twin.step();
    }
    assert_eq!(twin.hash(), state.hash());
}

/// What does not fit waits for the next ship.
#[test]
fn a_ship_holds_forty() {
    let mut state = islands(1);
    let [first, second] = [stocked_harbor(&mut state, 1), stocked_harbor(&mut state, 2)];
    state.add_to_stock(first, &[(Good::Wood, 60)], &[]);
    collect(&mut state, 2);
    let waiting = |s: &State| (s.harbor(first).people.len(), s.harbor(first).wares.len());
    // One thing every 80 frames.
    run_until(&mut state, 7000, |s| waiting(s) == (10, 70));
    assert_eq!((state.warehouse(first).goods(Good::Wood), state.warehouse(first).visual.goods[Good::Wood]), (0, 70));
    assert_eq!((state.ships_needed(first), state.need_for_ship(first, 0), state.need_for_ship(first, 1)), (1, 400, 0));
    let water = by(place(&state, 1), -2, 0);
    state.launch_ship(0, water).unwrap();
    let mut voyages = Vec::new();
    for left in [(0, 40), (0, 0)] {
        run_until(&mut state, 1000, |s| the_ship(s).state == ShipState::TransportSailing);
        voyages.push((the_ship(&state).figures.len(), the_ship(&state).wares.len()));
        assert_eq!(waiting(&state), left);
        run_until(&mut state, 1000, |s| the_ship(s).state != ShipState::TransportSailing);
    }
    assert_eq!(voyages, [(10, 30), (0, 40)]);
    run_until(&mut state, 300, idles);
    assert_eq!((state.warehouse(second).goods(Good::Wood), state.warehouse(second).people(Job::Woodcutter)), (80, 20));
}

/// Harbours and the ship itself disappear at any time, with goods and people under way.
#[test]
fn nothing_is_lost_from_the_books() {
    for frames in (50..1500).step_by(115) {
        for what in 0..4 {
            let (mut state, [_, colony]) = overseas();
            let at = state.pos(colony);
            for item in [Item::Good(Good::Boards), Item::Job(Job::Helper), Item::Job(Job::PackDonkey)] {
                order(&mut state, Command::Inventory { at, item, orders: COLLECT }).unwrap();
            }
            run(&mut state, frames);
            let home = place(&state, 1);
            match what {
                0 => state.destroy_at(home),
                1 => state.destroy_at(at),
                2 => {
                    state.destroy_at(home);
                    state.destroy_at(at);
                }
                _ => {
                    let ship = state.players[0].ships[0];
                    state.destroy(ship);
                }
            }
            let faults = state.check();
            assert!(faults.is_empty(), "{what} after {frames}: {faults:#?}");
            run(&mut state, 700);
        }
    }
}

// Soldiers. They have no will of their own yet, so the test tells the ship what they do.

fn soldiers_at_harbor(state: &mut State, harbor: ObjId, count: usize) -> Vec<ObjId> {
    let (at, player) = (state.pos(harbor), state.node(harbor).player);
    let soldiers = (0..count).map(|_| state.new_figure(Job::Private, at, player, None, Role::Passive));
    let soldiers: Vec<ObjId> = soldiers.collect();
    state.player_mut(player).change_people(Job::Private, count as i32);
    soldiers
}

/// An attack of three from the first island to the headquarters on the second.
fn sea_attack() -> (State, ObjId, Vec<ObjId>) {
    let mut state = islands(2);
    state.settings.options.sea_attack = SeaAttack::Free;
    let harbor = build_harbor(&mut state, 3);
    let at = Pt::new(10, 6);
    let barracks = put(&mut state, 0, BuildingType::Barracks, at);
    if !state.world.military_near(at, 3).contains(&barracks) {
        state.world.add_military(at, barracks);
    }
    let target = state.players[1].hq.unwrap();
    let landing = state.landing_places(0, target);
    assert_eq!((&landing.places[..], &landing.seas[..]), (&[4, 5, 6, 7][..], &[1][..]));
    let sources = state.sea_attack_sources(0, &landing);
    assert_eq!(sources.iter().map(|s| (s.building, s.harbor)).collect::<Vec<_>>(), [(barracks, harbor)]);
    let soldiers = soldiers_at_harbor(&mut state, harbor, 3);
    for &soldier in &soldiers {
        assert!(state.attacker_waits_for_ship(harbor, soldier, target));
    }
    assert!(state.check().is_empty(), "{:?}", state.check());
    assert_eq!((state.ships_needed(harbor), state.need_for_ship(harbor, 0)), (1, 30));
    let water = coast_of(&state, 1);
    state.launch_ship(0, water).unwrap();
    (state, harbor, soldiers)
}

fn coast_of(state: &State, number: usize) -> Pt {
    state.world.seas.coast(state.world.size(), number - 1, 1).unwrap()
}

/// He stands still where he is, off the map.
fn at_the_ship(state: &mut State, soldier: ObjId) {
    state.stop_walk_timer(soldier);
    let p = state.pos(soldier);
    state.world.remove_figure(p, soldier);
    state.fig_mut(soldier).phase = Phase::Job;
    state.fig_mut(soldier).walk = Default::default();
}

#[test]
fn soldiers_cross_the_sea() {
    let (mut state, harbor, soldiers) = sea_attack();
    let ship = state.players[0].ships[0];
    run_until(&mut state, 400, |s| the_ship(s).state == ShipState::AttackLoading);
    assert_eq!(the_ship(&state).figures, soldiers);
    run_until(&mut state, 200, |s| the_ship(s).state == ShipState::AttackSailing);
    run_until(&mut state, 1000, |s| the_ship(s).state == ShipState::AttackWaiting);
    let goal = voyage(&state).1.unwrap();
    assert!((5..=8).contains(&goal) && ship_at(&state) == coast(&state, goal));
    assert_eq!(the_ship(&state).ashore, 3);
    // One after the other.
    let first = run_until(&mut state, 30, |s| the_ship(s).figures.len() == 2);
    let second = run_until(&mut state, 40, |s| the_ship(s).figures.len() == 1);
    assert_eq!((first, second), (15, 30));
    // The first is dead before the last has left the ship.
    let gone = soldiers[0];
    at_the_ship(&mut state, gone);
    state.player_mut(0).change_people(Job::Private, -1);
    state.destroy(gone);
    state.attacker_stays_ashore(ship);
    run_until(&mut state, 40, |s| the_ship(s).figures.is_empty());
    assert_eq!((the_ship(&state).state, the_ship(&state).ashore), (ShipState::AttackWaiting, 2));
    for &soldier in &soldiers[1..] {
        assert!(!the_ship(&state).walk.moving);
        at_the_ship(&mut state, soldier);
        state.attacker_comes_aboard(ship, soldier);
    }
    assert_eq!(the_ship(&state).state, ShipState::AttackReturning);
    assert_eq!(voyage(&state).1, Some(3));
    run_until(&mut state, 1000, |s| the_ship(s).state == ShipState::AttackUnloading);
    let before = state.warehouse(harbor).people(Job::Private) + state.warehouse(harbor).reserve[0];
    run_until(&mut state, 200, idles);
    let after = state.warehouse(harbor).people(Job::Private) + state.warehouse(harbor).reserve[0];
    assert_eq!(after, before + 2);
    assert!(soldiers.iter().all(|&s| !state.exists(s)));
}

/// The harbour of the attackers is destroyed at every stage of the attack.
#[test]
fn an_attack_loses_its_harbor() {
    let stages = [
        ShipState::ToHarbor,
        ShipState::AttackLoading,
        ShipState::AttackSailing,
        ShipState::AttackWaiting,
        ShipState::AttackReturning,
        ShipState::AttackUnloading,
    ];
    for stage in stages {
        for other_harbor in [false, true] {
            let (mut state, harbor, soldiers) = sea_attack();
            if other_harbor {
                build_harbor(&mut state, 1);
            }
            // Everybody comes back as soon as the last one is ashore.
            let ship = state.players[0].ships[0];
            let go_on = |state: &mut State, until: &dyn Fn(&State) -> bool| {
                for _ in 0..3000 {
                    if until(state) {
                        return;
                    }
                    if the_ship(state).state == ShipState::AttackWaiting && the_ship(state).figures.is_empty() {
                        for &soldier in &soldiers {
                            at_the_ship(state, soldier);
                            state.attacker_comes_aboard(ship, soldier);
                        }
                    } else {
                        run(state, 1);
                    }
                }
                panic!("{stage:?}, {other_harbor}: the ship hangs in {:?}", the_ship(state).state);
            };
            go_on(&mut state, &|s| the_ship(s).state == stage);
            let at = state.pos(harbor);
            state.destroy_at(at);
            let faults = state.check();
            assert!(faults.is_empty(), "{stage:?}: {faults:#?}");
            go_on(&mut state, &|s| idles(s) || the_ship(s).lost);
            // Only who was still in the harbour, or has another one, is not lost at sea.
            assert_eq!(the_ship(&state).lost, stage != ShipState::ToHarbor && !other_harbor, "{stage:?}");
            if the_ship(&state).lost {
                assert_eq!(the_ship(&state).figures, soldiers);
                build_harbor(&mut state, 2);
                go_on(&mut state, &idles);
            }
            let people = state.players[0].stock.people[Job::Private];
            run(&mut state, 200);
            assert!(people == 3 || stage == ShipState::ToHarbor, "{stage:?}: {people} soldiers");
        }
    }
}

#[test]
fn soldiers_leave_the_queue_for_a_ship() {
    let (mut state, harbor, soldiers) = sea_attack();
    assert!(state.attacker_leaves_ship_queue(harbor, soldiers[1]));
    assert!(!state.attacker_leaves_ship_queue(harbor, soldiers[1]));
    state.warehouse_takes_figure(harbor, soldiers[1], false);
    assert_eq!(state.defender_from_ship_queue(harbor), Some(soldiers[0]));
    state.warehouse_takes_figure(harbor, soldiers[0], false);
    run(&mut state, 1);
    assert_eq!(state.harbor(harbor).soldiers.len(), 1);
    // Nobody left when the ship comes: it stays idle.
    assert_eq!(state.defender_from_ship_queue(harbor), Some(soldiers[2]));
    state.warehouse_takes_figure(harbor, soldiers[2], false);
    assert_eq!(state.defender_from_ship_queue(harbor), None);
    run_until(&mut state, 400, idles);
    run(&mut state, 100);
    assert!(idles(&state));
}

/// With the stricter option nobody lands where an enemy harbour stands.
#[test]
fn harbors_block_a_landing() {
    let (mut state, ..) = sea_attack();
    let target = state.players[1].hq.unwrap();
    let at = place(&state, 5);
    put(&mut state, 1, BuildingType::HarborBuilding, at);
    assert_eq!(state.landing_places(0, target).places, [4, 5, 6, 7]);
    state.settings.options.sea_attack = SeaAttack::HarborsBlock;
    assert_eq!(state.landing_places(0, target).places, [5, 6, 7]);
    // But the harbour itself can be attacked.
    assert!(state.landing_places(0, at).places.contains(&4));
}
