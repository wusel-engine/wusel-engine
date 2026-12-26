// SPDX-License-Identifier: GPL-3.0-or-later

//! Rivers from the starts and from anywhere to the sea.

use super::blob::{Waiting, near};
use super::layout::{Cell, DESERT, LAND, Layout, MOUNTAIN, RIVER, SEA};
use super::{Map, WAYS, ground};
use crate::chance::Chance;
use crate::key::Mirror;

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

/// The nearest shallow water, over everything.
fn shore(map: &Map, from: Cell) -> Option<Cell> {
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

fn river(map: &mut Map, from: Cell, end: Cell, chance: &mut Chance) {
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
