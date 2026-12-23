// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Writes maps so that this engine and Widelands open them: the files of a
//! map ([`Map::write`]) and the archive that holds them ([`zip`]).
//!
//! Immovables and critters begin anew, as they do when Widelands' editor puts
//! them on the map.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use crate::Result;
use crate::ini::Ini;
use crate::map::{Map, Place};

/// Files by their path within the map.
pub type MapFiles = BTreeMap<String, Vec<u8>>;

/// Files that [`Map::write`] writes from the map alone; there is no need to
/// keep those of a map that was read.
pub const WRITTEN: [&str; 11] = [
    "player_position",
    "port_spaces",
    "binary/heights",
    "binary/terrain",
    "binary/resource",
    "binary/mapobjects",
    "binary/bob",
    "binary/node_ownership",
    "binary/owned_fields",
    "binary/wincondition",
    "minimap.png",
];

/// Number for "no resource" in the file.
const NO_RESOURCE: u32 = 255;
/// More players need a newer Widelands.
const PLAYERS_OF_OLD: usize = 8;

/// Collects the numbers of a binary file, little endian.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.0.extend(value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.0.extend(text.bytes().filter(|&b| b != 0));
        self.0.push(0);
    }

    fn place(&mut self, (x, y): Place) {
        self.u16(x);
        self.u16(y);
    }

    fn object_head(&mut self, serial: u32) {
        self.u8(1);
        self.u8(2);
        self.u32(serial);
        self.u8(0);
    }
}

fn place(place: Option<Place>) -> String {
    match place {
        Some((x, y)) => format!("{x} {y}"),
        None => "-1 -1".into(),
    }
}

impl Map {
    /// The files of the map. `old` are those of the map it was read from
    /// (empty for a new one): scripts, pictures, objectives and everything
    /// unknown stay as they are, in the text files only what the map tells is
    /// changed.
    pub fn write(&self, old: &MapFiles) -> Result<MapFiles> {
        let mut files = old.clone();
        for name in WRITTEN {
            files.remove(name);
        }
        let text = |name: &str| {
            let bytes = old.get(name).map(|b| String::from_utf8_lossy(b));
            let ini = bytes.map_or_else(|| Ok(Ini::default()), |t| Ini::parse(&t));
            ini.map_err(|e| crate::Error::Invalid(format!("{name}: {e}")))
        };
        let mut texts = vec![
            ("elemental", self.elemental(text("elemental")?)),
            ("version", self.version(text("version")?)),
            ("player_names", self.players(text("player_names")?)),
            ("player_position", self.positions()),
            ("port_spaces", self.ports()),
        ];
        if !old.contains_key("objective") {
            let mut ini = Ini::default();
            ini.section_mut("global").set("packet_version", 2);
            texts.push(("objective", ini));
        }
        for (name, ini) in texts {
            files.insert(name.into(), ini.write().into_bytes());
        }
        let mut binary = |name: &str, bytes: Vec<u8>| files.insert(format!("binary/{name}"), bytes);
        binary("heights", self.write_heights());
        binary("terrain", self.write_terrain());
        binary("resource", self.write_resources());
        binary("mapobjects", self.write_objects());
        if self.owners.iter().any(|&o| o != 0) {
            let mut out = Out::default();
            out.u16(1);
            out.0.extend(&self.owners);
            binary("node_ownership", out.0);
        }
        if !self.valuable_places.is_empty() {
            let mut out = Out::default();
            out.u8(1);
            out.u32(self.valuable_places.len() as u32);
            self.valuable_places.iter().for_each(|&p| out.place(p));
            binary("wincondition", out.0);
        }
        Ok(files)
    }

    fn elemental(&self, mut ini: Ini) -> Ini {
        let info = &self.info;
        let players = info.players.len();
        let global = ini.section_mut("global");
        // Old names were translated when the map was read.
        global.remove("world");
        global.set("packet_version", if players <= PLAYERS_OF_OLD { 1 } else { 2 });
        global.set("map_w", info.width);
        global.set("map_h", info.height);
        global.set("nr_players", players);
        global.set_translated("name", &info.name);
        global.set("author", &info.author);
        global.set_translated("descr", &info.description);
        global.set_translated("hint", &info.hint);
        match &info.background {
            Some(background) => global.set("background", background),
            None => global.remove("background"),
        }
        global.set("theme", &info.theme);
        global.set("tags", info.tags.join(","));
        let addons: Vec<String> = info.addons.iter().map(|a| format!("{}:{}", a.name, a.version)).collect();
        global.set("addons", addons.join(","));
        ini.sections.retain(|s| !s.name.starts_with("teams"));
        for (i, suggestion) in info.teams.iter().enumerate() {
            let section = ini.section_mut(&format!("teams{i:02}"));
            for (n, team) in suggestion.iter().enumerate() {
                let team: Vec<String> = team.iter().map(u8::to_string).collect();
                section.set(&format!("team{}", n + 1), team.join(","));
            }
        }
        ini
    }

    fn version(&self, mut ini: Ini) -> Ini {
        let origin = &self.info.origin;
        let global = ini.section_mut("global");
        global.set("map_source_url", &origin.url);
        global.set("map_release", &origin.release);
        global.set("map_creator_version", &origin.creator);
        global.set("map_version_major", origin.version.0);
        global.set("map_version_minor", origin.version.1);
        global.set("map_version_timestamp", origin.time);
        global.set("packet_version", 1);
        global.set("packet_compatibility", 1);
        global.remove("needs_widelands_version_after");
        global.set("minimum_required_widelands_version", "1.2");
        ini
    }

    fn players(&self, mut ini: Ini) -> Ini {
        ini.section_mut("global").set("packet_version", 2);
        let known: BTreeSet<String> = (1..=self.info.players.len()).map(|n| format!("player_{n}")).collect();
        ini.sections.retain(|s| !s.name.starts_with("player_") || known.contains(&s.name));
        for (i, player) in self.info.players.iter().enumerate() {
            let section = ini.section_mut(&format!("player_{}", i + 1));
            section.set("name", &player.name);
            section.set("tribe", player.tribe.as_deref().unwrap_or_default());
            section.set("ai", player.ai.as_deref().unwrap_or_default());
            section.set("closeable", player.closeable);
        }
        ini
    }

    fn positions(&self) -> Ini {
        let mut ini = Ini::default();
        let global = ini.section_mut("global");
        global.set("packet_version", 2);
        for i in 0..self.info.players.len() {
            let at = self.starting_positions.get(i).copied().flatten();
            global.set(&format!("player_{}", i + 1), place(at));
        }
        ini
    }

    fn ports(&self) -> Ini {
        let mut ini = Ini::default();
        let global = ini.section_mut("global");
        global.set("packet_version", 1);
        global.set("waterway_max_length", self.waterway_max_length);
        global.set("number_of_port_spaces", self.port_spaces.len());
        let spaces = ini.section_mut("port_spaces");
        for (i, &at) in self.port_spaces.iter().enumerate() {
            spaces.set(&i.to_string(), place(Some(at)));
        }
        ini
    }

    fn write_heights(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u16(2);
        out.u8(self.max_height_difference);
        out.0.extend(&self.heights);
        out.0
    }

    fn write_terrain(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u16(2);
        let mut named = vec![false; self.terrain_names.len()];
        for id in self.terrains.iter().flatten().copied() {
            out.u16(id);
            let i = usize::from(id);
            if !std::mem::replace(&mut named[i], true) {
                out.text(&self.terrain_names[i]);
            }
        }
        out.0
    }

    fn write_resources(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u16(2);
        out.u32(self.resource_names.len() as u32);
        for (i, name) in self.resource_names.iter().enumerate() {
            out.u32(i as u32);
            out.text(name);
        }
        for deposit in &self.resources {
            let (id, amount, at_first) = match deposit {
                Some(d) => (u32::from(d.resource), d.amount, d.at_first),
                None => (NO_RESOURCE, 0, 0),
            };
            out.u32(id);
            out.u32(amount);
            out.u32(at_first);
        }
        out.0
    }

    fn write_objects(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u8(2);
        let mut serial = 0;
        for i in &self.immovables {
            serial += 1;
            out.u8(2);
            out.u8(11);
            out.text(&self.immovable_names[usize::from(i.kind)]);
            out.object_head(serial);
            out.u8(i.owner);
            out.place(i.place);
            // No building stood here before.
            out.u8(0);
            // The animation and its start, nothing is being built.
            out.text("idle");
            out.u32(0);
            out.u32(0);
            // At the first action of the first program.
            out.text("main");
            out.u32(0);
            out.u32(0);
            out.u32(0);
            // No data of an action, nobody wants it removed.
            out.text("");
            out.u8(0);
        }
        for &(kind, at) in &self.critters {
            serial += 1;
            out.u8(6);
            out.u8(4);
            out.text(&self.critter_names[usize::from(kind)]);
            out.u32(0);
            out.object_head(serial);
            out.u8(1);
            out.u8(0);
            out.place(at);
            out.text("idle");
            out.u32(0);
            // Does not walk, has no plans.
            out.u8(0);
            out.u32(0);
            out.text("");
            out.u32(0);
        }
        out.u8(0);
        out.0
    }
}

/// Packs files into an archive. The same files always give the same bytes.
pub fn zip(files: &MapFiles) -> Vec<u8> {
    let mut out = Out::default();
    let mut directory = Out::default();
    for (name, bytes) in files {
        let mut crc = flate2::Crc::new();
        crc.update(bytes);
        let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
        // (writing to memory cannot fail)
        let packed = packer.write_all(bytes).and_then(|()| packer.finish());
        let (method, data) = match packed {
            Ok(packed) if packed.len() < bytes.len() => (8, packed),
            _ => (0, bytes.clone()),
        };
        let at = out.0.len() as u32;
        out.u32(0x0403_4B50);
        let mut head = Out::default();
        head.u16(20);
        // The names are UTF-8.
        head.u16(1 << 11);
        head.u16(method);
        // No time; the date is the first there is, 1 January 1980.
        head.u16(0);
        head.u16(1 << 5 | 1);
        head.u32(crc.sum());
        head.u32(data.len() as u32);
        head.u32(bytes.len() as u32);
        head.u16(name.len() as u16);
        head.u16(0);
        out.0.extend(&head.0);
        out.0.extend(name.as_bytes());
        out.0.extend(&data);
        directory.u32(0x0201_4B50);
        directory.u16(20);
        directory.0.extend(&head.0);
        // No comment, on the first disk, no attributes.
        directory.u16(0);
        directory.u16(0);
        directory.u16(0);
        directory.u32(0);
        directory.u32(at);
        directory.0.extend(name.as_bytes());
    }
    let at = out.0.len() as u32;
    out.0.extend(&directory.0);
    out.u32(0x0605_4B50);
    out.u16(0);
    out.u16(0);
    out.u16(files.len() as u16);
    out.u16(files.len() as u16);
    out.u32(directory.0.len() as u32);
    out.u32(at);
    out.u16(0);
    out.0
}
