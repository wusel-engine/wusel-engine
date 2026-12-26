// SPDX-License-Identifier: GPL-3.0-or-later

//! The map while it is being made: the same for all games. What the numbers
//! of the terrains are is only decided when the document is written.

use crate::Note;
use crate::game::{Rules, rules};
use crate::guide::Guide;
use crate::hill::Hill;
use crate::space::{FAR, Same, Space};
use wusel_map::doc::{Game, Resource};
use wusel_map::names::{ObjectKind, object_kind};

/// What kind of ground a point has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Class {
    Sea,
    River,
    /// Settlers III and IV: sand between grass and water.
    Beach,
    Grass,
    Dry,
    Desert,
    Mud,
    Swamp,
    Mountain,
    Snow,
    Lava,
}

impl Class {
    pub const ALL: [Class; 11] = [
        Class::Sea, Class::River, Class::Beach, Class::Grass, Class::Dry, Class::Desert, Class::Mud, Class::Swamp,
        Class::Mountain, Class::Snow, Class::Lava,
    ];

    pub fn is_water(self) -> bool {
        matches!(self, Class::Sea | Class::River)
    }

    /// Part of a mountain, whatever is on top.
    pub fn is_high(self) -> bool {
        matches!(self, Class::Mountain | Class::Snow | Class::Lava)
    }

    /// Ground other than grass, with a border of grass around it.
    pub fn is_special(self) -> bool {
        !matches!(self, Class::Sea | Class::River | Class::Beach | Class::Grass)
    }

    /// The region it belongs to: all of a mountain is one.
    fn region(self) -> Class {
        if self.is_high() { Class::Mountain } else { self }
    }
}

/// A place laid out near a start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Mountain,
    Wood,
    Stones,
}

/// Farther than any border is looked for.
pub const NO_BORDER: u8 = 41;

pub struct Plan {
    pub space: Space,
    pub rules: &'static Rules,
    /// Settlers II: 0 greenland, 1 wasteland, 2 winter world.
    pub landscape: u8,
    pub class: Vec<Class>,
    pub height: Vec<i16>,
    /// Names of the objects; the first one is empty.
    pub names: Vec<String>,
    /// What each of the names is.
    pub kinds: Vec<ObjectKind>,
    pub object: Vec<u16>,
    /// As in the document's layer, see [`Resource::value`].
    pub resource: Vec<u16>,
    pub animal: Vec<u8>,
    pub harbour: Vec<bool>,
    pub dark: Vec<bool>,
    /// Goods lying around: where, name, amount.
    pub things: Vec<(usize, &'static str, u16)>,

    /// Places to begin: whole groups of images, so there can be more than
    /// players.
    pub sites: Vec<usize>,
    /// By site: which ones belong on one land (the same number).
    pub lands: Vec<u8>,
    /// By player.
    pub starts: Vec<usize>,
    pub teams: Vec<u8>,
    /// By point: the nearest site, the distance to it and to the next one, in
    /// sixteenths of a step.
    pub nearest: Vec<u8>,
    pub first_distance: Vec<i32>,
    pub second_distance: Vec<i32>,
    /// By point: steps to the border with a start that is no friend (up to
    /// 40), and which start is here and there.
    pub border: Vec<(u8, u8, u8)>,
    /// By point: steps to the border with another land (up to 40).
    pub apart: Vec<u8>,
    /// Usual distance between two sites, in steps.
    pub spacing: i32,
    pub same: Same,
    /// The style, after "original" has been decided.
    pub style: String,
    /// Shares of land and the like found by the steps, for later ones.
    pub spots: Vec<(Spot, usize)>,
    /// What lies in the middle: centres and radius in steps.
    pub middle: Option<(Vec<usize>, i32)>,
    /// The same if it is a hill to fight for.
    pub hill: Option<Hill>,
    /// From the source to the mouth.
    pub rivers: Vec<Vec<u32>>,
    pub notes: Vec<Note>,
    /// The sketch the steps follow, if there is one.
    pub guide: Option<Guide>,
    /// Points the steps may change; empty = all.
    pub area: Vec<bool>,
}

impl Plan {
    pub fn new(space: Space, landscape: u8) -> Self {
        let n = space.len();
        Plan {
            rules: rules(space.game),
            landscape,
            class: vec![Class::Sea; n],
            height: vec![0; n],
            names: vec![String::new()],
            kinds: vec![ObjectKind::Other],
            object: vec![0; n],
            resource: vec![0; n],
            animal: vec![0; n],
            harbour: vec![false; n],
            dark: vec![false; n],
            things: Vec::new(),
            sites: Vec::new(),
            lands: Vec::new(),
            starts: Vec::new(),
            teams: Vec::new(),
            nearest: vec![0; n],
            border: vec![(NO_BORDER, 0, 0); n],
            apart: vec![NO_BORDER; n],
            first_distance: vec![i32::MAX / 4; n],
            second_distance: vec![i32::MAX / 4; n],
            spacing: space.grid.w.min(space.grid.h),
            same: Same::default(),
            style: String::new(),
            spots: Vec::new(),
            middle: None,
            hill: None,
            rivers: Vec::new(),
            notes: Vec::new(),
            guide: None,
            area: Vec::new(),
            space,
        }
    }

    pub fn len(&self) -> usize {
        self.class.len()
    }

    pub fn game(&self) -> Game {
        self.space.game
    }

    pub fn has_triangles(&self) -> bool {
        self.game().has_triangles()
    }

    /// Whether the steps may change a point.
    pub fn may(&self, i: usize) -> bool {
        self.area.is_empty() || self.area[i]
    }

    pub fn is_land(&self, i: usize) -> bool {
        self.class[i] != Class::Sea
    }

    pub fn noise(&self, seed: u64, name: &str, width: i32, smallest: i32) -> Vec<i32> {
        self.noise_at(seed, name, width, smallest, |_| true)
    }

    /// The same, but only where it is needed.
    pub fn noise_at(&self, seed: u64, name: &str, width: i32, smallest: i32, needed: impl Fn(usize) -> bool) -> Vec<i32> {
        self.space.noise(crate::num::hash(seed, name), width, smallest, &self.same, needed)
    }

    /// Sets a class on a point and all its images.
    pub fn put(&mut self, i: usize, class: Class) {
        for j in self.space.orbit(i) {
            self.class[j] = class;
        }
    }

    /// Works out for every point which start is the nearest.
    pub fn measure_starts(&mut self) {
        for i in 0..self.len() {
            let mut best = [(i64::MAX, 0u8); 2];
            for (n, &s) in self.sites.iter().enumerate() {
                let (x, y) = self.space.way(s, i);
                let d = (x * x + y * y, n as u8);
                if d < best[0] {
                    best = [d, best[0]];
                } else if d < best[1] {
                    best[1] = d;
                }
            }
            let far = |d: i64| if d == i64::MAX { i32::MAX / 4 } else { crate::num::root(d / 256) };
            self.nearest[i] = best[0].1;
            (self.first_distance[i], self.second_distance[i]) = (far(best[0].0), far(best[1].0));
        }
        self.space.even(&mut self.first_distance);
        self.space.even(&mut self.second_distance);
    }

    /// Whether nobody can stand on a class.
    fn is_blocked(&self, c: Class) -> bool {
        match c {
            Class::Sea | Class::Snow | Class::Lava | Class::Swamp => true,
            // people wade through the small rivers of the later games
            Class::River => self.has_triangles(),
            _ => false,
        }
    }

    /// Where people can walk, by the ground alone.
    pub fn walkable(&self) -> Vec<bool> {
        let good = |i: usize| !self.is_blocked(self.class[i]);
        if !self.has_triangles() {
            return (0..self.len()).map(good).collect();
        }
        let deadly = |i: usize| matches!(self.class[i], Class::Snow | Class::Lava);
        (0..self.len())
            .map(|i| {
                good(i)
                    && !self.space.neighbours(i).any(deadly)
                    && self.space.triangles(i).iter().any(|t| t.iter().all(|&j| good(j)))
            })
            .collect()
    }

    /// Whether people can go from one point to the next. With triangles they
    /// need good ground on one side of the way.
    pub fn can_step(&self, i: usize, j: usize) -> bool {
        if !self.has_triangles() {
            return true;
        }
        let good = |i: usize| !self.is_blocked(self.class[i]);
        let near = &self.space.near[i];
        let d = near.iter().position(|&n| n as usize == j).unwrap_or(0);
        good(i) && good(j) && [near[(d + 1) % 6], near[(d + 5) % 6]].iter().any(|&k| good(k as usize))
    }

    /// Connected lands: the number of each point's land and the sizes.
    pub fn lands(&self) -> (Vec<u32>, Vec<u32>) {
        let walk = self.walkable();
        self.space.connected(|i| walk[i], |i, j| self.can_step(i, j))
    }

    /// Steps on foot from some points.
    pub fn walk(&self, from: &[usize], limit: u16) -> Vec<u16> {
        let walk = self.walkable();
        self.space.walk(from.iter().copied(), limit, |i, j| walk[j] && self.can_step(i, j))
    }

    /// Steps to the nearest water of the sea and lakes (0 in the water).
    pub fn from_water(&self, limit: u16) -> Vec<u16> {
        self.space.depth(limit, |i| self.class[i] != Class::Sea)
    }

    /// Steps to the nearest land (0 on land).
    pub fn from_land(&self, limit: u16) -> Vec<u16> {
        self.space.depth(limit, |i| self.class[i] == Class::Sea)
    }

    /// Puts grass wherever two grounds touch that need some in between.
    /// Settlers II needs more of it around what cannot be crossed.
    pub fn separate(&mut self) {
        let wide = self.has_triangles();
        let old = self.class.clone();
        let mut out = Vec::new();
        for i in 0..self.len() {
            let c = old[i];
            if !c.is_special() || !self.may(i) {
                continue;
            }
            let clash = |j: usize| old[j] != Class::Grass && old[j] != Class::Beach && old[j].region() != c.region();
            let mut bad = self.space.neighbours(i).any(clash);
            // (the swamp round a hill has to be whole: there the others make room)
            if !bad && wide && self.is_blocked(c) && !self.is_on_hill(i) {
                bad = self.space.around(i, 3).into_iter().any(|j| clash(j) && self.is_blocked(old[j]));
            }
            if bad {
                out.push(i);
            }
        }
        for i in out {
            self.class[i] = Class::Grass;
        }
        // nothing but rock around snow and lava
        let top = |c: Class| matches!(c, Class::Snow | Class::Lava);
        if self.class.iter().any(|&c| top(c)) {
            let least = if wide { 2 } else { 4 };
            let depth = self.space.depth(least + 1, |i| self.class[i].is_high());
            for i in 0..self.len() {
                if top(self.class[i]) && depth[i] <= least {
                    self.class[i] = Class::Mountain;
                }
            }
        }
    }

    /// Sea and land without teeth and crumbs: every point becomes what most
    /// of its surroundings are.
    pub fn smooth(&self, inside: &mut Vec<bool>, times: i32) {
        for _ in 0..times {
            let new = (0..inside.len())
                .map(|i| {
                    let n = self.space.neighbours(i).filter(|&j| inside[j]).count();
                    if inside[i] { n >= 3 } else { n >= 4 }
                })
                .collect();
            *inside = new;
        }
    }

    /// Takes away connected parts that are too small.
    pub fn drop_small(&self, inside: &mut [bool], least: u32) {
        let (number, sizes) = self.space.connected(|i| inside[i], |_, _| true);
        for i in 0..inside.len() {
            if number[i] != 0 && sizes[number[i] as usize - 1] < least {
                inside[i] = false;
            }
        }
    }

    /// The number of an object's name.
    pub fn name(&mut self, name: &str) -> u16 {
        match self.names.iter().position(|n| n == name) {
            Some(n) => n as u16,
            None => {
                self.names.push(name.to_owned());
                self.kinds.push(object_kind(name));
                self.names.len() as u16 - 1
            }
        }
    }

    pub fn ore(&self, i: usize) -> Option<(Resource, u8)> {
        Resource::read(self.resource[i])
    }

    /// Points where ore can lie.
    pub fn ore_ground(&self) -> Vec<bool> {
        if self.has_triangles() {
            let rock = |i: usize| self.class[i] == Class::Mountain;
            // all six triangles have to be rock
            let near = |i: usize| self.space.neighbours(i).all(|j| self.class[j].is_high());
            return (0..self.len()).map(|i| rock(i) && near(i)).collect();
        }
        let depth = self.space.depth(4, |i| self.class[i].is_high());
        let snow = self.space.depth(2, |i| self.class[i] != Class::Snow);
        (0..self.len()).map(|i| self.class[i] == Class::Mountain && depth[i] >= 3 && snow[i] >= 1).collect()
    }

    /// Kinds of ground houses can stand on.
    pub fn is_building_land(&self, i: usize) -> bool {
        match self.class[i] {
            Class::Grass | Class::Dry => true,
            Class::Desert => !self.has_triangles(),
            _ => false,
        }
    }

    /// Settlers II: whether a large house fits by ground, slopes and what
    /// stands around. The other games: open land that is nearly level.
    pub fn is_big_site(&self, i: usize) -> bool {
        let h = |j: usize| i32::from(self.height[j]);
        if !self.has_triangles() {
            return self.is_building_land(i)
                && self.object[i] == 0
                && self.space.neighbours(i).all(|j| self.is_building_land(j) && self.object[j] == 0 && (h(j) - h(i)).abs() <= 4);
        }
        let near = self.space.near[i];
        let house = |j: usize| self.is_building_land(j);
        if self.object_blocks(i) || !house(i) || !self.space.neighbours(i).all(house) {
            return false;
        }
        let door = near[1] as usize;
        h(door) <= h(i) + 1
            && self.space.neighbours(i).all(|j| (h(j) - h(i)).abs() <= 3 && !self.object_blocks(j))
            && self.space.around(i, 2).into_iter().all(|j| (h(j) - h(i)).abs() <= if self.space.grid.distance(i, j) == 2 { 2 } else { 3 })
    }

    /// Trees, stones and the few small things that take a place.
    pub fn object_blocks(&self, i: usize) -> bool {
        matches!(self.kind(i), Some(ObjectKind::Tree | ObjectKind::Stone))
    }

    /// What stands on a point.
    pub fn kind(&self, i: usize) -> Option<ObjectKind> {
        match self.object[i] {
            0 => None,
            n => Some(self.kinds[n as usize]),
        }
    }

    /// Straight distance to the nearest of some places in sixteenths of a
    /// step, exact up to `reach` steps and very large beyond.
    pub fn near(&self, places: &[usize], reach: i32) -> Vec<i32> {
        let mut out = vec![1 << 20; self.len()];
        for &p in places {
            for i in self.space.around(p, reach + reach / 6 + 1) {
                out[i] = out[i].min(self.space.distance(p, i));
            }
        }
        out
    }

    /// The number of the start a point belongs to, and `None` beyond the
    /// homes: the first one on foot, if it is near enough.
    pub fn homes(&self, reach: u16) -> Vec<Option<u8>> {
        let mut best = vec![(FAR, None); self.len()];
        let walk = self.walkable();
        for (n, &s) in self.sites.iter().enumerate() {
            let way = self.space.walk([s], reach, |i, j| walk[j] && self.can_step(i, j));
            for (b, w) in best.iter_mut().zip(way) {
                if w < b.0 {
                    *b = (w, Some(n as u8));
                } else if w == b.0 && w != FAR {
                    // as near to both: nobody's
                    b.1 = None;
                }
            }
        }
        best.into_iter().map(|b| b.1).collect()
    }
}
