// SPDX-License-Identifier: GPL-3.0-or-later

//! Any map several times side by side, so that more people have room.
//!
//! [`MapData::repeated`] makes the large map: a map like any other, so the
//! rules, places to begin, savegames and guests need to know nothing about it.
//! [`Setup::repeat`] says how often; the places of all copies are there at
//! once ([`Setup::set_repeat`]), whoever only has the setup needs no map for it.

use crate::ai::Computer;
use crate::setup::{COLORS, FirstWorld, MapData, Place, Problem, Setup, Tribe, usual_color};
use crate::starts::{Kind, Node, Spots};
use crate::{GameId, Rulebook, files};
use serde::{Deserialize, Serialize};
use wusel_formats_s2::Map as S2Map;
use wusel_formats_s3::map::MapFile as S3Map;
use wusel_formats_wl::map::{Immovable, Map as WlMap};
use wusel_formats_wl::model::TerrainKind;
use wusel_map::doc::{Document, Game};
use wusel_map::{formats, memory};
use wusel_map::repeat::isthmus::Isle;
use wusel_map::repeat::{self, Layout, Repeat as Times};
use wusel_map::terrain::Kind as Floor;

/// The part of a [`Setup`] about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub across: u16,
    pub down: u16,
    /// Every other copy is a mirror image ([`Repeat::can_mirror`]).
    pub mirrored: bool,
    /// There are as many copies as the players need.
    pub as_needed: bool,
    /// Columns and rows of the map itself.
    pub size: (u16, u16),
    /// The places of the map itself.
    pub places: Vec<OfMap>,
    /// It has a script of its own, which only the map itself is played with.
    pub script: bool,
}

/// What the map says about one of its places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OfMap {
    /// It decides about the tribe.
    pub tribe: Option<Tribe>,
    pub team: u8,
    /// Nobody can begin there.
    pub closed: bool,
    /// The temple of the Dark Tribe has no place there ([`Setup::know_temples`]).
    #[serde(default)]
    pub no_temple: bool,
}

impl Default for Repeat {
    fn default() -> Self {
        Repeat { across: 1, down: 1, mirrored: false, as_needed: false, size: (0, 0), places: Vec::new(), script: false }
    }
}

impl Repeat {
    pub fn copies(&self) -> usize {
        usize::from(self.across) * usize::from(self.down)
    }

    fn nodes(&self) -> u64 {
        u64::from(self.size.0) * u64::from(self.size.1) * self.copies() as u64
    }

    pub fn is_once(&self) -> bool {
        self.copies() <= 1
    }

    /// The maps of Settlers I, III and IV are slanted: a mirror image would tear
    /// neighbours apart.
    pub fn can_mirror(game: GameId) -> bool {
        matches!(game, GameId::S2 | GameId::Wl)
    }

    fn times(&self) -> Times {
        Times { mirrored: self.mirrored, ..Times::new(self.across, self.down) }
    }

    /// Columns and rows of the large map, or a few less: at the edges of the
    /// maps of Settlers III and IV sea is left out. `None`: more than the
    /// coordinates of the rules can tell apart.
    pub fn sides(&self) -> Option<(u16, u16)> {
        let side = |of_map: u16, times: u16| u16::try_from(u32::from(of_map) * u32::from(times)).ok().filter(|n| *n <= wusel_map::doc::MAX_SIDE);
        Some((side(self.size.0, self.across)?, side(self.size.1, self.down)?))
    }

    /// How many players have a place with so many copies: all numbers there
    /// are for players, but always whole copies.
    pub fn room(&self, game: GameId, copies: usize) -> usize {
        let of_map = self.places.len().max(1);
        copies.min((most_players(game) / of_map).max(1)) * of_map
    }
}

/// What this machine can give to a match, in MB; 0: the system does not tell.
pub fn memory_here() -> u32 {
    memory::here()
}

pub use memory::gigabytes;

/// The longest side of a map the originals and their editors knew, and the longest one offered here
/// for a new map ([`memory::longest_side`]).
pub fn longest_sides(game: GameId) -> (u32, u32) {
    (memory::usual_side(ground(game)).into(), memory::longest_side(ground(game)).into())
}

/// What a match on a new map of this size takes of memory, in MB.
pub fn memory_of(game: GameId, (width, height): (u32, u32)) -> u32 {
    memory::of_match(ground(game), u64::from(width) * u64::from(height), 0)
}

fn ground(game: GameId) -> Game {
    match game {
        GameId::S1 => Game::S1,
        GameId::S2 => Game::S2,
        GameId::S3 => Game::S3,
        GameId::S4 => Game::S4,
        GameId::Wl => Game::Widelands,
    }
}

/// The most players the rules of a game can tell apart.
pub fn most_players(game: GameId) -> usize {
    match game {
        GameId::S1 | GameId::S2 | GameId::Wl => wusel_s2::loader::MAX_PLAYERS,
        GameId::S3 => wusel_s3::player::MAX_PLAYERS,
        GameId::S4 => wusel_game::MAX_PLAYERS,
    }
}

impl MapData {
    /// Columns and rows.
    pub fn sides(&self) -> (u16, u16) {
        let side = |n: u32| n.min(u16::MAX.into()) as u16;
        match self {
            MapData::S4(m) => m.general().map_or((0, 0), |g| (side(g.size), side(g.height))),
            MapData::S3(m) => m.sides().map_or((0, 0), |(w, h)| (side(w), side(h))),
            MapData::S2(m) => (m.header.width, m.header.height),
            MapData::Wl(m) => (m.info.width, m.info.height),
            MapData::S1(world) => world.sides(),
        }
    }

    /// How far the map is moved before it is mirrored ([`repeat::away_from_mirrors`]), for
    /// pictures that are made without the large map.
    pub fn moved_for_mirrors(&self, repeat: &Repeat) -> (u16, u16) {
        match self {
            _ if !repeat.mirrored => (0, 0),
            MapData::S2(m) => formats::of_s2(m).map_or((0, 0), |doc| {
                let starts = doc.info().players.iter().filter_map(|p| p.start);
                repeat::away_from_mirrors(doc.size(), starts, repeat.times())
            }),
            MapData::Wl(m) => away(m, repeat.times()),
            _ => (0, 0),
        }
    }

    /// The map as often as `repeat` says. The same on every machine.
    pub fn repeated(&self, repeat: &Repeat) -> Result<MapData, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        let times = repeat.times();
        let many = |doc: wusel_map::Result<Document>| -> Result<Vec<u8>, String> {
            let doc = doc.map_err(|e| text(&e))?;
            let large = repeat::document_for(&doc, times, repeat.places.len()).map_err(|e| text(&e))?;
            drop(doc);
            formats::for_playing(&large.doc).map_err(|e| text(&e))
        };
        memory::check(ground(self.game()), repeat.nodes(), 0).map_err(|e| text(&e))?;
        Ok(match self {
            MapData::S4(m) => MapData::S4(Box::new(wusel_formats::map::MapFile::parse(many(formats::read(m.data.clone()))?).map_err(|e| text(&e))?)),
            MapData::S3(m) => MapData::S3(Box::new(S3Map::parse(many(formats::read(m.bytes().to_vec()))?).map_err(|e| text(&e))?)),
            MapData::S2(m) => MapData::S2(Box::new(S2Map::parse(&many(formats::of_s2(m))?).map_err(|e| text(&e))?)),
            MapData::Wl(m) => MapData::Wl(Box::new(widelands(m, times, repeat.places.len())?)),
            MapData::S1(world) => MapData::S1(Box::new(match &**world {
                FirstWorld::Numbered(world) => {
                    let (across, down) = world.size.repeat();
                    let times = across.checked_mul(repeat.across).zip(down.checked_mul(repeat.down));
                    let size = times.and_then(|(a, d)| world.size.repeated(a, d)).ok_or("the world would be too large")?;
                    FirstWorld::Numbered(wusel_formats_s1::map::World { size, ..*world })
                }
                FirstWorld::Drawn(doc) => FirstWorld::Drawn(repeat::document_for(doc, times, repeat.places.len()).map_err(|e| text(&e))?.doc),
            })),
        })
    }
}

/// The script of a map of Settlers IV that is more than an empty frame.
pub(crate) fn does_something(script: &[u8]) -> bool {
    let empty = |line: &str| {
        let line = line.split("--").next().unwrap_or("").trim();
        line.is_empty() || line == "end" || line.starts_with("function ") && line.ends_with(')')
    };
    !String::from_utf8_lossy(script).lines().all(empty)
}

/// Does the map do something by itself? (An empty script, as the editors of
/// Settlers IV write it, does nothing.)
fn has_script(map: &MapData) -> bool {
    match map {
        MapData::S4(m) => {
            let script = wusel_game::script::GameSetup::from_map(m).script.unwrap_or_default();
            does_something(&script)
        }
        MapData::Wl(m) => !m.scripts.is_empty(),
        _ => false,
    }
}

/// A way from every copy to the next, if nobody could leave them on foot:
/// `None` if nothing has to change.
fn joined(map: &WlMap, times: Times) -> Result<Option<WlMap>, String> {
    let data = files::widelands()?.data.clone();
    let kind = |name: &String| {
        data.terrains.iter().find(|t| t.name == *name).map(|t| match t.kind {
            TerrainKind::Arable => Floor::Grass,
            TerrainKind::Walkable => Floor::Desert,
            TerrainKind::Mineable => Floor::Mountain,
            TerrainKind::Water => Floor::Water,
            TerrainKind::Unwalkable => Floor::Swamp,
            TerrainKind::Unreachable => Floor::Lava,
        })
    };
    let (right, down): (Vec<u16>, Vec<u16>) = map.terrains.iter().map(|t| (t[0], t[1])).unzip();
    let heights: Vec<u16> = map.heights.iter().map(|h| u16::from(*h)).collect();
    let w = usize::from(map.info.width);
    let index = |(x, y): (u16, u16)| usize::from(y) * w + usize::from(x);
    let isle = Isle {
        ground: Game::Widelands,
        size: (map.info.width, map.info.height),
        kinds: map.terrain_names.iter().map(kind).collect(),
        // (first: the triangle below the node, second: the one at its right)
        terrain: [&down, &right],
        heights: &heights,
        starts: map.starting_positions.iter().flatten().map(|p| index(*p)).collect(),
        harbours: map.port_spaces.iter().map(|p| index(*p)).collect(),
    };
    let all = isle.joined(times).map_err(|e| e.to_string())?;
    if all.is_empty() {
        return Ok(None);
    }
    let mut out = map.clone();
    let mut new = vec![false; map.terrains.len()];
    for dug in &all {
        for &(i, second, terrain) in &dug.triangles {
            out.terrains[i][usize::from(!second)] = terrain;
            new[i] = true;
        }
        for &(i, h) in &dug.heights {
            out.heights[i] = h as u8;
        }
    }
    // (what lies in the ground follows from the ground when a match begins)
    out.resources.iter_mut().zip(&new).filter(|r| *r.1).for_each(|(r, _)| *r = None);
    out.immovables.retain(|i| i.owner != 0 || !new[index(i.place)]);
    Ok(Some(out))
}

fn away(map: &WlMap, times: Times) -> (u16, u16) {
    let starts = map.starting_positions.iter().flatten().copied();
    repeat::away_from_mirrors((map.info.width, map.info.height), starts, times)
}

/// The same land with another first column and row: it has no edge. `down` is even.
fn moved(map: &WlMap, (right, down): (u16, u16)) -> WlMap {
    let (w, h) = (map.info.width, map.info.height);
    let place = |(x, y): (u16, u16)| ((x + right) % w, (y + down) % h);
    let mut out = map.clone();
    fn all<T: Clone>(from: &[T], to: &mut [T], index: impl Fn(usize) -> usize) {
        from.iter().enumerate().for_each(|(i, v)| to[index(i)] = v.clone());
    }
    let index = |i: usize| {
        let (x, y) = place(((i % usize::from(w)) as u16, (i / usize::from(w)) as u16));
        usize::from(y) * usize::from(w) + usize::from(x)
    };
    all(&map.heights, &mut out.heights, index);
    all(&map.terrains, &mut out.terrains, index);
    all(&map.resources, &mut out.resources, index);
    all(&map.owners, &mut out.owners, index);
    out.starting_positions.iter_mut().flatten().chain(&mut out.port_spaces).chain(&mut out.valuable_places).for_each(|p| *p = place(*p));
    out.immovables.iter_mut().for_each(|i| i.place = place(i.place));
    out.critters.iter_mut().for_each(|c| c.1 = place(c.1));
    out
}

/// A map of Widelands has no form in the editor yet, so it is repeated here.
fn widelands(map: &WlMap, times: Times, players: usize) -> Result<WlMap, String> {
    let by = away(map, times);
    let shifted = (by != (0, 0)).then(|| moved(map, by));
    let map = shifted.as_ref().unwrap_or(map);
    let joined = joined(map, times)?;
    let map = joined.as_ref().unwrap_or(map);
    let layout = Layout::new(Game::Widelands, map.info.width, map.info.height, times, [0; 4]).map_err(|e| e.to_string())?;
    let players = players.max(1);
    let room = (most_players(GameId::Wl) / players).min(layout.copies());
    let copies = 0..layout.copies();
    let owner = |copy: usize, owner: u8| match owner {
        0 => 0,
        _ if copy >= room => 0,
        n => (copy * players + usize::from(n)) as u8,
    };
    let place = |copy: usize, at: (u16, u16)| layout.place(copy, at);
    let all = |list: &[(u16, u16)]| -> Vec<(u16, u16)> {
        copies.clone().flat_map(|c| list.iter().filter_map(move |p| place(c, *p))).collect()
    };
    let nodes: Vec<(usize, usize)> = (0..layout.grid().len()).map(|j| layout.source(j)).collect();
    let mut out = map.clone();
    (out.info.width, out.info.height) = (layout.grid().w as u16, layout.grid().h as u16);
    // (its scripts count on the places of the one map)
    (out.info.scenario, out.info.multiplayer_scenario) = (false, false);
    (out.scripts, out.objectives) = (Vec::new(), Vec::new());
    out.info.players = (0..room).flat_map(|_| map.info.players.iter().cloned()).collect();
    out.info.teams = map
        .info
        .teams
        .iter()
        .map(|teams| (0..room).flat_map(|c| teams.iter().map(move |t| t.iter().map(|p| (c * players + usize::from(*p)) as u8).collect())).collect())
        .collect();
    let starts = (0..room).flat_map(|c| map.starting_positions.iter().map(move |p| p.and_then(|p| place(c, p))));
    out.starting_positions = starts.collect();
    out.port_spaces = all(&map.port_spaces);
    out.heights = layout.points(&map.heights);
    // (first: the triangle below the node, second: the one at its right)
    let (right, down): (Vec<u16>, Vec<u16>) = map.terrains.iter().map(|t| (t[0], t[1])).unzip();
    let [down, right] = layout.triangles(&down, &right);
    out.terrains = right.into_iter().zip(down).map(|(r, d)| [r, d]).collect();
    if !map.resources.is_empty() {
        out.resources = layout.points(&map.resources);
    }
    let things = |c: usize| map.immovables.iter().filter_map(move |i| Some((c, i, place(c, i.place)?)));
    out.immovables = copies.clone().flat_map(things).map(|(c, i, place)| Immovable { place, owner: owner(c, i.owner), ..*i }).collect();
    out.critters = copies.clone().flat_map(|c| map.critters.iter().filter_map(move |(kind, p)| Some((*kind, place(c, *p)?)))).collect();
    if !map.owners.is_empty() {
        out.owners = nodes.iter().map(|&(c, i)| owner(c, map.owners[i])).collect();
    }
    let allowed = |list: &[Vec<(String, bool)>]| -> Vec<Vec<(String, bool)>> {
        if list.is_empty() {
            return Vec::new();
        }
        (0..room).flat_map(|_| (0..players).map(|p| list.get(p).cloned().unwrap_or_default())).collect()
    };
    out.allowed_workers = allowed(&map.allowed_workers);
    out.allowed_buildings = allowed(&map.allowed_buildings);
    out.valuable_places = all(&map.valuable_places);
    Ok(out)
}

/// What a match asks of a machine, roughly: enough to warn somebody whose land is getting out
/// of hand. Measured with the example `crowd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    /// In MB.
    pub memory: u32,
    /// Part of the time of one core of a fast laptop at the usual speed, in per cent.
    pub load: u32,
}

impl Setup {
    /// With everybody who plays now, once they have towns.
    ///
    /// Measured with 64 computer players after 15 to 20 minutes, on 1024 nodes a side (III, IV)
    /// and 512 (others), for each player: 2.9 thousandths of a core in III and IV, 1.5 in
    /// Widelands, 1.0 in II, 0.3 in I. Towns go on growing, so about twice as much is reckoned with.
    pub fn cost(&self) -> Cost {
        let players = self.players().len() as u64;
        // for a million nodes and for each player: thousandths of a core
        let (land, player) = match self.rules() {
            GameId::S1 => (4, 1),
            GameId::S2 => (4, 3),
            GameId::Wl => (4, 3),
            GameId::S3 | GameId::S4 => (4, 6),
        };
        let load = (self.repeat.nodes() * land / 1_000_000 + players * player) / 10;
        Cost { memory: self.memory_for(&self.repeat), load: load.min(u32::MAX.into()) as u32 }
    }

    /// What the match would take of memory if the map was repeated like this, in MB.
    pub fn memory_for(&self, repeat: &Repeat) -> u32 {
        memory::of_match(ground(self.rules()), repeat.nodes(), self.players().len() as u64)
    }

    /// The machine that has the least memory, if it is too little for a map repeated like this. A
    /// map as it is never is refused.
    pub fn too_large(&self, repeat: &Repeat) -> Option<Problem> {
        let least = self.machines.iter().filter(|m| m.memory > 0).min_by_key(|m| m.memory)?;
        let need = self.memory_for(repeat);
        (!repeat.is_once() && need > least.memory).then(|| Problem::Memory { machine: least.number, need, have: least.memory })
    }

    /// Whether there are coordinates and memory for it.
    pub fn can_be_repeated(&self, repeat: &Repeat) -> bool {
        repeat.sides().is_some() && self.too_large(repeat).is_none()
    }

    /// Notes what the map itself has, for [`Setup::set_repeat`]. Belongs to
    /// [`Setup::for_map`].
    pub(crate) fn know_map(&mut self, map: &MapData) {
        self.know_size(map.sides());
        self.repeat.script = has_script(map);
        if let MapData::S1(world) = map {
            // the world itself may be a repeated one already
            debug_assert_eq!(self.places.len(), usize::from(world.parties()));
        }
    }

    /// The same if only the size of the map is known; the places are there.
    pub fn know_size(&mut self, size: (u16, u16)) {
        let place = |p: &Place| OfMap { tribe: p.tribe.filter(|_| p.fixed), team: p.team, closed: p.closed, no_temple: false };
        self.repeat = Repeat { size, places: self.places.iter().map(place).collect(), ..Repeat::default() };
    }

    /// Campaigns and their missions are played on the one map they are made for.
    pub fn can_repeat(&self) -> bool {
        !self.campaign && self.repeat.size.0 > 0 && !self.repeat.places.is_empty()
    }

    /// `Name 2 × 2`.
    pub fn title(&self) -> String {
        repeat::title(&self.map.name, self.repeat.times())
    }

    /// Host: the map so many times side by side and below each other. The
    /// places of the first copy keep their people, those of the others follow
    /// with the next numbers; whoever has none any more watches or gets
    /// another one. False if there are no coordinates for a land that large, or if a machine has
    /// too little memory for it (then it still can be made smaller).
    pub fn set_repeat(&mut self, across: u16, down: u16, mirrored: bool) -> bool {
        let new = Repeat { across: across.max(1), down: down.max(1), mirrored: mirrored && Repeat::can_mirror(self.map.game), ..self.repeat.clone() };
        let fits = new.sides().is_some() && (new.copies() <= self.repeat.copies() || self.too_large(&new).is_none());
        if !self.can_repeat() || !fits || new == self.repeat {
            return false;
        }
        let whole = self.places.len() == self.repeat.room(self.map.game, self.repeat.copies());
        let copies = new.copies();
        self.repeat = new;
        let count = self.repeat.room(self.map.game, copies);
        // more places than the map has, chosen by the host: they stay
        if whole || self.places.len() < count || !self.starts_chosen() {
            self.places.truncate(count);
            while self.places.len() < count {
                let place = self.place_of_copy(self.places.len());
                self.places.push(place);
            }
        }
        self.places.iter_mut().for_each(|p| p.at = None);
        (self.starts.now, self.starts.areas) = (None, Vec::new());
        self.seat_again();
        if self.script.is_some() {
            self.scripts_changed();
        }
        true
    }

    /// Host: as many copies as the players need, from now on.
    pub fn set_repeat_as_needed(&mut self, on: bool) {
        if self.can_repeat() {
            self.repeat.as_needed = on;
            self.fit_repeat(0);
        }
    }

    /// Host: the options may say that the land grows with the players. What was chosen for
    /// this match stays.
    pub fn repeat_as_optioned(&mut self) {
        if self.repeat.is_once() && wusel_options::value_in(&self.options, "repeat_map") != 0 {
            self.set_repeat_as_needed(true);
        }
    }

    /// Host: another map has come with [`Setup::set_map`], and `new` is a setup
    /// for it. It is repeated as the last one was (`before`).
    pub fn repeat_as_before(&mut self, new: &Setup, before: &Repeat) {
        self.repeat = Repeat { as_needed: before.as_needed, ..new.repeat.clone() };
        if self.repeat.as_needed {
            self.fit_repeat(0);
        } else {
            self.set_repeat(before.across, before.down, before.mirrored);
        }
        // (not everybody can have here what they had there)
        self.one_in_each_team();
    }

    /// Host: a free place for somebody who has none. With
    /// [`Repeat::as_needed`] there always is one.
    pub fn seat(&mut self, machine: u32, local: u8) -> bool {
        if self.free_place().is_none() {
            self.fit_repeat(1);
        }
        let free = self.free_place();
        match self.people.iter_mut().find(|p| (p.machine, p.local) == (machine, local) && p.place.is_none()) {
            Some(p) if free.is_some() => {
                p.place = free;
                true
            }
            _ => false,
        }
    }

    /// The place with this index as the map has it, with a colour that is
    /// still free.
    fn place_of_copy(&self, i: usize) -> Place {
        let of_map = self.repeat.places.len().max(1);
        let p = self.repeat.places.get(i % of_map).copied().unwrap_or_default();
        let teams = self.repeat.places.iter().map(|p| usize::from(p.team)).max().unwrap_or(0);
        let team = if p.team == 0 { 0 } else { u8::try_from(i / of_map * teams + usize::from(p.team)).unwrap_or(0) };
        Place {
            tribe: p.tribe,
            fixed: p.tribe.is_some(),
            team,
            color: self.free_color(i),
            computer: None,
            closed: p.closed,
            at: None,
            guise: None,
            handicap: Default::default(),
            temper: self.temper_of_all().unwrap_or_default(),
            given: false,
            plain_start: false,
            most_soldiers: 0,
            excluded: None,
        }
    }

    pub(crate) fn free_color(&self, i: usize) -> u8 {
        let used = |c: u8| self.places.iter().any(|p| p.color == c);
        let usual = usual_color(self.map.game, i);
        std::iter::once(usual).chain(0..COLORS).find(|c| !used(*c)).unwrap_or(usual)
    }

    /// Whoever sat on a place that is gone gets a free one.
    fn seat_again(&mut self) {
        let count = self.places.len();
        for i in 0..self.people.len() {
            if self.people[i].place.is_some_and(|at| usize::from(at) > count) {
                self.people[i].ready = false;
                self.people[i].place = self.free_place();
            }
        }
    }

    /// With [`Repeat::as_needed`]: so many copies that everybody who plays has
    /// a place, and `more` besides. True if the land has changed.
    pub(crate) fn fit_repeat(&mut self, more: usize) -> bool {
        if !self.repeat.as_needed || !self.can_repeat() {
            return false;
        }
        let of_map = self.repeat.places.len();
        let open = self.repeat.places.iter().filter(|p| !p.closed).count().max(1);
        let last = self.players().last().map_or(0, |n| usize::from(*n));
        let free = self.places.iter().take(last.max(of_map)).enumerate().filter(|(i, p)| !p.closed && !self.taken(*i as u8 + 1)).count();
        let copies = last.div_ceil(of_map).max(1) + more.saturating_sub(free).div_ceil(open);
        let new = self.for_copies(copies.min((most_players(self.map.game) / of_map).max(1)));
        self.set_repeat(new.across, new.down, new.mirrored)
    }

    fn for_copies(&self, copies: usize) -> Repeat {
        let (w, h) = self.repeat.size;
        let times = Times::for_copies(copies, w, h);
        Repeat { across: times.across, down: times.down, ..self.repeat.clone() }
    }

    /// With [`Repeat::as_needed`] and no free place: the machine whose memory is why the land
    /// does not grow any more.
    pub fn cannot_grow(&self) -> Option<Problem> {
        self.too_large(&self.for_copies(self.repeat.copies() + 1)).filter(|_| self.repeat.as_needed)
    }

    /// Host: one computer player more, on the first free place. With
    /// [`Repeat::as_needed`] the land grows if there is none. False if there is
    /// no place.
    pub fn add_computer(&mut self, computer: Option<Computer>) -> bool {
        if self.free_place().is_none() {
            self.fit_repeat(1);
        }
        let Some(place) = self.free_place() else { return false };
        match computer.or_else(|| self.usual_computer(place)) {
            Some(c) => self.set_computer(place, Some(c)),
            None => false,
        }
    }

    /// Before the match begins: houses stand at the left of their flag, so a
    /// mirrored place can be too narrow for the first one. It moves to the
    /// nearest with room.
    pub(crate) fn mirrored_starts(&mut self, map: &MapData, book: &Rulebook) -> Result<(), String> {
        if !self.repeat.mirrored || self.repeat.is_once() || self.starts.kind != Kind::Map || self.campaign {
            return Ok(());
        }
        let spots = Spots::of_land(map, &self.empty_land(map, book)?)?;
        let of_map = self.repeat.places.len();
        let room = |n: usize| spots.own.get(n).copied().flatten().is_some_and(|at| spots.has_room(at));
        for n in self.players().into_iter().map(|n| usize::from(n) - 1) {
            let own: Option<Node> = spots.own.get(n).copied().flatten();
            // (only as good as it is on the map itself)
            if let Some(at) = own.filter(|_| room(n % of_map) && !room(n)) {
                self.places[n].at = spots.nearest_room(at);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{Device, Map, Wish};

    fn setup(places: usize) -> Setup {
        let mut s = Setup::new(Map { game: GameId::S4, name: "Isle".into(), checksum: 0 }, vec![None; places], "Host", vec![GameId::S4]);
        s.machines[0].memory = 0;
        s.places.iter_mut().enumerate().for_each(|(i, p)| p.team = i as u8 % 2 + 1);
        let of_map = s.places.iter().map(|p| OfMap { tribe: None, team: p.team, closed: false, no_temple: false }).collect();
        s.repeat = Repeat { size: (256, 256), places: of_map, ..Repeat::default() };
        s
    }

    fn join(s: &mut Setup, machine: u32) -> Option<u8> {
        s.add_machine(machine, "PC");
        s.apply(machine, Wish::Join { local: 0, name: format!("P{machine}"), device: Device::Mouse });
        s.person(machine, 0).and_then(|p| p.place)
    }

    #[test]
    fn places_of_all_copies() {
        let mut s = setup(4);
        assert_eq!(join(&mut s, 0), Some(1));
        assert!(s.set_repeat(2, 2, true));
        assert_eq!((s.places.len(), s.repeat.mirrored), (16, false));
        assert_eq!(s.title(), "Isle 2 × 2");
        let teams: Vec<u8> = s.places.iter().map(|p| p.team).collect();
        assert_eq!(teams, [1, 2, 1, 2, 3, 4, 3, 4, 5, 6, 5, 6, 7, 8, 7, 8]);
        let mut colors: Vec<u8> = s.places.iter().map(|p| p.color).take(COLORS.into()).collect();
        let count = colors.len();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), count);
        assert_eq!(s.copies_teamed(), Some(false));
        s.team_copies();
        assert_eq!((s.copies_teamed(), s.place(4).unwrap().team, s.place(5).unwrap().team, s.place(16).unwrap().team), (Some(true), 1, 2, 4));
        s.people[0].place = Some(14);
        assert!(s.set_repeat(1, 1, false));
        assert_eq!((s.places.len(), s.people[0].place, s.title()), (4, Some(1), "Isle".into()));
        // the options may ask for as many as there are players; once chosen, it stays
        let mut t = setup(2);
        t.set_options(vec![("repeat_map".into(), 1)]);
        t.repeat_as_optioned();
        assert!(t.repeat.as_needed && t.repeat.is_once());
        let mut t = setup(2);
        assert!(t.set_repeat(3, 1, false));
        t.set_options(vec![("repeat_map".into(), 1)]);
        t.repeat_as_optioned();
        assert!(!t.repeat.as_needed && t.repeat.copies() == 3);
        // the same again is no change
        assert!(!s.set_repeat(1, 1, false));
        // no coordinates for that
        assert!(!s.set_repeat(200, 1, false));
    }

    #[test]
    fn as_many_as_come() {
        let mut s = setup(2);
        s.set_repeat_as_needed(true);
        for n in 0..9 {
            assert_eq!(join(&mut s, n), Some(n as u8 + 1));
        }
        assert_eq!((s.repeat.across, s.repeat.down, s.places.len()), (3, 2, 12));
        assert!((0..4).all(|_| s.add_computer(None)));
        assert_eq!(s.places.len(), 18);
        // those at the end go: the land gets smaller again
        for n in (10..=13).rev() {
            s.set_computer(n, None);
        }
        for n in 3..9 {
            s.remove_machine(n);
        }
        assert_eq!((s.repeat.across, s.repeat.down, s.places.len()), (2, 1, 4));
        assert_eq!(s.players(), [1, 2, 3]);
    }

    /// The machine with the least memory says how large the land gets.
    #[test]
    fn as_much_as_everybody_has_memory_for() {
        let mut s = setup(4);
        s.machines[0].memory = 16_000;
        assert_eq!(join(&mut s, 0), Some(1));
        let once = s.memory_for(&s.repeat);
        assert!(s.set_repeat(6, 6, false) && s.problems().is_empty());
        // somebody comes whose device has room for a few copies only
        s.add_machine(1, "Phone");
        s.apply(1, Wish::Memory { mb: once + 100 });
        let need = s.memory_for(&s.repeat);
        assert_eq!(s.problems(), [Problem::Files { machine: 1, game: GameId::S4 }, Problem::Memory { machine: 1, need, have: once + 100 }]);
        s.repeat.as_needed = true;
        assert!(matches!(s.cannot_grow(), Some(Problem::Memory { machine: 1, .. })));
        s.repeat.as_needed = false;
        assert!(s.cannot_grow().is_none());
        // no larger, but smaller
        assert!(!s.set_repeat(6, 7, false));
        assert!(s.set_repeat(5, 6, false));
        assert!(s.set_repeat(1, 1, false) && s.too_large(&s.repeat).is_none());
        // the map as it is may be more than it has: that is only a hint
        s.apply(1, Wish::Memory { mb: 100 });
        assert!(s.too_large(&s.repeat).is_none());
        assert!(!s.set_repeat(2, 1, false));
        s.remove_machine(1);
        assert!(s.set_repeat(2, 1, false));
    }

    /// There are only so many numbers for players: always whole copies.
    #[test]
    fn as_many_numbers_as_there_are() {
        let mut s = setup(3);
        assert!(s.set_repeat(50, 50, false));
        assert_eq!(s.places.len(), most_players(GameId::S4) / 3 * 3);
    }
}
