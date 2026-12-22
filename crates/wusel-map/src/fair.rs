// SPDX-License-Identifier: GPL-3.0-or-later

//! How equal the start positions of a map are.
//!
//! Every point of land counts for the player who gets there first on foot
//! (for several if they are equally far away), up to [`REACH`] steps. What
//! lies there is compared with the average of all players. A map is as fair
//! as its weakest start.

use crate::doc::{Document, Game, Layer, Resource};
use crate::land::{self, FAR};
use crate::names::ObjectKind;
use crate::terrain::{Kind, kinds};
use crate::{s2, tidy};

/// Farther away nobody settles in the part of a match that decides it.
pub const REACH: u16 = 100;
/// Fishers stand this far from the water at most.
const CAST: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Good {
    /// Points where houses can be built.
    Land,
    Trees,
    Stones,
    Fish,
    Coal,
    Iron,
    Gold,
    /// Steps to the nearest rival.
    Distance,
}

/// How much each counts, in the order of [`Good::ALL`].
const WEIGHTS: [u64; Good::ALL.len()] = [4, 1, 2, 1, 2, 2, 1, 2];

impl Good {
    pub const ALL: [Good; 8] = [
        Good::Land, Good::Trees, Good::Stones, Good::Fish, Good::Coal, Good::Iron, Good::Gold, Good::Distance,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// Number of the player.
    pub player: usize,
    /// What the player can get, in the order of [`Good::ALL`].
    pub goods: [u64; Good::ALL.len()],
    /// 100 = nothing is below the average of all players.
    pub score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fairness {
    pub starts: Vec<Start>,
    /// Score of the weakest start: 100 for a perfectly symmetric map.
    pub score: u32,
}

/// What a point adds to each of the goods.
struct Values {
    land: Vec<bool>,
    object: Vec<Option<ObjectKind>>,
    /// Water that is counted from the shore.
    water: Vec<bool>,
}

/// `None` if there are fewer than two starts.
pub fn fairness(doc: &Document) -> Option<Fairness> {
    let grid = doc.grid();
    let players = doc.info().players.iter().enumerate();
    let starts: Vec<(usize, usize)> =
        players.filter_map(|(n, p)| p.start.and_then(|(x, y)| Some((n, grid.index(x, y)?)))).collect();
    if starts.len() < 2 {
        return None;
    }
    let free = land::free(doc);
    // who is there first
    let mut first = vec![FAR; grid.len()];
    for s in &starts {
        let way = land::steps(&grid, &free, s.1, REACH);
        first.iter_mut().zip(way).for_each(|(a, b)| *a = (*a).min(b));
    }
    let values = values(doc);
    let mut out: Vec<Start> = starts
        .iter()
        .map(|&(player, at)| {
            // the whole way, for the distance to rivals
            let way = land::steps(&grid, &free, at, FAR);
            let mine = |i: usize| way[i] <= REACH && way[i] == first[i];
            let mut goods = count(doc, &values, mine);
            // starts on other islands count as twice as far away
            let rivals = starts.iter().filter(|s| s.1 != at).map(|s| match way[s.1] {
                FAR => 2 * grid.distance(at, s.1) as u64,
                n => n as u64,
            });
            goods[Good::ALL.len() - 1] = rivals.min().unwrap_or(0);
            Start { player, goods, score: 0 }
        })
        .collect();
    let count = out.len() as u64;
    let mut sums = [0u64; Good::ALL.len()];
    for s in &out {
        sums.iter_mut().zip(s.goods).for_each(|(a, b)| *a += b);
    }
    for s in &mut out {
        // what nobody has says nothing about a start
        let used = (0..sums.len()).filter(|&g| sums[g] > 0);
        let (points, most) = used.fold((0, 0), |(points, most), g| {
            let share = (s.goods[g] * count * 100 / sums[g]).min(100);
            (points + share * WEIGHTS[g], most + WEIGHTS[g])
        });
        s.score = points.checked_div(most).unwrap_or(100) as u32;
    }
    let score = out.iter().map(|s| s.score).min().unwrap_or(100);
    Some(Fairness { starts: out, score })
}

fn values(doc: &Document) -> Values {
    let grid = doc.grid();
    let land = if doc.ground() == Game::S2 {
        let rules = s2::Rules::new(doc, &grid);
        (0..grid.len()).map(|i| (s2::site::HUT..=s2::site::CASTLE).contains(&rules.place(i))).collect()
    } else {
        let ground = kinds(doc);
        let good = |&t: &u16| ground.get(t as usize).copied().flatten().is_some_and(Kind::is_building_land);
        doc.full_layer(Layer::Ground).iter().map(good).collect()
    };
    let objects = tidy::object_kinds(doc);
    let kind = |&o: &u16| if o == 0 { None } else { objects.get(o as usize).copied() };
    let object = doc.full_layer(Layer::Object).iter().map(kind).collect();
    Values { land, object, water: (0..grid.len()).map(|i| doc.is_water(i)).collect() }
}

fn count(doc: &Document, values: &Values, mine: impl Fn(usize) -> bool) -> [u64; Good::ALL.len()] {
    let grid = doc.grid();
    let mut goods = [0u64; Good::ALL.len()];
    let mut seen = vec![false; grid.len()];
    for i in 0..grid.len() {
        // Trees and stones stand in the way themselves, large stones block
        // the points around them as well: they belong to who comes near.
        let beside = || grid.around(i, 2).into_iter().any(&mine);
        match values.object[i] {
            Some(ObjectKind::Tree) if beside() => goods[1] += 1,
            Some(ObjectKind::Stone) if beside() => goods[2] += 1,
            _ => {}
        }
        if !mine(i) {
            continue;
        }
        goods[0] += values.land[i] as u64;
        if let Some((kind, amount)) = doc.resource(i) {
            match kind {
                Resource::Coal => goods[4] += amount as u64,
                Resource::Iron => goods[5] += amount as u64,
                Resource::Gold => goods[6] += amount as u64,
                _ => {}
            }
        }
        if grid.neighbours(i).any(|j| values.water[j]) {
            for j in grid.around(i, CAST) {
                if let (false, true, Some((Resource::Fish, n))) = (seen[j], values.water[j], doc.resource(j)) {
                    goods[3] += n as u64;
                    seen[j] = true;
                }
            }
        }
    }
    goods
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Brush;
    use crate::edit::Editor;
    use crate::grid::Symmetry;
    use crate::tools::{Amount, Tool};

    #[test]
    fn mirrored_maps_are_fair() {
        for symmetry in [Symmetry::HalfTurn, Symmetry::None] {
            let doc = Document::new(Game::S4, 0, 96, 96).unwrap();
            let mut e = Editor::new(doc);
            e.set_symmetry(symmetry).unwrap();
            let grid = *e.grid();
            let at = |x, y| grid.index(x, y).unwrap();
            let ground = |id| Tool::Ground { mix: vec![(id, 1)], grow: crate::rings::Grow::Auto };
            e.stroke(&ground(16), &Brush::round(20), at(30, 48), at(66, 48), 1).unwrap();
            e.stroke(&ground(32), &Brush::round(5), at(28, 40), at(28, 40), 2).unwrap();
            let coal = Tool::Resource(Some(Resource::Coal), Amount::Set(9));
            e.stroke(&coal, &Brush::round(9), at(28, 40), at(28, 40), 3).unwrap();
            e.place_start(0, at(30, 50)).unwrap();
            if symmetry == Symmetry::None {
                e.place_start(1, at(66, 46)).unwrap();
            }
            let f = fairness(e.doc()).unwrap();
            assert_eq!(f.starts.len(), 2);
            assert!(f.starts[0].goods[0] > 500 && f.starts[0].goods[4] > 0, "{f:?}");
            if symmetry == Symmetry::None {
                // only one of them has coal
                assert_eq!(f.starts[1].goods[4], 0);
                assert!(f.score < 90, "{f:?}");
            } else {
                assert_eq!(f.starts[0].goods, f.starts[1].goods);
                assert_eq!(f.score, 100);
            }
        }
    }

    #[test]
    fn needs_two_starts() {
        assert_eq!(fairness(&Document::new(Game::S2, 0, 32, 32).unwrap()), None);
    }
}
