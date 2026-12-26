// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Maps: folders or zip files with the extension `.wmf`.
//!
//! Nodes are numbered row by row, `y * width + x`. Rows with an odd `y` are
//! shifted to the right by half a field, and the map wraps around at its
//! edges. Two triangles belong to every node: "right" lies between it and its
//! right and lower right neighbours, "down" below it between its lower left
//! and lower right neighbours.
//!
//! Savegames have the same form with more files; they are not read.

use serde::{Deserialize, Serialize};

use crate::addon::{Needed, Version};
use crate::compat::{self, Kind, OldWorld};
use crate::files::Files;
use crate::ini::{Ini, Section};
use crate::model::{CritterId, Data, ImmovableId, ResourceId, TerrainId};
use crate::{Error, Result};

/// The largest map of the original's editor has 512 and 8 players. Here it is what the game can
/// tell apart.
const MAX_SIDE: i64 = i16::MAX as i64;
const MAX_PLAYERS: i64 = 250;
const MAX_HEIGHT: u8 = 60;

type Res<T> = std::result::Result<T, String>;

/// `(x, y)`
pub type Place = (u16, u16);

/// What the menus show about a map; quick to read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub name: String,
    pub author: String,
    pub description: String,
    pub hint: String,
    /// A picture for the loading screen, relative to the data folder.
    pub background: Option<String>,
    /// `summer`, `winter`, `wasteland`, `desert`, or that of an add-on.
    pub theme: String,
    /// Words like `official`, `seafaring`, `1v1`.
    pub tags: Vec<String>,
    pub width: u16,
    pub height: u16,
    pub players: Vec<Player>,
    /// Suggestions: each is a list of teams with players, counted from 0.
    pub teams: Vec<Vec<Vec<u8>>>,
    /// World add-ons that must be loaded.
    pub addons: Vec<Needed>,
    pub origin: Origin,
    /// Has a script for one player or for several.
    pub scenario: bool,
    pub multiplayer_scenario: bool,
    /// Defines units of its own, which this reader does not load.
    pub own_units: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// Empty if the map has no special name.
    pub name: String,
    /// For scenarios.
    pub tribe: Option<String>,
    pub ai: Option<String>,
    /// The place may stay free in a scenario.
    pub closeable: bool,
}

/// Who made the map, and with what.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub url: String,
    pub release: String,
    pub creator: String,
    pub version: (u32, u32),
    /// Seconds since 1970, or 0.
    pub time: u32,
    pub needs_game: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub info: Info,
    /// By player; unfinished maps may lack some.
    pub starting_positions: Vec<Option<Place>>,
    pub port_spaces: Vec<Place>,
    /// 0: no waterways.
    pub waterway_max_length: u32,
    /// How much two neighbours may differ when workers change the land.
    pub max_height_difference: u8,
    /// 0 to 60.
    pub heights: Vec<u8>,
    /// Today's names; the next lists refer to them by position.
    pub terrain_names: Vec<String>,
    /// The right and the down triangle of each node.
    pub terrains: Vec<[u16; 2]>,
    pub resource_names: Vec<String>,
    pub resources: Vec<Option<Deposit>>,
    pub immovable_names: Vec<String>,
    pub immovables: Vec<Immovable>,
    pub critter_names: Vec<String>,
    pub critters: Vec<(u16, Place)>,
    pub objectives: Vec<Objective>,
    /// Land that belongs to somebody from the start: 0 for nobody, else the
    /// player counted from 1. Empty if nothing belongs to anybody.
    pub owners: Vec<u8>,
    /// Worker and building types that differ from the usual, by player.
    pub allowed_workers: Vec<Vec<(String, bool)>>,
    pub allowed_buildings: Vec<Vec<(String, bool)>>,
    /// The land that counts for win conditions like "Territorial Lord".
    pub valuable_places: Vec<Place>,
    /// Paths within the map.
    pub scripts: Vec<String>,
}

/// A resource in the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deposit {
    /// Position in [`Map::resource_names`].
    pub resource: u16,
    pub amount: u32,
    /// Before anybody took some.
    pub at_first: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Immovable {
    /// Position in [`Map::immovable_names`].
    pub kind: u16,
    pub place: Place,
    /// Counted from 1; 0 for nobody.
    pub owner: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Objective {
    pub name: String,
    pub descname: String,
    pub text: String,
    pub visible: bool,
    pub done: bool,
}

/// The ids for the names of a map.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ids {
    pub terrains: Vec<TerrainId>,
    pub resources: Vec<ResourceId>,
    pub immovables: Vec<ImmovableId>,
    pub critters: Vec<CritterId>,
}

/// A number of a binary file, little endian.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Res<&'a [u8]> {
        match self.0.split_at_checked(count) {
            Some((taken, rest)) => {
                self.0 = rest;
                Ok(taken)
            }
            None => Err("the file ends too early".into()),
        }
    }

    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Res<u16> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().unwrap_or_default(),
        ))
    }

    fn u32(&mut self) -> Res<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }

    /// Ends with a zero byte.
    fn text(&mut self) -> Res<&'a str> {
        let end = self
            .0
            .iter()
            .position(|&b| b == 0)
            .ok_or("a text without end")?;
        let text = &self.take(end + 1)?[..end];
        std::str::from_utf8(text).map_err(|_| "a text that is not UTF-8".into())
    }
}

fn version(found: impl Into<i64>, known: std::ops::RangeInclusive<i64>) -> Res<i64> {
    let found = found.into();
    match known.contains(&found) {
        true => Ok(found),
        false => Err(format!("version {found} is not supported")),
    }
}

/// The names of one kind that a map uses.
struct Names {
    world: Option<OldWorld>,
    kind: Kind,
    list: Vec<String>,
}

impl Names {
    fn new(world: Option<OldWorld>, kind: Kind) -> Names {
        Names {
            world,
            kind,
            list: Vec::new(),
        }
    }

    fn id(&mut self, name: &str) -> Res<u16> {
        let name = compat::current(self.world, self.kind, name);
        let at = match self.list.iter().position(|n| n == name) {
            Some(at) => at,
            None => {
                self.list.push(name.into());
                self.list.len() - 1
            }
        };
        u16::try_from(at).map_err(|_| "too many names".into())
    }
}

/// Reads a text file of the map; `None` if there is none.
fn ini(files: &Files, folder: &str, name: &str) -> Result<Option<Ini>> {
    let path = join(folder, name);
    if !files.exists(&path) {
        return Ok(None);
    }
    let ini = Ini::parse(&files.read_text(&path)?);
    ini.map(Some)
        .map_err(|e| Error::Invalid(format!("{path}: {e}")))
}

fn join(folder: &str, name: &str) -> String {
    match folder {
        "" => name.into(),
        _ => format!("{folder}/{name}"),
    }
}

fn global(ini: &Ini, known: std::ops::RangeInclusive<i64>) -> Res<&Section> {
    let section = ini.section("global").ok_or("section 'global' is missing")?;
    let found = section
        .int("packet_version")
        .ok_or("'packet_version' is missing")?;
    version(found, known)?;
    Ok(section)
}

/// `"12 34"`, or `"-1 -1"` for no place.
fn place(text: &str, info: &Info) -> Res<Option<Place>> {
    let mut numbers = text.split_whitespace().map(str::parse::<i32>);
    let (Some(Ok(x)), Some(Ok(y)), None) = (numbers.next(), numbers.next(), numbers.next()) else {
        return Err(format!("'{text}' is not a place"));
    };
    if (x, y) == (-1, -1) {
        return Ok(None);
    }
    match (u16::try_from(x), u16::try_from(y)) {
        (Ok(x), Ok(y)) if x < info.width && y < info.height => Ok(Some((x, y))),
        _ => Err(format!("'{text}' is outside the map")),
    }
}

impl Info {
    /// `folder` is where the map is mounted in `files`.
    pub fn read(files: &Files, folder: &str) -> Result<Info> {
        let path = join(folder, "elemental");
        let elemental = ini(files, folder, "elemental")?;
        let elemental = elemental.ok_or_else(|| Error::Missing(path.clone()))?;
        let within = |path: &str, e: String| Error::Invalid(format!("{path}: {e}"));
        let mut info = elements(&elemental).map_err(|e| within(&path, e))?;
        if let Some(file) = ini(files, folder, "version")? {
            info.origin = origin(&file).map_err(|e| within(&join(folder, "version"), e))?;
        }
        if let Some(file) = ini(files, folder, "player_names")? {
            let path = join(folder, "player_names");
            global(&file, 1..=2).map_err(|e| within(&path, e))?;
            for (i, player) in info.players.iter_mut().enumerate() {
                let Some(section) = file.section(&format!("player_{}", i + 1)) else {
                    continue;
                };
                let some = |key| section.get(key).filter(|t| !t.is_empty()).map(String::from);
                *player = Player {
                    name: some("name")
                        .filter(|n| *n != format!("Player {}", i + 1))
                        .unwrap_or_default(),
                    tribe: some("tribe"),
                    ai: some("ai"),
                    closeable: section.flag("closeable").unwrap_or(false),
                };
            }
        }
        let exists = |name: &str| files.exists(&join(folder, name));
        info.scenario = exists("scripting/init.lua");
        info.multiplayer_scenario = exists("scripting/multiplayer_init.lua");
        info.own_units = !files.list(&join(folder, "scripting/tribes")).is_empty();
        Ok(info)
    }

    fn nodes(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }
}

/// Before there was one world for all maps, each belonged to one of four.
fn old_world(elemental: &Ini) -> Res<Option<OldWorld>> {
    let global = elemental.section("global");
    match global.and_then(|g| g.get("world")).unwrap_or_default() {
        "" => Ok(None),
        name => match OldWorld::parse(name) {
            Some(world) => Ok(Some(world)),
            None => Err(format!("unknown world '{name}'")),
        },
    }
}

fn elements(ini: &Ini) -> Res<Info> {
    let global = global(ini, 1..=2)?;
    let number = |key: &str, max: i64| match global.int(key) {
        Some(n) if (1..=max).contains(&n) => Ok(n as u16),
        _ => Err(format!("'{key}' is not a number from 1 to {max}")),
    };
    let old_theme = old_world(ini)?.map_or("", OldWorld::theme);
    let list = |key: &str| {
        let text = global.get(key).unwrap_or_default();
        let parts = text.split(',').map(str::trim).filter(|p| !p.is_empty());
        parts.map(String::from).collect::<Vec<_>>()
    };
    let players = number("nr_players", MAX_PLAYERS)?;
    let mut addons = Vec::new();
    for addon in list("addons") {
        let parts = addon.split_once(':');
        let parts = parts.and_then(|(name, version)| Some((name, Version::parse(version)?)));
        let (name, version) = parts.ok_or_else(|| format!("wrong add-on '{addon}'"))?;
        addons.push(Needed {
            name: name.into(),
            version,
        });
    }
    let mut teams = Vec::new();
    while let Some(section) = ini.section(&format!("teams{:02}", teams.len())) {
        let mut suggestion = Vec::new();
        while let Some(team) = section.get(&format!("team{}", suggestion.len() + 1)) {
            if team.is_empty() {
                break;
            }
            let team = team.split(',').map(|p| p.trim().parse::<u8>());
            let team: std::result::Result<Vec<u8>, _> = team.collect();
            suggestion.push(team.map_err(|_| "a team that is not a list of numbers")?);
        }
        teams.push(suggestion);
    }
    let teams = real_teams(teams, players);
    Ok(Info {
        name: global.text("name"),
        author: global.text("author"),
        description: global.text("descr"),
        hint: global.text("hint"),
        background: global
            .get("background")
            .filter(|b| !b.is_empty())
            .map(String::from),
        theme: global
            .get("theme")
            .filter(|t| !t.is_empty())
            .unwrap_or(old_theme)
            .into(),
        tags: list("tags"),
        width: number("map_w", MAX_SIDE)?,
        height: number("map_h", MAX_SIDE)?,
        players: vec![Player::default(); usize::from(players)],
        teams,
        addons,
        ..Info::default()
    })
}

/// Leaves out players that do not exist or are in two teams, then everything
/// that is empty or there twice.
fn real_teams(suggestions: Vec<Vec<Vec<u8>>>, players: u16) -> Vec<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    for mut suggestion in suggestions {
        let mut used = Vec::new();
        for team in &mut suggestion {
            team.retain(|&player| {
                let fine = u16::from(player) < players && !used.contains(&player);
                used.push(player);
                fine
            });
        }
        suggestion.retain(|team| !team.is_empty());
        if !suggestion.is_empty() && !out.contains(&suggestion) {
            out.push(suggestion);
        }
    }
    out
}

fn origin(ini: &Ini) -> Res<Origin> {
    let global = ini.section("global").ok_or("section 'global' is missing")?;
    let number = |key| {
        global
            .int(key)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
    };
    // A newer file says itself whether older programs can read it.
    if global.int("packet_version") != Some(1) {
        version(global.int("packet_compatibility").unwrap_or(0), 1..=1)?;
    }
    let after = global
        .int("needs_widelands_version_after")
        .map(|build| match build {
            ..=20 => format!("build {}", build.saturating_add(1)),
            _ => "1.0".into(),
        });
    let needs_game = global
        .get("minimum_required_widelands_version")
        .map(String::from);
    Ok(Origin {
        url: global.text("map_source_url"),
        release: global.text("map_release"),
        creator: global.text("map_creator_version"),
        version: (number("map_version_major"), number("map_version_minor")),
        time: number("map_version_timestamp"),
        needs_game: needs_game.or(after),
    })
}

impl Map {
    /// `folder` is where the map is mounted in `files`.
    pub fn read(files: &Files, folder: &str) -> Result<Map> {
        let info = Info::read(files, folder)?;
        let mut map = Map {
            info,
            ..Map::default()
        };
        let world = ini(files, folder, "elemental")?.as_ref().map(old_world);
        let world = world.transpose().map_err(Error::Invalid)?.flatten();
        map.texts(files, folder)?;

        let mut part =
            |name: &str, needed: bool, read: &mut dyn FnMut(&mut Map, &mut Bytes) -> Res<()>| {
                let path = join(folder, name);
                if !needed && !files.exists(&path) {
                    return Ok(false);
                }
                let bytes = files.read(&path)?;
                match read(&mut map, &mut Bytes(&bytes)) {
                    Ok(()) => Ok(true),
                    Err(e) => Err(Error::Invalid(format!("{path}: {e}"))),
                }
            };
        part("binary/heights", true, &mut Map::heights)?;
        let mut names = Names::new(world, Kind::Terrain);
        part("binary/terrain", true, &mut |map, bytes| {
            map.terrain(bytes, &mut names)
        })?;
        let mut resources = Names::new(world, Kind::Resource);
        part("binary/resource", true, &mut |map, bytes| {
            map.resources(bytes, &mut resources)
        })?;
        let mut immovables = Names::new(world, Kind::Immovable);
        let mut critters = Names::new(world, Kind::Critter);
        part("binary/mapobjects", true, &mut |map, bytes| {
            map.objects(bytes, &mut immovables, &mut critters)
        })?;
        part("binary/bob", false, &mut |map, bytes| {
            map.old_critters(bytes, &mut critters)
        })?;
        for name in ["binary/node_ownership", "binary/owned_fields"] {
            if part(name, false, &mut Map::ownership)? {
                break;
            }
        }
        part("binary/wincondition", false, &mut Map::valuable)?;
        map.terrain_names = names.list;
        map.resource_names = resources.list;
        map.immovable_names = immovables.list;
        map.critter_names = critters.list;
        Ok(map)
    }

    fn texts(&mut self, files: &Files, folder: &str) -> Result<()> {
        let mut part = |name: &str, read: &mut dyn FnMut(&mut Map, &Ini) -> Res<()>| {
            let Some(file) = ini(files, folder, name)? else {
                return Ok(false);
            };
            let result = read(self, &file);
            let path = join(folder, name);
            result
                .map(|()| true)
                .map_err(|e| Error::Invalid(format!("{path}: {e}")))
        };
        let found = part("player_position", &mut |map, file| {
            let global = global(file, 2..=2)?;
            for player in 1..=map.info.players.len() {
                let key = format!("player_{player}");
                let text = global
                    .get(&key)
                    .ok_or_else(|| format!("'{key}' is missing"))?;
                map.starting_positions.push(place(text, &map.info)?);
            }
            Ok(())
        })?;
        if !found {
            return Err(Error::Missing(join(folder, "player_position")));
        }
        part("port_spaces", &mut |map, file| {
            let global = global(file, 1..=1)?;
            let number = |key| {
                global
                    .int(key)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0)
            };
            map.waterway_max_length = number("waterway_max_length");
            let count = number("number_of_port_spaces");
            for i in 0..count {
                let section = file.section("port_spaces");
                let text = section.and_then(|s| s.get(&i.to_string()));
                let text = text.ok_or_else(|| format!("port space {i} is missing"))?;
                let place = place(text, &map.info)?;
                map.port_spaces
                    .push(place.ok_or("a port space without place")?);
            }
            Ok(())
        })?;
        part("objective", &mut |map, file| {
            global(file, 2..=2)?;
            for section in file.sections.iter().filter(|s| s.name != "global") {
                if map.objectives.iter().any(|o| o.name == section.name) {
                    return Err(format!("objective '{}' twice", section.name));
                }
                map.objectives.push(Objective {
                    name: section.name.clone(),
                    descname: section.get("name").unwrap_or(&section.name).into(),
                    text: section.text("descr"),
                    visible: section
                        .flag("visible")
                        .ok_or("'visible' is not yes or no")?,
                    done: section.flag("done").unwrap_or(false),
                });
            }
            Ok(())
        })?;
        let allowed = |map: &Map, file: &Ini| {
            global(file, 1..=1)?;
            let mut out = vec![Vec::new(); map.info.players.len()];
            for (i, list) in out.iter_mut().enumerate() {
                let Some(section) = file.section(&format!("player_{}", i + 1)) else {
                    continue;
                };
                for (name, _, _) in &section.values {
                    let name_now = compat::current(None, Kind::Building, name);
                    let yes = section
                        .flag(name)
                        .ok_or_else(|| format!("'{name}' is not yes or no"))?;
                    list.push((name_now.to_string(), yes));
                }
            }
            Ok::<_, String>(out)
        };
        part("allowed_worker_types", &mut |map, file| {
            map.allowed_workers = allowed(map, file)?;
            Ok(())
        })?;
        for name in ["allowed_building_types", "allowed_buildings"] {
            let found = part(name, &mut |map, file| {
                map.allowed_buildings = allowed(map, file)?;
                Ok(())
            })?;
            if found {
                break;
            }
        }
        let scripts = files.list(&join(folder, "scripting")).into_iter();
        let scripts = scripts.filter(|e| !e.folder && e.name.ends_with(".lua"));
        self.scripts = scripts.map(|e| format!("scripting/{}", e.name)).collect();
        Ok(())
    }

    fn heights(&mut self, bytes: &mut Bytes) -> Res<()> {
        self.max_height_difference = match version(bytes.u16()?, 1..=2)? {
            1 => 5,
            _ => bytes.u8()?,
        };
        // Like the original: 128 and more are negative numbers.
        let height = |&h: &u8| if h > 127 { 0 } else { h.min(MAX_HEIGHT) };
        self.heights = bytes.take(self.info.nodes())?.iter().map(height).collect();
        Ok(())
    }

    fn terrain(&mut self, bytes: &mut Bytes, names: &mut Names) -> Res<()> {
        let nodes = self.info.nodes();
        if version(bytes.u16()?, 1..=2)? == 1 {
            let count = bytes.u16()?;
            let mut list: Vec<Option<&str>> = vec![None; 256];
            for _ in 0..count {
                let (id, name) = (bytes.u16()?, bytes.text()?);
                // The nodes cannot refer to higher numbers.
                match list.get_mut(usize::from(id)) {
                    Some(Some(_)) => return Err(format!("terrain {id} twice")),
                    Some(entry) => *entry = Some(name),
                    None => {}
                }
            }
            // Old maps list all terrains; only keep those they use.
            let mut ids = vec![None; 256];
            for pair in bytes.take(nodes * 2)?.chunks_exact(2) {
                let mut node = [0; 2];
                for (out, &id) in node.iter_mut().zip(pair) {
                    let id = usize::from(id);
                    let known = match ids[id] {
                        Some(known) => known,
                        None => names.id(list[id].ok_or_else(|| format!("no terrain {id}"))?)?,
                    };
                    ids[id] = Some(known);
                    *out = known;
                }
                self.terrains.push(node);
            }
            return Ok(());
        }
        // Each name stands behind the first use of its number.
        let mut ids = std::collections::BTreeMap::new();
        for _ in 0..nodes {
            let mut node = [0; 2];
            for out in &mut node {
                let id = bytes.u16()?;
                *out = match ids.get(&id) {
                    Some(known) => *known,
                    None => {
                        let known = names.id(bytes.text()?)?;
                        ids.insert(id, known);
                        known
                    }
                };
            }
            self.terrains.push(node);
        }
        Ok(())
    }

    fn resources(&mut self, bytes: &mut Bytes, names: &mut Names) -> Res<()> {
        let wide = version(bytes.u16()?, 1..=2)? == 2;
        let count = if wide {
            bytes.u32()?
        } else {
            bytes.u16()?.into()
        };
        let mut ids = std::collections::BTreeMap::new();
        for _ in 0..count {
            let id = if wide {
                bytes.u32()?
            } else {
                bytes.u16()?.into()
            };
            ids.insert(id, names.id(bytes.text()?)?);
        }
        for _ in 0..self.info.nodes() {
            let mut numbers = [0; 3];
            for number in &mut numbers {
                *number = if wide {
                    bytes.u32()?
                } else {
                    bytes.u8()?.into()
                };
            }
            let [id, amount, at_first] = numbers;
            self.resources.push(ids.get(&id).map(|&resource| Deposit {
                resource,
                amount,
                at_first,
            }));
        }
        Ok(())
    }

    fn place(&self, bytes: &mut Bytes) -> Res<Place> {
        let (x, y) = (bytes.u16()?, bytes.u16()?);
        match x < self.info.width && y < self.info.height {
            true => Ok((x, y)),
            false => Err(format!("({x}, {y}) is outside the map")),
        }
    }

    fn objects(
        &mut self,
        bytes: &mut Bytes,
        immovables: &mut Names,
        critters: &mut Names,
    ) -> Res<()> {
        // Says something only about workers.
        bytes.u8()?;
        loop {
            match bytes.u8()? {
                0 => return Ok(()),
                2 => {
                    let immovable = self.immovable(bytes, immovables)?;
                    self.immovables.push(immovable);
                }
                6 => {
                    let critter = self.critter(bytes, critters)?;
                    self.critters.push(critter);
                }
                kind => return Err(format!("object {kind}: this is a savegame, not a map")),
            }
        }
    }

    /// What it is just doing is read over: in a new match everything begins
    /// with its first action.
    fn immovable(&self, bytes: &mut Bytes, names: &mut Names) -> Res<Immovable> {
        let version = version(bytes.u8()?, 1..=11)?;
        if version < 11 {
            // `world` or a tribe; the names are unique without it.
            bytes.text()?;
        }
        let kind = names.id(bytes.text()?)?;
        object_head(bytes)?;
        let owner = if version >= 5 { bytes.u8()? } else { 0 };
        let place = self.place(bytes)?;
        if version > 7 && (version < 11 || bytes.u8()? != 0) && owner != 0 {
            // The building whose ruins it is.
            bytes.text()?;
        }
        // Animation and its start.
        bytes.text()?;
        bytes.u32()?;
        if version >= 4 && bytes.u32()? != 0 {
            bytes.u32()?;
        }
        if version > 1 || bytes.u8()? != 0 {
            bytes.text()?;
        }
        bytes.take(8)?;
        if version >= 8 {
            bytes.u32()?;
        }
        if (3..=5).contains(&version) {
            bytes.u8()?;
        }
        if version >= 4 && !bytes.text()?.is_empty() {
            return Err("something is being built: this is a savegame, not a map".into());
        }
        if version >= 10 {
            let count = bytes.u8()?;
            bytes.take(count.into())?;
        }
        Ok(Immovable { kind, place, owner })
    }

    fn critter(&self, bytes: &mut Bytes, names: &mut Names) -> Res<(u16, Place)> {
        let version = version(bytes.u8()?, 1..=4)?;
        if version < 4 {
            bytes.text()?;
        }
        let kind = names.id(bytes.text()?)?;
        if version >= 3 {
            bytes.u32()?;
        }
        object_head(bytes)?;
        if bytes.u8()? != 1 {
            return Err("an unknown version of a critter".into());
        }
        // The owner, always nobody.
        bytes.u8()?;
        let place = self.place(bytes)?;
        bytes.text()?;
        bytes.u32()?;
        if bytes.u8()? != 0 {
            // It walks: since when and until when.
            bytes.take(8)?;
        }
        bytes.u32()?;
        bytes.text()?;
        let tasks = bytes.u32()?;
        for _ in 0..tasks {
            // Name of the task, three numbers, an object, a text, a place.
            bytes.text()?;
            bytes.take(16)?;
            bytes.text()?;
            bytes.take(4)?;
            if bytes.u8()? != 0 {
                for _ in 0..6 {
                    bytes.text()?;
                }
            }
            if bytes.u8()? != 0 {
                if bytes.u8()? != 1 {
                    return Err("an unknown version of a path".into());
                }
                bytes.take(4)?;
                let steps = bytes.u32()?;
                bytes.take(steps as usize)?;
            }
            if bytes.u8()? != 0 {
                bytes.take(4)?;
                let flags = usize::from(bytes.u16()?);
                bytes.take(flags * 4)?;
            }
            bytes.text()?;
        }
        Ok((kind, place))
    }

    /// Before 2010 the critters had their own file.
    fn old_critters(&mut self, bytes: &mut Bytes, names: &mut Names) -> Res<()> {
        version(bytes.u16()?, 1..=1)?;
        for y in 0..self.info.height {
            for x in 0..self.info.width {
                for _ in 0..bytes.u32()? {
                    let (owner, name) = (bytes.text()?, bytes.text()?);
                    let kind = bytes.u8()?;
                    bytes.u32()?;
                    if owner != "world" || kind != 0 {
                        return Err(format!("'{owner}/{name}' is not a critter"));
                    }
                    self.critters.push((names.id(name)?, (x, y)));
                }
            }
        }
        Ok(())
    }

    fn ownership(&mut self, bytes: &mut Bytes) -> Res<()> {
        version(bytes.u16()?, 1..=1)?;
        let owners = bytes.take(self.info.nodes())?;
        let players = self.info.players.len();
        if owners.iter().any(|&owner| usize::from(owner) > players) {
            return Err("land of an unknown player".into());
        }
        if owners.iter().any(|&owner| owner != 0) {
            self.owners = owners.into();
        }
        Ok(())
    }

    fn valuable(&mut self, bytes: &mut Bytes) -> Res<()> {
        version(bytes.u8()?, 1..=1)?;
        for _ in 0..bytes.u32()? {
            let place = self.place(bytes)?;
            self.valuable_places.push(place);
        }
        Ok(())
    }

    pub fn node(&self, (x, y): Place) -> usize {
        usize::from(y) * usize::from(self.info.width) + usize::from(x)
    }

    /// The six triangles that meet at a node, as positions in
    /// [`Map::terrain_names`].
    pub fn terrains_around(&self, (x, y): Place) -> [u16; 6] {
        let (width, height) = (self.info.width, self.info.height);
        let left = |x: u16| if x == 0 { width - 1 } else { x - 1 };
        let above = if y == 0 { height - 1 } else { y - 1 };
        // Maps with an odd height do not wrap well; the original asks for the
        // row that it looks at.
        let above_left = if above % 2 == 1 { left(x) } else { x };
        let above_right = if y % 2 == 1 { (x + 1) % width } else { x };
        let at = |x, y| self.terrains[self.node((x, y))];
        let [right, down] = at(x, y);
        let [above_left_right, above_left_down] = at(above_left, above);
        [
            right,
            down,
            above_left_right,
            above_left_down,
            at(above_right, above)[1],
            at(left(x), y)[0],
        ]
    }

    /// Finds all units of the map; the error lists the unknown ones.
    pub fn ids(&self, data: &Data) -> Result<Ids> {
        let mut unknown = Vec::new();
        let ids = Ids {
            terrains: find(
                &self.terrain_names,
                "terrain",
                |n| data.terrain(n),
                &mut unknown,
            ),
            resources: find(
                &self.resource_names,
                "resource",
                |n| data.resource(n),
                &mut unknown,
            ),
            immovables: find(
                &self.immovable_names,
                "immovable",
                |n| data.immovable(n),
                &mut unknown,
            ),
            critters: find(
                &self.critter_names,
                "critter",
                |n| data.critter(n),
                &mut unknown,
            ),
        };
        match unknown.is_empty() {
            true => Ok(ids),
            false => Err(Error::Units(unknown)),
        }
    }
}

fn find<T>(
    names: &[String],
    kind: &str,
    find: impl Fn(&str) -> Option<T>,
    unknown: &mut Vec<String>,
) -> Vec<T> {
    let mut out = Vec::new();
    for name in names {
        match find(name) {
            Some(id) => out.push(id),
            None => unknown.push(format!("unknown {kind} '{name}'")),
        }
    }
    out
}

/// The number by which other objects of a savegame refer to it.
fn object_head(bytes: &mut Bytes) -> Res<()> {
    if bytes.u8()? != 1 {
        return Err("an object without number".into());
    }
    let version = version(bytes.u8()?, 1..=2)?;
    bytes.u32()?;
    if version >= 2 {
        bytes.u8()?;
    }
    Ok(())
}
