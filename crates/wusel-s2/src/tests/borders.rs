// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Border stones and who owns the land.

use super::*;

const NODE: usize = 0;
const EAST: usize = 1;
const SOUTH_EAST: usize = 2;
const SOUTH_WEST: usize = 3;

#[test]
fn stones_stand_along_the_border() {
    // Once in the middle and once where the map wraps.
    for middle in [Pt::new(5, 5), Pt::new(0, 0)] {
        let mut state = meadow(10, 8, 1);
        let size = state.world.size();
        let mut expected = vec![[0u8; 4]; size.count()];
        let own = |state: &mut State, p: Pt| {
            state.world.set_owner(p, 1);
            state.recalc_all_border_stones();
        };
        let near = size.neighbours(middle);
        let [w, nw, ne, e, _, sw] = near;

        own(&mut state, middle);
        expected[size.index(middle)][NODE] = 1;
        assert_eq!(state.world.stones, expected);

        for p in near {
            own(&mut state, p);
            expected[size.index(p)][NODE] = 1;
        }
        expected[size.index(middle)][NODE] = 0;
        for (p, half) in [
            (w, SOUTH_EAST),
            (nw, EAST),
            (nw, SOUTH_WEST),
            (ne, SOUTH_EAST),
            (e, SOUTH_WEST),
            (sw, EAST),
        ] {
            expected[size.index(p)][half] = 1;
        }
        assert_eq!(state.world.stones, expected);

        let far = size.neighbour(w, Dir::W);
        own(&mut state, far);
        expected[size.index(far)] = [1, 1, 0, 0];
        assert_eq!(state.world.stones, expected);

        let (above, below) = (size.neighbour(far, Dir::NE), size.neighbour(far, Dir::SE));
        own(&mut state, above);
        own(&mut state, below);
        expected[size.index(above)] = [1, 1, 0, 1];
        expected[size.index(below)] = [1, 1, 0, 0];
        expected[size.index(far)] = [1, 0, 1, 0];
        expected[size.index(w)] = [0, 0, 0, 0];
        expected[size.index(nw)][SOUTH_WEST] = 0;
        assert_eq!(state.world.stones, expected);
    }
}

#[test]
fn land_goes_to_the_nearest() {
    let (mut state, [first, second]) = two_players(30, 10);
    let size = state.world.size();
    let half = u32::from(second.x - first.x) / 2;
    for (hq, owner) in [(first, 1), (second, 2)] {
        for p in size.around(hq, half) {
            assert_eq!(state.world.owner(p), owner, "{p:?}");
        }
    }

    // The second headquarters burns down: only the first one's circle is left.
    state.destroy_at(second);
    state.destroy_at(second); // The fire.
    for p in size.points() {
        assert_eq!(state.world.owner(p), u8::from(size.distance(p, first) <= 9), "{p:?}");
    }

    // A new one, closer.
    let near = right(first, 7);
    empty_headquarters(&mut state, 1, near);
    for (hq, owner) in [(first, 1), (near, 2)] {
        for p in size.around(hq, 3) {
            assert_eq!(state.world.owner(p), owner, "{p:?}");
        }
    }
}

#[test]
fn a_lost_headquarters_ends_the_match() {
    let (mut state, [first, second]) = two_players(40, 20);
    state.command(0, &Command::DestroyAll).unwrap();
    assert!(state.building_at(first).is_none());
    assert!(state.building_at(second).is_some());
    assert!(state.players[0].hq.is_none() && state.players[0].defeated);
    assert!(state.players[1].hq.is_some() && !state.players[1].defeated);
    assert!(state.world.size().points().all(|p| state.world.owner(p) != 1));
    assert_eq!(state.command(0, &Command::DestroyAll), Err(Refused::Player));
    run(&mut state, 100);

    state.command(1, &Command::Surrender).unwrap();
    assert!(state.players[1].defeated && state.building_at(second).is_some());
}

/// As in the original game, wherever the two are and whoever comes first.
#[test]
fn halfway_the_first_one_keeps_the_land() {
    let places = [Pt::new(12, 10), Pt::new(12, 21), Pt::new(22, 10), Pt::new(18, 18)];
    for (a, b) in places.iter().flat_map(|&a| places.iter().map(move |&b| (a, b))).filter(|(a, b)| a != b) {
        for first in 0..2 {
            let mut state = meadow(40, 40, 2);
            empty_headquarters(&mut state, first, a);
            empty_headquarters(&mut state, 1 - first, b);
            let (size, mut draws) = (state.world.size(), 0);
            for p in size.points() {
                let (near, far) = (size.distance(p, a), size.distance(p, b));
                // (a single node at the rim may be tidied away)
                if near.min(far) > 9 || near.min(far) == 9 && state.world.owner(p) == 0 {
                    continue;
                }
                draws += (near == far) as u32;
                let owner = if near <= far { first } else { 1 - first };
                assert_eq!(state.world.owner(p), owner + 1, "{p:?} between {a:?} and {b:?}");
            }
            assert!(draws > 0);
        }
    }
}
