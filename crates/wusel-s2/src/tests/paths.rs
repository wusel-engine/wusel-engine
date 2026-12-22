// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ways over land and along roads.

use super::*;
use crate::nature::Granite;
use crate::object::Kind;
use crate::roads::RoadKind;
use crate::settings::Exploration;

/// The triangle to the right of a step, seen in its direction.
fn set_right(land: &mut S2Ground, size: Size, p: Pt, dir: Dir, surface: Surface) {
    use crate::ground::Ground;
    let (at, below) = match dir {
        Dir::W => (size.neighbour(p, Dir::NW), true),
        Dir::NW => (size.neighbour(p, Dir::NW), false),
        Dir::NE => (size.neighbour(p, Dir::NE), true),
        Dir::E => (p, false),
        Dir::SE => (p, true),
        Dir::SW => (size.neighbour(p, Dir::W), false),
    };
    let (mut one, mut two) = (land.below(at), land.lower_right(at));
    *(if below { &mut one } else { &mut two }) = surface;
    land.set_surfaces(at, one, two);
}

fn set_left(land: &mut S2Ground, size: Size, p: Pt, dir: Dir, surface: Surface) {
    set_right(land, size, p, dir.turn(5), surface);
}

fn world(land: S2Ground) -> State {
    let settings = Settings { exploration: Exploration::Classic, ..Settings::default() };
    State::new(Land::S2(land), &[PlayerSetup::human(Nation::Romans)], settings).unwrap()
}

fn length(state: &mut State, from: Pt, to: Pt) -> Option<usize> {
    state.way_on_foot(from, to, 99, false).map(|way| way.len())
}

#[test]
fn straight_on() {
    let size = Size { w: 10, h: 8 };
    for surface in [Surface::MEADOW, Surface::DESERT, Surface::MOUNTAIN] {
        let mut state = world(S2Ground::flat(size, surface));
        let from = Pt::new(0, 6);
        for dir in Dir::ALL {
            let to = size.follow(from, &[dir; 3]);
            assert_eq!(length(&mut state, from, to), Some(3));
            assert_eq!(length(&mut state, to, from), Some(3));
        }
    }
}

/// Along the shore one can go; the land lies once to the left and once to the right.
#[test]
fn along_the_coast() {
    let size = Size { w: 10, h: 8 };
    let mut land = S2Ground::flat(size, Surface::WATER);
    let from = Pt::new(5, 2);
    let mut set = |p: Pt, below: bool| {
        use crate::ground::Ground;
        let (mut one, mut two) = (land.below(p), land.lower_right(p));
        *(if below { &mut one } else { &mut two }) = Surface::DESERT;
        land.set_surfaces(p, one, two);
    };
    set(size.neighbour(from, Dir::NW), false);
    let mut p = size.neighbour(from, Dir::NE);
    set(p, false);
    p = size.neighbour(p, Dir::SE);
    set(p, true);
    p = size.neighbour(p, Dir::SE);
    set(size.neighbour(p, Dir::NE), true);
    p = size.neighbour(p, Dir::NE);
    set(size.neighbour(p, Dir::NE), true);
    p = size.neighbour(p, Dir::E);
    set(p, false);
    let mut state = world(land);
    let to = size.wrap(i32::from(from.x) + 4, i32::from(from.y));
    let there = [Dir::NE, Dir::SE, Dir::SE, Dir::NE, Dir::E, Dir::E];
    assert_eq!(state.way_on_foot(from, to, 99, false), Some(there.to_vec()));
    let back: Vec<_> = there.iter().rev().map(|d| d.opposite()).collect();
    assert_eq!(state.way_on_foot(to, from, 99, false), Some(back));
    assert_eq!(state.way_on_foot(from, to, 5, false), None);
}

/// Nobody walks between two triangles of water, but a road may go there.
#[test]
fn across_water() {
    let size = Size { w: 12, h: 10 };
    let from = Pt::new(1, 2);
    for dir in [Dir::E, Dir::SE, Dir::NE] {
        let mut land = S2Ground::flat(size, Surface::DESERT);
        let wet = size.neighbour(from, dir);
        set_left(&mut land, size, wet, dir, Surface::WATER);
        set_right(&mut land, size, wet, dir, Surface::WATER);
        let mut state = world(land);
        empty_headquarters(&mut state, 0, Pt::new(6, 5));
        for p in size.points() {
            state.world.set_owner(p, 1);
        }
        for p in size.points() {
            state.update_quality(p);
        }
        let to = size.follow(from, &[dir; 3]);
        assert_eq!(length(&mut state, from, to), Some(4));
        assert_eq!(length(&mut state, to, from), Some(4));
        for (a, b, d) in [(from, to, dir), (to, from, dir.opposite())] {
            order(&mut state, Command::SetFlag { at: a }).unwrap();
            road(&mut state, a, d, 3).unwrap();
            assert!(state.flag_at(b).is_some());
            order(&mut state, Command::DestroyFlag { at: b }).unwrap();
            order(&mut state, Command::DestroyFlag { at: a }).unwrap();
        }
    }
}

/// Lava keeps everybody and every road one step away.
#[test]
fn around_lava() {
    let size = Size { w: 12, h: 10 };
    for dir in Dir::ALL {
        let mut from = Pt::new(1, 2);
        let mut land = S2Ground::flat(size, Surface::DESERT);
        set_left(&mut land, size, size.neighbour(from, dir), dir, Surface::LAVA);
        let mut state = world(land);
        empty_headquarters(&mut state, 0, Pt::new(6, 5));
        for p in size.points() {
            state.world.set_owner(p, 1);
        }
        for p in size.points() {
            state.update_quality(p);
        }
        let mut to = size.follow(from, &[dir; 3]);
        // On both sides of the lava.
        for _ in 0..2 {
            assert_eq!(length(&mut state, from, to), Some(4), "{dir:?}");
            assert_eq!(length(&mut state, to, from), Some(4), "{dir:?}");
            for (a, d) in [(from, dir), (to, dir.opposite())] {
                if order(&mut state, Command::SetFlag { at: a }).is_ok() {
                    assert!(road(&mut state, a, d, 3).is_err());
                    order(&mut state, Command::DestroyFlag { at: a }).unwrap();
                }
            }
            from = size.neighbour(from, dir.turn(5));
            to = size.neighbour(to, dir.turn(5));
        }
    }
}

#[test]
fn between_stones() {
    let mut state = meadow(10, 8, 1);
    let size = state.world.size();
    let from = Pt::new(3, 6);
    for p in size.neighbours(from) {
        state.place(p, Kind::Granite(Granite { kind: 0, size: 1 }));
    }
    for i in 0..12 {
        assert_eq!(length(&mut state, from, size.neighbour2(from, i)), None);
    }
    state.destroy_at(size.neighbour(from, Dir::W));
    assert!(length(&mut state, from, size.neighbour2(from, 0)).is_some());
}

/// Wares take the shortest way, people as well; busy flags count for wares only.
#[test]
fn along_roads() {
    let (mut state, hq) = one_player(40, 40);
    let home = state.world.next(hq, Dir::SE);
    // A short way to the east and a detour below it.
    road(&mut state, home, Dir::E, 4).unwrap();
    let route = vec![Dir::SE, Dir::SE, Dir::E, Dir::E, Dir::NE, Dir::NE];
    order(&mut state, Command::BuildRoad { from: home, route, boats: false }).unwrap();
    let (start, end) = (state.flag_at(home).unwrap(), state.flag_at(right(home, 4)).unwrap());
    let short = state.path_for_ware(start, end, None).unwrap();
    // A road without a carrier counts as 500 steps longer for wares.
    assert_eq!(short.length, 504);
    let next = short.first;
    let person = state.path_for_person(start, end, None).unwrap();
    assert_eq!((person.length, person.first), (4, next));
    assert_eq!(state.path_for_ware(start, end, Some(503)).map(|w| w.length), None);

    // Without the short road.
    let first = state.node(start).routes[Dir::E as usize].unwrap();
    assert_eq!(state.path_for_person(start, end, Some(first)).unwrap().length, 6);
    assert_eq!(state.road(first).kind, RoadKind::Normal);
    order(&mut state, Command::DestroyRoad { flag: home, dir: Dir::E }).unwrap();
    assert_eq!(state.path_for_ware(start, end, None).unwrap().length, 506);
    order(&mut state, Command::DestroyRoad { flag: home, dir: Dir::SE }).unwrap();
    assert!(state.path_for_ware(start, end, None).is_none());
}
