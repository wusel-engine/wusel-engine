// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of all games as the same kind of land with the same kinds of things on it. Every
//! node, height, triangle, tree and stone is where the game has it.

use std::path::Path;

use anyhow::{Context, Result, bail};
use wusel_formats_s2::content::MapPicture;
use wusel_formats_s2::terrain::{HEIGHT_STEP, Landscape, TRIANGLE_HEIGHT, TRIANGLE_WIDTH};
use wusel_gpu3d::Slant;
use wusel_land::{Cover, Ground, Land, Shape, chance};

use crate::houses::Town;
use crate::pose::Flat;

/// Something that grows or lies about: which model, and how large beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct What {
    /// `things/<file>.glb`
    pub file: &'static str,
    /// Measured on the pictures of the old games; 1 is as large as in the fourth, where trees are
    /// about nine units high
    pub size: f32,
    /// From 0 to 1 how much is left of a rock, whose variants go from small to large
    pub left: Option<f32>,
    pub sort: Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Tree,
    Rock,
    /// Whatever isn't in the way
    Small,
    /// Somebody made it, so there is only one like it, as large as it is and always with its front to +z
    Made,
    /// And whose it is
    Flag(usize),
}

pub const fn tree(file: &'static str, size: f32) -> What {
    What { file, size, left: None, sort: Sort::Tree }
}

pub const fn rock(file: &'static str, size: f32) -> What {
    What { file, size, left: None, sort: Sort::Rock }
}

pub const fn small(file: &'static str, size: f32) -> What {
    What { file, size, left: None, sort: Sort::Small }
}

pub const fn made(file: &'static str, size: f32) -> What {
    What { file, size, left: None, sort: Sort::Made }
}

pub struct Thing {
    pub what: What,
    pub node: (i32, i32),
}

/// Nodes of the Tenth's land from field to field.
const FINE: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    First,
    Second,
    Third,
    Fourth,
    /// The second game once more, ten years later and with a map format of its own
    Tenth,
}

/// What a land looks like: the same kinds of ground, trees and houses look different in each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Country {
    #[default]
    Green,
    /// That of the second game: green, with a savannah where others have a desert
    Plains,
    /// That of the Tenth: green, but its earth is khaki
    Khaki,
    /// Burned by volcanoes: olive and brown, with bare trees and moors
    Waste,
    /// Under snow
    Winter,
}

/// What a country does to all that grows there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Coat {
    None,
    Snow,
    /// Its leaves are as dry as straw
    Dry,
}

impl From<Landscape> for Country {
    fn from(landscape: Landscape) -> Country {
        match landscape {
            Landscape::Greenland => Country::Plains,
            Landscape::Wasteland => Country::Waste,
            Landscape::Winterworld => Country::Winter,
        }
    }
}

impl Country {
    /// A tree of the kind the second game has this number for.
    fn tree(self, kind: u8) -> What {
        let kind = usize::from(kind % 9);
        match self {
            Country::Green | Country::Plains | Country::Khaki => [
                tree("cypress", 0.95),
                tree("birch", 0.95),
                tree("round", 0.85),
                tree("palm", 0.75),
                tree("palm", 0.8),
                tree("lowpalm", 1.4),
                tree("pine", 0.62),
                tree("copper", 0.82),
                tree("fir", 1.0),
            ][kind],
            Country::Waste => [
                tree("dead", 1.4),
                tree("willow", 0.72),
                tree("dead", 1.25),
                tree("willow", 0.78),
                tree("dead", 1.5),
                tree("lowpalm", 1.4),
                tree("dead", 1.3),
                tree("copper", 0.82),
                tree("willow", 0.82),
            ][kind],
            Country::Winter => [
                tree("cypress", 0.95),
                tree("birch", 0.95),
                tree("fir", 0.85),
                tree("palm", 0.75),
                tree("palm", 0.8),
                tree("lowpalm", 1.4),
                tree("pine", 0.62),
                tree("fir", 0.92),
                tree("fir", 1.0),
            ][kind],
        }
    }

    /// How something that grows or lies about there differs from the same elsewhere: its tint, and what
    /// happened to it.
    pub(crate) fn coat(self, file: &str) -> ([f32; 3], Coat) {
        match (self, file) {
            (Country::Waste, "dead") => ([1.5, 1.2, 1.05], Coat::None),
            (Country::Waste, "willow") => ([1.6, 0.78, 0.36], Coat::Dry),
            (Country::Waste, "grass" | "fern" | "bush") => ([1.3, 1.05, 0.5], Coat::Dry),
            // (that is how its pictures have them: fields and palms stay as they are)
            (Country::Winter, "palm" | "lowpalm" | "wheat" | "vines" | "pile") => ([1.0; 3], Coat::None),
            (Country::Winter, _) => ([1.0; 3], Coat::Snow),
            // The 10th's are of black lava, those of the second game of pale stone
            (_, "spire" | "peak" | "crag") => ([1.9, 1.75, 1.6], Coat::None),
            _ => ([1.0; 3], Coat::None),
        }
    }
}

/// How many pictures of the charburner's pile there are: four while the wood is put up, three while it gets its
/// cover, one that smoulders, five while the cover comes off, six while the coal is taken away, and what is left.
pub const STAGES: usize = 20;

impl Game {
    /// The land of a world of the first or the second game with so many nodes each way.
    pub fn shape(self, width: u16, height: u16) -> Shape {
        let (columns, rows) = (i32::from(width), i32::from(height));
        match self {
            // (from its lower edge one comes to the upper one straight, not along the slanted columns)
            Game::Second => Shape { columns, rows, field: SECOND.field, round: Some(rows / 2) },
            _ => Shape { columns, rows, field: FIRST.field, round: Some(0) },
        }
    }

    /// The node at these coordinates of the game.
    pub fn node(self, shape: &Shape, (x, y): (i32, i32)) -> (i32, i32) {
        if self == Game::Tenth {
            // Its rows count from the south, and every second one begins half a field further right
            let step = self.step();
            return corner(shape, x * step + y.rem_euclid(2) * step / 2, y * step);
        }
        // In the second game every second row begins half a field further right, here every row
        // half a field further left. (The first one is played on the same fields)
        let x = if matches!(self, Game::First | Game::Second) { x + (y + 1) / 2 } else { x };
        if shape.round.is_some() { (x.rem_euclid(shape.columns), y) } else { (x, y) }
    }

    /// The other way round.
    pub fn told(self, shape: &Shape, (c, r): (i32, i32)) -> (i32, i32) {
        let r = if shape.round.is_some() { r.rem_euclid(shape.rows) } else { r };
        match self {
            Game::First | Game::Second => ((c - (r + 1) / 2).rem_euclid(shape.columns), r),
            Game::Tenth => ((c - (r + 1) / 2).div_euclid(self.step()), (shape.rows - 1 - r) / self.step()),
            _ => (c, r),
        }
    }

    /// The node at these coordinates of the grid of heights, which is the same but in the Tenth.
    pub fn fine(self, shape: &Shape, (x, y): (i32, i32)) -> (i32, i32) {
        if self == Game::Tenth { corner(shape, x, y) } else { self.node(shape, (x, y)) }
    }

    /// Nodes from field to field: the land of the Tenth is finer than what is built on it.
    pub fn step(self) -> i32 {
        if self == Game::Tenth { FINE } else { 1 }
    }

    /// Do houses have a flag, to which their roads lead?
    pub fn flags(self) -> bool {
        matches!(self, Game::First | Game::Second | Game::Tenth)
    }

    /// A tree of the kind the game has this number for.
    pub fn tree(self, kind: u8, country: Country) -> What {
        match self {
            // (played by the rules of the second game, whose kinds these are)
            Game::First => match kind {
                0 | 8 => tree("fir", 0.55),
                _ => tree(["round", "roundblue"][usize::from(kind % 2)], 0.55),
            },
            Game::Second | Game::Fourth | Game::Tenth => country.tree(kind),
            Game::Third => match kind {
                2 | 3 => tree("gnarled", 1.08),
                4 | 5 => tree("gnarled", 0.82),
                10 | 11 => tree("palm", 1.08),
                n if n % 2 == 0 => tree("round", 1.26),
                _ => tree("roundblue", 1.26),
            },
        }
    }

    /// What the ground with this number is.
    pub fn ground(self, landscape: Landscape, id: u8) -> Ground {
        if self == Game::First { first_ground(id) } else { terrain(landscape, id) }
    }

    /// What lies about, by the picture the game has for it.
    pub fn lying(self, picture: MapPicture) -> Option<What> {
        match picture {
            // (there straw on bare earth, here weeds in the green)
            MapPicture::Map(number) => decoration(number).map(|what| match what.file {
                STUBBLE if self == Game::First => What { size: 0.75, left: Some(0.9), ..what },
                _ => what,
            }),
            MapPicture::Mission { file, index } => found_there(file, index),
            MapPicture::First(number) => first_object(number.try_into().ok()?),
        }
    }

    /// How many blocks of granite lie on one heap at most.
    pub fn blocks(self) -> u8 {
        if self == Game::First { 8 } else { 6 }
    }

    /// Granite to be cut, of which so much is left.
    pub fn granite(self, left: f32) -> What {
        let (file, size, left) = match self {
            // (without the spire that only whole heaps of the second game have)
            Game::First => ("heap", 0.55, left * 0.8),
            Game::Second => ("heap", 1.0, left),
            Game::Tenth => ("granite", 0.9, left),
            Game::Third => ("granite", 1.0, left),
            Game::Fourth => ("granite", 1.1, left),
        };
        What { file, size, left: Some(left), sort: Sort::Rock }
    }

    /// How far the edge of such a heap is from its middle, to the side.
    pub fn edge(self, left: f32) -> f32 {
        self.granite(left).size * (0.75 + 2.45 * left)
    }

    /// Of these fields.
    pub fn field(self, wine: bool, grown: f32) -> What {
        let size = match self {
            Game::First => 0.7,
            Game::Second | Game::Tenth => 1.0,
            Game::Third => 0.75,
            Game::Fourth => 0.5,
        };
        let (file, size) = if wine { ("vines", 1.0) } else { ("wheat", size) };
        What { file, size, left: Some(grown), sort: Sort::Small }
    }

    /// The charburner's pile at one of its [`STAGES`].
    pub fn pile(self, stage: usize) -> What {
        What { file: "pile", size: 1.0, left: Some((stage as f32 + 0.5) / STAGES as f32), sort: Sort::Small }
    }
}

pub struct Found {
    pub game: Game,
    pub land: Land,
    pub things: Vec<Thing>,
    /// A node to look at first: where a player begins
    pub start: (i32, i32),
    /// Width of a field and height of a row on the picture of the old game
    pub pixels: [f32; 2],
    /// How much larger the ground is painted than in the fourth game: from the old camera of the
    /// other games one sees more land
    pub large: f32,
    pub country: Country,
}

/// Units from node to node, so that a person is about 1.9 high in all games.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub field: f32,
    pub pixels: [f32; 2],
    /// Pixels a node moves up for one step of its height
    pub step: f32,
}

pub const FIRST: Scale = Scale { field: 3.6, pixels: [32.0, 20.0], step: 4.0 };
/// Heights are told in steps of its files; a person is as high as there.
pub const FOURTH: Scale = Scale { field: 1.5, pixels: [24.0, 12.0], step: 0.051_562_5 * 24.0 };
/// Its heights are told in steps of two pixels; people and houses are as large as in the fourth.
pub const THIRD: Scale = Scale { field: 1.5, pixels: [16.0, 9.0], step: 2.0 };
pub const SECOND: Scale = Scale { field: 6.0, pixels: [TRIANGLE_WIDTH as f32, TRIANGLE_HEIGHT as f32], step: HEIGHT_STEP as f32 };

/// So much of a height is left in 3D. The flat pictures show a mountain by its height alone; here one looks at it from
/// the side, and as high as there it is far too steep to build on by the look of it.
const LOWER: f32 = 0.5;

impl Scale {
    /// Units for one step of height: on the slanted picture all heights are shorter, and here they are [`LOWER`].
    pub fn rise(&self) -> f32 {
        let tilt = Slant::tilt_of(self.pixels[0], self.pixels[1]);
        LOWER * self.step * self.field / self.pixels[0] / tilt.cos()
    }

    /// What a camera has to know of it.
    pub fn flat(&self) -> Flat {
        Flat { pixels: self.pixels, field: self.field, lift: self.step / self.rise() }
    }
}

/// What a map's file says.
pub struct Known {
    pub game: Game,
    pub shape: Shape,
    pub heights: Vec<f32>,
    pub cover: Cover,
    pub things: Vec<Thing>,
    pub start: (i32, i32),
    pub scale: Scale,
    pub large: f32,
    pub country: Country,
}

/// Reads maps that this crate knows nothing about; `None` for all others.
pub type Reader<'a> = &'a dyn Fn(&str) -> Option<Result<Known>>;

/// `s1:<number of the world>`, a file, one that `reader` knows, or `show:<name>+<name>…` for models side by side on a
/// meadow. A list of what stands in a game played on it (see [`Town::read`]) says what has grown
/// and been trodden there since.
pub fn read(name: &str, list: Option<&Path>, reader: Reader) -> Result<(Found, Option<Town>)> {
    if let Some(names) = name.strip_prefix("show:") {
        return Ok((show(names), Some(Town::default())));
    }
    let mut map = file(name, reader)?;
    let town = list.map(|list| {
        let text = std::fs::read_to_string(list).with_context(|| list.display().to_string())?;
        Town::read(&text, map.game, &map.shape)
    });
    let town = town.transpose()?;
    if let Some(town) = &town {
        town.grow((map.game, map.country), &map.shape, &mut map.things);
        // (a world of the first game doesn't say where one begins)
        let castle = town.houses.iter().find(|h| h.name == "Headquarters");
        if let Some(castle) = castle.filter(|_| map.game == Game::First) {
            map.start = castle.node;
        }
        if let Cover::Nodes(cover) = &mut map.cover {
            for path in &town.paths {
                cover[map.shape.index(*path)] = Ground::Path;
            }
        }
    }
    let woods = map.things.iter().filter(|t| t.what.sort == Sort::Tree && t.what.file != "dead");
    let woods: Vec<_> = woods.map(|t| t.node).collect();
    let land = Land::new(map.shape, map.heights, map.cover, &woods);
    let Known { game, things, start, scale, large, country, .. } = map;
    Ok((Found { game, land, things, start, pixels: scale.pixels, large, country }, town))
}

fn file(name: &str, reader: Reader) -> Result<Known> {
    if let Some(digits) = name.strip_prefix("s1:") {
        return first(digits.parse()?);
    }
    if let Some(known) = reader(name) {
        return known;
    }
    let path = Path::new(name);
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match end.as_str() {
        "wld" | "swd" => second(path),
        // The third and the fourth game have the same ending, not the same contents
        "map" => match wusel_formats_s3::map::MapFile::open(path) {
            Ok(map) if map.area().is_ok() => third(&map),
            _ => fourth(path),
        },
        _ => bail!("no map: {name}"),
    }
}

/// Small plants that no map has, so that a wide meadow isn't empty: thick in some places, none in
/// others, and too small to be taken for something that counts.
pub fn sow(Found { land, things, country, .. }: &mut Found) {
    let taken: std::collections::HashSet<_> = things.iter().map(|t| t.node).collect();
    for i in 0..land.shape.nodes() {
        let node = (i as i32 % land.shape.columns, i as i32 / land.shape.columns);
        if !taken.contains(&node) {
            things.extend(sown(land, node, *country).map(|what| Thing { what, node }));
        }
    }
}

/// What grows by itself on a node where nothing else is.
pub fn sown(land: &Land, node: (i32, i32), country: Country) -> Option<What> {
    let each = land.shape.field * land.shape.field * 0.866;
    let i = land.shape.index(node) as u32;
    let dice = |n: u32| chance(i * 7 + n + 90_001);
    let [x, z] = land.shape.place(node);
    let thick = (0.5 + 0.5 * (x * 0.071 + 1.7 * (z * 0.043).sin()).sin()) * (0.5 + 0.5 * (z * 0.063 - 1.3 * (x * 0.037).cos()).sin());
    if dice(0) > each * 0.05 * thick * thick || land.worn(x, z) > 0.2 {
        return None;
    }
    Some(match land.ground(node) {
        // (nothing blooms there)
        Ground::Meadow | Ground::Flowers if country == Country::Waste => match (dice(1) * 10.0) as u32 {
            0..=4 => small("grass", 0.4),
            5 | 6 => small("branch", 0.5),
            _ => small("pebbles", 0.4),
        },
        Ground::Meadow | Ground::DarkMeadow | Ground::Flowers => match (dice(1) * 10.0) as u32 {
            0..=4 => small("grass", 0.4),
            5 | 6 => small("fern", 0.55),
            7 => small("whiteflowers", 0.45),
            8 => small("flowers", 0.4),
            _ => small("pebbles", 0.35),
        },
        Ground::Steppe | Ground::Savannah | Ground::Straw | Ground::Earth | Ground::SandyMeadow | Ground::DryMeadow | Ground::HighMeadow => {
            [small("grass", 0.42), small("pebbles", 0.45)][usize::from(dice(1) > 0.7)]
        }
        Ground::Thaw => [small("grass", 0.42), small("fern", 0.5)][usize::from(dice(1) > 0.7)],
        Ground::Rock | Ground::Scree | Ground::Desert | Ground::Tundra => small("pebbles", 0.6),
        _ => return None,
    })
}

/// Four variants of each model from left to right, large behind small.
fn show(names: &str) -> Found {
    let shape = Shape { columns: 160, rows: 160, field: 1.5, round: None };
    let mut things = Vec::new();
    let mut row = 80;
    for name in names.split('+') {
        let (name, size) = name.split_once('*').unwrap_or((name, "1"));
        let (name, apart) = name.split_once('/').unwrap_or((name, "8"));
        let (size, apart) = (size.parse().unwrap_or(1.0), apart.parse().unwrap_or(8));
        for i in 0..4 {
            let what = What { file: String::from(name).leak(), size, left: Some((i as f32 + 0.5) / 4.0), sort: Sort::Tree };
            things.push(Thing { what, node: (80 + i * apart - apart * 3 / 2 - (80 - row) / 2, row) });
        }
        row -= apart;
    }
    let cover = Cover::Nodes(vec![Ground::Meadow; shape.nodes()]);
    let land = Land::new(shape, vec![1.0; shape.nodes()], cover, &[]);
    Found { game: Game::Fourth, land, things, start: (80, 80), pixels: [24.0, 12.0], large: 1.0, country: Country::Green }
}

fn first(digits: u64) -> Result<Known> {
    use wusel_formats_s1::map::{Map, MapNumber, Size};
    let number = MapNumber::from_digits(digits).context("not a number of a world")?;
    let map = Map::generate(number, Size::MISSION);
    let scale = FIRST;
    let shape = Shape {
        columns: map.size.columns() as i32,
        rows: map.size.rows() as i32,
        field: scale.field,
        round: Some(0),
    };
    let mut things = Vec::new();
    for row in 0..shape.rows {
        for column in 0..shape.columns {
            let object = map.cell(column, row).object;
            things.extend(first_object(object).map(|what| Thing { what, node: (column, row) }));
        }
    }
    let heights = map.cells.iter().map(|c| f32::from(c.height) * scale.rise()).collect();
    let cover = Cover::Triangles(map.cells.iter().map(|c| [first_ground(c.up), first_ground(c.down)]).collect());
    // (in this game everybody looks for a place themselves: some meadow)
    let meadow = |c: i32, r: i32| {
        let near = (-6..=6).flat_map(|i| (-6..=6).map(move |k| (c + i, r + k)));
        near.filter(|(c, r)| (4..=7).contains(&map.cell(*c, *r).down)).count()
    };
    let nodes = (0..shape.rows).flat_map(|r| (0..shape.columns).map(move |c| (c, r)));
    let start = nodes.max_by_key(|(c, r)| meadow(*c, *r)).unwrap_or_default();
    Ok(Known { game: Game::First, shape, heights, cover, things, start, scale, large: 1.0, country: Country::Green })
}

/// What one of the sixteen kinds of ground of the first game is.
pub fn first_ground(kind: u8) -> Ground {
    match kind {
        0..=3 => Ground::Water,
        4..=7 => Ground::Meadow,
        8..=10 => Ground::Beach,
        14.. => Ground::Snow,
        _ => Ground::Rock,
    }
}

/// What grows and lies about on the worlds of the first game, by its number there.
pub fn first_object(object: u8) -> Option<What> {
    use wusel_formats_s1::content::object as o;
    Some(match object {
        o::TREE..o::PINE => tree(["round", "roundblue"][usize::from(object / 2 % 2)], 0.55),
        o::PINE..o::PALM => tree("fir", 0.55),
        o::PALM..o::WATER_TREE => tree("palm", 0.62),
        28..=31 => tree("willow", 0.3),
        o::STONE..o::SANDSTONE => Game::First.granite((f32::from(80 - object) - 0.5) / 8.0),
        o::SANDSTONE => What { left: Some(1.0), ..rock("brownheap", 1.0) },
        81 => What { left: Some(0.5), ..rock("brownheap", 1.0) },
        o::CROSS => made("cross", 0.9),
        o::SMALL_STONE => What { left: Some(0.0), ..rock("heap", 0.45) },
        85 => What { left: Some(0.0), ..rock("brownheap", 0.65) },
        o::SKELETON => small("bones", 0.55),
        87 => small("skull", 0.5),
        o::STUMP => small("stump", 0.8),
        o::WATER_STONE | 89 => rock("pebbles", 1.4),
        o::CACTUS | 91 => rock("cactus", 0.42),
        o::DEAD_TREE => tree("bare", 0.3),
        _ => return None,
    })
}

/// What a terrain of the second game is.
pub fn terrain(landscape: Landscape, id: u8) -> Ground {
    use wusel_formats_s2::terrain::Kind;
    let Some(terrain) = landscape.terrain(id) else { return Ground::Meadow };
    match (terrain.kind, terrain.name) {
        (Kind::Water, _) => Ground::Water,
        (Kind::Lava, "lava many stone") => Ground::Rock,
        (Kind::Lava, _) => Ground::Lava,
        (Kind::Snow, _) => Ground::Snow,
        // (the one of the wasteland is only called so: nothing but dark stones)
        (Kind::Mountain, "mountain meadow" | "alp pasture") if landscape != Landscape::Wasteland => Ground::HighMeadow,
        (Kind::Mountain, _) => Ground::Rock,
        // Water with floes on it, on which nobody can walk
        (Kind::Land, "ice floe") => Ground::Water,
        (Kind::Land, "tundra 2" | "tundra 3" | "tundra 4") => Ground::Thaw,
        (Kind::Land, name) => match name.trim_end_matches([' ', '1', '2', '3', '4']) {
            "swamp" => Ground::Swamp,
            // (in the green country that is the coast's pale sand)
            "desert" if landscape == Landscape::Greenland => Ground::Beach,
            "desert" | "wasteland" => Ground::Desert,
            // (both feed less than a meadow does, the steppe the least: one has to see it)
            "savannah" => Ground::Savannah,
            "steppe" => Ground::Straw,
            "l steppe" => Ground::Earth,
            "d steppe" => Ground::Steppe,
            "meadow flowers" | "flower pasture" => Ground::Flowers,
            "taiga" | "tundra" | "tundra flower" => Ground::Tundra,
            "ice" => Ground::Ice,
            _ => Ground::Meadow,
        },
    }
}

/// Tufts of what is left of a field; there are several on each, see [`tufts`].
pub const STUBBLE: &str = "stubble";

/// Where the tufts of a cut field are, from its middle, if they are as large as in the second game.
pub fn tufts() -> impl Iterator<Item = [f32; 2]> {
    let row = |z: i32, many: i32| (0..many).map(move |i| [(i as f32 - (many - 1) as f32 / 2.0) * 1.45, z as f32 * 1.15]);
    row(-1, 3).chain(row(0, 4)).chain(row(1, 3))
}

/// What lies about on maps of the second game, by the number of its picture. As large as there, where a field is 56
/// pixels wide and six units here.
pub fn decoration(picture: usize) -> Option<What> {
    Some(match picture {
        500 | 550 => small("mushroom", 0.9),
        501 => small("toadstool", 0.6),
        502 => small("pebbles", 0.5),
        503 | 551 => small("pebbles", 0.75),
        504 | 552 => rock("palestone", 0.4),
        505 => small("branch", 1.6),
        506 => tree("bare", 0.5),
        507 => small("skeleton", 1.5),
        508 => small("bones", 1.0),
        509 => small("redflowers", 0.65),
        510 | 542 => rock("bush", 0.75),
        // (the only one of these that is in the way)
        511 => rock("palestone", 1.3),
        512 => rock("cactus", 0.9),
        513 => rock("cactus", 0.7),
        514 => small("reed", 0.75),
        515 => small("grass", 0.9),
        531 => small("stump", 0.55),
        // What is left of a field, with either kind of grain
        536 | 541 => What { left: Some(0.1), ..small(STUBBLE, 1.0) },
        543 => rock("bush", 0.55),
        544 => small("bush", 0.35),
        545 => small("reed", 0.6),
        546 => small("reed", 0.45),
        553 => small("pebbles", 1.4),
        554 => small("pebbles", 1.1),
        555 => small("pebbles", 0.9),
        556 => small("fern", 1.0),
        557 => small("blueflowers", 0.7),
        558 => small("grass", 0.55),
        559 => made("snowman", 1.0),
        560 => made("gate", 1.0),
        561 => made("opengate", 1.0),
        _ => return None,
    })
}

/// The files with pictures for the missions of the second game, and how many numbers each has. (Every second one is a
/// shadow)
const MISSIONS: [usize; 6] = [2, 32, 10, 2, 2, 6];

/// What lies about on maps of the second game and has its picture in one of the files for its missions.
pub fn found_there(file: usize, index: usize) -> Option<What> {
    Some(match (file, index) {
        (0, 0) => made("wreck", 1.0),
        // Seven groups of spires of rock, from small ones to large ones
        (1, 0) => rock("crag", 0.3),
        (1, 2) => rock("peak", 0.28),
        (1, 4) => rock("spire", 0.3),
        (1, 6) => rock("spire", 0.33),
        (1, 8) => rock("peak", 0.45),
        (1, 10) => rock("spire", 0.42),
        (1, 12) => rock("peak", 0.5),
        (1, 20) => tree("dead", 0.75),
        (1, 22) => tree("dead", 0.82),
        (1, 30) => rock("ribs", 1.0),
        (2, 0) => made("camp", 1.0),
        (2, 2) => made("hutruin", 1.0),
        (2, 4) => made("towerruin", 1.0),
        (2, 6) => made("castleruin", 1.0),
        (2, 8) => made("doll", 1.0),
        (3, 0) => made("boat", 1.0),
        (4, 0) => made("scrolls", 1.0),
        (5, 0) => made("whale", 1.0),
        (5, 2) => made("whaleleft", 1.0),
        (5, 4) => made("cave", 1.0),
        _ => return None,
    })
}

/// All that [`decoration`] and [`found_there`] have a model for.
pub fn all_lying() -> impl Iterator<Item = What> {
    let missions = MISSIONS.into_iter().enumerate().flat_map(|(file, many)| (0..many).filter_map(move |index| found_there(file, index)));
    (500..=561).filter_map(decoration).chain(missions)
}

fn second(path: &Path) -> Result<Known> {
    use wusel_formats_s2::map::{Layer, Map, Object};
    let map = Map::open(path)?;
    let landscape = map.landscape()?;
    let scale = SECOND;
    let (width, height) = (map.header.width, map.header.height);
    let shape = Game::Second.shape(width, height);
    let node = |x: u16, y: u16| Game::Second.node(&shape, (i32::from(x), i32::from(y)));
    let mut heights = vec![0.0; shape.nodes()];
    let mut cover = vec![[Ground::Meadow; 2]; shape.nodes()];
    let mut things = Vec::new();
    for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
        let i = shape.index(node(x, y));
        heights[i] = f32::from(map.at(Layer::Height, x, y)) * scale.rise();
        let (below, right) = map.terrains(x, y);
        cover[i] = [below, right].map(|id| terrain(landscape, id));
        let what = match map.object(x, y) {
            Some(Object::Tree { kind, .. }) => Game::Second.tree(kind, landscape.into()),
            Some(Object::Granite { size, .. }) => Game::Second.granite((f32::from(size) + 0.5) / 6.0),
            Some(Object::Decoration { picture, .. }) => match Game::Second.lying(picture) {
                Some(what) => what,
                None => continue,
            },
            _ => continue,
        };
        things.push(Thing { what, node: node(x, y) });
    }
    let start = map.start_positions().into_iter().flatten().next().unwrap_or((width / 2, height / 2));
    let (cover, start) = (Cover::Triangles(cover), node(start.0, start.1));
    Ok(Known { game: Game::Second, shape, heights, cover, things, start, scale, large: 1.6, country: landscape.into() })
}

/// The numbers the third and the fourth game share.
pub fn numbered(number: u8) -> Option<Ground> {
    Some(match number {
        0..=8 => Ground::Water,
        96..=99 => Ground::River,
        24..=27 => Ground::Steppe,
        28 | 29 => Ground::Path,
        144 | 145 => Ground::Mud,
        // Grass on the edge of rocks and of a desert (that of a swamp and of mud is like any other)
        17 => Ground::HighMeadow,
        20 => Ground::SandyMeadow,
        16..=25 => Ground::Meadow,
        32..=35 => Ground::Rock,
        48 => Ground::Beach,
        64 | 65 => Ground::Desert,
        80 | 81 => Ground::Swamp,
        128 | 129 => Ground::Snow,
        _ => return None,
    })
}

/// The ground of the third and, where it is the same, of the fourth game.
pub(crate) fn third_ground(number: u8) -> Ground {
    numbered(number).unwrap_or(Ground::Meadow)
}

/// And those that are something else in the fourth.
pub(crate) fn fourth_ground(number: u8) -> Ground {
    match number {
        18 => Ground::DarkMeadow,
        25 => Ground::DryMeadow,
        _ => third_ground(number),
    }
}

/// What lies about on maps of the third game: the name of its kind, and which of them it is, from 1 on.
pub fn third_lying(name: &str, which: u8) -> Option<What> {
    use crate::fourth::objects::OWN;
    Some(match name {
        "big stone" => rock("palestone", 1.2),
        "stone" | "boundary stone" => rock("palestone", 0.75),
        "small stone" => small("pebbles", 1.2),
        "wreck" => made("shipwreck", OWN),
        "grave" => made("grave-mound", OWN),
        "small plant" => small("fern", 1.3),
        "mushroom" => small("toadstool", 0.9),
        "tree stump" => small("stump", 1.3),
        "dead tree" => small("branch", 2.4),
        "cactus" => rock("cactus", 1.2),
        "bones" => made("carcass", 1.0),
        "flower" => small("redflowers", 1.2),
        "small shrub" => small("fern", 1.5),
        "shrub" => rock("bush", [0.9, 1.0, 1.05][usize::from(which % 3)]),
        "reed" => small("reed", 1.4),
        "reef" => rock("reef", 1.0),
        _ => return None,
    })
}

fn third(map: &wusel_formats_s3::map::MapFile) -> Result<Known> {
    use wusel_formats_s3::map::types::{MapObject, map_object};
    let area = map.area()?;
    // (a file counts heights in half the steps of a match)
    let scale = Scale { step: THIRD.step / 2.0, ..THIRD };
    let shape = Shape { columns: area.size as i32, rows: area.height as i32, field: scale.field, round: None };
    let mut things = Vec::new();
    for (i, tile) in area.tiles.iter().enumerate() {
        let node = (i as i32 % shape.columns, i as i32 / shape.columns);
        let what = match map_object(tile.object) {
            Some(MapObject::Tree(kind)) => Game::Third.tree(kind, Country::Green),
            Some(MapObject::CuttableStone(left)) => Game::Third.granite(f32::from(left) / 12.0),
            Some(MapObject::Decoration(name, n)) => match third_lying(name, n) {
                Some(what) => what,
                None => continue,
            },
            _ => continue,
        };
        things.push(Thing { what, node });
    }
    let heights = area.tiles.iter().map(|t| f32::from(t.height) * scale.rise()).collect();
    let cover = Cover::Nodes(area.tiles.iter().map(|t| third_ground(t.landscape)).collect());
    let start = map.players()?.first().map_or((shape.columns / 2, shape.rows / 2), |p| (p.start_x as i32, p.start_y as i32));
    Ok(Known { game: Game::Third, shape, heights, cover, things, start, scale, large: 1.0, country: Country::Green })
}

fn fourth(path: &Path) -> Result<Known> {
    use crate::fourth::objects::{self, Shown};
    use wusel_formats::map;
    let map = map::MapFile::open(path)?;
    let land = map.landscape()?;
    let scale = FOURTH;
    let shape = Shape { columns: land.w as i32, rows: land.h as i32, field: scale.field, round: None };
    let objects = map.chunk(map::kind::OBJECTS).map(|c| map.unpack(c)).transpose()?.unwrap_or_default();
    let things = objects.chunks_exact(4).map(|o| o[0]).enumerate().filter_map(|(i, object)| match objects::object(object.into(), 3) {
        Shown::Stands(what) => Some(Thing { what, node: (i as i32 % shape.columns, i as i32 / shape.columns) }),
        _ => None,
    });
    let things = things.collect();
    let heights = land.tiles.iter().map(|t| f32::from(t.height) * scale.rise()).collect();
    let cover = Cover::Nodes(land.tiles.iter().map(|t| fourth_ground(t.terrain)).collect());
    let start = map.players()?.first().map_or((shape.columns / 2, shape.rows / 2), |p| (p.start.0 as i32, p.start.1 as i32));
    Ok(Known { game: Game::Fourth, shape, heights, cover, things, start, scale, large: 1.0, country: Country::Green })
}

/// The node of the land at these coordinates of the Tenth's fine grid.
pub fn corner(shape: &Shape, x: i32, y: i32) -> (i32, i32) {
    let row = shape.rows - 1 - y;
    (x + (row + 1).div_euclid(2), row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_of_the_tenth_are_where_they_are() {
        let shape = Shape { columns: 41 + 21, rows: 41, field: 1.5, round: None };
        for (field, east, north) in [((0, 0), 0.0, 0.0), ((3, 1), 21.0, 1.0), ((9, 9), 57.0, 9.0), ((4, 6), 24.0, 6.0)] {
            let node = Game::Tenth.node(&shape, field);
            let [x, z] = shape.place(node);
            // (half a node aside, as its rows are)
            assert!((x - east).abs() < 1e-3, "{field:?}: {x}");
            assert!((z - (40.0 * 1.299_038 - north * 5.196_152)).abs() < 1e-3);
            assert_eq!(Game::Tenth.told(&shape, node), field);
        }
        // The neighbour in the south-east, where the flag is
        let (c, r) = Game::Tenth.node(&shape, (3, 4));
        assert_eq!(Game::Tenth.node(&shape, (3, 3)), (c + 4, r + 4));
    }

    /// Whatever may lie on a map of the first or the second game has a model.
    #[test]
    fn all_objects_of_maps_have_models() {
        use wusel_formats_s2::map::Object;
        let mut without = Vec::new();
        let mut pictures = 0;
        for (kind, index) in (0..=255).flat_map(|kind| (0..=255).map(move |index| (kind, index))) {
            if let Some(Object::Decoration { picture, .. }) = Object::read(kind, index) {
                pictures += 1;
                if Game::Second.lying(picture).is_none() {
                    without.push(format!("II: {kind:#x} {index:#x} {picture:?}"));
                }
            }
        }
        assert!(pictures >= 0x36, "{pictures}");
        // (what is less than 72 are trees and signs, and beyond 92 fields and what is felled)
        without.extend((72..=92).filter(|o| first_object(*o).is_none()).map(|o| format!("I: {o}")));
        assert!(without.is_empty(), "{without:#?}");
    }

    /// And whatever may lie on one of the third.
    #[test]
    fn all_objects_of_the_third_have_models() {
        use wusel_formats_s3::map::types::{MapObject, map_object};
        for number in 0..=255 {
            if let Some(MapObject::Decoration(name, n)) = map_object(number) {
                assert!(third_lying(name, n).is_some(), "{number}: {name}");
            }
        }
    }

    #[test]
    fn a_node_of_the_land_is_the_one_of_the_game_again() {
        for game in [Game::First, Game::Second] {
            let shape = game.shape(32, 24);
            for at in (0..24).flat_map(|y| (0..32).map(move |x| (x, y))) {
                assert_eq!(game.told(&shape, game.node(&shape, at)), at, "{game:?}");
            }
        }
    }
}
