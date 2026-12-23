// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Where what can be built.

use super::*;
use crate::data::Quality;
use crate::nature::{Decoration, Picture};
use crate::object::Kind;
use crate::world::RoadLook;

/// All given nodes allow a castle, except those in the list.
#[track_caller]
fn expect(state: &State, nodes: &[Pt], less: &[(Pt, Quality)]) {
    for &p in nodes {
        // The last entry counts, so that a list can be added to.
        let wanted = less.iter().rev().find(|(q, _)| *q == p).map_or(Quality::Castle, |&(_, quality)| quality);
        assert_eq!(state.world.quality[state.world.index(p)], wanted, "{p:?}");
    }
}

fn nodes_around(state: &State, p: Pt, radius: u32) -> Vec<Pt> {
    std::iter::once(p).chain(state.world.size().around(p, radius)).collect()
}

#[test]
fn next_to_a_building() {
    let (mut state, hq) = one_player(12, 10);
    let size = state.world.size();
    let flag = size.wrap(i32::from(hq.x) - 5, i32::from(hq.y) - 6);
    let place = state.world.next(flag, Dir::NW);
    let nodes = nodes_around(&state, place, 4);
    expect(&state, &nodes, &[]);

    order(&mut state, Command::SetFlag { at: flag }).unwrap();
    let mut less = vec![(flag, Quality::Nothing)];
    for dir in [Dir::W, Dir::NE] {
        less.push((size.neighbour(flag, dir), Quality::Nothing));
    }
    for dir in [Dir::E, Dir::SE, Dir::SW] {
        less.push((size.neighbour(flag, dir), Quality::House));
    }
    for dir in [Dir::W, Dir::NW, Dir::NE] {
        less.push((size.neighbour(place, dir), Quality::Flag));
    }
    expect(&state, &nodes, &less);
    assert!(!state.road_possible(flag, false));

    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    expect(&state, &nodes, &[]);

    less.push((place, Quality::Nothing));
    for i in 0..12 {
        less.push((size.neighbour2(place, i), Quality::House));
    }
    for building in [BuildingType::Woodcutter, BuildingType::Sawmill] {
        order(&mut state, Command::Build { building, at: place }).unwrap();
        expect(&state, &nodes, &less);
        assert!(!state.road_possible(flag, false) && !state.road_possible(place, false));
        for p in size.neighbours(place) {
            assert!(p == flag || state.road_possible(p, false));
        }
        order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
        expect(&state, &nodes, &[]);
    }

    order(&mut state, Command::Build { building: BuildingType::Fortress, at: place }).unwrap();
    for dir in [Dir::W, Dir::NW, Dir::NE] {
        let wing = size.neighbour(place, dir);
        less.push((wing, Quality::Nothing));
        less.push((size.neighbour(wing, Dir::NW), Quality::Flag));
        assert!(!state.road_possible(wing, false));
    }
    expect(&state, &nodes, &less);
    assert!(state.road_possible(size.neighbour(place, Dir::SW), false));
    assert!(state.road_possible(size.neighbour(place, Dir::E), false));
    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    expect(&state, &nodes, &[]);
}

#[test]
fn next_to_a_road() {
    let mut state = meadow(10, 8, 1);
    let mut p = Pt::new(2, 3);
    let mut road = vec![p];
    for _ in 0..6 {
        state.world.set_road(p, Dir::SE, RoadLook::Normal);
        state.update_quality_for_road(p);
        p = state.world.next(p, Dir::SE);
        road.push(p);
    }
    state.update_quality_for_road(p);
    let quality = |p| state.world.quality[state.world.index(p)];
    for &p in &road {
        assert!(state.world.on_road(p));
        assert_eq!(quality(p), Quality::Flag);
        let left = if p == road[0] { Quality::Castle } else { Quality::House };
        assert_eq!(quality(state.world.next(p, Dir::W)), left, "{p:?}");
        assert_eq!(quality(state.world.next(p, Dir::E)), Quality::House, "{p:?}");
    }
}

#[test]
fn at_the_border() {
    let (mut state, hq) = one_player(22, 20);
    let size = state.world.size();
    const RADIUS: u32 = 9;
    for p in size.around(hq, RADIUS + 1) {
        let own = state.world.inside_territory(p, Some(1));
        let expected = match size.distance(p, hq) {
            0..3 => continue,
            d if d + 1 < RADIUS => Quality::Castle,
            d if d < RADIUS && state.world.inside_territory(size.neighbour(p, Dir::SE), Some(1)) => Quality::Castle,
            d if d < RADIUS => Quality::Flag,
            _ => Quality::Nothing,
        };
        assert_eq!(own, size.distance(p, hq) < RADIUS);
        assert_eq!(state.world.owner(p), u8::from(size.distance(p, hq) <= RADIUS));
        assert_eq!(state.quality(p, 0), expected, "{p:?}");
    }

    let flag = (0..RADIUS - 2).fold(hq, |p, i| size.neighbour(p, if i % 2 == 1 { Dir::SE } else { Dir::SW }));
    assert_eq!(state.quality(size.neighbour(flag, Dir::SE), 0), Quality::Flag);
    order(&mut state, Command::SetFlag { at: flag }).unwrap();
    for (dir, quality) in [
        (Dir::W, Quality::Nothing),
        (Dir::NW, Quality::Castle),
        (Dir::NE, Quality::Nothing),
        (Dir::E, Quality::House),
        (Dir::SE, Quality::Nothing),
        (Dir::SW, Quality::Nothing),
    ] {
        assert_eq!(state.quality(size.neighbour(flag, dir), 0), quality, "{dir:?}");
    }
}

#[test]
fn next_to_decorations() {
    let (mut state, hq) = one_player(12, 10);
    let size = state.world.size();
    let p = size.wrap(i32::from(hq.x) - 3, i32::from(hq.y) - 6);
    let nodes = nodes_around(&state, p, 2);
    let put = |state: &mut State, size: u8| {
        state.destroy_at(p);
        let picture = Picture { archive: 1, index: 0 };
        let id = state.place(p, Kind::Decoration(Decoration { picture, size }));
        if size == 2 {
            for dir in [Dir::W, Dir::NW, Dir::NE] {
                state.place(state.world.next(p, dir), Kind::Extension(id));
            }
        }
        state.update_quality_around(p);
    };
    put(&mut state, 0);
    expect(&state, &nodes, &[]);
    assert!(nodes_around(&state, p, 1).iter().all(|&q| state.road_possible(q, false)));

    put(&mut state, 1);
    // It does not get in the way of large houses.
    let mut less = vec![(p, Quality::Nothing), (size.neighbour(p, Dir::NW), Quality::Flag)];
    expect(&state, &nodes, &less);
    assert!(nodes_around(&state, p, 1).iter().all(|&q| state.road_possible(q, false) == (p != q)));
    // The object keeps its place while the house is there and afterwards.
    let (there, at) = (state.object_at(p), size.neighbour(p, Dir::SE));
    order(&mut state, Command::Build { building: BuildingType::Farm, at }).unwrap();
    assert!(matches!(state.get(state.object_at(size.neighbour(at, Dir::NE)).unwrap()).kind, Kind::Extension(_)));
    assert_eq!(state.object_at(p), there);
    order(&mut state, Command::DestroyFlag { at: size.neighbour(at, Dir::SE) }).unwrap();
    assert_eq!(state.object_at(p), there);
    expect(&state, &nodes, &less);

    put(&mut state, 2);
    for dir in [Dir::W, Dir::NW, Dir::NE] {
        let wing = size.neighbour(p, dir);
        less.push((wing, Quality::Nothing));
        less.push((size.neighbour(wing, Dir::NW), Quality::Flag));
    }
    expect(&state, &nodes, &less);
    for dir in Dir::ALL {
        let free = matches!(dir, Dir::E | Dir::SE | Dir::SW);
        assert_eq!(state.road_possible(size.neighbour(p, dir), false), free, "{dir:?}");
    }
}

/// Heights: a castle needs level ground, a hut may stand on a slope.
#[test]
fn on_slopes() {
    use crate::ground::{Ground, LEVEL};
    let p = Pt::new(5, 4);
    for (dir, height, expected) in [
        (Dir::E, 0, Quality::Castle),
        (Dir::E, 3, Quality::Castle),
        (Dir::E, 4, Quality::Flag),
        (Dir::SE, 1, Quality::Castle),
        (Dir::SE, 2, Quality::Flag),
    ] {
        let mut state = meadow(10, 8, 1);
        let n = state.world.next(p, dir);
        state.world.land.set_height(n, LEVEL + height);
        assert_eq!(state.calc_quality(p), expected, "{dir:?} {height}");
    }
    for (height, expected) in [(2, Quality::Castle), (3, Quality::Hut)] {
        let mut state = meadow(10, 8, 1);
        let n = state.world.size().neighbour2(p, 3);
        state.world.land.set_height(n, LEVEL + height);
        assert_eq!(state.calc_quality(p), expected, "two steps away: {height}");
    }
}

#[test]
fn on_other_ground() {
    let mut state = meadow(12, 10, 1);
    let p = Pt::new(5, 4);
    let Land::S2(land) = &mut state.world.land;
    land.set_around(p, Surface::MOUNTAIN);
    assert_eq!(state.calc_quality(p), Quality::Mine);
    // Half mountain, half meadow.
    assert_eq!(state.calc_quality(state.world.next(p, Dir::E)), Quality::Flag);
    let Land::S2(land) = &mut state.world.land;
    land.set_around(p, Surface::DESERT);
    assert_eq!(state.calc_quality(p), Quality::Flag);
    let Land::S2(land) = &mut state.world.land;
    land.set_around(p, Surface::WATER);
    assert_eq!(state.calc_quality(p), Quality::Nothing);
    assert_eq!(state.calc_quality(state.world.next(p, Dir::E)), Quality::Flag);
    let Land::S2(land) = &mut state.world.land;
    land.set_around(p, Surface::LAVA);
    assert_eq!(state.calc_quality(p), Quality::Nothing);
    assert_eq!(state.calc_quality(state.world.next(p, Dir::E)), Quality::Nothing);
}
