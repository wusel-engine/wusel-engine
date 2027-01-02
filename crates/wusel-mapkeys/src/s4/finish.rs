// SPDX-License-Identifier: GPL-3.0-or-later

//! Ores and fish, mirrors, the last touches on heights and starts, light, and
//! all objects.

use super::blob::{Paint, Sheet};
use super::land::snow_line;
use super::layout::{Cell, DESERT, EDGE, LAND, Layout, START, STONES, WOOD};
use super::parts::Orbits;
use super::{Map, ground};
use crate::chance::Chance;
use crate::real::Real;
use std::path::Path;
use std::sync::OnceLock;

const COAL: u8 = 16;
const IRON: u8 = 32;
const GOLD: u8 = 48;
const SULPHUR: u8 = 64;
const STONE: u8 = 80;

/// Points of a vein beside a start, and tries to find a place for it.
const HOME_VEIN: usize = 16;
const TRIES: usize = 50;
/// Points around a start that are free grass.
const FREE: usize = 96;

/// Flags of a point.
pub(super) const BLOCKED: u8 = 1;
const NO_HOUSE: u8 = 0x40;
const TAKEN: u8 = 0x43;

/// Points around another, those nearer in the picture first.
pub fn round() -> &'static [Cell] {
    static ROUND: OnceLock<Vec<Cell>> = OnceLock::new();
    ROUND.get_or_init(|| {
        let mut sixth: Vec<Cell> = (1..).flat_map(|a| (0..a).map(move |b| (a, b))).take(2000).collect();
        sixth.sort_by_key(|(a, b)| (100 * a - 50 * b).pow(2) + (87 * b).pow(2));
        let all = sixth.into_iter().flat_map(|(a, b)| [(a, b), (a - b, a), (-b, a - b), (-a, -b), (b - a, -a), (b, b - a)]);
        std::iter::once((0, 0)).chain(all).collect()
    })
}

fn amount(map: &Map, kind: u8, chance: &mut Chance) -> u8 {
    let least = u32::from(map.key.minerals);
    // (with more than 16 the original gets a huge number here)
    let r = chance.draw() % 16u32.wrapping_sub(least);
    kind | (least + r) as u8
}

pub fn ores(map: &mut Map, layout: &Layout, chance: &mut Chance) {
    homes(map, layout, chance);
    others(map, chance);
}

/// Three small veins in the mountain beside each start.
pub fn homes(map: &mut Map, layout: &Layout, chance: &mut Chance) {
    let s = layout.scale;
    for c in &layout.mountains {
        for kind in [COAL, IRON, STONE] {
            let mut at = (0, 0);
            for _ in 0..TRIES {
                let mut within = |c: i32| (s * c + layout.edge + chance.below(s.cut())).cut();
                at = (within(c.0), 0);
                at.1 = within(c.1);
                if map.index(at).is_some_and(|i| map.ground[i] == ground::ROCK && map.resource[i] == 0) {
                    break;
                }
            }
            for d in &round()[..HOME_VEIN] {
                if let Some(i) = map.index((at.0 + d.0, at.1 + d.1)).filter(|i| map.ground[*i] == ground::ROCK) {
                    map.resource[i] = amount(map, kind, chance);
                }
            }
        }
    }
}

/// Veins anywhere in rock, and fish.
pub fn others(map: &mut Map, chance: &mut Chance) {
    let minerals = i32::from(map.key.minerals);
    for i in 0..map.ground.len() {
        if map.ground[i] == ground::ROCK && chance.below(250 - 10 * minerals) == 0 {
            let (kind, points) = match chance.below(20) {
                0..=6 => (COAL, 48),
                7..=11 => (IRON, 24),
                12..=14 => (GOLD, 18),
                15..=16 => (SULPHUR, 24),
                _ => (STONE, 24),
            };
            let (x, y) = (i as i32 % map.size, i as i32 / map.size);
            for d in &round()[..points] {
                let there = map.index((x + d.0, y + d.1));
                if let Some(n) = there.filter(|n| map.ground[*n] == ground::ROCK && map.resource[*n] == 0) {
                    map.resource[n] = amount(map, kind, chance);
                }
            }
        }
        if map.ground[i] < ground::SEA {
            map.resource[i] = amount(map, 0, chance);
        }
    }
}

/// Copies one half of the map to the other, for each of the mirrors.
pub fn mirror(map: &mut Map) {
    let w = map.size as usize;
    let mut copy = |from: usize, to: usize| {
        for layer in [&mut map.height, &mut map.ground, &mut map.light, &mut map.object, &mut map.flags, &mut map.resource] {
            layer[to] = layer[from];
        }
    };
    if map.key.mirror.short() {
        for y in 0..w {
            (0..y).for_each(|x| copy(y * w + x, x * w + y));
        }
    }
    if map.key.mirror.long() {
        for y in 0..w {
            (0..w - 1 - y).for_each(|x| copy(y * w + x, (w - 1 - x) * w + w - 1 - y));
        }
    }
}

/// No cliffs from one row to the next. (After the mirrors, so mirrored maps
/// are a little different at both sides.)
pub fn heights(map: &mut Map) {
    let w = map.size as usize;
    let snow = snow_line(map);
    for y in 1..w {
        for x in 1..w - 1 {
            let i = y * w + x;
            let (a, b) = (i32::from(map.height[i - w - 1]), i32::from(map.height[i - w]));
            let (low, high) = (a.min(b), a.max(b));
            let mut h = i32::from(map.height[i]);
            if h > low + 5 {
                h = low + 5;
                snow_or_not(map, i, h, snow);
            }
            if h < high - 7 {
                snow_or_not(map, i, high - 7, snow);
            }
        }
    }
}

fn snow_or_not(map: &mut Map, i: usize, height: i32, snow: i32) {
    map.height[i] = height as u8;
    if height > snow && map.ground[i] == ground::ROCK {
        (map.ground[i], map.resource[i]) = (ground::SNOW, 0);
    } else if height < snow && map.ground[i] == ground::SNOW {
        map.ground[i] = ground::ROCK;
    }
}

/// Free grass where players begin.
pub fn starts(map: &mut Map) {
    for (x, y) in map.starts.clone() {
        for d in &round()[..FREE] {
            if let Some(i) = map.index((x + d.0, y + d.1)) {
                (map.ground[i], map.resource[i]) = (ground::GRASS, 0);
            }
        }
    }
}

/// How light the slopes are, and where nobody can walk.
pub fn light(map: &mut Map) {
    let w = map.size as usize;
    for i in 0..map.height.len() {
        let above = i32::from(map.height[i.checked_sub(w).unwrap_or(i)]);
        let below = i32::from(map.height.get(i + w).copied().unwrap_or(map.height[i]));
        map.light[i] = (8 + ((above - below) >> 1)) as u8 & 15;
        if matches!(map.ground[i], 0..=8 | 80 | 81 | 128 | 129) {
            map.flags[i] |= BLOCKED;
        }
    }
}

/// How much room each kind of object needs: circles nobody can walk through,
/// and more of them where nothing can be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sizes(Vec<(u8, u8)>);

impl Sizes {
    /// From the game's own table.
    pub fn read(game: &Path) -> wusel_formats::Result<Sizes> {
        let all = wusel_formats::gamedata::GameData::load(&game.join("GameData"), false)?;
        let mut sizes = vec![(0, 0); 256];
        for o in all.objects.values() {
            if let Some(s) = usize::try_from(o.id).ok().and_then(|id| sizes.get_mut(id)) {
                *s = (o.blocking.clamp(0, 15) as u8, o.building.clamp(0, 15) as u8);
            }
        }
        Ok(Sizes(sizes))
    }

    /// For tests without the game: the same for all objects.
    pub fn all(blocking: u8, building: u8) -> Sizes {
        Sizes(vec![(blocking, building); 256])
    }
}

/// Steps between two points.
pub fn distance((ax, ay): Cell, (bx, by): Cell) -> i32 {
    let (x, y) = (ax - bx, ay - by);
    if (x < 0) == (y < 0) { x.abs().max(y.abs()) } else { x.abs() + y.abs() }
}

/// Points at the distance `d`.
fn circles() -> &'static [Vec<Cell>] {
    static CIRCLES: OnceLock<Vec<Vec<Cell>>> = OnceLock::new();
    CIRCLES.get_or_init(|| {
        let mut out = vec![Vec::new(); 31];
        for (x, y) in (-30..=30i32).flat_map(|y| (-30..=30i32).map(move |x| (x, y))) {
            let d = distance((x, y), (0, 0));
            if let Some(c) = out.get_mut(d as usize) {
                c.push((x, y));
            }
        }
        out
    })
}

/// A group of objects: one of `kinds` from `first` on, on one of `n` points.
struct Group<'a> {
    map: &'a mut Map,
    /// Those of our own parts: what is drawn in one of them is in all.
    orbits: Option<&'a Orbits>,
    sizes: &'a Sizes,
    first: u8,
    kinds: i32,
    n: i32,
    ground: u8,
}

impl Paint for Group<'_> {
    fn fill(&mut self, i: usize, (x, y): Cell, chance: &mut Chance) {
        if chance.below(self.n) != 0 {
            return;
        }
        if let Some(orbits) = self.orbits {
            self.in_all_parts(orbits, i, (x, y), chance);
            return;
        }
        // (in line with a start, not only near it: that is how it is)
        if self.map.starts.iter().any(|s| (x - s.0).abs() < 7 || (y - s.1).abs() < 7) {
            return;
        }
        if self.map.ground[i] & 0xF0 != self.ground {
            return;
        }
        let kind = self.first + chance.below(self.kinds) as u8;
        let far = self.map.size - 1;
        let mirror = self.map.key.mirror;
        self.place((x, y), kind);
        if mirror.short() {
            self.place((y, x), kind);
        }
        if mirror.long() {
            self.place((far - y, far - x), kind);
        }
        if mirror.short() && mirror.long() {
            self.place((far - x, far - y), kind);
        }
    }
}

impl Group<'_> {
    fn in_all_parts(&mut self, orbits: &Orbits, i: usize, at: Cell, chance: &mut Chance) {
        if !orbits.is_home(i) || self.map.ground[i] & 0xF0 != self.ground || orbits.near_a_start(at) {
            return;
        }
        let kind = self.first + chance.below(self.kinds) as u8;
        let (blocking, building) = self.sizes.0[usize::from(kind)];
        let all = orbits.images(at);
        // everywhere or nowhere, also where the parts meet
        let apart = all.iter().skip(1).all(|c| distance(at, *c) >= 2 * i32::from(blocking + building));
        if apart && all.iter().all(|c| self.room(*c, kind).is_some()) {
            all.into_iter().for_each(|c| self.place(c, kind));
        }
    }

    fn place(&mut self, at: Cell, kind: u8) {
        if let Some((inner, outer)) = self.room(at, kind) {
            if let Some(i) = self.map.index(at) {
                self.map.object[i] = kind;
            }
            inner.into_iter().for_each(|i| self.map.flags[i] |= BLOCKED | NO_HOUSE);
            outer.into_iter().for_each(|i| self.map.flags[i] |= NO_HOUSE);
        }
    }

    /// The points that an object needs: where nobody can walk, and where only nobody can build.
    fn room(&self, (x, y): Cell, kind: u8) -> Option<(Vec<usize>, Vec<usize>)> {
        let (blocking, building) = self.sizes.0[usize::from(kind)];
        let (blocking, all) = (usize::from(blocking), usize::from(blocking + building));
        let there = |d: &Cell| self.map.index((x + d.0, y + d.1));
        let bare = |i: usize| self.map.flags[i] & TAKEN == 0;
        let free = |i: usize| bare(i) && self.map.object[i] == 0;
        let circles = circles();
        let inner = || circles[..blocking.max(1)].iter().flatten();
        let outer = || circles[blocking..all].iter().flatten();
        if !inner().all(|d| there(d).is_some_and(free)) || !outer().all(|d| there(d).is_some_and(bare)) {
            return None;
        }
        let points = |of: &mut dyn Iterator<Item = &Cell>| of.filter_map(there).collect::<Vec<_>>();
        Some((points(&mut circles[..blocking].iter().flatten()), points(&mut outer())))
    }
}

pub fn objects(map: &mut Map, layout: &Layout, sheet: &mut Sheet, sizes: &Sizes, orbits: Option<&Orbits>) {
    let s = layout.scale;
    for (c, v) in layout.all() {
        let from = layout.corner(c);
        let to = ((Real::from(from.0) + s).cut(), (Real::from(from.1) + s).cut());
        let mut group = |sheet: &mut Sheet, first: u8, kinds: i32, n: i32, ground: u8| {
            sheet.blob(from, to, &mut Group { map, orbits, sizes, first, kinds, n, ground });
        };
        let (grass, desert) = (ground::GRASS, ground::DESERT);
        if v == WOOD {
            let n = 40 - sheet.chance.below(25);
            group(sheet, 1, 10, n, grass);
            group(sheet, 174, 4, 60, grass);
            group(sheet, 181, 3, 95, grass);
        }
        if v == STONES {
            group(sheet, 124, 11, 10, grass);
        }
        if matches!(v, LAND | WOOD | START | STONES | EDGE) {
            group(sheet, 76, 10, 20, grass);
            group(sheet, 43, 7, 95, grass);
        }
        if v == LAND && sheet.chance.below(10) == 0 {
            group(sheet, 184, 5, 20, grass);
        }
        if matches!(v, LAND | WOOD | STONES) && sheet.chance.below(20) == 0 {
            group(sheet, 56, 20, 98, grass);
        }
        if v == DESERT {
            group(sheet, 52, 2, 400, desert);
            group(sheet, 120, 3, 100, desert);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_and_round() {
        let all = round();
        assert_eq!(all[..7], [(0, 0), (1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)]);
        let mut first: Vec<Cell> = all[..1000].to_vec();
        first.sort_unstable();
        first.dedup();
        assert_eq!(first.len(), 1000, "no point twice");
        let circles = circles();
        assert_eq!((circles[0].len(), circles[1].len(), circles[4].len(), circles[30].len()), (1, 6, 24, 180));
    }
}
