// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of a map of any game as a surface to look at from all sides. A game says how
//! high its nodes are and what lies on its triangles or nodes ([`Cover`]); [`Land`] makes the
//! rest of it: soft slopes between the nodes, a bed below the water, shores, places for grass.
//!
//! What a player has to see stays as the game has it: every node keeps its height (except under
//! water, where nobody stands) and every triangle its kind of ground.
//!
//! While a game runs the land changes: ground is levelled, trees and houses come and go. Then only
//! what lies around that is worked out again, and [`Land::touched`] tells where. Water stays water.
//!
//! The world: x to the east, y up, z to the south.

use std::collections::HashMap;

mod mesh;
mod shape;

pub use mesh::{Net, Tuft};
pub use shape::{AROUND, Area, DEEP, Shape, Spot, chance};

/// What the ground is, for the eye. The games have more kinds that differ only in their rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Water,
    /// Water that is nowhere deep
    River,
    Meadow,
    /// High and dark, as below trees
    DarkMeadow,
    /// The last grass before a desert, with sand in it
    SandyMeadow,
    /// The last grass before a steppe
    DryMeadow,
    Flowers,
    Steppe,
    /// Dry grass. (It has the picture of the desert, which is not in the same land: see [`Ground::mix`])
    Savannah,
    /// The same with more bare earth than grass
    Straw,
    /// Dry, with little grass
    Earth,
    Swamp,
    Beach,
    Desert,
    Rock,
    /// Grass between rocks
    HighMeadow,
    /// Rocks with a little grass between them
    Scree,
    Snow,
    /// Snow with bare earth here and there
    Tundra,
    /// Snow with grass here and there
    Thaw,
    /// Of frozen water. (There is no desert in the same land: see [`Ground::mix`])
    Ice,
    Lava,
    Mud,
    /// Trodden by many feet
    Path,
}

/// Parts of the surface: the first ten are pictures, in the order of [`LAYERS`].
type Mix = [f32; 12];
pub const LAYERS: [&str; 10] =
    ["meadow", "steppe", "swamp", "beach", "desert", "rock", "snow", "lava", "mud", "path"];
const ROCK: usize = 5;
const PATH: usize = 9;
/// See [`Land::wither`].
const WITHERED: u8 = 0x80;
/// How deep the sea is far from any shore.
pub const SEA: f32 = 4.5;
const FLOWERS: usize = 10;
const WOOD: usize = 11;
/// Kinds that make the ground bumpy: rock the most, the others less.
const ROUGH: [usize; 4] = [ROCK, 6, 7, 4];

impl Ground {
    pub fn wet(self) -> bool {
        matches!(self, Ground::Water | Ground::River)
    }

    fn mix(self) -> Mix {
        let mut mix = [0.0; 12];
        let parts: &[(usize, f32)] = match self {
            Ground::Meadow => &[(0, 1.0)],
            Ground::DarkMeadow => &[(0, 1.0), (WOOD, 0.9)],
            Ground::SandyMeadow => &[(0, 0.7), (4, 0.3)],
            Ground::DryMeadow => &[(0, 0.7), (1, 0.3)],
            Ground::Flowers => &[(0, 1.0), (FLOWERS, 1.0)],
            Ground::Steppe => &[(0, 0.5), (1, 0.5)],
            // (there is no real desert in the lands with these two)
            Ground::Savannah => &[(4, 0.85), (0, 0.15)],
            Ground::Straw => &[(4, 0.5), (PATH, 0.5)],
            Ground::Earth => &[(PATH, 0.72), (1, 0.28)],
            Ground::Swamp => &[(2, 1.0)],
            // (what is seen of the bed)
            Ground::River => &[(2, 0.5), (3, 0.5)],
            Ground::Water | Ground::Beach => &[(3, 1.0)],
            // (a land has no more than so many pictures: where there is ice, it has that of the desert)
            Ground::Desert | Ground::Ice => &[(4, 1.0)],
            Ground::Rock => &[(ROCK, 1.0)],
            Ground::HighMeadow => &[(0, 0.6), (ROCK, 0.4)],
            Ground::Scree => &[(ROCK, 0.68), (1, 0.32)],
            Ground::Snow => &[(6, 1.0)],
            Ground::Tundra => &[(6, 0.62), (1, 0.38)],
            Ground::Thaw => &[(6, 0.5), (0, 0.5)],
            Ground::Lava => &[(7, 1.0)],
            Ground::Mud => &[(8, 1.0)],
            Ground::Path => &[(PATH, 1.0)],
        };
        for (part, much) in parts {
            mix[*part] = *much;
        }
        mix
    }
}

fn blend<const N: usize>(parts: impl IntoIterator<Item = ([f32; N], f32)>) -> [f32; N] {
    let mut sum = [0.0; N];
    for (part, much) in parts {
        sum.iter_mut().zip(part).for_each(|(s, p)| *s += p * much);
    }
    sum
}

/// What a game knows a kind of ground for.
#[derive(Clone)]
pub enum Cover {
    /// For every node the triangle below it and the one to the right of it (I and II)
    Triangles(Vec<[Ground; 2]>),
    /// For every node itself (III and IV)
    Nodes(Vec<Ground>),
}

/// Where a house stands: level ground, trodden around it and on the way to its door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yard {
    /// Middle of the house in the world
    pub at: [f32; 2],
    /// From there to its furthest wall
    pub wide: f32,
    /// So far around its middle the ground is level
    pub level: f32,
    /// Where the way from its door ends, and how wide that is
    pub way: [f32; 2],
    pub across: f32,
}

/// A road, trodden or paved, from one place to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// Across
    pub wide: f32,
    /// Has it stones, or is it bare earth?
    pub paved: bool,
}

/// Yards and ways by squares of the world, so that nobody has to look at all of them.
#[derive(Clone, Default)]
struct Squares {
    /// With the height of the ground there
    yards: Vec<(Yard, f32)>,
    ways: Vec<Way>,
    /// Numbers of the yards and of the ways that reach into a square
    at: HashMap<(i32, i32), [Vec<u32>; 2]>,
    /// Numbers of those that are gone
    free: [Vec<u32>; 2],
}

impl Yard {
    /// So far around it and its way something changes.
    fn reach(&self) -> f32 {
        1.9 * self.wide.max(self.level) + 1.5
    }

    /// How much the ground there has its height, from 0 to 1.
    fn level(&self, place: [f32; 2]) -> f32 {
        let level = 1.0 - ((far(place, self.at) - self.level) / (0.8 * self.level)).clamp(0.0, 1.0);
        level * level * (3.0 - 2.0 * level)
    }

    /// How trodden it is there around it.
    fn trodden(&self, place: [f32; 2]) -> f32 {
        (1.25 - (far(place, self.at) / self.wide).powi(2) * 0.75).clamp(0.0, 1.0)
    }

    fn way(&self) -> Way {
        Way { from: self.at, to: self.way, wide: self.across, paved: false }
    }
}

/// The height of the ground where the yards of several houses meet: there is no step from one to the next.
#[derive(Clone, Copy, Default)]
struct Agreed {
    height: f32,
    /// How much the ground has it: as much as the nearest yard wants
    most: f32,
    weight: f32,
}

impl Agreed {
    fn add(&mut self, height: f32, level: f32) {
        if level > 0.0 {
            // (close to a house nobody else has a say)
            let weight = level * level / (1.001 - level);
            self.weight += weight;
            self.height += (height - self.height) * weight / self.weight;
            self.most = self.most.max(level);
        }
    }
}

fn far([x, z]: [f32; 2], [a, b]: [f32; 2]) -> f32 {
    ((x - a) * (x - a) + (z - b) * (z - b)).sqrt()
}

impl Way {
    fn reach(&self) -> f32 {
        self.wide + 0.5
    }

    /// How trodden it is there: its edge is as wide as a third of it.
    fn trodden(&self, place: [f32; 2]) -> f32 {
        // From the nearest place between both ends
        let way = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let long = way[0] * way[0] + way[1] * way[1];
        let along = (((place[0] - self.from[0]) * way[0] + (place[1] - self.from[1]) * way[1]) / long.max(1e-6)).clamp(0.0, 1.0);
        let beside = far(place, [self.from[0] + way[0] * along, self.from[1] + way[1] * along]);
        (2.0 - 3.0 * beside / self.wide).clamp(0.0, 1.0)
    }
}

const SQUARE: f32 = 12.0;

impl Squares {
    fn of(at: [f32; 2]) -> (i32, i32) {
        ((at[0] / SQUARE).floor() as i32, (at[1] / SQUARE).floor() as i32)
    }

    /// The squares where something between two places is felt that reaches so far around them.
    fn near([a, b]: [[f32; 2]; 2], reach: f32) -> impl Iterator<Item = (i32, i32)> {
        let low = Self::of([0, 1].map(|k| a[k].min(b[k]) - reach));
        let high = Self::of([0, 1].map(|k| a[k].max(b[k]) + reach));
        (low.0..=high.0).flat_map(move |x| (low.1..=high.1).map(move |z| (x, z)))
    }

    /// The number of a new yard (0) or way (1).
    fn number(&mut self, sort: usize, last: usize) -> u32 {
        self.free[sort].pop().unwrap_or(last as u32)
    }

    fn yard(&mut self, yard: Yard, height: f32) {
        let number = self.number(0, self.yards.len());
        Self::near([yard.at, yard.way], yard.reach()).for_each(|at| self.at.entry(at).or_default()[0].push(number));
        put(&mut self.yards, number, (yard, height));
    }

    fn way(&mut self, way: Way) {
        let number = self.number(1, self.ways.len());
        Self::near([way.from, way.to], way.reach()).for_each(|at| self.at.entry(at).or_default()[1].push(number));
        put(&mut self.ways, number, way);
    }

    /// Forgets a yard (0) or a way (1) there that is the wanted one.
    fn remove(&mut self, sort: usize, ends: [[f32; 2]; 2], reach: f32, wanted: impl Fn(&Squares, usize) -> bool) {
        let all = self.at.get(&Self::of(ends[0])).map_or(&[][..], |s| &s[sort]);
        let Some(number) = all.iter().copied().find(|n| wanted(self, *n as usize)) else { return };
        for at in Self::near(ends, reach) {
            if let Some(square) = self.at.get_mut(&at) {
                square[sort].retain(|n| *n != number);
            }
        }
        self.free[sort].push(number);
    }
}

/// Puts something where its number says, which is at most the next one.
fn put<T>(all: &mut Vec<T>, number: u32, new: T) {
    match all.get_mut(number as usize) {
        Some(old) => *old = new,
        None => all.push(new),
    }
}

/// Where the land is another one than before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touched {
    /// Around these nodes it has another height, and maybe another look
    Nodes(Area),
    /// Only something else grows or lies there
    Looks(Area),
    /// Only roads lie elsewhere there
    Roads(Area),
}

impl Touched {
    /// The same elsewhere.
    pub fn on(self, area: Area) -> Touched {
        match self {
            Touched::Nodes(_) => Touched::Nodes(area),
            Touched::Looks(_) => Touched::Looks(area),
            Touched::Roads(_) => Touched::Roads(area),
        }
    }

    /// Makes one of those that are close to each other.
    pub fn gather(all: &[Touched]) -> Vec<Touched> {
        let of = |kind: fn(Area) -> Touched| {
            let same = all.iter().filter(move |t| kind(t.area()) == **t).map(Touched::area);
            Area::gather(same).into_iter().map(kind)
        };
        of(Touched::Nodes).chain(of(Touched::Looks)).chain(of(Touched::Roads)).collect()
    }

    pub fn area(&self) -> Area {
        let (Touched::Nodes(area) | Touched::Looks(area) | Touched::Roads(area)) = self;
        *area
    }
}

#[derive(Clone)]
pub struct Land {
    pub shape: Shape,
    squares: Squares,
    cover: Cover,
    /// Where one stands, or the bed below the water
    heights: Vec<f32>,
    /// So far below the height that the game knows is that bed
    depths: Vec<f32>,
    /// Trees at each node
    trees: Vec<u8>,
    /// Where whatever is on the ground has withered ([`WITHERED`]), and how many triangles around a node that
    /// makes grey: all that have such a corner
    withered: Vec<u8>,
    /// How much it rises to the east and to the south
    slopes: Vec<[f32; 2]>,
    mixes: Vec<Mix>,
    /// Surface of the water at nodes at or next to it
    levels: Vec<Option<f32>>,
    /// Is there a river, not a lake or the sea?
    rivers: Vec<bool>,
    /// How much of the sky a node sees
    open: Vec<f32>,
    touched: Vec<Touched>,
}

/// The land at one place.
#[derive(Clone, Copy, Debug)]
struct Here {
    height: f32,
    mix: Mix,
    /// How trodden by yards and ways
    worn: f32,
    /// The water there, if any is near
    level: Option<f32>,
    /// Of a river, from 0 to 1
    river: f32,
    open: f32,
    /// How withered, from 0 to 1
    withered: f32,
}

impl Land {
    /// `heights` in the world and `cover` for every node, row by row; `woods`: where trees stand.
    pub fn new(shape: Shape, heights: Vec<f32>, cover: Cover, woods: &[(i32, i32)]) -> Land {
        let all = || (0..shape.rows).flat_map(|r| (0..shape.columns).map(move |c| (c, r)));
        let mut land = Land {
            shape,
            squares: Squares::default(),
            mixes: all().map(|node| node_mix(&shape, &cover, node)).collect(),
            cover,
            levels: vec![None; heights.len()],
            rivers: vec![false; heights.len()],
            open: vec![1.0; heights.len()],
            slopes: vec![[0.0; 2]; heights.len()],
            depths: vec![0.0; heights.len()],
            trees: vec![0; heights.len()],
            withered: vec![0; heights.len()],
            touched: Vec::new(),
            heights,
        };
        let shade = land.shade();
        for tree in woods {
            land.trees[shape.index(*tree)] += 1;
            for (step, much) in shade.iter().filter(|(step, _)| shape.on(add(*tree, *step))) {
                let wood = &mut land.mixes[shape.index(add(*tree, *step))][WOOD];
                *wood = (*wood + much).min(1.0);
            }
        }
        land.dig(&all().collect::<Vec<_>>());
        all().for_each(|node| land.lean(node));
        land
    }

    /// Which way the ground falls at a node, and how much of the sky one sees there.
    fn lean(&mut self, node: (i32, i32)) {
        let (shape, i) = (self.shape, self.shape.index(node));
        let (mut slope, mut above) = ([0.0; 2], 0.0);
        for step in AROUND {
            let rise = self.heights[shape.index(add(node, step))] - self.heights[i];
            let way = shape.place(step);
            slope = [0, 1].map(|k| slope[k] + rise * way[k] / (3.0 * shape.field * shape.field));
            above += rise / (6.0 * shape.field);
        }
        self.slopes[i] = slope;
        self.open[i] = (1.0 - 1.6 * above).clamp(0.45, 1.0);
    }

    /// A node and its neighbours on the map.
    fn close(&self, node: (i32, i32)) -> impl Iterator<Item = (i32, i32)> + use<> {
        let shape = self.shape;
        std::iter::once((0, 0)).chain(AROUND).map(move |step| add(node, step)).filter(move |n| shape.on(*n))
    }

    /// How high a node is, as [`Land::raise`] takes it.
    pub fn raised(&self, node: (i32, i32)) -> f32 {
        let i = self.shape.index(node);
        self.heights[i] + self.depths[i]
    }

    /// Gives nodes another height.
    pub fn raise(&mut self, nodes: &[((i32, i32), f32)]) {
        for (node, height) in nodes {
            let i = self.shape.index(*node);
            self.heights[i] = height - self.depths[i];
        }
        for (node, _) in nodes {
            for near in self.close(*node) {
                self.lean(near);
                let i = self.shape.index(near);
                if self.levels[i].is_some() {
                    self.levels[i] = self.level(near, &|node| self.grounds(node).iter().any(|g| g.wet()));
                }
            }
            self.touch(Touched::Nodes, *node, 1);
        }
    }

    /// Something else grows or lies on a node: for I and II on the triangle below it and the one to the
    /// right of it, for III and IV the first one on the node itself.
    pub fn turn(&mut self, node: (i32, i32), to: [Ground; 2]) {
        let i = self.shape.index(node);
        // (what the trees around do to it stays)
        let near: Vec<_> = self.close(node).map(|near| (near, self.dark(near))).collect();
        let was = match &mut self.cover {
            Cover::Triangles(all) => std::mem::replace(&mut all[i], to),
            Cover::Nodes(all) => [std::mem::replace(&mut all[i], to[0]), to[1]],
        };
        if was == to {
            return;
        }
        // (rocks aren't smooth, and water has a bed)
        let shape = |ground: Ground| (ground.wet(), ROUGH.map(|kind| ground.mix()[kind]));
        let as_high = was.map(shape) == to.map(shape);
        for (near, was) in near {
            let i = self.shape.index(near);
            let wood = self.mixes[i][WOOD];
            self.mixes[i] = node_mix(&self.shape, &self.cover, near);
            let dark = self.mixes[i][WOOD];
            self.mixes[i][WOOD] = if dark == was { wood } else { self.shadow(near, &self.shade()) };
        }
        self.touch(if as_high { Touched::Looks } else { Touched::Nodes }, node, 1);
    }

    /// What is on the ground there withers, whatever it is, or is fresh again.
    pub fn wither(&mut self, node: (i32, i32), withered: bool) {
        let i = self.shape.index(node);
        if (self.withered[i] & WITHERED != 0) == withered {
            return;
        }
        self.withered[i] ^= WITHERED;
        for near in self.close(node) {
            let has = |step| {
                let there = add(near, step);
                self.shape.on(there) && self.withered[self.shape.index(there)] & WITHERED != 0
            };
            let grey = (0..6).filter(|k| has((0, 0)) || has(AROUND[*k]) || has(AROUND[(k + 1) % 6])).count() as u8;
            let i = self.shape.index(near);
            self.withered[i] = self.withered[i] & WITHERED | grey;
        }
        self.touch(Touched::Looks, node, 2);
    }

    /// A tree has come to stand on a node.
    pub fn plant(&mut self, node: (i32, i32)) {
        let i = self.shape.index(node);
        self.trees[i] += 1;
        self.wood(node);
    }

    /// One is gone from there.
    pub fn fell(&mut self, node: (i32, i32)) {
        let i = self.shape.index(node);
        self.trees[i] = self.trees[i].saturating_sub(1);
        self.wood(node);
    }

    /// The ground below trees is not a meadow: how much around each one.
    fn shade(&self) -> Vec<((i32, i32), f32)> {
        let wide = self.shape.field.max(2.5);
        let reach = (1.5 * wide / self.shape.field) as i32;
        let steps = Area { from: [-reach; 2], to: [reach; 2] }.all();
        let much = |step| {
            let [x, z] = self.shape.place(step);
            (step, 0.8 * (-(x * x + z * z) / (0.6 * wide * wide)).exp())
        };
        steps.map(much).collect()
    }

    /// Works out again what the trees around a node do to the ground.
    fn wood(&mut self, node: (i32, i32)) {
        let shade = self.shade();
        let mut reach = 0;
        for here in shade.iter().map(|(step, _)| add(node, *step)).filter(|n| self.shape.on(*n)) {
            let i = self.shape.index(here);
            self.mixes[i][WOOD] = self.shadow(here, &shade);
            reach = reach.max((here.0 - node.0).abs());
        }
        self.touch(Touched::Looks, node, reach);
    }

    /// How much of the floor of a wood is at a node: what lies there is dark by itself, and trees stand around it.
    fn shadow(&self, here: (i32, i32), shade: &[((i32, i32), f32)]) -> f32 {
        let all = shade.iter().map(|((c, r), much)| ((here.0 - c, here.1 - r), much));
        let all = all.filter(|(n, _)| self.shape.on(*n));
        let trees: f32 = all.map(|(n, much)| f32::from(self.trees[self.shape.index(n)]) * much).sum();
        (self.dark(here) + trees).min(1.0)
    }

    /// The same without the trees.
    fn dark(&self, node: (i32, i32)) -> f32 {
        node_mix(&self.shape, &self.cover, node)[WOOD]
    }

    fn touch(&mut self, how: fn(Area) -> Touched, (c, r): (i32, i32), around: i32) {
        self.touched.push(how(Area { from: [c, r], to: [c, r] }.further(around)));
    }

    /// All nodes between which something is that reaches so far around these places.
    fn nodes([a, b]: [[f32; 2]; 2], reach: f32, shape: &Shape) -> Area {
        let [x, z] = [0, 1].map(|k| [a[k].min(b[k]) - reach, a[k].max(b[k]) + reach]);
        let ends = [[x[0], z[0]], [x[1], z[0]], [x[0], z[1]], [x[1], z[1]]].map(|[x, z]| shape.grid(x, z));
        let end = |i: usize, f: fn(f32, f32) -> f32| ends.iter().map(|e| e[i]).reduce(f).unwrap_or(0.0);
        Area { from: [0, 1].map(|i| end(i, f32::min).floor() as i32), to: [0, 1].map(|i| end(i, f32::max).ceil() as i32) }
    }

    /// Where it has changed since the last time one asked.
    pub fn touched(&mut self) -> Vec<Touched> {
        Touched::gather(&std::mem::take(&mut self.touched))
    }

    /// The same place as often as the map repeats itself in sight.
    fn copies(&self) -> Vec<[f32; 2]> {
        let Some([right, down]) = self.shape.again() else { return vec![[0.0; 2]] };
        (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (i as f32, j as f32)))
            .map(|(i, j)| [right[0] * i + down[0] * j, right[1] * i + down[1] * j])
            .collect()
    }

    /// Puts yards into the land, each on the height that its middle has now.
    pub fn build(&mut self, yards: &[Yard]) {
        let heights: Vec<_> = yards.iter().map(|yard| self.height(yard.at[0], yard.at[1])).collect();
        for [x, z] in self.copies() {
            for (yard, height) in yards.iter().zip(&heights) {
                let moved = |p: [f32; 2]| [p[0] + x, p[1] + z];
                self.squares.yard(Yard { at: moved(yard.at), way: moved(yard.way), ..*yard }, *height);
            }
        }
        yards.iter().for_each(|yard| self.settled(yard));
    }

    /// Takes yards away that have been built; the ground is as it was before.
    pub fn raze(&mut self, yards: &[Yard]) {
        for [x, z] in self.copies() {
            for yard in yards {
                let moved = |p: [f32; 2]| [p[0] + x, p[1] + z];
                let old = Yard { at: moved(yard.at), way: moved(yard.way), ..*yard };
                self.squares.remove(0, [old.at, old.way], old.reach(), |all, n| all.yards[n].0 == old);
            }
        }
        yards.iter().for_each(|yard| self.settled(yard));
    }

    /// A yard has come or gone.
    fn settled(&mut self, yard: &Yard) {
        self.touched.push(Touched::Nodes(Self::nodes([yard.at; 2], 1.8 * yard.level, &self.shape)));
        self.worn_by([yard.at; 2], 1.3 * yard.wide);
        self.worn_by([yard.at, yard.way], yard.across);
    }

    fn worn_by(&mut self, ends: [[f32; 2]; 2], reach: f32) {
        self.touched.push(Touched::Roads(Self::nodes(ends, reach, &self.shape)));
    }

    /// Puts roads on the land.
    pub fn tread(&mut self, ways: &[Way]) {
        for [x, z] in self.copies() {
            for way in ways {
                let moved = |p: [f32; 2]| [p[0] + x, p[1] + z];
                self.squares.way(Way { from: moved(way.from), to: moved(way.to), ..*way });
            }
        }
        ways.iter().for_each(|way| self.worn_by([way.from, way.to], way.wide));
    }

    /// Takes roads away that are there.
    pub fn untread(&mut self, ways: &[Way]) {
        for [x, z] in self.copies() {
            for way in ways {
                let moved = |p: [f32; 2]| [p[0] + x, p[1] + z];
                let old = Way { from: moved(way.from), to: moved(way.to), ..*way };
                self.squares.remove(1, [old.from, old.to], old.reach(), |all, n| all.ways[n] == old);
            }
        }
        ways.iter().for_each(|way| self.worn_by([way.from, way.to], way.wide));
    }

    /// How trodden the ground is there by yards and ways, from 0 to 1.
    pub fn worn(&self, x: f32, z: f32) -> f32 {
        self.trodden([x, z]).map_or(0.0, |t| t.1)
    }

    /// The same as a picture with `per` dots for a field, row by row: roads are narrower than the
    /// ground has corners. The second number of a dot: how much of that is paved.
    pub fn roads(&self, per: i32) -> Vec<[u8; 2]> {
        let shape = self.shape.finer(per);
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get()) as i32;
        let rows = (shape.rows + cores - 1) / cores;
        std::thread::scope(|scope| {
            let some = |from| Area { from: [0, from], to: [shape.columns - 1, (from + rows).min(shape.rows) - 1] };
            let parts = (0..shape.rows).step_by(rows as usize).map(some);
            let running: Vec<_> = parts.map(|area| scope.spawn(move || self.roads_on(per, area))).collect();
            running.into_iter().flat_map(|part| part.join().expect("a part of the roads")).collect()
        })
    }

    /// Only these dots of it.
    pub fn roads_on(&self, per: i32, area: Area) -> Vec<[u8; 2]> {
        let shape = self.shape.finer(per);
        let [wide, high] = area.size();
        let mut dots = vec![[0u8; 2]; (wide * high) as usize];
        // What is near, each once
        let ([west, _], [east, _]) = (shape.place((area.from[0], area.to[1])), shape.place((area.to[0], area.from[1])));
        let [north, south] = [area.from[1], area.to[1]].map(|row| shape.place((0, row))[1]);
        let mut near = [Vec::new(), Vec::new()];
        for square in Squares::near([[west, north], [east, south]], 0.0).filter_map(|at| self.squares.at.get(&at)) {
            near.iter_mut().zip(square).for_each(|(near, all)| near.extend_from_slice(all));
        }
        near.iter_mut().for_each(|all| {
            all.sort_unstable();
            all.dedup();
        });
        // Puts something on it that lies between two places and reaches so far around them
        let mut put = |[a, b]: [[f32; 2]; 2], reach: f32, paved: bool, trodden: &dyn Fn([f32; 2]) -> f32| {
            let [x, z] = [0, 1].map(|k| [a[k].min(b[k]) - reach, a[k].max(b[k]) + reach]);
            let [from, to] = z.map(|z| shape.grid(0.0, z)[1]);
            for row in (from.ceil() as i32).max(area.from[1])..=(to.floor() as i32).min(area.to[1]) {
                let [from, to] = x.map(|x| x / shape.field + row as f32 / 2.0);
                for column in (from.ceil() as i32).max(area.from[0])..=(to.floor() as i32).min(area.to[0]) {
                    let on = (trodden(shape.place((column, row))) * 255.0).round() as u8;
                    let dot = &mut dots[((row - area.from[1]) * wide + column - area.from[0]) as usize];
                    *dot = [on.max(dot[0]), if paved { on.max(dot[1]) } else { dot[1] }];
                }
            }
        };
        for (yard, _) in near[0].iter().map(|n| &self.squares.yards[*n as usize]) {
            put([yard.at; 2], 1.3 * yard.wide, false, &|at| yard.trodden(at));
            put([yard.at, yard.way], yard.across, false, &|at| yard.way().trodden(at));
        }
        for way in near[1].iter().map(|n| &self.squares.ways[*n as usize]) {
            put([way.from, way.to], way.wide, way.paved, &|at| way.trodden(at));
        }
        dots
    }

    /// The height a yard wants there and how much.
    fn levelled(&self, place: [f32; 2]) -> Option<[f32; 2]> {
        let [yards, _] = self.squares.at.get(&Squares::of(place))?;
        let mut found: Option<Agreed> = None;
        for (yard, height) in yards.iter().map(|n| &self.squares.yards[*n as usize]) {
            found.get_or_insert_default().add(*height, yard.level(place));
        }
        found.map(|agreed| [agreed.height, agreed.most])
    }

    /// That, and how trodden the ground is.
    fn trodden(&self, place: [f32; 2]) -> Option<([f32; 2], f32)> {
        let [yards, ways] = self.squares.at.get(&Squares::of(place))?;
        let mut found: Option<(Agreed, f32)> = None;
        for (yard, height) in yards.iter().map(|n| &self.squares.yards[*n as usize]) {
            let (agreed, on) = found.get_or_insert_default();
            agreed.add(*height, yard.level(place));
            *on = on.max(yard.trodden(place)).max(yard.way().trodden(place));
        }
        for way in ways.iter().map(|n| &self.squares.ways[*n as usize]) {
            let (_, on) = found.get_or_insert_default();
            *on = on.max(way.trodden(place));
        }
        found.map(|(agreed, on)| ([agreed.height, agreed.most], on))
    }

    /// Lets the ground fall below the water, the further from the shore the deeper.
    fn dig(&mut self, all: &[(i32, i32)]) {
        let shape = self.shape;
        let (mut wet, mut river) = (vec![false; shape.nodes()], vec![false; shape.nodes()]);
        // Steps to the nearest dry ground
        let mut far = vec![i32::MAX; shape.nodes()];
        for node in all {
            let i = shape.index(*node);
            let around = self.grounds(*node);
            wet[i] = around.iter().any(|g| g.wet());
            river[i] = around.contains(&Ground::River);
            if around.iter().any(|g| !g.wet()) {
                far[i] = 0;
            }
        }
        let mut edge: Vec<_> = all.iter().copied().filter(|n| far[shape.index(*n)] == 0).collect();
        while !edge.is_empty() {
            let mut next = Vec::new();
            for node in edge {
                let steps = far[shape.index(node)] + 1;
                for step in AROUND {
                    let there = add(node, step);
                    let i = shape.index(there);
                    if far[i] > steps {
                        far[i] = steps;
                        next.push(there);
                    }
                }
            }
            edge = next;
        }
        for node in all {
            self.levels[shape.index(*node)] = self.level(*node, &|node| wet[shape.index(node)]);
        }
        for i in 0..self.heights.len() {
            let deepest = if river[i] { 0.7 } else { SEA };
            let far = far[i].min(1000) as f32;
            if wet[i] {
                let depth = deepest * (1.0 - (-0.35 * far * shape.field / deepest).exp());
                // (the sea around a map that ends goes on from its edge)
                let (c, r) = (i as i32 % shape.columns, i as i32 / shape.columns);
                let edge = c.min(r).min(shape.columns - 1 - c).min(shape.rows - 1 - r) as f32 * shape.field;
                let out = if shape.round.is_some() || river[i] { 0.0 } else { (1.0 - edge / 12.0).max(0.0) };
                let out = out * out * (3.0 - 2.0 * out) * (far / 4.0).min(1.0);
                self.depths[i] = depth + (deepest - depth) * out;
                self.heights[i] -= self.depths[i];
            }
        }
        self.rivers = river;
    }

    /// Surface of the water at a node, if there is any at it or next to it: a little below where one can
    /// still stand.
    fn level(&self, node: (i32, i32), wet: &dyn Fn((i32, i32)) -> bool) -> Option<f32> {
        let below = 0.035 * self.shape.field;
        let height = |node| {
            let i = self.shape.index(node);
            self.heights[i] + self.depths[i] - below
        };
        if wet(node) {
            return Some(height(node));
        }
        let near: Vec<f32> = AROUND.map(|step| add(node, step)).into_iter().filter(|n| wet(*n)).map(height).collect();
        (!near.is_empty()).then(|| (near.iter().sum::<f32>() / near.len() as f32).min(height(node)))
    }

    /// The kind of ground at a node, for I and II the one below it.
    pub fn ground(&self, node: (i32, i32)) -> Ground {
        self.grounds(node)[0]
    }

    /// Kinds of ground at a node: its own, or those of the six triangles around it.
    fn grounds(&self, node: (i32, i32)) -> Vec<Ground> {
        grounds(&self.shape, &self.cover, node)
    }

    /// Kinds of ground there, or only those that `take` takes.
    fn mixed<const N: usize>(&self, spot: &Spot, nodes: [usize; 3], take: impl Fn(&Mix) -> [f32; N]) -> [f32; N] {
        let mix = blend((0..3).map(|i| (take(&self.mixes[nodes[i]]), spot.near[i])));
        let Cover::Triangles(grounds) = &self.cover else { return mix };
        // What lies on this triangle, strongest in its middle, nothing at its sides
        let own = take(&grounds[nodes[0]][spot.half].mix());
        let much = (27.0 * spot.near.iter().product::<f32>()).min(1.0) * 0.85;
        blend([(mix, 1.0 - much), (own, much)])
    }

    /// Height of the ground without any yards, where it is so [`ROUGH`].
    fn bare(&self, spot: &Spot, nodes: [usize; 3], [column, row]: [f32; 2], [rock, others @ ..]: [f32; 4]) -> f32 {
        let [x, z] = self.shape.at(column, row);
        // Between the nodes half flat, half as each corner would go on
        const SOFT: f32 = 0.75;
        let mut height = 0.0;
        for i in 0..3 {
            let ([cx, cz], [sx, sz]) = (self.shape.place(spot.corners[i]), self.slopes[nodes[i]]);
            let on = (x - cx) * sx + (z - cz) * sz;
            height += spot.near[i] * (self.heights[nodes[i]] + SOFT * on);
        }
        // Rocks are not smooth, but nodes stay where they are
        let off = 1.5 * (1.0 - spot.near.iter().map(|n| n * n).sum::<f32>());
        let rough = 0.012 + 0.2 * rock + 0.05 * (others[0] + others[1] + others[2]);
        let bumps = shape::hills(&self.shape, column, row, 2) * 0.6 + shape::hills(&self.shape, column, row, 4) * 0.4;
        height + off * rough * bumps * self.shape.field - self.washed(&spot.corners, spot.near, spot.half)
    }

    /// How much deeper it is in a triangle of water than at its corners. One can stand at all of those along a
    /// brook, but from one of its triangles to the next the water goes on.
    fn washed(&self, corners: &[(i32, i32); 3], [a, b, c]: [f32; 3], half: usize) -> f32 {
        let Cover::Triangles(grounds) = &self.cover else { return 0.0 };
        let node = corners[0];
        if !grounds[self.shape.index(node)][half].wet() {
            return 0.0;
        }
        // The triangles behind the sides across from each corner; behind the end of a map the sea goes on
        let (steps, other) = if half == 0 { ([(0, 1), (0, 0), (-1, 0)], 1) } else { ([(1, 0), (0, -1), (0, 0)], 0) };
        let on = steps.map(|step| {
            let there = add(node, step);
            f32::from(!self.shape.on(there) || grounds[self.shape.index(there)][other].wet())
        });
        let much = 4.0 * (on[0] * b * c + on[1] * a * c + on[2] * a * b) + 12.0 * a * b * c;
        0.15 * self.shape.field * much
    }

    /// How high water stands between these nodes, wherever the ground is.
    fn watered(&self, nodes: [usize; 3], near: [f32; 3]) -> Option<f32> {
        let levels = nodes.map(|n| self.levels[n]);
        levels.iter().any(Option::is_some).then(|| {
            // (where only some corners know, the others take what those say)
            let known: f32 = (0..3).filter(|i| levels[*i].is_some()).map(|i| near[i]).sum();
            let sum: f32 = (0..3).filter_map(|i| Some(levels[i]? * near[i])).sum();
            if known > 0.0 { sum / known } else { f32::MIN }
        })
    }

    /// The height alone, as [`Land::here`] tells it: that is much less work.
    fn high(&self, column: f32, row: f32) -> f32 {
        let spot = self.shape.spot(column, row);
        self.high_on(&spot, spot.corners.map(|c| self.shape.index(c)), [column, row])
    }

    fn high_on(&self, spot: &Spot, nodes: [usize; 3], [column, row]: [f32; 2]) -> f32 {
        let height = self.bare(spot, nodes, [column, row], self.mixed(spot, nodes, |mix| ROUGH.map(|i| mix[i])));
        let [level, much] = self.levelled(self.shape.at(column, row)).unwrap_or_default();
        height + (level - height) * much
    }

    /// What is on the ground there, and how withered that is, from 0 to 1.
    fn look(&self, spot: &Spot, nodes: [usize; 3]) -> (Mix, f32) {
        let mut mix = self.mixed(spot, nodes, |mix| *mix);
        if let Cover::Triangles(_) = &self.cover {
            mix[WOOD] = (0..3).map(|i| self.mixes[nodes[i]][WOOD] * spot.near[i]).sum();
        }
        (mix, (0..3).map(|i| f32::from(self.withered[nodes[i]] & !WITHERED) / 6.0 * spot.near[i]).sum())
    }

    fn here(&self, column: f32, row: f32) -> Here {
        let spot = self.shape.spot(column, row);
        let nodes = spot.corners.map(|c| self.shape.index(c));
        let (mix, withered) = self.look(&spot, nodes);
        let mut height = self.bare(&spot, nodes, [column, row], ROUGH.map(|i| mix[i]));
        let mut worn = 0.0;
        if let Some(([level, much], on)) = self.trodden(self.shape.at(column, row)) {
            height += (level - height) * much;
            worn = on;
        }
        let level = self.watered(nodes, spot.near);
        let open = (0..3).map(|i| self.open[nodes[i]] * spot.near[i]).sum();
        let river = (0..3).filter(|i| self.rivers[nodes[*i]]).map(|i| spot.near[i]).sum();
        Here { height, mix, worn, level, river, open, withered }
    }

    /// Height of the ground, under water of its bed.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let [column, row] = self.shape.grid(x, z);
        self.high(column, row)
    }

    /// Surface of the water there, if there is any.
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        let (height, level) = self.both(x, z);
        level.filter(|level| *level > height)
    }

    /// Whatever is on top there, ground or water.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        let (height, level) = self.both(x, z);
        level.map_or(height, |level| level.max(height))
    }

    /// Height of the ground, and how high water stands there if any is near.
    fn both(&self, x: f32, z: f32) -> (f32, Option<f32>) {
        let [column, row] = self.shape.grid(x, z);
        let spot = self.shape.spot(column, row);
        let nodes = spot.corners.map(|c| self.shape.index(c));
        (self.high_on(&spot, nodes, [column, row]), self.watered(nodes, spot.near))
    }
}

fn add(a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    (a.0 + b.0, a.1 + b.1)
}

fn grounds(shape: &Shape, cover: &Cover, node: (i32, i32)) -> Vec<Ground> {
    match cover {
        Cover::Nodes(grounds) => vec![grounds[shape.index(node)]],
        Cover::Triangles(grounds) => {
            let at = |step, half: usize| grounds[shape.index(add(node, step))][half];
            let (own, left, up) = ((0, 0), (-1, -1), (0, -1));
            vec![at(own, 0), at(own, 1), at(left, 0), at(left, 1), at(up, 0), at((-1, 0), 1)]
        }
    }
}

fn node_mix(shape: &Shape, cover: &Cover, node: (i32, i32)) -> Mix {
    let around = grounds(shape, cover, node);
    // Dry ground alone says how a shore looks, and a little sand
    let dry: Vec<_> = around.iter().filter(|g| !g.wet()).collect();
    let wet = around.len() - dry.len();
    if dry.is_empty() {
        return around[0].mix();
    }
    let sand = 0.5 * wet as f32 / around.len() as f32;
    let each = (1.0 - sand) / dry.len() as f32;
    blend(dry.iter().map(|g| (g.mix(), each)).chain([(Ground::Beach.mix(), sand)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(round: Option<i32>) -> Shape {
        Shape { columns: 10, rows: 8, field: 6.0, round }
    }

    fn land(round: Option<i32>, ground: impl Fn(i32, i32) -> Ground) -> Land {
        let shape = shape(round);
        let all = (0..8).flat_map(|r| (0..10).map(move |c| (c, r)));
        let heights = (0..80).map(|i| (i * 37 % 11) as f32).collect();
        let cover = Cover::Triangles(all.map(|(c, r)| [ground(c, r); 2]).collect());
        Land::new(shape, heights, cover, &[(4, 4)])
    }

    #[test]
    fn nodes_keep_their_height() {
        let land = land(None, |_, _| Ground::Rock);
        for (c, r) in [(1, 1), (5, 6), (9, 7)] {
            let [x, z] = land.shape.place((c, r));
            let high = ((r * 10 + c) * 37 % 11) as f32;
            assert!((land.height(x, z) - high).abs() < 0.02, "{c} {r}");
        }
        assert_eq!(land.water(0.0, 0.0), None);
    }

    #[test]
    fn no_steps_between_triangles() {
        let land = land(Some(4), |c, _| if c % 3 == 0 { Ground::Rock } else { Ground::Meadow });
        for i in 0..200 {
            let t = i as f32 * 0.37;
            // Both sides of a slanted and of a level side
            for (a, b) in [((t, t + 1e-3), (t, t - 1e-3)), ((t, 3.0 + 1e-3), (t, 3.0 - 1e-3))] {
                let [a, b] = [a, b].map(|(c, r)| land.here(c, r));
                assert!((a.height - b.height).abs() < 0.05);
                assert!(a.mix.iter().zip(b.mix).all(|(a, b)| (a - b).abs() < 0.03));
            }
        }
        // Round the world
        let (a, b) = (land.here(2.3, 1.6), land.here(2.3 + 4.0 + 10.0, 1.6 + 8.0));
        assert!((a.height - b.height).abs() < 0.01);
    }

    #[test]
    fn a_triangle_keeps_its_ground() {
        let shape = shape(None);
        let mut grounds = vec![[Ground::Meadow; 2]; 80];
        grounds[shape.index((3, 3))][0] = Ground::Rock;
        let land = Land::new(shape, vec![0.0; 80], Cover::Triangles(grounds), &[]);
        assert!(land.here(3.333, 3.667).mix[ROCK] > 0.8);
        assert!(land.here(3.667, 3.333).mix[ROCK] < 0.2);
    }

    #[test]
    fn water_has_a_bed_and_a_shore() {
        let shape = shape(None);
        let ground = |i: usize| if i % 10 < 5 { Ground::Meadow } else { Ground::Water };
        let land = Land::new(shape, vec![3.0; 80], Cover::Nodes((0..80).map(ground).collect()), &[]);
        let at = |c| {
            let [x, z] = shape.place((c, 4));
            (land.height(x, z), land.water(x, z))
        };
        assert_eq!(at(2), (3.0, None));
        assert_eq!(at(4), (3.0, None));
        let ((near, level), (far, _)) = (at(5), at(9));
        assert!(near < 2.5 && far < near);
        assert!((level.unwrap() - 2.79).abs() < 1e-4);
    }

    #[test]
    fn what_is_on_top_is_the_same_whoever_asks() {
        // (with a yard, a shore and hills)
        let shape = shape(Some(0));
        let grounds = (0..80).map(|i| if i % 10 < 6 { Ground::Meadow } else { Ground::Water }).collect();
        let heights = (0..80).map(|i| (i * 37 % 11) as f32 * 0.2).collect();
        let mut land = Land::new(shape, heights, Cover::Nodes(grounds), &[(4, 4)]);
        land.build(&[Yard { at: [12.0, 24.0], wide: 5.0, level: 5.0, way: [12.0, 33.0], across: 0.8 }]);
        let mut wet = 0;
        for i in 0..900 {
            let [column, row] = [(i % 30) as f32 * 0.33, (i / 30) as f32 * 0.26];
            let ([x, z], here) = (shape.at(column, row), land.here(column, row));
            let level = here.level.filter(|level| *level > here.height + 1e-3);
            let close = |a: f32, b: f32| (a - b).abs() < 2e-3;
            assert!(close(land.height(x, z), here.height), "{i}");
            assert!(close(land.surface(x, z), level.unwrap_or(here.height)), "{i}");
            if let Some(level) = level {
                assert!(close(land.water(x, z).expect("it is wet there"), level), "{i}");
                wet += 1;
            }
        }
        assert!((100..800).contains(&wet), "{wet}");
    }

    #[test]
    fn a_brook_goes_on() {
        // One row of triangles, up and down the hills
        let mut grounds = vec![[Ground::Meadow; 2]; 80];
        grounds[30..40].fill([Ground::Water; 2]);
        let heights = (0..80).map(|i| (i * 37 % 11) as f32 * 0.15).collect();
        let land = Land::new(shape(Some(0)), heights, Cover::Triangles(grounds), &[]);
        for i in 0..400 {
            let [x, z] = land.shape.at(i as f32 * 0.025, 3.5);
            assert!(land.water(x, z).is_some_and(|level| level > land.height(x, z) + 0.1), "{i}");
        }
        // Not where one stands
        for node in (0..10).flat_map(|c| [(c, 3), (c, 4), (c, 2)]) {
            let [x, z] = land.shape.place(node);
            assert_eq!(land.water(x, z), None, "{node:?}");
        }
        // No steps at the banks and between its triangles
        for i in 0..400 {
            let t = i as f32 * 0.025;
            for (a, b) in [((t, 2.999), (t, 3.001)), ((t, 3.0 + t.fract() - 1e-3), (t, 3.0 + t.fract() + 1e-3))] {
                let [a, b] = [a, b].map(|(c, r)| land.here(c, r).height);
                assert!((a - b).abs() < 0.03, "{i}: {a} {b}");
            }
        }
    }

    #[test]
    fn yards_are_level() {
        let mut land = land(Some(4), |_, _| Ground::Meadow);
        let [x, z] = land.shape.place((4, 4));
        let (high, far) = (land.height(x, z), land.height(x + 24.0, z));
        land.build(&[Yard { at: [x, z], wide: 5.0, level: 5.0, way: [x, z + 9.0], across: 0.8 }]);
        for (dx, dz) in [(0.0, 0.0), (4.0, 0.0), (-3.0, 3.0), (0.0, -4.5)] {
            assert!((land.height(x + dx, z + dz) - high).abs() < 1e-3);
        }
        assert_eq!(land.height(x + 24.0, z), far);
        let on = |dx: f32, dz: f32| {
            let [c, r] = land.shape.grid(x + dx, z + dz);
            land.here(c, r).worn
        };
        assert!(on(0.0, 0.0) > 0.99 && on(0.0, 8.5) > 0.99 && on(9.0, 0.0) < 0.01);
        // The same place, once round the world
        let [right, _] = land.shape.again().unwrap();
        assert!((land.height(x + right[0] + 3.0, z + right[1]) - high).abs() < 1e-3);
    }

    /// A small house beside a large one on a slope: nowhere a step in the ground between them.
    #[test]
    fn yards_meet_without_a_step() {
        let mut land = land(Some(4), |_, _| Ground::Meadow);
        let ([x, z], [a, b]) = (land.shape.place((4, 4)), land.shape.place((6, 4)));
        land.raise(&[((6, 4), 30.0), ((7, 4), 30.0)]);
        let yard = |at: [f32; 2], wide| Yard { at, wide, level: wide, way: at, across: 0.8 };
        land.build(&[yard([x, z], 7.0), yard([a, b], 3.0)]);
        let along: Vec<f32> = (0..=400).map(|i| i as f32 / 400.0).map(|k| land.height(x + (a - x) * k, z + (b - z) * k)).collect();
        let all = (along[400] - along[0]).abs();
        let step = along.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(all > 5.0 && step < 0.06 * all, "{step} of {all}");
    }

    /// Whatever is done to a land, it is as if it had been so from the beginning.
    #[test]
    fn a_changed_land_is_as_a_new_one() {
        for round in [None, Some(4)] {
            let shape = shape(round);
            let high = |i: i32| (i * 37 % 11) as f32;
            let wet = |i: i32| i % 10 > 6;
            let cover = |new: bool| {
                let ground = |i| match i {
                    42 if new => Ground::Rock,
                    55 if new => Ground::Path,
                    _ if wet(i) => Ground::Water,
                    _ => Ground::Meadow,
                };
                Cover::Triangles((0..80).map(|i| [ground(i); 2]).collect())
            };
            let mut heights: Vec<f32> = (0..80).map(high).collect();
            let mut land = Land::new(shape, heights.clone(), cover(false), &[(4, 4), (0, 0)]);
            let parts = 4;
            let mut net = land.net(parts);
            let mut roads = land.roads(6);
            let places = [(1, 1), (0, 7), (5, 3)].map(|n| shape.place(n));
            let yard = |i: usize| Yard { at: places[i], wide: 5.0, level: 5.0, way: [places[i][0], places[i][1] + 9.0], across: 0.8 };
            let way = Way { from: places[0], to: places[2], wide: 1.0, paved: true };
            land.build(&[yard(1), yard(0)]);
            land.tread(&[way]);
            land.raze(&[yard(1)]);
            land.raise(&[((6, 5), 20.0), ((3, 0), 8.0)]);
            land.plant((9, 7));
            land.fell((4, 4));
            land.turn((2, 4), [Ground::Rock; 2]);
            land.turn((5, 5), [Ground::Path; 2]);
            assert!(matches!(land.touched.last(), Some(Touched::Looks(_))));
            // (it is that already)
            let count = land.touched.len();
            land.turn((5, 5), [Ground::Path; 2]);
            assert_eq!(land.touched.len(), count);
            // The same at once
            heights[56] = 20.0;
            heights[3] = 8.0;
            let mut other = Land::new(shape, heights, cover(true), &[(0, 0), (9, 7)]);
            let level = land.height(places[0][0], places[0][1]);
            other.build(&[yard(0)]);
            other.tread(&[way]);
            assert!((other.height(places[0][0], places[0][1]) - level).abs() < 1e-3);
            // And what is told to have changed is all that has
            let fine = shape.finer(6);
            for touched in land.touched() {
                match touched {
                    Touched::Nodes(area) => {
                        for piece in land.stirred(parts, area) {
                            let part = land.part(parts, piece);
                            for (i, (c, r)) in piece.all().enumerate() {
                                let at = (r * net.columns + c) as usize;
                                (net.heights[at], net.faces[at], net.mixes[at]) = (part.heights[i], part.faces[i], part.mixes[i]);
                            }
                        }
                    }
                    Touched::Looks(area) => {
                        for piece in land.stirred(parts, area) {
                            for ((c, r), looks) in piece.all().zip(land.looks(parts, piece)) {
                                net.mixes[(r * net.columns + c) as usize] = looks;
                            }
                        }
                    }
                    Touched::Roads(area) => {
                        for piece in fine.pieces(area.finer(6)) {
                            for (dot, new) in piece.all().zip(land.roads_on(6, piece)) {
                                roads[fine.index(dot)] = new;
                            }
                        }
                    }
                }
            }
            assert!(land.touched().is_empty());
            let new = other.net(parts);
            for i in 0..new.heights.len() {
                let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3);
                let at = (i as i32 % new.columns, i as i32 / new.columns);
                assert!(close(&net.heights[i], &new.heights[i]), "{round:?} {at:?}: {:?} {:?}", net.heights[i], new.heights[i]);
                assert!(close(&net.faces[i], &new.faces[i]), "{round:?} {at:?}: {:?} {:?}", net.faces[i], new.faces[i]);
                assert!(net.mixes[i].iter().zip(new.mixes[i]).all(|(a, b)| a.abs_diff(b) < 2), "{round:?} {at:?}");
            }
            assert!(roads.iter().zip(other.roads(6)).all(|(a, b)| a[0].abs_diff(b[0]) < 2 && a[1].abs_diff(b[1]) < 2));
            assert!(roads.iter().any(|dot| dot[1] > 200) && roads.iter().all(|dot| dot[1] <= dot[0]));
            // The picture says the same as the land
            let dots = (0..fine.rows).flat_map(|r| (0..fine.columns).map(move |c| (c, r)));
            for (dot, on) in dots.zip(other.roads(6)) {
                let [x, z] = fine.place(dot);
                assert_eq!((other.worn(x, z) * 255.0).round() as u8, on[0], "{round:?} {dot:?}");
            }
        }
    }

    #[test]
    fn roads_lie_on_the_land() {
        let mut land = land(Some(4), |_, _| Ground::Meadow);
        let [a, b] = [(3, 3), (4, 3)].map(|n| land.shape.place(n));
        let high = land.height(a[0] + 3.0, a[1]);
        land.tread(&[Way { from: a, to: b, wide: 1.0, paved: false }]);
        assert_eq!(land.height(a[0] + 3.0, a[1]), high);
        assert!(land.worn(a[0] + 3.0, a[1] + 0.2) > 0.99 && land.worn(a[0] + 3.0, a[1] + 0.8) < 0.01);
        let [right, _] = land.shape.again().unwrap();
        assert!(land.worn(a[0] + 3.0 + right[0], a[1] + right[1]) > 0.99);
    }

    #[test]
    fn below_trees_is_wood() {
        let land = land(None, |_, _| Ground::Meadow);
        assert!(land.here(4.0, 4.0).mix[WOOD] > 0.7);
        assert!(land.here(8.0, 4.0).mix[WOOD] < 0.01);
    }

    #[test]
    fn dark_grass_is_dark_without_trees() {
        let mut land = land(None, |_, _| Ground::Meadow);
        let wood = |land: &Land| land.mixes[land.shape.index((8, 4))][WOOD];
        land.turn((8, 4), [Ground::DarkMeadow; 2]);
        let dark = wood(&land);
        assert!(dark > 0.2, "{dark}");
        land.plant((8, 4));
        assert!(wood(&land) > dark + 0.2);
        land.fell((8, 4));
        assert_eq!(wood(&land), dark);
        land.turn((8, 4), [Ground::Meadow; 2]);
        assert_eq!(wood(&land), 0.0);
    }
}
