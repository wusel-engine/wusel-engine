// SPDX-License-Identifier: GPL-3.0-or-later

//! The map as the editor holds it.
//!
//! A map has the ground of exactly one game. Everything on top of the ground
//! is named with its game (`s4:tree01a`, `s2:bakery`), so things of several
//! games can stand on one map.

use crate::{Error, Result, file, grid::Grid};

/// Longest side of a map. This is no choice: the rules of Settlers III count
/// columns and rows in 16 bits with a sign, and all points of a map together
/// have to fit into 32.
pub const MAX_SIDE: u16 = i16::MAX as u16;
/// Smallest side of a map.
pub const MIN_SIDE: u16 = 16;
pub const MAX_PLAYERS: usize = wusel_players::MOST;
pub const MAX_THINGS: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Game {
    S1,
    S2,
    S3,
    S4,
    Widelands,
}

impl Game {
    pub const ALL: [Game; 5] = [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands];

    /// The first part of a name.
    pub fn prefix(self) -> &'static str {
        ["s1", "s2", "s3", "s4", "wl"][self as usize]
    }

    pub fn from_prefix(p: &str) -> Option<Game> {
        Self::ALL.into_iter().find(|g| g.prefix() == p)
    }

    /// The game a name like `s2:bakery` belongs to.
    pub fn of(name: &str) -> Option<Game> {
        Self::from_prefix(name.split_once(':')?.0)
    }

    /// Terrain belongs to points and needs transitions, as opposed to
    /// triangles that fit next to any other.
    pub fn has_rings(self) -> bool {
        matches!(self, Game::S3 | Game::S4)
    }

    pub fn has_triangles(self) -> bool {
        !self.has_rings()
    }

    /// The number of the first team in its files. With 0 everybody is in a
    /// team, with 1 those with a 0 have none.
    pub fn first_team(self) -> u8 {
        u8::from(matches!(self, Game::S1 | Game::S2))
    }

    /// Every row starts half a point left of the row above it, so that a
    /// whole map is a parallelogram on the screen.
    pub fn is_slanted(self) -> bool {
        matches!(self, Game::S1 | Game::S3 | Game::S4)
    }
}

/// One value per point. What a map does not use is all zeros and takes no
/// memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Layer {
    Height,
    /// Terrain of the point, or of its first triangle (see
    /// [`Grid::corners`]). The original game's number; for Widelands a number
    /// from [`Document::terrains`].
    Ground,
    /// Terrain of the second triangle.
    Ground2,
    /// Number of a name, see [`Names`]; 0 = nothing.
    Object,
    /// See [`Resource`].
    Resource,
    /// 0 = nobody, else the player's number from 1.
    Owner,
    /// What the original stores about who can walk where, see [`blocked`].
    Blocked,
    /// Brightness as stored by the original.
    Light,
    /// Settlers IV: land of the Dark Tribe.
    Dark,
    /// Settlers II: an animal starts here (1 rabbit, 2 fox, 3 stag, 4 deer,
    /// 5 duck, 6 sheep). Widelands: one of [`crate::wl::CRITTERS`], from 1.
    Animal,
    /// A harbour can be built here.
    Harbour,
    /// Settlers II: what can be built, as stored by its editor.
    Site,
    /// Settlers II: number of the connected water or land, for ships.
    Area,
    /// Settlers II: roads.
    Road,
    /// Bits of the original without a known meaning.
    Marks,
    Unknown1,
    Unknown2,
    Unknown3,
}

impl Layer {
    pub const COUNT: usize = 18;
    pub const ALL: [Layer; Self::COUNT] = {
        use Layer::*;
        [
            Height, Ground, Ground2, Object, Resource, Owner, Blocked, Light, Dark, Animal, Harbour,
            Site, Area, Road, Marks, Unknown1, Unknown2, Unknown3,
        ]
    };

    /// Computed from the others after every change.
    pub fn is_derived(self) -> bool {
        matches!(self, Layer::Blocked | Layer::Light | Layer::Site | Layer::Area)
    }
}

/// Bits of [`Layer::Blocked`] on Settlers III and IV ground.
pub mod blocked {
    /// Nobody can walk here.
    pub const WALK: u16 = 0x01;
    pub const SLOW: u16 = 0x02;
    pub const BUILDING: u16 = 0x08;
    /// Too close to an object to build.
    pub const NEAR_OBJECT: u16 = 0x40;
}

/// What lies in the ground or swims in the water. The same goods in all
/// games, so a mine of one game finds the coal of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Resource {
    Fish = 1,
    Coal,
    Iron,
    Gold,
    /// Stone in mountains (granite).
    Stone,
    Sulfur,
    Gems,
    /// Drinking water for wells.
    Water,
}

impl Resource {
    pub const ALL: [Resource; 8] = {
        use Resource::*;
        [Fish, Coal, Iron, Gold, Stone, Sulfur, Gems, Water]
    };

    /// The value for [`Layer::Resource`].
    pub fn value(self, amount: u8) -> u16 {
        (self as u16) << 8 | amount as u16
    }

    /// Kind and amount of a value. Values of the original without a known
    /// meaning have a kind above 0x7F and are none.
    pub fn read(value: u16) -> Option<(Resource, u8)> {
        let kind = (value >> 8) as usize;
        let kind = *Self::ALL.get(kind.checked_sub(1)?)?;
        Some((kind, value as u8))
    }

    pub fn is_ore(self) -> bool {
        !matches!(self, Resource::Fish | Resource::Water)
    }
}

/// The names used on a map. Number 0 is "nothing".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names(pub(crate) Vec<String>);

impl Default for Names {
    fn default() -> Self {
        Names(vec![String::new()])
    }
}

impl Names {
    pub fn get(&self, id: u16) -> &str {
        self.0.get(id as usize).map_or("", String::as_str)
    }

    pub fn find(&self, name: &str) -> Option<u16> {
        self.0.iter().position(|n| n == name).map(|i| i as u16)
    }

    /// For readers of maps; the editor adds names through its edits so that
    /// undo can take them back.
    pub(crate) fn add(&mut self, name: &str) -> Result<u16> {
        if let Some(id) = self.find(name) {
            return Ok(id);
        }
        if self.0.len() > u16::MAX as usize {
            return Err(Error::TooMany("names"));
        }
        self.0.push(name.to_owned());
        Ok((self.0.len() - 1) as u16)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.len() <= 1
    }

    pub fn iter(&self) -> impl Iterator<Item = (u16, &str)> {
        self.0.iter().enumerate().skip(1).map(|(i, n)| (i as u16, n.as_str()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum ThingKind {
    Building,
    Settler,
    Vehicle,
    /// Goods lying on the ground.
    Goods,
    Animal,
}

impl ThingKind {
    pub const ALL: [ThingKind; 5] = {
        use ThingKind::*;
        [Building, Settler, Vehicle, Goods, Animal]
    };
}

/// Something that stands on the map besides the natural objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    pub kind: ThingKind,
    /// Number in [`Document::names`].
    pub name: u16,
    pub x: u16,
    pub y: u16,
    /// 0 = nobody, else the player's number from 1.
    pub owner: u8,
    /// Goods: how many. Buildings: 1 if soldiers are inside from the start.
    pub amount: u8,
    /// Buildings: soldiers inside, name and number.
    pub garrison: Vec<(u16, u8)>,
    /// Bytes of the original without a known meaning.
    pub marks: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Player {
    pub start: Option<(u16, u16)>,
    /// `s4:roman`; empty = chosen in the lobby.
    pub tribe: String,
    pub name: String,
    /// Settlers II: portrait of the opponent.
    pub face: u8,
}

/// One choice of teams offered in the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Setup {
    pub name: String,
    /// For every player the team (see [`Game::first_team`]), and who may take
    /// the place (see [`slot`]).
    pub places: Vec<(u8, u8)>,
}

/// Who may take a player's place in the lobby.
pub mod slot {
    pub const OPEN: u8 = 0;
    pub const HUMAN: u8 = 1;
    pub const COMPUTER: u8 = 2;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Conflict,
    Mission,
    Cooperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StartGoods {
    #[default]
    Default,
    Few,
    Medium,
    Many,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum TextKind {
    Description,
    Tips,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub kind: TextKind,
    /// `de`, `en` and so on; `*` = every language without its own text.
    pub language: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    /// The game whose functions it calls.
    pub game: Game,
    /// `lua3.2` and `lua5.3`: with the functions of that game. [`Script::OWN`]: with those of
    /// this engine, the same in all games.
    pub language: String,
    pub source: String,
}

impl Script {
    pub const OWN: &str = "wusel";

    /// It is for this engine: the original games know nothing of it.
    pub fn is_own(&self) -> bool {
        self.language == Self::OWN
    }
}

/// A place scripts can refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    pub x: u16,
    pub y: u16,
    pub radius: u16,
}

/// Everything about the map that is not lying on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Info {
    pub title: String,
    pub author: String,
    pub players: Vec<Player>,
    pub setups: Vec<Setup>,
    pub mode: Mode,
    pub start_goods: StartGoods,
    /// Flag bits of the original's header.
    pub flags: u32,
    pub texts: Vec<Text>,
    pub script: Option<Script>,
    pub places: Vec<Place>,
}

/// A part of the original file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: u32,
    pub number: u16,
    pub param: i32,
    /// `None`: read into the document and written from it; the entry keeps
    /// the place in the order.
    pub data: Option<Vec<u8>>,
}

/// What the original file had and the editor does not understand. It is
/// written back unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Original {
    /// Format version of the file; 0 = the map did not come from one.
    pub version: u32,
    pub parts: Vec<Part>,
    /// Settlers II: the connected areas in the header (kind, x, y, points).
    pub areas: Vec<(u8, u16, u16, u32)>,
    /// Checksum of the ground when the file was read: if it is still the
    /// same, computed parts are written back as they were.
    pub ground_sum: u32,
    /// The same for everything seen on the preview picture.
    pub looks_sum: u32,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub(crate) ground: Game,
    /// Settlers II: 0 greenland, 1 wasteland, 2 winter world. Settlers IV: 1 =
    /// textures of the second mission CD. Widelands: the theme, see
    /// [`crate::wl::THEMES`].
    pub(crate) landscape: u8,
    pub(crate) w: u16,
    pub(crate) h: u16,
    /// By [`Layer`]; empty = all zeros.
    pub(crate) layers: Vec<Vec<u16>>,
    /// Widelands: names of the terrains, by the numbers in the ground layers.
    pub(crate) terrains: Vec<String>,
    pub(crate) names: Names,
    pub(crate) things: Vec<Thing>,
    pub(crate) info: Info,
    pub(crate) original: Original,
    /// Sections of a file written by a newer version.
    pub(crate) unknown: Vec<file::Section>,
}

fn is_zero(l: &[u16]) -> bool {
    l.iter().all(|&v| v == 0)
}

impl PartialEq for Document {
    fn eq(&self, o: &Self) -> bool {
        let same_layer = |(a, b): (&Vec<u16>, &Vec<u16>)| {
            a == b || (a.is_empty() && is_zero(b)) || (b.is_empty() && is_zero(a))
        };
        (self.ground, self.landscape, self.w, self.h) == (o.ground, o.landscape, o.w, o.h)
            && self.layers.iter().zip(&o.layers).all(same_layer)
            && self.terrains == o.terrains
            && self.names == o.names
            && self.things == o.things
            && self.info == o.info
            && self.original == o.original
            && self.unknown == o.unknown
    }
}

impl Document {
    /// An empty map: open sea for Settlers III and IV, meadow for the others.
    pub fn new(ground: Game, landscape: u8, w: u16, h: u16) -> Result<Self> {
        check_size(ground, w, h)?;
        let mut d = Self::blank(ground, landscape, w, h);
        match ground {
            Game::S3 | Game::S4 => {
                d.fill_layer(Layer::Ground, crate::terrain::DEEP);
                d.fill_layer(Layer::Blocked, blocked::WALK);
                if ground == Game::S4 {
                    d.fill_layer(Layer::Light, 8);
                }
            }
            Game::S2 => {
                d.fill_layer(Layer::Ground, 8);
                d.fill_layer(Layer::Ground2, 8);
                d.fill_layer(Layer::Height, 10);
                d.fill_layer(Layer::Light, 64);
                d.fill_layer(Layer::Resource, Resource::Water.value(1));
                d.fill_layer(Layer::Site, 4);
                d.fill_layer(Layer::Unknown2, 7);
                d.info.flags = 0;
            }
            Game::S1 => {
                d.fill_layer(Layer::Ground, crate::s1::MEADOW);
                d.fill_layer(Layer::Ground2, crate::s1::MEADOW);
                d.fill_layer(Layer::Height, 10);
            }
            Game::Widelands => {
                d = Self::new_world(landscape, w, h);
                let meadow = crate::wl::meadow(landscape);
                d.fill_layer(Layer::Ground, meadow);
                d.fill_layer(Layer::Ground2, meadow);
                d.fill_layer(Layer::Height, 10);
                d.info.flags = crate::formats::WIDELANDS_FLAGS;
            }
        }
        d.info.players = vec![Player::default(); 2];
        Ok(d)
    }

    /// Without the size check and with nothing on it, for readers.
    pub(crate) fn blank(ground: Game, landscape: u8, w: u16, h: u16) -> Self {
        Document {
            ground,
            landscape,
            w,
            h,
            layers: vec![Vec::new(); Layer::COUNT],
            terrains: Vec::new(),
            names: Names::default(),
            things: Vec::new(),
            info: Info::default(),
            original: Original::default(),
            unknown: Vec::new(),
        }
    }

    /// A blank map of Widelands with the names of all its terrains.
    pub(crate) fn new_world(theme: u8, w: u16, h: u16) -> Self {
        let mut d = Self::blank(Game::Widelands, theme.min(3), w, h);
        d.terrains = crate::wl::TERRAINS.iter().map(|t| t.name.to_owned()).collect();
        d
    }

    /// The number of a terrain of Widelands, given out if it has none yet.
    pub(crate) fn terrain_number(&mut self, name: &str) -> Result<u16> {
        let at = match self.terrains.iter().position(|t| t == name) {
            Some(at) => at,
            None => {
                self.terrains.push(name.to_owned());
                self.terrains.len() - 1
            }
        };
        u16::try_from(at).map_err(|_| Error::TooMany("terrains"))
    }

    fn fill_layer(&mut self, l: Layer, value: u16) {
        self.layers[l as usize] = vec![value; self.cells()];
    }

    pub fn ground(&self) -> Game {
        self.ground
    }

    pub fn landscape(&self) -> u8 {
        self.landscape
    }

    pub fn size(&self) -> (u16, u16) {
        (self.w, self.h)
    }

    pub fn cells(&self) -> usize {
        self.w as usize * self.h as usize
    }

    pub fn grid(&self) -> Grid {
        Grid::new(self.ground, self.w, self.h)
    }

    /// The value at a point; 0 where the map has none.
    pub fn get(&self, l: Layer, i: usize) -> u16 {
        self.layers[l as usize].get(i).copied().unwrap_or(0)
    }

    /// A layer row by row; empty if it is all zeros.
    pub fn layer(&self, l: Layer) -> &[u16] {
        &self.layers[l as usize]
    }

    /// The same with the zeros written out.
    pub fn full_layer(&self, l: Layer) -> std::borrow::Cow<'_, [u16]> {
        match self.layer(l) {
            [] => vec![0; self.cells()].into(),
            values => values.into(),
        }
    }

    pub(crate) fn put(&mut self, l: Layer, i: usize, v: u16) {
        let cells = self.cells();
        let layer = &mut self.layers[l as usize];
        if layer.is_empty() {
            if v == 0 {
                return;
            }
            layer.resize(cells, 0);
        }
        if let Some(x) = layer.get_mut(i) {
            *x = v;
        }
    }

    pub(crate) fn set_layer(&mut self, l: Layer, values: Vec<u16>) {
        self.layers[l as usize] = if is_zero(&values) { Vec::new() } else { values };
    }

    pub fn names(&self) -> &Names {
        &self.names
    }

    pub fn things(&self) -> &[Thing] {
        &self.things
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    pub fn original(&self) -> &Original {
        &self.original
    }

    pub fn terrains(&self) -> &[String] {
        &self.terrains
    }

    /// Name of the object at a point; empty = none.
    pub fn object(&self, i: usize) -> &str {
        self.names.get(self.get(Layer::Object, i))
    }

    pub fn resource(&self, i: usize) -> Option<(Resource, u8)> {
        Resource::read(self.get(Layer::Resource, i))
    }

    /// Every game whose files are needed to play the map, the ground's first.
    pub fn games_needed(&self) -> Vec<Game> {
        let mut used = [false; 5];
        used[self.ground as usize] = true;
        let mut named = vec![false; self.names.len()];
        for &v in self.layer(Layer::Object) {
            if let Some(n) = named.get_mut(v as usize) {
                *n = true;
            }
        }
        for t in &self.things {
            for id in std::iter::once(t.name).chain(t.garrison.iter().map(|g| g.0)) {
                if let Some(n) = named.get_mut(id as usize) {
                    *n = true;
                }
            }
        }
        let on_map = self.names.iter().filter(|(id, _)| named[*id as usize]).map(|(_, n)| n);
        let tribes = self.info.players.iter().map(|p| p.tribe.as_str());
        for g in on_map.chain(tribes).filter_map(Game::of) {
            used[g as usize] = true;
        }
        if let Some(s) = &self.info.script {
            used[s.game as usize] = true;
        }
        let rest = Game::ALL.into_iter().filter(|&g| g != self.ground && used[g as usize]);
        std::iter::once(self.ground).chain(rest).collect()
    }

    /// Finds what cannot be: used on everything read from a file.
    pub(crate) fn validate(&self) -> Result<()> {
        let bad = |what: &str| Err(Error::Invalid(what.to_owned()));
        if self.w == 0 || self.h == 0 || self.w > MAX_SIDE || self.h > MAX_SIDE {
            return bad("impossible map size");
        }
        if self.grid().wraps && self.ground.has_triangles() && self.h % 2 != 0 {
            return bad("odd number of rows");
        }
        if self.layers.iter().any(|l| !l.is_empty() && l.len() != self.cells()) {
            return bad("layer of wrong size");
        }
        if self.ground == Game::Widelands {
            let unnamed = |l: Layer| self.full_layer(l).iter().any(|&v| usize::from(v) >= self.terrains.len());
            if unnamed(Layer::Ground) || unnamed(Layer::Ground2) {
                return bad("terrain without a name");
            }
        }
        let names = self.names.len();
        if names == 0 || self.layer(Layer::Object).iter().any(|&v| v as usize >= names) {
            return bad("object without a name");
        }
        let inside = |x: u16, y: u16| x < self.w && y < self.h;
        for t in &self.things {
            if !inside(t.x, t.y) {
                return bad("something stands outside of the map");
            }
            let garrison = t.garrison.iter().map(|g| g.0);
            if std::iter::once(t.name).chain(garrison).any(|n| n as usize >= names) {
                return bad("something has no name");
            }
        }
        let starts = self.info.players.iter().filter_map(|p| p.start);
        let places = self.info.places.iter().map(|p| (p.x, p.y));
        if starts.chain(places).any(|(x, y)| !inside(x, y)) {
            return bad("a start position or place outside of the map");
        }
        if self.info.players.len() > MAX_PLAYERS {
            return bad("too many players");
        }
        Ok(())
    }

    /// Checksum of the given layers.
    pub(crate) fn sum(&self, layers: &[Layer]) -> u32 {
        let mut sum = crc32fast::Hasher::new();
        for &l in layers {
            let data = self.layer(l);
            let used = !data.is_empty() && !is_zero(data);
            sum.update(&[l as u8, used as u8]);
            if used {
                let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
                sum.update(&bytes);
            }
        }
        sum.update(&self.w.to_le_bytes());
        sum.finalize()
    }

    pub(crate) fn ground_sum(&self) -> u32 {
        self.sum(&[Layer::Ground, Layer::Ground2])
    }

    pub(crate) fn looks_sum(&self) -> u32 {
        self.sum(&[Layer::Ground, Layer::Ground2, Layer::Height, Layer::Light])
    }
}

/// Sizes a new map of a game can have.
pub fn check_size(ground: Game, w: u16, h: u16) -> Result<()> {
    let sides = MIN_SIDE..=MAX_SIDE;
    if !sides.contains(&w) || !sides.contains(&h) {
        return Err(Error::Invalid(format!("a map of {w}×{h} points")));
    }
    if ground.has_triangles() && h % 2 != 0 {
        return Err(Error::Invalid("the number of rows must be even".into()));
    }
    Ok(())
}
