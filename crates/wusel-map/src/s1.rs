// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of The Settlers (the first game) for maps of one's own: names of
//! its things, the shades of its ground, and what can be built where.
//!
//! Its grounds come in shades that say how far the next other ground is:
//! water gets lighter towards the shore, a desert has a border of three.
//! Nobody paints these; they follow from what was painted ([`shades`]).

use crate::doc::{Document, Game, Layer, MAX_PLAYERS, Player, Resource};
use crate::grid::{Grid, SOUTH_EAST};
use crate::names;
use crate::s2::site;
use crate::sheet::Sheet;
use crate::terrain::{Kind, layer_of};
use crate::{Error, Result};
use wusel_formats_s1::content::object;
use wusel_formats_s1::map::{Cell, Map, Mineral, Size, World};

/// What is offered for painting: the innermost shade of each ground.
pub const WATER: u16 = 0;
pub const MEADOW: u16 = 5;
pub const DESERT: u16 = 10;
pub const MOUNTAIN: u16 = 13;
pub const SNOW: u16 = 15;
pub const PAINTED: [u16; 5] = [WATER, MEADOW, DESERT, MOUNTAIN, SNOW];

/// How many fish water has that is painted anew: the game gives its own 0 to 7.
pub const FISH: u8 = 4;

/// The last number of a ground.
const LAST: u16 = 15;
/// Largest amount of anything in the ground.
pub const MOST: i32 = 31;

/// Red, green, blue by number, for maps seen from far away: about what one sees in the game.
pub const COLOURS: [[u8; 3]; 16] = [
    [3, 3, 163], [3, 7, 171], [7, 15, 179], [15, 27, 187],
    [91, 143, 39], [75, 131, 27], [79, 123, 35], [103, 143, 43],
    [163, 119, 87], [171, 127, 91], [183, 135, 99],
    [155, 107, 75], [147, 99, 67], [139, 91, 63],
    [211, 211, 215], [235, 235, 239],
];
16] = [
    [27, 47, 131], [31, 55, 139], [39, 63, 147], [47, 75, 159],
    [91, 143, 39], [75, 131, 27], [79, 123, 35], [103, 143, 43],
    [187, 159, 67], [207, 175, 75], [219, 187, 83],
    [127, 107, 91], [119, 103, 91], [111, 99, 91],
    [207, 211, 219], [235, 239, 247],
];

/// The five grounds, whatever their shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Water,
    Grass,
    Desert,
    Mountain,
    Snow,
}

impl Class {
    fn of(number: u16) -> Self {
        match number {
            0..=3 => Class::Water,
            4..=7 => Class::Grass,
            8..=10 => Class::Desert,
            11..=13 => Class::Mountain,
            _ => Class::Snow,
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The number somebody paints with for ground of this kind, whatever its shade.
pub fn painted(number: u16) -> u16 {
    PAINTED[Class::of(number) as usize]
}

pub fn kind(number: u16) -> Option<Kind> {
    match number {
        0..=3 => Some(Kind::Water),
        4..=6 => Some(Kind::Grass),
        7 => Some(Kind::DryGrass),
        8..=10 => Some(Kind::Desert),
        11..=13 => Some(Kind::Mountain),
        // Nobody builds in the snow, but one can cross it.
        14..=LAST => Some(Kind::Rock),
        _ => None,
    }
}

/// Kinds of things: first number, how many, name.
const THINGS: [(u8, u8, &str); 14] = [
    (object::TREE, 8, "tree"),
    (object::PINE, 8, "pine"),
    (object::PALM, 4, "palm"),
    (object::WATER_TREE, 4, "water_tree"),
    // from a whole one to the last piece
    (object::STONE, 8, "stone"),
    (object::SANDSTONE, 2, "sandstone"),
    (object::CROSS, 1, "cross"),
    (object::STUMP, 1, "stump"),
    (object::SMALL_STONE, 2, "small_stone"),
    (object::SKELETON, 2, "skeleton"),
    (object::WATER_STONE, 2, "water_stone"),
    (object::CACTUS, 2, "cactus"),
    (object::DEAD_TREE, 1, "dead_tree"),
    (0, 0, ""),
];

/// The name of a thing without its game; `None` for numbers that are none.
pub fn name(number: u16) -> Option<String> {
    let found = THINGS.iter().find(|t| (u16::from(t.0)..u16::from(t.0) + u16::from(t.1)).contains(&number))?;
    Some(match found.1 {
        1 => found.2.to_owned(),
        _ => format!("{}_{}", found.2, number - u16::from(found.0) + 1),
    })
}

pub fn number(name: &str) -> Option<u16> {
    THINGS.iter().filter(|t| t.1 > 0).find_map(|&(first, count, kind)| {
        if count == 1 {
            return (kind == name).then_some(first.into());
        }
        let n: u8 = name.strip_prefix(kind)?.strip_prefix('_')?.parse().ok()?;
        (1..=count).contains(&n).then(|| u16::from(first) + u16::from(n) - 1)
    })
}

/// How things get in the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocks {
    Nothing,
    Tree,
    /// Only its own place.
    Own,
    Stone,
}

fn blocks(number: u16) -> Blocks {
    match number {
        8..=23 => Blocks::Tree,
        72..=79 => Blocks::Stone,
        83..=87 => Blocks::Nothing,
        24..=31 | 80..=92 => Blocks::Own,
        _ => Blocks::Nothing,
    }
}

/// Everything needed to look at many points of one map.
pub struct Rules<'a> {
    doc: &'a Document,
    grid: &'a Grid,
    /// By number of the object's name.
    blocks: Vec<Blocks>,
    starts: Vec<usize>,
}

impl<'a> Rules<'a> {
    pub fn new(doc: &'a Document, grid: &'a Grid) -> Self {
        let block = |name: &str| match names::object_number(Game::S1, name) {
            Some(n) => blocks(n),
            None if names::footprint(name).walk.is_some() => Blocks::Stone,
            None => Blocks::Nothing,
        };
        let mut by_name = vec![Blocks::Nothing];
        by_name.extend(doc.names().iter().map(|(_, n)| block(n)));
        let starts = doc.info().players.iter().filter_map(|p| p.start);
        let starts = starts.filter_map(|(x, y)| grid.index(x, y)).collect();
        Rules { doc, grid, blocks: by_name, starts }
    }

    fn around(&self, i: usize) -> [u16; 6] {
        self.grid.triangles_around(i).map(|t| t.map_or(0, |(j, second)| self.doc.get(layer_of(second), j)))
    }

    fn blocks(&self, i: usize) -> Blocks {
        self.blocks.get(usize::from(self.doc.get(Layer::Object, i))).copied().unwrap_or(Blocks::Nothing)
    }

    fn flag(&self, i: usize) -> bool {
        self.blocks(i) == Blocks::Nothing && self.around(i).iter().any(|&t| Class::of(t) != Class::Water)
    }

    /// The largest thing that can be built at a point: values of
    /// [`mod@site`].
    pub fn place(&self, i: usize) -> u16 {
        if !self.flag(i) {
            return site::NOTHING;
        }
        let around = self.around(i);
        let count = |of: std::ops::RangeInclusive<u16>| around.iter().filter(|t| of.contains(t)).count();
        let (even, grass, mountain) = (count(MEADOW..=MEADOW), count(4..=7), count(11..=13));
        let mut best = match (even, grass, mountain) {
            (6, ..) => site::CASTLE,
            (_, 6, _) => site::HUT,
            (_, _, 1..) if grass + mountain == 6 => site::MINE,
            _ => site::FLAG,
        };
        let near: Vec<usize> = self.grid.neighbours(i).collect();
        if best == site::CASTLE {
            let free = near.iter().all(|&j| matches!(self.blocks(j), Blocks::Nothing | Blocks::Tree));
            let ring = self.grid.around(i, 2).into_iter().filter(|&j| self.grid.distance(i, j) == 2);
            let heights = ring.map(|j| self.doc.get(Layer::Height, j));
            let (low, high) = heights.fold((u16::MAX, 0), |(low, high), h| (low.min(h), high.max(h)));
            if !free || high.saturating_sub(low) >= 9 {
                best = site::HUT;
            }
        }
        if near.iter().any(|&j| self.blocks(j) == Blocks::Stone) || !near.get(SOUTH_EAST).is_some_and(|&j| self.flag(j)) {
            best = site::FLAG;
        }
        best
    }

    /// The same, with the castles around.
    pub fn site(&self, i: usize) -> u16 {
        let best = self.place(i);
        let near = self.starts.iter().map(|&s| self.grid.distance(i, s)).min().unwrap_or(i32::MAX);
        match near {
            1 => site::NOTHING,
            2 => if best == site::MINE { best } else { best.min(site::HUT) },
            _ => best,
        }
    }

    /// Fish swim where both triangles of the point are water; ore lies where
    /// a mountain is near enough to dig for it.
    pub fn resource_fits(&self, i: usize, kind: Resource) -> bool {
        let own = [false, true].map(|second| Class::of(self.doc.get(layer_of(second), i)));
        match kind {
            Resource::Fish => own == [Class::Water; 2],
            Resource::Coal | Resource::Iron | Resource::Gold | Resource::Stone => {
                self.around(i).iter().any(|&t| (11..=14).contains(&t))
            }
            _ => false,
        }
    }
}

/// Which grounds touch a point, and which touch those around it.
struct Near<'a> {
    doc: &'a Document,
    grid: &'a Grid,
    /// Bits of [`Class`] at most so many steps away; 0: nobody has looked.
    within: [Sheet<u8>; 3],
}

impl Near<'_> {
    fn classes(&mut self, i: usize, steps: usize) -> u8 {
        if self.within[steps][i] == 0 {
            let found = match steps {
                0 => {
                    let around = self.grid.triangles_around(i).into_iter().flatten();
                    around.fold(0, |all, (j, second)| all | Class::of(self.doc.get(layer_of(second), j)).bit())
                }
                _ => {
                    let own = self.classes(i, steps - 1);
                    self.grid.neighbours(i).fold(own, |all, j| all | self.classes(j, steps - 1))
                }
            };
            self.within[steps][i] = found;
        }
        self.within[steps][i]
    }

    /// The shade a triangle should have.
    fn shade(&mut self, i: usize, second: bool) -> u16 {
        let old = self.doc.get(layer_of(second), i);
        let class = Class::of(old);
        let grid = self.grid;
        let corners = Grid::corners(grid.hex(i), second).map(|c| grid.at(c));
        let mut near = |steps: usize| corners.iter().flatten().fold(0, |all, &c| all | self.classes(c, steps));
        // how many steps to a ground of another kind, up to 3
        let mut depth = |others: u8| (0..3).find(|&steps| near(steps) & others != 0).unwrap_or(3) as u16;
        match class {
            Class::Water => 3 - depth(!Class::Water.bit()),
            Class::Desert => (8 + depth(!Class::Desert.bit())).min(DESERT),
            Class::Mountain => (11 + depth(!(Class::Mountain.bit() | Class::Snow.bit()))).min(MOUNTAIN),
            Class::Snow => (14 + depth(!Class::Snow.bit())).min(SNOW),
            Class::Grass => match near(0) {
                all if all & Class::Water.bit() != 0 => 4,
                all if all & Class::Desert.bit() != 0 => 7,
                all if all & (Class::Mountain.bit() | Class::Snow.bit()) != 0 => 6,
                // (the game's own worlds have the uneven kind on all high meadows)
                _ if old == 6 => 6,
                _ => MEADOW,
            },
        }
    }
}

/// The triangles among these whose shade does not fit their surroundings, and
/// the shades they should have.
pub fn shades(doc: &Document, grid: &Grid, triangles: impl Iterator<Item = (usize, bool)>) -> Vec<(usize, bool, u16)> {
    let within = [(); 3].map(|()| Sheet::new(0, grid.len()));
    let mut near = Near { doc, grid, within };
    let new = triangles.map(|(i, second)| (i, second, near.shade(i, second)));
    new.filter(|&(i, second, shade)| doc.get(layer_of(second), i) != shade).collect()
}

/// Whether a point lies at height 0 because water touches it.
pub fn is_shore(doc: &Document, grid: &Grid, i: usize) -> bool {
    grid.triangles_around(i).into_iter().flatten().any(|(j, second)| doc.get(layer_of(second), j) <= 3)
}

/// Whether all around a point is water.
pub fn is_open_sea(doc: &Document, grid: &Grid, i: usize) -> bool {
    grid.triangles_around(i).into_iter().flatten().all(|(j, second)| doc.get(layer_of(second), j) <= 3)
}

/// The size of the land as the game's rules want it; a name for how it is
/// divided matters only for numbered worlds.
fn size(doc: &Document) -> Result<Size> {
    let (w, h) = doc.size();
    Size::of_cells(w, h).ok_or_else(|| Error::Invalid(format!("no land of {w}×{h} points is possible")))
}

/// The land for a match, and where the castles stand.
pub fn world(doc: &Document) -> Result<Map> {
    if doc.ground() != Game::S1 {
        return Err(Error::Invalid("the map has the ground of another game".into()));
    }
    let mut numbers = vec![0u8];
    numbers.extend(doc.names().iter().map(|(_, n)| {
        names::object_number(Game::S1, n).and_then(|n| u8::try_from(n).ok()).unwrap_or(0)
    }));
    let cell = |i: usize| {
        let (mineral, amount) = match doc.resource(i) {
            Some((Resource::Coal, n)) => (Some(Mineral::Coal), n),
            Some((Resource::Iron, n)) => (Some(Mineral::Iron), n),
            Some((Resource::Gold, n)) => (Some(Mineral::Gold), n),
            Some((Resource::Stone, n)) => (Some(Mineral::Stone), n),
            Some((Resource::Fish, n)) => (None, n),
            _ => (None, 0),
        };
        Cell {
            height: doc.get(Layer::Height, i).min(31) as u8,
            up: doc.get(Layer::Ground, i).min(LAST) as u8,
            down: doc.get(Layer::Ground2, i).min(LAST) as u8,
            object: numbers.get(usize::from(doc.get(Layer::Object, i))).copied().unwrap_or(0),
            mineral: mineral.filter(|_| amount > 0),
            amount: amount.min(MOST as u8),
        }
    };
    Ok(Map { size: size(doc)?, cells: (0..doc.cells()).map(cell).collect() })
}

/// A world by its number as a map of one's own, for as many as play in it. Nobody has a place
/// there: they look for one when a match begins.
pub fn numbered(world: &World) -> Result<Document> {
    let mut doc = document(&world.map())?;
    let digits = world.number.to_string();
    let four = digits.as_bytes().chunks(4).map(|d| std::str::from_utf8(d).unwrap_or_default());
    doc.info.title = four.collect::<Vec<_>>().join(" ");
    let (across, down) = world.size.repeat();
    let once = if world.size.number() < 5 { 4 } else { 8 };
    let players = (once * usize::from(across) * usize::from(down)).min(MAX_PLAYERS);
    doc.info.players = vec![Player::default(); players];
    Ok(doc)
}

/// The same from what somebody types: 16 digits from 1 to 8, a size from 1 to 8, and how many of
/// them there are side by side and below each other.
pub fn numbered_by(number: &str, size: u8, (across, down): (u16, u16)) -> Result<Document> {
    let number = number.parse().map_err(|e| Error::Invalid(format!("{e}")))?;
    let once = Size::new(size).map_err(|e| Error::Invalid(e.to_string()))?;
    let size = once.repeated(across, down).ok_or_else(|| Error::Invalid("the world would be too large".into()))?;
    numbered(&World { number, size })
}

/// A world of the game as a map of one's own.
pub fn document(map: &Map) -> Result<Document> {
    let (w, h) = (map.size.columns(), map.size.rows());
    let side = |n: usize| u16::try_from(n).map_err(|_| Error::Invalid(format!("a map of {w}×{h} points")));
    let mut doc = Document::blank(Game::S1, 0, side(w)?, side(h)?);
    let layer = |of: &dyn Fn(&Cell) -> u16| map.cells.iter().map(of).collect::<Vec<u16>>();
    doc.set_layer(Layer::Height, layer(&|c| c.height.into()));
    doc.set_layer(Layer::Ground, layer(&|c| c.up.into()));
    doc.set_layer(Layer::Ground2, layer(&|c| c.down.into()));
    let resource = |c: &Cell| match c.mineral {
        Some(Mineral::Coal) => Resource::Coal.value(c.amount),
        Some(Mineral::Iron) => Resource::Iron.value(c.amount),
        Some(Mineral::Gold) => Resource::Gold.value(c.amount),
        Some(Mineral::Stone) => Resource::Stone.value(c.amount),
        None if c.amount > 0 && c.up <= 3 && c.down <= 3 => Resource::Fish.value(c.amount),
        None => 0,
    };
    doc.set_layer(Layer::Resource, layer(&resource));
    let mut objects = Vec::with_capacity(map.cells.len());
    for c in &map.cells {
        objects.push(match c.object {
            0 => 0,
            n => doc.names.add(&names::object(Game::S1, n.into()))?,
        });
    }
    doc.set_layer(Layer::Object, objects);
    doc.validate()?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Brush;
    use crate::edit::Editor;
    use crate::rings::Grow;
    use crate::tools::Tool;
    use wusel_formats_s1::map::MapNumber;

    fn numbered() -> Document {
        let number: MapNumber = "8667715887436237".parse().unwrap();
        document(&Map::generate(number, Size::MISSION)).unwrap()
    }

    #[test]
    fn a_world_there_and_back() {
        let number: MapNumber = "8667715887436237".parse().unwrap();
        let map = Map::generate(number, Size::MISSION);
        let doc = document(&map).unwrap();
        let back = world(&doc).unwrap();
        assert_eq!((back.size.columns(), back.size.rows()), (64, 64));
        assert!(back.cells == map.cells);
        assert_eq!(doc.object(2), "s1:pine_7");
        // it is as the game makes it: water lies flat
        let grid = doc.grid();
        let high = (0..grid.len()).filter(|&i| is_shore(&doc, &grid, i) && doc.get(Layer::Height, i) != 0).count();
        assert!(high * 50 < grid.len(), "{high}");
    }

    #[test]
    fn a_world_by_what_somebody_types() {
        let doc = numbered_by("8667715887436237", 3, (2, 1)).unwrap();
        assert_eq!((doc.size(), doc.info().players.len()), ((128, 64), 8));
        assert_eq!(doc.info().title, "8667 7158 8743 6237");
        // nobody has a place, and that is as it should be
        assert!(crate::check::is_playable(&crate::check::check(&doc)));
        assert!(numbered_by("9667715887436237", 3, (1, 1)).is_err());
        assert!(numbered_by("8667715887436237", 9, (1, 1)).is_err());
    }

    /// The rule finds the shades of the game's own worlds.
    #[test]
    fn shades_of_the_game() {
        let doc = numbered();
        let grid = doc.grid();
        let all = (0..grid.len()).flat_map(|i| [(i, false), (i, true)]);
        let wrong = shades(&doc, &grid, all);
        // (mountains follow the height there; only water and deserts are the same)
        let wrong = wrong.iter().filter(|(i, s, _)| {
            let old = doc.get(layer_of(*s), *i);
            matches!(Class::of(old), Class::Water | Class::Desert)
        });
        let wrong = wrong.count();
        assert!(wrong * 20 < 2 * grid.len(), "{wrong}");
    }

    #[test]
    fn painted_ground_gets_its_shades() {
        let mut e = Editor::new(Document::new(Game::S1, 0, 64, 64).unwrap());
        let paint = |id| Tool::Ground { mix: vec![(id, 1)], grow: Grow::Auto };
        let at = 30 * 64 + 30;
        e.stroke(&paint(WATER), &Brush::round(6), at, at, 1).unwrap();
        let ground = |e: &Editor, i| e.doc().get(Layer::Ground, i);
        assert_eq!(ground(&e, at), 0);
        assert_eq!((ground(&e, at + 5), ground(&e, at + 4)), (3, 2));
        assert_eq!((ground(&e, at + 6), ground(&e, at + 9)), (4, 5));
        assert_eq!((e.doc().get(Layer::Height, at), e.doc().get(Layer::Height, at + 6)), (0, 0));
        assert!(e.doc().get(Layer::Height, at + 7) <= 4);
        let hill = 10 * 64 + 10;
        e.stroke(&paint(MOUNTAIN), &Brush::round(6), hill, hill, 1).unwrap();
        assert_eq!((ground(&e, hill), ground(&e, hill + 5), ground(&e, hill + 6)), (13, 11, 6));
        let (doc, grid) = (e.doc(), *e.grid());
        let rules = Rules::new(doc, &grid);
        assert_eq!(rules.place(hill), site::MINE);
        assert_eq!(rules.place(hill + 20), site::CASTLE);
        assert_eq!(rules.place(at), site::NOTHING);
        assert!(rules.resource_fits(hill, Resource::Gold) && rules.resource_fits(at, Resource::Fish));
        assert!(e.undo() && e.undo() && !e.undo());
        assert_eq!(e.doc().get(Layer::Height, at), 10);
    }
}
