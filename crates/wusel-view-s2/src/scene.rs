// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the view draws: plain data, filled from the simulation (or a map file,
//! or by hand). The notions are those of Return to the Roots: every node has at
//! most one object, and figures belong to the node they stand on or come from.
//!
//! Only what is visible is needed in [`Scene::things`]:
//! [`crate::view::window`] tells which nodes that are. Everything about time is
//! in milliseconds of game time.

use crate::look::*;
use wusel_drawings::Kind;
use wusel_drawings::wares::Ware;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::palette::shades_of;
use wusel_formats_s2::terrain::{HEIGHT_STEP, Landscape, TRIANGLE_HEIGHT, TRIANGLE_WIDTH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RoadKind {
    /// On mountains the view takes the texture made for them.
    Normal = 1,
    /// For donkeys.
    Upgraded = 2,
    Boat = 3,
}

/// How much the player whose eyes we see through knows of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Fog {
    /// Black.
    Unseen = 0,
    /// Darker and without anything that moves. The caller passes what was
    /// there when it was seen last.
    Seen = 1,
    #[default]
    Visible = 2,
}

/// How far apart the nodes are drawn, in land pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// From a node to its eastern neighbour.
    pub width: i32,
    /// From one row to the next.
    pub height: i32,
    /// By how much one step of height lifts a node.
    pub step: i32,
}

impl Grid {
    /// Settlers II.
    pub const SECOND: Self =
        Self { width: TRIANGLE_WIDTH, height: TRIANGLE_HEIGHT, step: HEIGHT_STEP };
    /// Settlers I.
    pub const FIRST: Self = Self { width: 32, height: 20, step: 4 };

    /// Place of a node at height 0.
    pub fn flat(self, x: i32, y: i32) -> [i32; 2] {
        [x * self.width + (y & 1) * self.width / 2, y * self.height]
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::SECOND
    }
}

/// The land. All lists go row by row and have one entry per node.
///
/// The view compares the land with what is on the graphics card in every frame
/// and sends the rows that changed, so just change it.
#[derive(Debug, Clone)]
pub struct Land {
    pub landscape: Landscape,
    pub width: u16,
    /// Even, since the map goes on at its edges.
    pub height: u16,
    pub heights: Vec<u8>,
    /// Terrain numbers of the triangle that stands on its base with the tip at
    /// the node, and of the one to the right of it that stands on its tip.
    pub terrains: Vec<[u8; 2]>,
    /// 0 dark to 128 bright, 64 on flat land; from [`Land::shade`].
    pub light: Vec<u8>,
    /// Roads to the east, south-east and south-west.
    pub roads: Vec<[Option<RoadKind>; 3]>,
    /// Player number + 1, 0 for nobody. Only for the small map.
    pub owners: Vec<u8>,
    /// Border stones on the node and halfway to the east, south-east and
    /// south-west: player number + 1, 0 for none; from [`Land::set_stones`].
    pub stones: Vec<[u8; 4]>,
    pub fog: Vec<Fog>,
    /// By how many land pixels each node is lifted; empty: by its height. Another game's land
    /// has finer steps.
    pub lift: Vec<f32>,
    pub edges: Edges,
    pub grid: Grid,
    /// The lower edge of a joined map meets the upper one so many nodes further to the east:
    /// worlds of Settlers I.
    pub shift: u16,
    /// Only told to who shows all of it in a way of their own, as in 3D: Widelands has them.
    pub bridges: Vec<Bridge>,
    /// Which of our drawings of houses there may be in the match: to have them at hand.
    pub drawings: Vec<Kind>,
}

/// A road over the water.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bridge {
    pub x: u16,
    pub y: u16,
    /// From that node to the east, the south-east or the south-west, as in [`Land::roads`].
    pub way: u8,
    /// For a busy road.
    pub busy: bool,
}

/// What is beyond the edges of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edges {
    /// The map goes on at its other side.
    #[default]
    Joined,
    /// Nothing. The left and right edges lean to the left as they do on maps of Settlers III
    /// and IV: every second row begins half a node farther left than the one above.
    Leaning,
}

impl Land {
    /// Flat and visible, without roads and borders.
    pub fn new(landscape: Landscape, width: u16, height: u16, terrain: u8) -> Self {
        let nodes = width as usize * height as usize;
        Self {
            landscape,
            width,
            height,
            heights: vec![10; nodes],
            terrains: vec![[terrain; 2]; nodes],
            light: vec![64; nodes],
            roads: vec![[None; 3]; nodes],
            owners: vec![0; nodes],
            stones: vec![[0; 4]; nodes],
            fog: vec![Fog::Visible; nodes],
            lift: Vec::new(),
            edges: Edges::Joined,
            grid: Grid::SECOND,
            shift: 0,
            bridges: Vec::new(),
            drawings: Vec::new(),
        }
    }

    /// Terrain, heights and light of a map file, everything visible.
    pub fn from_map(map: &wusel_formats_s2::map::Map) -> wusel_formats_s2::Result<Self> {
        let (width, height) = (map.header.width, map.header.height);
        let mut land = Self::new(map.landscape()?, width, height, 0);
        for y in 0..height {
            for x in 0..width {
                let i = land.index(x, y);
                land.heights[i] = map.at(wusel_formats_s2::map::Layer::Height, x, y);
                let (a, b) = map.terrains(x, y);
                land.terrains[i] = [a, b];
            }
        }
        land.shade_all();
        Ok(land)
    }

    pub fn index(&self, x: u16, y: u16) -> usize {
        y as usize * self.width as usize + x as usize
    }

    /// The node on the map for one beyond its edges.
    pub fn wrap(&self, x: i32, y: i32) -> (u16, u16) {
        let height = self.height.max(1) as i32;
        let x = x + y.div_euclid(height) * self.shift as i32;
        (x.rem_euclid(self.width.max(1) as i32) as u16, y.rem_euclid(height) as u16)
    }

    /// Height of a node, also beyond the edges.
    pub fn height_at(&self, x: i32, y: i32) -> i32 {
        let (x, y) = self.wrap(x, y);
        self.heights[self.index(x, y)] as i32
    }

    /// Place of a node in land pixels; goes on beyond the edges.
    pub fn place(&self, x: i32, y: i32) -> [f32; 2] {
        let [px, py] = self.grid.flat(x, y);
        let (nx, ny) = self.wrap(x, y);
        [px as f32, py as f32 - self.lift_of(self.index(nx, ny))]
    }

    /// How far a node is lifted, in land pixels.
    pub fn lift_of(&self, node: usize) -> f32 {
        self.lift.get(node).copied().unwrap_or(self.heights[node] as f32 * self.grid.step as f32)
    }

    pub(crate) fn highest(&self) -> f32 {
        match self.lift.is_empty() {
            true => self.heights.iter().copied().max().unwrap_or(0) as f32 * self.grid.step as f32,
            false => self.lift.iter().copied().fold(0.0, f32::max),
        }
    }

    /// Where a node of the map lies between the edges.
    pub fn home(&self, x: u16, y: u16) -> (i32, i32) {
        let (x, y) = (x as i32, y as i32);
        match self.edges {
            Edges::Joined => (x, y),
            Edges::Leaning => ((x + (y + 1) / 2).rem_euclid(self.width.max(1) as i32) - (y + 1) / 2, y),
        }
    }

    /// The middle of a view, kept on the map.
    pub fn keep(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.size().map(|s| s.max(1.0));
        match self.edges {
            Edges::Joined => {
                let x = x + y.div_euclid(h) * (self.shift as i32 * self.grid.width) as f32;
                [x.rem_euclid(w), y.rem_euclid(h)]
            }
            Edges::Leaning => {
                let y = y.clamp(0.0, h);
                let left = -y * (self.grid.width / 2) as f32 / self.grid.height as f32;
                [x.clamp(left, left + w), y]
            }
        }
    }

    /// Is there anything at this place, which may lie beyond the edges?
    pub fn holds(&self, x: i32, y: i32) -> bool {
        match self.edges {
            Edges::Joined => true,
            Edges::Leaning => {
                (0..self.height as i32).contains(&y) && (0..self.width as i32).contains(&(x + (y + 1) / 2))
            }
        }
    }

    /// The way from a node to its neighbour in land pixels.
    pub fn way(&self, x: i32, y: i32, to: Direction) -> [f32; 2] {
        let (nx, ny) = neighbour(x, y, to);
        let (a, b) = (self.place(x, y), self.place(nx, ny));
        [b[0] - a[0], b[1] - a[1]]
    }

    /// Size of the map in land pixels.
    pub fn size(&self) -> [f32; 2] {
        let (w, h) = (self.width as i32 * self.grid.width, self.height as i32 * self.grid.height);
        [w as f32, h as f32]
    }

    /// The light of a node, from its own and its neighbours' heights; the same
    /// numbers as in the original's map files.
    pub fn shade(&self, x: u16, y: u16) -> u8 {
        let (x, y) = (x as i32, y as i32);
        let own = self.height_at(x, y);
        let up = |(x, y): (i32, i32)| self.height_at(x, y) - own;
        // Two to the west and one down.
        let west_south_west = (x - 2 + (y & 1), y + 1);
        let light = 64 + 9 * up(neighbour(x, y, Direction::NorthEast))
            - 3 * up((x - 2, y))
            - 6 * up((x - 1, y))
            - 9 * up(west_south_west);
        light.clamp(0, 128) as u8
    }

    pub fn shade_all(&mut self) {
        self.light = self.nodes().map(|(x, y)| self.shade(x, y)).collect();
    }

    /// After a node's height changed: the light of all nodes it matters to.
    pub fn shade_around(&mut self, x: u16, y: u16) {
        for dy in -1..=1 {
            for dx in -2..=2 {
                let (nx, ny) = self.wrap(x as i32 + dx, y as i32 + dy);
                let i = self.index(nx, ny);
                self.light[i] = self.shade(nx, ny);
            }
        }
    }

    /// Sets the border stones from [`Self::owners`].
    pub fn set_stones(&mut self) {
        let owner = |(x, y): (i32, i32)| {
            let (x, y) = self.wrap(x, y);
            self.owners[self.index(x, y)]
        };
        let border = |(x, y): (i32, i32), of: u8| {
            of != 0
                && owner((x, y)) == of
                && Direction::ALL.iter().any(|&d| owner(neighbour(x, y, d)) != of)
        };
        self.stones = self
            .nodes()
            .map(|(x, y)| {
                let at = (x as i32, y as i32);
                let own = owner(at);
                if !border(at, own) {
                    return [0; 4];
                }
                let halfway = |d| if border(neighbour(at.0, at.1, d), own) { own } else { 0 };
                [
                    own,
                    halfway(Direction::East),
                    halfway(Direction::SouthEast),
                    halfway(Direction::SouthWest),
                ]
            })
            .collect();
    }

    /// Adds or removes a piece of road from a node to a neighbour.
    pub fn set_road(&mut self, x: u16, y: u16, to: Direction, road: Option<RoadKind>) {
        let (at, to) = match to {
            Direction::East | Direction::SouthEast | Direction::SouthWest => ((x, y), to as usize),
            _ => {
                let (nx, ny) = neighbour(x as i32, y as i32, to);
                (self.wrap(nx, ny), to as usize - 3)
            }
        };
        let i = self.index(at.0, at.1);
        self.roads[i][to] = road;
    }

    fn nodes(&self) -> impl Iterator<Item = (u16, u16)> + use<> {
        let width = self.width;
        (0..self.height).flat_map(move |y| (0..width).map(move |x| (x, y)))
    }
}

/// The next node; may lie beyond the edge of the map.
pub fn neighbour(x: i32, y: i32, to: Direction) -> (i32, i32) {
    let odd = y & 1;
    match to {
        Direction::East => (x + 1, y),
        Direction::SouthEast => (x + odd, y + 1),
        Direction::SouthWest => (x - 1 + odd, y + 1),
        Direction::West => (x - 1, y),
        Direction::NorthWest => (x - 1 + odd, y - 1),
        Direction::NorthEast => (x + odd, y - 1),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Player {
    pub nation: Nation,
    pub folk: Folk,
    /// On the minimap.
    pub color: [u8; 3],
    /// Bright to dark, for the pictures. The game's own colours change their hue
    /// from shade to shade, see [`crate::s2look::S2Look::player`].
    pub shades: [[u8; 3]; 4],
    /// Marks the border in a match of another game: as in [`Foreign`].
    pub stone: Option<Part>,
}

impl Player {
    /// With any colour.
    pub fn new(nation: Nation, color: [u8; 3]) -> Self {
        Self { nation, folk: nation.into(), color, shades: shades_of(color), stone: None }
    }
}

/// Something on a node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thing {
    pub x: u16,
    pub y: u16,
    /// Number in [`Scene::players`]; no matter for nature.
    pub player: u8,
    /// Whoever moves keeps this number, and nobody else has it. 0 if the match does not tell.
    pub number: u32,
    pub what: What,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Building(BuildingInfo),
    Fire(FireInfo),
    /// The first good is the first to be fetched.
    Flag { kind: FlagKind, goods: [Option<Good>; 8] },
    /// Animals may have a [`Way`].
    Nature(NatureInfo, Option<Way>),
    /// A ship being built, percent.
    ShipSite(u8),
    /// With a [`Way`], the view chooses the steps of [`Pose::Walk`] by itself:
    /// just say `Pose::Walk { cycle: 0.0 }`.
    Settler(SettlerInfo, Option<Way>),
    Ship(ShipInfo, Option<Way>),
    /// Settlers II has nothing like it: only [`Foreign::whole`] is drawn. `way`: for somebody who
    /// walks to the neighbour in that direction.
    Other { group: Group, way: Option<(Direction, Way)> },
}

/// What a match of another game knows about a thing beside what Settlers II would call it. The
/// pictures of the parts are those of the look that has [`Look::other`], their places as in all
/// parts: land pixels from the thing's point.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Foreign {
    /// The thing as its own game shows it, for looks that have no other picture of it.
    pub whole: Vec<Part>,
    /// The same for each good at a flag as `whole` for the flag; for a building the good that
    /// lies before a stand-in ([`BuildingInfo::heap`]).
    pub goods: Vec<Part>,
    /// For looks that know them, [`Look::foreign_good`]: what lies at the same place as in `goods`.
    pub wares: Vec<Option<Ware>>,
    /// Drawn over it wherever it does not look as in its own game: what others have no picture
    /// of, such as a good that somebody carries.
    pub beside: Vec<Part>,
    /// Always drawn over it: the health of a soldier, a mark.
    pub over: Vec<Part>,
    /// The thing is so far from where it would be otherwise, land pixels: on a bridge.
    pub shift: [f32; 2],
}

pub use wusel_formats_s2::content::Good;

/// Where between the nodes somebody is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// On the way to the neighbour in his direction, 0 to 1. If a building
    /// stands at the upper end, the way starts or ends at its door.
    ToNext(f32),
    /// Beside the building's door, in land pixels: builders.
    FromDoor([f32; 2]),
}

/// A stone thrown by a catapult.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub flight: Progress,
    /// After the stone hit the ground.
    pub bursting: Option<Progress>,
}

/// A symbol for the person playing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub x: u16,
    pub y: u16,
    /// Halfway to a neighbour instead of on the node.
    pub toward: Option<Direction>,
    pub what: MarkInfo,
    /// The symbol of the match's own game, if that is not Settlers II, as in [`Foreign`].
    pub other: Option<Part>,
}

impl Mark {
    pub fn new(x: u16, y: u16, what: MarkInfo) -> Self {
        Self { x, y, toward: None, what, other: None }
    }

    /// The first game's symbols while a road is planned: a sign at each neighbour that tells how
    /// steep the way is, or that there is none.
    pub fn road_of_first(
        land: &Land,
        (x, y): (u16, u16),
        next: &[(Direction, bool)],
        back: Option<Direction>,
    ) -> Vec<Self> {
        let (fx, fy) = (x as i32, y as i32);
        let sign = |d: Direction| {
            let (nx, ny) = neighbour(fx, fy, d);
            let (nx, ny) = land.wrap(nx, ny);
            let up = land.height_at(nx as i32, ny as i32) - land.height_at(fx, fy);
            let what = match () {
                _ if back == Some(d) => MarkInfo::RoadBack,
                _ if next.iter().any(|n| n.0 == d) => MarkInfo::RoadNext(up.clamp(-4, 4) as i8),
                _ => MarkInfo::RoadBlocked,
            };
            Self::new(nx, ny, what)
        };
        std::iter::once(Self::new(x, y, MarkInfo::RoadEnd)).chain(Direction::ALL.map(sign)).collect()
    }

    /// The symbols while a road is planned that has come to a node.
    /// `next`: the neighbours it can go on to, and whether there is a flag.
    /// `back`: the way it came.
    pub fn road(
        land: &Land,
        (x, y): (u16, u16),
        next: &[(Direction, bool)],
        back: Option<Direction>,
    ) -> Vec<Self> {
        let (fx, fy) = (x as i32, y as i32);
        let at = |d| {
            let (nx, ny) = neighbour(fx, fy, d);
            land.wrap(nx, ny)
        };
        let mut marks = vec![Self::new(x, y, MarkInfo::RoadEnd)];
        for &(d, flag) in next {
            let (nx, ny) = at(d);
            let up = land.height_at(nx as i32, ny as i32) - land.height_at(fx, fy);
            let steep = match up.abs() {
                0 => 0,
                1 => 1,
                2..=3 => 2,
                4..=5 => 3,
                _ => 0,
            };
            let slope = MarkInfo::RoadNext(steep * up.signum() as i8);
            if flag {
                marks.push(Self { toward: Some(d), ..Self::new(x, y, slope) });
                marks.push(Self::new(nx, ny, MarkInfo::Selected));
            } else {
                marks.push(Self::new(nx, ny, slope));
            }
        }
        if let Some((nx, ny)) = back.map(at) {
            marks.push(Self::new(nx, ny, MarkInfo::RoadBack));
        }
        marks
    }
}

/// Everything to be drawn in one frame.
#[derive(Debug, Clone)]
pub struct Scene {
    pub land: Land,
    pub players: Vec<Player>,
    /// In any order. At one node the object comes before the figures.
    pub things: Vec<Thing>,
    /// For each of the things, in a match of a game that is not Settlers II; else empty.
    pub others: Vec<Foreign>,
    pub shots: Vec<Shot>,
    /// In the order in which they are drawn, above everything else.
    pub marks: Vec<Mark>,
    /// Game time in milliseconds; it moves trees, water and flags.
    pub time: u32,
}

impl Scene {
    /// Nothing but land.
    pub fn new(land: Land, players: Vec<Player>) -> Self {
        let (things, others) = (Vec::new(), Vec::new());
        Self { land, players, things, others, shots: Vec::new(), marks: Vec::new(), time: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_go_there_and_back() {
        for (x, y) in [(4, 4), (4, 5), (0, 0), (-3, -3)] {
            for (i, &d) in Direction::ALL.iter().enumerate() {
                let (nx, ny) = neighbour(x, y, d);
                assert_eq!(neighbour(nx, ny, Direction::ALL[(i + 3) % 6]), (x, y));
                let (a, b) = (Grid::SECOND.flat(x, y), Grid::SECOND.flat(nx, ny));
                let expect = [[56, 0], [28, 28], [-28, 28], [-56, 0], [-28, -28], [28, -28]][i];
                assert_eq!([b[0] - a[0], b[1] - a[1]], expect);
            }
        }
    }

    #[test]
    fn light() {
        let mut land = Land::new(Landscape::Greenland, 8, 8, 8);
        assert_eq!(land.shade(3, 3), 64);
        land.heights[3 * 8 + 3] += 2;
        land.shade_around(3, 3);
        let around = land.light.clone();
        land.shade_all();
        assert_eq!(land.light, around);
        // 2 * (-9 + 3 + 6 + 9)
        assert_eq!(land.light[3 * 8 + 3], 82);
        assert_eq!(land.light[3 * 8 + 4], 52);
    }

    #[test]
    fn stones_around_a_country() {
        let mut land = Land::new(Landscape::Greenland, 12, 12, 8);
        for y in 3..8 {
            for x in 3..8 {
                land.owners[y * 12 + x] = 2;
            }
        }
        land.set_stones();
        assert_eq!(land.stones[5 * 12 + 5], [0; 4]);
        assert_eq!(land.stones[3 * 12 + 4][..2], [2, 2]);
        assert_eq!(land.stones[3 * 12 + 7][1], 0);
        assert_eq!(land.stones.iter().filter(|s| s[0] == 2).count(), 16);
        assert_eq!(land.stones[0], [0; 4]);
    }

    #[test]
    fn roads_are_kept_at_the_upper_node() {
        let mut land = Land::new(Landscape::Greenland, 8, 8, 8);
        land.set_road(0, 0, Direction::NorthWest, Some(RoadKind::Boat));
        assert_eq!(land.roads[7 * 8 + 7][1], Some(RoadKind::Boat));
        land.set_road(3, 3, Direction::West, Some(RoadKind::Normal));
        assert_eq!(land.roads[3 * 8 + 2][0], Some(RoadKind::Normal));
    }

    #[test]
    fn planned_road() {
        let mut land = Land::new(Landscape::Greenland, 8, 8, 8);
        land.heights[3 * 8 + 4] = 13;
        land.heights[3 * 8 + 2] = 9;
        let marks = Mark::road(
            &land,
            (3, 3),
            &[(Direction::East, false), (Direction::West, true)],
            Some(Direction::SouthEast),
        );
        let what: Vec<_> = marks.iter().map(|m| (m.x, m.y, m.what)).collect();
        assert_eq!(what, [
            (3, 3, MarkInfo::RoadEnd),
            (4, 3, MarkInfo::RoadNext(2)),
            (3, 3, MarkInfo::RoadNext(-1)),
            (2, 3, MarkInfo::Selected),
            (4, 4, MarkInfo::RoadBack),
        ]);
    }
}
