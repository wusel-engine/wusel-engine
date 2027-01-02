// SPDX-License-Identifier: GPL-3.0-or-later

//! Rivers from the starts and from anywhere to the sea.

use super::blob::{Waiting, near};
use super::finish::BLOCKED;
use super::layout::{Cell, DESERT, LAND, Layout, MOUNTAIN, RIVER, SEA};
use super::parts::Orbits;
use super::{Map, WAYS, ground};
use crate::chance::Chance;
use crate::key::Mirror;
use std::collections::HashSet;

/// The original's list of points that wait is a ring of this size.
const WAITING: usize = 1024;
/// A river that has got lost ends here.
const LOST: usize = 1 << 16;

pub fn rivers(map: &mut Map, layout: &mut Layout, chance: &mut Chance) {
    let s = layout.scale;
    let players = layout.starts.len() as i32;
    // the middle of four cells, and of one
    let corner = |(x, y): Cell| ((s * x + 50 + s).cut(), (s * y + 50 + s).cut());
    let middle = |(x, y): Cell| ((s * x + 50 + s / 2).cut(), (s * y + 50 + s / 2).cut());

    let of_players = if map.key.mirror == Mirror::None { players } else { (players + 1) / 2 };
    for p in 0..of_players {
        let from = layout.fine(p as usize);
        let edge = [0, layout.n - 2];
        let sea = if edge.contains(&from.0) || edge.contains(&from.1) { Some(from) } else { layout.nearest(from, SEA, false) };
        if let Some(end) = sea.and_then(|c| shore(map, corner(c))) {
            river(map, corner(from), end, chance);
        }
    }

    for _ in 0..map.size / (150 - layout.land) - players {
        let Some(from) = (0..LOST).map(|_| layout.anywhere(chance)).find(|c| !matches!(layout.get(*c), SEA | MOUNTAIN)) else { continue };
        let Some(sea) = layout.nearest(from, SEA, false) else { continue };
        let end = shore(map, middle(sea)).unwrap_or((-1, 0));
        // it begins right behind the coast
        let (x, y) = sea;
        let next = [((x + 1, y), true), ((x, y + 1), true), ((x - 1, y), x - 1 > 0), ((x, y - 1), y - 1 > 0)];
        let Some((c, _)) = next.into_iter().find(|(c, there)| *there && !matches!(layout.get(*c), SEA | MOUNTAIN | DESERT)) else { continue };
        if layout.get(c) == LAND {
            layout.set(c, RIVER);
        }
        river(map, middle(c), end, chance);
    }
}

/// So many points at most lie between a river and the sea.
const GAP: usize = 6;

/// The rivers of the original end two or three points before the sea. On a finished map this leads each of
/// them that comes close to it there, by the shortest way; all else stays.
pub fn to_the_sea(map: &mut Map) {
    if let Some(orbits) = Orbits::of(&map.key) {
        let before = map.clone();
        lead_to_the_sea(map);
        orbits.changes(map, &before);
    } else {
        lead_to_the_sea(map);
    }
}

fn lead_to_the_sea(map: &mut Map) {
    let is_river = |g: u8| (ground::RIVER..=ground::MOUTH).contains(&g);
    let w = map.size;
    let mut seen = vec![false; map.ground.len()];
    for i in 0..map.ground.len() {
        if seen[i] || !is_river(map.ground[i]) {
            continue;
        }
        // the whole river with its arms
        seen[i] = true;
        let mut river = vec![i];
        let mut next = 0;
        while let Some(at) = river.get(next).copied() {
            next += 1;
            for n in near(at, w) {
                if is_river(map.ground[n]) && !std::mem::replace(&mut seen[n], true) {
                    river.push(n);
                }
            }
        }
        // (from its lower part, if there is a way)
        let low: Vec<usize> = river.iter().copied().filter(|at| map.ground[*at] == ground::MOUTH).collect();
        let way = way_to_the_sea(map, &river, &low).or_else(|| way_to_the_sea(map, &river, &river));
        for at in way.into_iter().flatten() {
            map.ground[at] = ground::MOUTH;
            (map.object[at], map.resource[at]) = (0, 0);
            seen[at] = true;
        }
    }
}

/// The points between a part of a river and the shallow water; none lie between them if it is there already.
fn way_to_the_sea(map: &Map, river: &[usize], part: &[usize]) -> Option<Vec<usize>> {
    // each point with the one before it
    let mut found: Vec<(usize, Option<usize>)> = part.iter().map(|at| (*at, None)).collect();
    let mut known: HashSet<usize> = river.iter().copied().collect();
    let mut from = 0;
    for _ in 0..=GAP {
        let to = found.len();
        for k in from..to {
            for n in near(found[k].0, map.size) {
                if map.ground[n] == ground::SHORE {
                    let mut way = Vec::new();
                    let mut at = k;
                    while let (point, Some(before)) = found[at] {
                        way.push(point);
                        at = before;
                    }
                    return Some(way);
                }
                // (not through trees and stones)
                let free = map.flags[n] & BLOCKED == 0 && matches!(map.ground[n], 16..=31 | ground::BEACH);
                if free && known.insert(n) {
                    found.push((n, Some(k)));
                }
            }
        }
        from = to;
    }
    None
}

/// The nearest shallow water, over everything.
pub fn shore(map: &Map, from: Cell) -> Option<Cell> {
    let w = map.size;
    let from = map.index(from)?;
    let mut seen = vec![false; map.ground.len()];
    seen[from] = true;
    let mut waiting = Waiting::<WAITING>::new();
    waiting.put(from);
    while let Some(i) = waiting.take() {
        for n in near(i, w) {
            if std::mem::replace(&mut seen[n], true) {
                continue;
            }
            if map.ground[n] == ground::SHORE {
                return Some((n as i32 % w, n as i32 / w));
            }
            waiting.put(n);
        }
    }
    None
}

/// Draws one.
pub fn river(map: &mut Map, from: Cell, end: Cell, chance: &mut Chance) {
    let way = |(ax, ay): Cell, (bx, by): Cell| i64::from(ax - bx).pow(2) + i64::from(ay - by).pow(2);
    let long = way(from, end).isqrt();
    let minerals = i32::from(map.key.minerals);
    let mut at = from;
    let (mut wide, mut bend, mut dir, mut dry) = (0u8, 0, 0usize, false);
    let mut left = i64::MAX;
    for _ in 0..LOST {
        if left <= 3 {
            break;
        }
        let step = |k: usize| (at.0 + WAYS[k].0, at.1 + WAYS[k].1);
        let straight = (0..6).min_by_key(|k| way(step(*k), end).isqrt()).unwrap_or(0);
        left = way(step(straight), end).isqrt();
        if bend == 0 {
            dir = straight;
        }
        if chance.below(4) == 0 && bend == 0 && left > 8 {
            dir = (dir + 1) % 6;
            bend = 3;
        }
        if left < long / 4 * (3 - i64::from(wide)) {
            wide += 1;
        }
        let Some(here) = map.index(at) else { return };
        if map.ground[here] == ground::GRASS && !dry {
            map.ground[here] = ground::RIVER + wide;
            map.resource[here] = chance.below(minerals) as u8;
        } else {
            dry = false;
        }
        let before = at;
        at = (at.0 + WAYS[dir].0, at.1 + WAYS[dir].1);
        if bend != 0 {
            if bend % 2 != 0 {
                dir = (dir + 5) % 6;
            }
            bend -= 1;
        }
        for d in WAYS {
            let n = (at.0 + d.0, at.1 + d.1);
            if matches!(map.ground_at(n), 8 | 18..=31 | 48..=79) {
                for k in WAYS {
                    if map.ground_at((n.0 + k.0, n.1 + k.0)) == ground::SHORE {
                        left = 0;
                        map.set_ground(before, ground::MOUTH);
                        map.set_ground(at, ground::GRASS);
                    }
                }
                map.set_ground(n, ground::GRASS);
            }
            match map.ground_at(n) {
                ground::SHORE => {
                    map.set_ground(at, ground::MOUTH);
                    left = 0;
                }
                ground::FOOT => dry = true,
                _ => {}
            }
        }
    }
}
