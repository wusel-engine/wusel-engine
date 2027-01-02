// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of equal parts that the original does not have: three, six, crosses,
//! and two halves turned instead of mirrored.
//!
//! One part is planned, and drawn with the pieces of the original's
//! generator. Then each point and its images in the other parts become the
//! same: land wherever one of them is, and as high as the highest. So nothing
//! has a seam where the parts meet. Everything after that is done to a point
//! and to its images at once.

use super::blob::Sheet;
use super::finish::{self, Sizes, distance};
use super::land;
use super::layout::{Cell, DESERT, EDGE, LAND, Layout, MOUNTAIN, SEA, START, STONES, WOOD};
use super::water;
use super::{Map, WAYS, ground};
use crate::chance::Chance;
use crate::key::{Key, Mirror};
use crate::real::Real;

/// What becomes of a point seen from the middle: `(a·x + b·y, c·x + d·y)`.
type Way = [i32; 4];

const SAME: Way = [1, 0, 0, 1];
/// A sixth clockwise.
const SIXTH: Way = [1, -1, 1, 0];
/// Left and right change places.
const SIDEWAYS: Way = [-1, 1, 0, 1];
/// At the line that leads to the right and a little down.
const LEANING: Way = [1, 0, 1, -1];

/// Points between a hexagon of land and its border, as far as land is planned.
const ROOM: i32 = 32;
/// Nearer to the border there is never any land.
const ALWAYS_SEA: i32 = 12;
/// So much higher than its neighbour a point can be.
const STEEP: u8 = 5;
/// So far from a start objects begin.
const NEAR: i32 = 8;

/// So often places for the starts are drawn; the best ones count.
const DRAWS: usize = 16;

/// The first, then the second.
fn after(second: Way, first: Way) -> Way {
    let ([a, b, c, d], [e, f, g, h]) = (second, first);
    [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h]
}

/// Which points are the same.
pub struct Parts {
    size: i32,
    /// Of the map, in halves of points.
    middle: i32,
    /// From the first part to each of them, clockwise.
    ways: Vec<Way>,
    /// Where the first part lies, seen from the middle.
    toward: Cell,
    /// Only a hexagon around the middle can be turned by a sixth or a third.
    hexagon: bool,
}

impl Parts {
    /// `None` for the maps of the original.
    pub fn of(key: &Key) -> Option<Parts> {
        // (so many sixths from one turned part to the next, each with its mirror image)
        let (sixths, image, toward) = match key.mirror {
            Mirror::None | Mirror::Short | Mirror::Long | Mirror::Both => return None,
            Mirror::HalfTurn => (3, None, (-1, 1)),
            Mirror::Cross => (3, Some(SIDEWAYS), (4, 3)),
            // (not the part with the pointed corner: blobs are longest toward it, and the coast would be all teeth)
            Mirror::Aslant => (3, Some(LEANING), (3, 4)),
            Mirror::ThirdTurns => (2, None, (1, 1)),
            Mirror::SixthTurns => (1, None, (1, 1)),
            Mirror::SixthMirrors => (2, Some(SIDEWAYS), (1, 1)),
        };
        let mut ways = Vec::new();
        let mut turned = SAME;
        for _ in 0..6 / sixths {
            ways.push(turned);
            ways.extend(image.map(|image| after(turned, image)));
            turned = (0..sixths).fold(turned, |way, _| after(SIXTH, way));
        }
        let size = i32::from(key.size);
        let hexagon = key.mirror != Mirror::HalfTurn;
        Some(Parts { size, middle: if hexagon { size } else { size - 1 }, ways, toward, hexagon })
    }

    /// Steps to the border of what the parts share; below 0 outside of it.
    fn depth(&self, (x, y): Cell) -> i32 {
        if self.hexagon {
            self.size / 2 - 1 - distance((x, y), (self.middle / 2, self.middle / 2))
        } else {
            x.min(y).min(self.size - 1 - x).min(self.size - 1 - y)
        }
    }

    fn image(&self, [a, b, c, d]: Way, (x, y): Cell) -> Cell {
        let (x, y) = (2 * x - self.middle, 2 * y - self.middle);
        ((a * x + b * y + self.middle) / 2, (c * x + d * y + self.middle) / 2)
    }

    /// The point itself and those that are the same, each once.
    pub fn images(&self, c: Cell) -> Vec<Cell> {
        let mut all = vec![c];
        if self.depth(c) >= 0 {
            for way in &self.ways[1..] {
                let image = self.image(*way, c);
                if !all.contains(&image) {
                    all.push(image);
                }
            }
        }
        all
    }

    /// The one of them that lies in the first part.
    fn home(&self, c: Cell) -> Cell {
        if self.depth(c) < 0 {
            return c;
        }
        let (a, b) = self.toward;
        let along = |(x, y): Cell| {
            let (x, y) = (2 * x - self.middle, 2 * y - self.middle);
            2 * a * x + 2 * b * y - a * y - b * x
        };
        self.ways.iter().map(|way| self.image(*way, c)).max_by_key(|c| (along(*c), *c)).unwrap_or(c)
    }
}

/// What goes where in the first part.
pub struct Plan {
    pub parts: Parts,
    pub layout: Layout,
    /// Cells of the first part.
    cells: Vec<Cell>,
    /// Points in the first part where somebody can begin.
    starts: Vec<Cell>,
}

/// The middle of a cell on the map.
fn middle(layout: &Layout, c: Cell) -> Cell {
    let (x, y) = layout.corner(c);
    let half = (layout.scale / 2).cut();
    (x + half, y + half)
}

/// The four cells that meet where somebody begins.
fn four((x, y): Cell) -> [Cell; 4] {
    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
}

impl Plan {
    pub fn of(key: &Key) -> Option<Plan> {
        let parts = Parts::of(key)?;
        let chance = &mut Chance::new(key.seed);
        let size = i32::from(key.size);
        let edge = if parts.hexagon { ROOM } else { super::MARGIN };
        let n = Layout::row(size);
        let layout = Layout {
            n,
            cells: vec![SEA; (n * n) as usize],
            scale: Real::from(size - 2 * edge) / n,
            edge,
            starts: Vec::new(),
            mountains: Vec::new(),
            land: i32::from(key.land) + 9,
        };
        let room = edge + (layout.scale / 2).cut() - 1;
        let is_there = |c: &Cell| {
            let c = middle(&layout, *c);
            parts.depth(c) >= room && parts.home(c) == c
        };
        let cells = layout.all().map(|c| c.0).filter(is_there).collect();
        let mut plan = Plan { parts, layout, cells, starts: Vec::new() };
        let of_each = usize::from(key.players) / plan.parts.ways.len();
        let begin = plan.begin(of_each.max(1), chance);
        plan.land(&begin, chance);
        plan.mountains(&begin, chance);
        plan.rest(&begin, chance);
        plan.edges();
        Some(plan)
    }

    /// Places for so many starts, far from each other, from all images and from the coast. Gives
    /// the first of the four cells that meet at each.
    fn begin(&mut self, count: usize, chance: &mut Chance) -> Vec<Cell> {
        let (layout, parts) = (&self.layout, &self.parts);
        let all = layout.all().map(|(c, _)| (c, layout.corner((c.0 + 1, c.1 + 1))));
        let all = all.filter(|(c, at)| c.0 + 1 < layout.n && c.1 + 1 < layout.n && parts.depth(*at) >= layout.edge && parts.home(*at) == *at);
        // (one of the four cells may lie beyond the line to the next part: small ones have little room)
        let known = |c: Cell| four(c).iter().filter(|c| self.cells.contains(c)).count();
        let all: Vec<(usize, Cell, Cell)> = all.map(|(c, at)| (known(c), c, at)).collect();
        let most = all.iter().map(|a| a.0).max().unwrap_or(0).min(3);
        let all: Vec<(Cell, Cell)> = all.into_iter().filter(|a| a.0 >= most).map(|a| (a.1, a.2)).collect();
        if all.is_empty() {
            return Vec::new();
        }
        let between = |a: Cell, b: Cell| parts.images(b).into_iter().map(|c| distance(a, c)).min().unwrap_or(0);
        // (where the parts meet images fall together)
        let alone = |at: Cell| {
            let images = parts.images(at);
            let near = images.iter().skip(1).map(|c| distance(at, *c)).min().unwrap_or(0);
            if images.len() < parts.ways.len() { 0 } else { near.min(3 * (parts.depth(at) - layout.edge)) }
        };
        let mut best: (i32, Vec<(Cell, Cell)>) = (-1, Vec::new());
        for _ in 0..DRAWS {
            let first = all[chance.below(all.len() as i32) as usize];
            let (mut worst, mut list) = (alone(first.1), vec![first]);
            while list.len() < count {
                let free = |at: Cell| list.iter().map(|s| between(at, s.1)).fold(alone(at), i32::min);
                let Some((least, next)) = all.iter().map(|a| (free(a.1), *a)).max() else { break };
                worst = worst.min(least);
                list.push(next);
            }
            if worst > best.0 {
                best = (worst, list);
            }
        }
        for (c, at) in &best.1 {
            self.starts.push(*at);
            four(*c).into_iter().for_each(|c| self.layout.set(c, START));
        }
        best.1.into_iter().map(|s| s.0).collect()
    }

    /// Any cell of the first part with this in it.
    fn any(&self, kind: u8, chance: &mut Chance) -> Option<Cell> {
        let all: Vec<Cell> = self.cells.iter().copied().filter(|c| self.layout.get(*c) == kind).collect();
        all.get(chance.below(all.len() as i32) as usize).copied()
    }

    fn count(&self, kind: u8) -> i32 {
        self.cells.iter().filter(|c| self.layout.get(**c) == kind).count() as i32
    }

    /// Who begins in the same part begins on the same land: one of them alone on a small island would
    /// not have the same as the others. Gives the number of new cells.
    fn bridges(&mut self, begin: &[Cell]) -> i32 {
        let Some((first, others)) = begin.split_first() else { return 0 };
        let mut made = 0;
        for other in others {
            // each cell with the one before it, those near the first start first
            let mut found: Vec<(Cell, Option<usize>)> = four(*first).into_iter().filter(|c| self.cells.contains(c)).map(|c| (c, None)).collect();
            let mut next = 0;
            while let Some(&(c, before)) = found.get(next) {
                if four(*other).contains(&c) {
                    let mut way = before;
                    while let Some((c, before)) = way.map(|at| found[at]) {
                        if self.layout.get(c) == SEA {
                            self.layout.set(c, LAND);
                            made += 1;
                        }
                        way = before;
                    }
                    break;
                }
                for c in [(1, 0), (0, 1), (-1, 0), (0, -1)].map(|d| (c.0 + d.0, c.1 + d.1)) {
                    if self.cells.contains(&c) && !found.iter().any(|f| f.0 == c) {
                        found.push((c, Some(next)));
                    }
                }
                next += 1;
            }
        }
        made
    }

    /// Four cells at once, as in the original.
    fn land(&mut self, begin: &[Cell], chance: &mut Chance) {
        let most = self.cells.len() as i32 * self.layout.land / 100 - self.count(START);
        let mut made = self.bridges(begin);
        while made < most {
            let Some((x, y)) = self.any(SEA, chance) else { return };
            for c in four((x / 2 * 2, y / 2 * 2)) {
                if made < most && self.cells.contains(&c) && self.layout.get(c) == SEA {
                    self.layout.set(c, LAND);
                    made += 1;
                }
            }
        }
    }

    /// Cells of the first part but for the starts, those near this point first.
    fn around(&self, at: Cell) -> Vec<(i32, Cell)> {
        let others = self.cells.iter().filter(|c| self.layout.get(**c) != START);
        let mut all: Vec<(i32, Cell)> = others.map(|c| (distance(middle(&self.layout, *c), at), *c)).collect();
        all.sort_unstable();
        all
    }

    /// Some anywhere, and one beside every start.
    fn mountains(&mut self, begin: &[Cell], chance: &mut Chance) {
        for _ in 0..(Real::PART * self.count(LAND)).cut() {
            let Some((x, y)) = self.any(LAND, chance) else { break };
            self.layout.set((x, y), MOUNTAIN);
            let next = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)];
            if let Some(c) = next.into_iter().find(|c| self.cells.contains(c) && self.layout.get(*c) == LAND) {
                self.layout.set(c, MOUNTAIN);
            }
        }
        let far = self.layout.scale.cut() * 5 / 2;
        for (n, (x, y)) in begin.iter().enumerate() {
            let all = self.around(self.starts[n]);
            let there = all.iter().find(|(d, c)| *d <= far && self.layout.get(*c) == MOUNTAIN).map(|a| a.1);
            let beside: Vec<Cell> = all.iter().map(|a| a.1).filter(|c| (x - 1..=x + 2).contains(&c.0) && (y - 1..=y + 2).contains(&c.1)).collect();
            let new = beside.get(chance.below(beside.len() as i32) as usize).or(all.first().map(|a| &a.1)).copied();
            if let Some(c) = there.or(new) {
                self.layout.set(c, MOUNTAIN);
                self.layout.mountains.push(c);
            }
        }
    }

    /// Woods, stones and deserts: as many as in the original, and some of each near every start.
    fn rest(&mut self, begin: &[Cell], chance: &mut Chance) {
        let count = self.count(LAND);
        let kinds = [(WOOD, (Real::HALF * count).cut()), (STONES, (Real::PART * count).cut() + 1)];
        for (kind, most) in kinds {
            for _ in 0..most {
                if let Some(c) = self.any(LAND, chance) {
                    self.layout.set(c, kind);
                }
            }
        }
        let far = self.layout.scale.cut() * 3;
        for (n, c) in begin.iter().enumerate() {
            let (wood, stones) = (chance.below(4), 1 + chance.below(3));
            self.layout.set(four(*c)[wood as usize], WOOD);
            self.layout.set(four(*c)[((wood + stones) % 4) as usize], STONES);
            // (not the last meadow of a small part)
            let all = self.around(self.starts[n]);
            if let Some((_, c)) = all.into_iter().find(|(d, c)| *d <= far && self.layout.get(*c) == LAND).filter(|_| self.count(LAND) > 2) {
                self.layout.set(c, DESERT);
            }
        }
    }

    /// The cells right behind the first part: land where there is some in the part they belong to,
    /// so that it goes on where the parts meet.
    fn edges(&mut self) {
        let room = self.layout.edge + (self.layout.scale / 2).cut() - 1;
        for (c, kind) in self.layout.all() {
            let beside = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (c.0 + dx, c.1 + dy))).any(|c| self.cells.contains(&c));
            let at = middle(&self.layout, c);
            if kind != SEA || !beside || self.cells.contains(&c) || self.parts.depth(at) < room {
                continue;
            }
            if self.kind_at(at) != SEA {
                self.layout.set(c, EDGE);
            }
        }
    }

    /// What is planned for a point of the map.
    pub fn kind_at(&self, at: Cell) -> u8 {
        let room = self.layout.edge;
        if self.parts.depth(at) < room {
            return SEA;
        }
        let home = self.parts.home(at);
        let near = self.cells.iter().min_by_key(|c| (distance(middle(&self.layout, **c), home), **c));
        near.map_or(SEA, |c| self.layout.get(*c))
    }

    /// Where everybody begins, part by part around the middle.
    pub fn players(&self, players: u8) -> Vec<Cell> {
        // (with fewer players than parts the empty ones lie evenly between them)
        let every = (self.parts.ways.len() / usize::from(players.max(1))).max(1);
        let of_part = |way: &Way| self.starts.iter().map(|s| self.parts.image(*way, *s)).collect::<Vec<_>>();
        self.parts.ways.iter().step_by(every).flat_map(of_part).collect()
    }
}

/// The points that are the same, for every point of a map.
pub struct Orbits {
    parts: Parts,
    /// The number of the one that lies in the first part.
    home: Vec<u32>,
    /// The starts of all parts, also of those where nobody begins.
    starts: Vec<Cell>,
}

impl Orbits {
    /// `None` for the maps of the original.
    pub fn of(key: &Key) -> Option<Orbits> {
        Some(Orbits::new(Parts::of(key)?, &[]))
    }

    fn new(parts: Parts, starts: &[Cell]) -> Orbits {
        let w = parts.size;
        let home = (0..w * w).map(|i| parts.home((i % w, i / w))).map(|(x, y)| (y * w + x) as u32).collect();
        let starts = starts.iter().flat_map(|s| parts.images(*s)).collect();
        Orbits { parts, home, starts }
    }

    pub fn is_home(&self, i: usize) -> bool {
        self.home[i] as usize == i
    }

    pub fn images(&self, c: Cell) -> Vec<Cell> {
        self.parts.images(c)
    }

    pub fn near_a_start(&self, c: Cell) -> bool {
        self.starts.iter().any(|s| distance(*s, c) < NEAR)
    }

    fn at(&self, i: usize) -> Cell {
        (i as i32 % self.parts.size, i as i32 / self.parts.size)
    }

    fn index(&self, (x, y): Cell) -> usize {
        (y * self.parts.size + x) as usize
    }

    /// Does this to each point of the first part (and to those outside of all parts), with the
    /// numbers of all points that are the same.
    fn each(&self, mut f: impl FnMut(&[usize])) {
        for i in (0..self.home.len()).filter(|i| self.is_home(*i)) {
            let all: Vec<usize> = self.images(self.at(i)).into_iter().map(|c| self.index(c)).collect();
            f(&all);
        }
    }

    /// What has been drawn in one part is in all.
    fn join(&self, map: &mut Map) {
        let rank = |g: u8| match g {
            ground::SEA => 0,
            ground::GRASS => 1,
            ground::DRY => 2,
            ground::DESERT => 3,
            ground::ROCK => 4,
            _ => 5,
        };
        self.each(|all| {
            let (mut high, mut what) = (0, ground::SEA);
            if self.parts.depth(self.at(all[0])) >= ALWAYS_SEA {
                high = all.iter().map(|i| map.height[*i]).max().unwrap_or(0);
                what = all.iter().map(|i| map.ground[*i]).max_by_key(|g| rank(*g)).unwrap_or(what);
            }
            for i in all {
                (map.height[*i], map.ground[*i]) = (high, what);
            }
        });
    }

    /// What is different from before in one part becomes so in all.
    pub fn changes(&self, map: &mut Map, before: &Map) {
        self.each(|all| {
            let new = all.iter().filter(|i| map.ground[**i] != before.ground[**i]).map(|i| (map.ground[*i], map.resource[*i], map.object[*i]));
            if let Some(new) = new.max() {
                for i in all {
                    (map.ground[*i], map.resource[*i], map.object[*i]) = new;
                }
            }
        });
    }

    /// The same as [`land::ragged`], equally wide in all parts.
    fn ragged(&self, map: &mut Map, chance: &mut Chance, a: u8, b: u8, c: u8) {
        let before = map.ground.clone();
        let is = |(x, y): Cell, kind: u8| before[self.index((x, y))] == kind;
        for i in (0..before.len()).filter(|i| before[*i] == a && self.is_home(*i)) {
            let at = self.at(i);
            // (as far as it can reach all points are in a part)
            if self.parts.depth(at) < 4 || !WAYS.iter().any(|d| is((at.0 + d.0, at.1 + d.1), b)) {
                continue;
            }
            let wide = 1 + chance.below(4);
            for (x, y) in self.images(at) {
                for (dx, dy) in WAYS.into_iter().filter(|d| is((x + d.0, y + d.1), b)) {
                    for to in (0..wide).map(|k| (x - k * dx, y - k * dy)).filter(|to| is(*to, a)) {
                        map.ground[self.index(to)] = c;
                    }
                }
            }
        }
    }
}

/// No cliffs: every point is at most [`STEEP`] higher than each of its neighbours.
fn heights(map: &mut Map) {
    let (w, all) = (map.size, map.height.len());
    // (there and back, and both times from the three neighbours that are finished)
    let mut lower = |i: usize, ways: [Cell; 3]| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        for (dx, dy) in ways {
            if let Some(n) = map.index((x + dx, y + dy)) {
                map.height[i] = map.height[i].min(map.height[n].saturating_add(STEEP));
            }
        }
    };
    (0..all).for_each(|i| lower(i, [(-1, -1), (0, -1), (-1, 0)]));
    (0..all).rev().for_each(|i| lower(i, [(1, 1), (0, 1), (1, 0)]));
}

/// Snow lies high enough and not at the edge of the rock.
fn snow(map: &mut Map) {
    let line = land::snow_line(map);
    let w = map.size as usize;
    let rock: Vec<usize> = (0..map.ground.len()).filter(|i| matches!(map.ground[*i], ground::ROCK | ground::SNOW)).collect();
    let mut inner = vec![false; map.ground.len()];
    rock.iter().for_each(|i| inner[*i] = true);
    for _ in 0..3 {
        // (the border of the map is sea)
        let outer: Vec<usize> = rock.iter().copied().filter(|i| [i + 1, i - 1, i - w, i + w, i + w + 1, i - w - 1].iter().any(|n| !inner[*n])).collect();
        outer.into_iter().for_each(|i| inner[i] = false);
    }
    for i in rock {
        map.ground[i] = if inner[i] && i32::from(map.height[i]) >= line { ground::SNOW } else { ground::ROCK };
    }
}

/// A river from every start, and as many others as in the original.
fn rivers(map: &mut Map, plan: &Plan, orbits: &Orbits, chance: &mut Chance) {
    let before = map.clone();
    for from in &plan.starts {
        if let Some(end) = water::shore(map, *from) {
            water::river(map, *from, end, chance);
        }
    }
    let layout = &plan.layout;
    let free: Vec<Cell> = plan.cells.iter().copied().filter(|c| matches!(layout.get(*c), LAND | WOOD | STONES)).collect();
    let others = map.size / (150 - layout.land) / plan.parts.ways.len() as i32 - plan.starts.len() as i32;
    for _ in 0..others {
        // (one that is not far from the coast)
        let mut best: Option<(i32, Cell, Cell)> = None;
        for _ in 0..4 {
            let Some(c) = free.get(chance.below(free.len() as i32) as usize) else { continue };
            let from = middle(layout, *c);
            let way = water::shore(map, from).map(|end| (distance(from, end), from, end));
            best = best.into_iter().chain(way).min();
        }
        if let Some((_, from, end)) = best {
            water::river(map, from, end, chance);
        }
    }
    orbits.changes(map, &before);
}

/// Free grass where somebody begins or could begin.
fn starts(map: &mut Map, orbits: &Orbits) {
    for (x, y) in &orbits.starts {
        for (dx, dy) in (-6..=6).flat_map(|dx| (-6..=6).map(move |dy| (dx, dy))).filter(|(a, b)| a * a - a * b + b * b <= 25) {
            if let Some(i) = map.index((x + dx, y + dy)) {
                (map.ground[i], map.resource[i]) = (ground::GRASS, 0);
            }
        }
    }
}

/// Makes the map of a key with parts that are only ours.
pub fn generate(key: &Key, sizes: &Sizes) -> Map {
    let mut map = Map::empty(key);
    let (Some(plan), Some(parts)) = (Plan::of(key), Parts::of(key)) else { return map };
    let orbits = Orbits::new(parts, &plan.starts);
    let layout = &plan.layout;
    map.starts = plan.players(key.players);
    let mut sheet = Sheet::new(map.size, layout.edge, Chance::new(key.seed));
    land::land(&mut map, layout, &mut sheet);
    land::mountains(&mut map, layout, &mut sheet);
    land::deserts(&mut map, layout, &mut sheet);
    orbits.join(&mut map);
    heights(&mut map);
    snow(&mut map);
    land::border(&mut map, ground::ROCK, ground::SEA, ground::GRASS);
    land::borders(&mut map, &mut |map, a, b, c| orbits.ragged(map, &mut sheet.chance, a, b, c));
    rivers(&mut map, &plan, &orbits, &mut sheet.chance);
    finish::homes(&mut map, layout, &mut sheet.chance);
    orbits.each(|all| {
        let most = all.iter().map(|i| map.resource[*i]).max().unwrap_or(0);
        all.iter().for_each(|i| map.resource[*i] = most);
    });
    finish::others(&mut map, &mut sheet.chance);
    orbits.each(|all| all.iter().for_each(|i| map.resource[*i] = map.resource[all[0]]));
    land::late_borders(&mut map, &mut |map, a, b, c| orbits.ragged(map, &mut sheet.chance, a, b, c));
    starts(&mut map, &orbits);
    finish::light(&mut map);
    finish::objects(&mut map, layout, &mut sheet, sizes, Some(&orbits));
    map
}

/// The equal parts of a map, as somebody sees them: each point belongs to the
/// part whose start is nearest. Where the parts are mirror images, that is the
/// side of the mirror it lies on.
pub struct Fields {
    size: u16,
    /// With the number of the part.
    starts: Vec<(Cell, u8)>,
}

impl Fields {
    /// `None` for the maps of the original, whose pictures stay as they are.
    pub fn of(key: &Key) -> Option<Fields> {
        let plan = Plan::of(key)?;
        let mut starts = Vec::new();
        for (n, way) in plan.parts.ways.iter().enumerate() {
            starts.extend(plan.starts.iter().map(|s| (plan.parts.image(*way, *s), n as u8)));
        }
        Some(Fields { size: key.size, starts })
    }

    /// Points in a row of the map, and rows.
    pub fn size(&self) -> u16 {
        self.size
    }

    /// The number of the part this point lies in.
    pub fn at(&self, (x, y): Cell) -> u8 {
        // (as far as it looks on the map, not in steps: two starts can be equally many away)
        let way = |(sx, sy): Cell| (x - sx).pow(2) + (y - sy).pow(2) - (x - sx) * (y - sy);
        self.starts.iter().min_by_key(|(s, n)| (way(*s), *n)).map_or(0, |s| s.1)
    }
}
