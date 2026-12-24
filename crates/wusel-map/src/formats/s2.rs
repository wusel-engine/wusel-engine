// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
// SPDX-License-Identifier: GPL-3.0-or-later
// The original is under the GNU GPL, version 2 or later.

//! Maps of Settlers II (`.swd`, `.wld`). The writer follows libsiedler2.

use super::{Losses, Lost};
use crate::doc::*;
use crate::land::{Lands, step_rule};
use crate::{Error, Result, names};
use wusel_formats_s2::map::{Layer as S2Layer, Map};
use wusel_formats_s2::text::encode_char;

pub const MOST_PLAYERS: usize = 7;
/// Records of connected areas in the file.
const AREAS: usize = 250;
/// A point that belongs to no counted area.
const NO_AREA: u16 = 0xFE;
/// Object type of a headquarters; the index is the player.
const HEADQUARTERS: u16 = 0x80;
/// By the upper bits of the resource byte, from 0x40 on.
const ORES: [Resource; 4] = [Resource::Coal, Resource::Iron, Resource::Gold, Resource::Stone];

fn resource(byte: u8) -> u16 {
    match byte {
        0 => 0,
        0x20..=0x2F => Resource::Water.value(byte & 15),
        0x40..=0x5F => ORES[(byte as usize >> 3) & 3].value(byte & 7),
        0x80..=0x8F => Resource::Fish.value(byte & 15),
        _ => 0x8000 | byte as u16,
    }
}

fn resource_byte(value: u16) -> u8 {
    if value & 0x8000 != 0 {
        return value as u8;
    }
    match Resource::read(value) {
        Some((Resource::Water, n)) => 0x20 | n.min(15),
        Some((Resource::Fish, n)) => 0x80 | n.min(15),
        Some((r, n)) => match ORES.iter().position(|&o| o == r) {
            Some(k) => 0x40 | (k as u8) << 3 | n.min(7),
            None => 0,
        },
        None => 0,
    }
}

pub fn read(data: &[u8]) -> Result<Document> {
    document(&Map::parse(data)?)
}

pub fn document(map: &Map) -> Result<Document> {
    let head = &map.header;
    if head.height % 2 != 0 {
        return Err(Error::Invalid("the map has an odd number of rows".into()));
    }
    let mut doc = Document::blank(Game::S2, head.landscape, head.width, head.height);
    let cells = doc.cells();
    let layer = |l: S2Layer| match map.layer(l) {
        Some(d) => d.iter().map(|&b| b as u16).collect::<Vec<u16>>(),
        None => vec![0; cells],
    };
    let (first, second) = (layer(S2Layer::Terrain1), layer(S2Layer::Terrain2));
    // the upper bits of the terrains: a harbour, and three without a meaning
    doc.set_layer(Layer::Ground, first.iter().map(|t| t & 0x3F).collect());
    doc.set_layer(Layer::Ground2, second.iter().map(|t| t & 0x3F).collect());
    doc.set_layer(Layer::Harbour, first.iter().map(|t| t >> 6 & 1).collect());
    doc.set_layer(Layer::Marks, first.iter().zip(&second).map(|(a, b)| a >> 7 | b >> 6 << 1).collect());
    for (to, from) in PLAIN {
        doc.set_layer(to, layer(from));
    }
    let resources = layer(S2Layer::Resources).iter().map(|&b| resource(b as u8)).collect();
    doc.set_layer(Layer::Resource, resources);

    doc.info.title = head.title.clone();
    doc.info.author = head.author.clone();
    doc.info.flags = head.invalid as u32;
    // (land made for playing can have more, see `write`)
    let most = MOST_PLAYERS.max(head.players.into());
    let mut starts = vec![None; most];
    let mut objects = vec![0; cells];
    let (kinds, indexes) = (layer(S2Layer::ObjectType), layer(S2Layer::ObjectIndex));
    for i in 0..cells {
        let id = kinds[i] << 8 | indexes[i];
        let player = indexes[i] as usize;
        if kinds[i] == HEADQUARTERS && player < most && starts[player].is_none() {
            starts[player] = Some(doc.grid().xy(i));
        } else if id != 0 {
            objects[i] = doc.names.add(&names::object(Game::S2, id))?;
        }
    }
    doc.set_layer(Layer::Object, objects);
    let used = starts.iter().rposition(Option::is_some).map_or(0, |p| p + 1);
    for p in 0..used.max(head.players.into()) {
        doc.info.players.push(Player {
            start: starts[p].or(head.headquarters.get(p).copied().flatten()),
            face: head.faces.get(p).copied().unwrap_or(0),
            ..Player::default()
        });
    }
    for a in &map.extra_animals {
        if a.x < doc.w && a.y < doc.h {
            let name = doc.names.add(&names::thing(Game::S2, ThingKind::Animal, a.id as u16))?;
            doc.things.push(Thing {
                kind: ThingKind::Animal, name, x: a.x, y: a.y, owner: 0, amount: 1, garrison: Vec::new(), marks: 0,
            });
        }
    }
    doc.original.version = 1;
    doc.original.areas = head.areas.iter().map(|a| (a.kind, a.x, a.y, a.size)).collect();
    doc.original.ground_sum = doc.ground_sum();
    doc.original.looks_sum = doc.looks_sum();
    Ok(doc)
}

/// Layers that are the same in the file.
const PLAIN: [(Layer, S2Layer); 9] = [
    (Layer::Height, S2Layer::Height),
    (Layer::Road, S2Layer::Roads),
    (Layer::Animal, S2Layer::Animals),
    (Layer::Unknown1, S2Layer::Unknown7),
    (Layer::Site, S2Layer::BuildingQuality),
    (Layer::Unknown2, S2Layer::Unknown9),
    (Layer::Unknown3, S2Layer::Unknown10),
    (Layer::Light, S2Layer::Shadows),
    (Layer::Area, S2Layer::Lakes),
];

type Areas = Vec<(u8, u16, u16, u32)>;

/// Connected land and water from top to bottom, and to which each point
/// belongs. Ships use it. A point is land if people can walk on one of the
/// triangles around it, and water if all of them are. In the shipped maps this
/// holds for every point; which land is connected is the same in most.
pub fn areas(doc: &Document) -> (Areas, Vec<u16>) {
    let grid = doc.grid();
    let class = |i: usize| {
        if doc.is_water(i) {
            2u8
        } else {
            doc.around_point(i).any(|k| k.is_some_and(|k| !k.is_blocked())) as u8
        }
    };
    let classes: Vec<u8> = (0..grid.len()).map(class).collect();
    let step = step_rule(doc);
    let mut found: Vec<(u8, Vec<usize>)> = Vec::new();
    for kind in [1, 2] {
        let good: Vec<bool> = classes.iter().map(|&c| c == kind).collect();
        let lands = Lands::new(&grid, &good, |i, j| kind == 2 || step(i, j));
        let first = found.len();
        found.extend(lands.sizes.iter().map(|&n| (kind, Vec::with_capacity(n))));
        for (i, &n) in lands.number.iter().enumerate().filter(|n| *n.1 != 0) {
            found[first + n as usize - 1].1.push(i);
        }
    }
    // there is only room for the largest
    found.sort_by_key(|f| std::cmp::Reverse(f.1.len()));
    found.truncate(AREAS);
    found.sort_by_key(|f| f.1[0]);
    let mut layer = vec![NO_AREA; grid.len()];
    let mut list = Vec::new();
    for (n, (kind, part)) in found.into_iter().enumerate() {
        let (x, y) = grid.xy(part[0]);
        list.push((kind, x, y, part.len() as u32));
        part.into_iter().for_each(|i| layer[i] = n as u16);
    }
    (list, layer)
}

/// A text in code page 437 in a field that ends with a zero byte.
fn field(text: &str, len: usize) -> Vec<u8> {
    let mut out: Vec<u8> = text.chars().map(|c| encode_char(c).unwrap_or(b'?')).collect();
    out.truncate(len - 1);
    out.resize(len, 0);
    out
}

/// `quick`: for playing at once, with any number of players.
pub fn write(doc: &Document, quick: bool) -> Vec<u8> {
    let info = &doc.info;
    let (w, h) = doc.size();
    let grid = doc.grid();
    let cells = doc.cells();
    let mut out = b"WORLD_V1.0".to_vec();
    // The last four bytes of the title's field show the size in the menu,
    // unless the title needs them. Its end may take the first of them.
    let mut title = field(&info.title, 24);
    if title[20..] == [0; 4] {
        title[20..22].copy_from_slice(&w.to_le_bytes());
        title[22..].copy_from_slice(&h.to_le_bytes());
        if title[19] != 0 {
            title[20] = 0;
        }
    }
    out.extend(title);
    let most = if quick { MAX_PLAYERS } else { MOST_PLAYERS };
    let players = &info.players[..info.players.len().min(most)];
    out.extend([doc.landscape, players.len() as u8]);
    out.extend(field(&info.author, 20));
    let start = |p: usize| players.get(p).and_then(|p| p.start);
    for p in 0..MOST_PLAYERS {
        out.extend(start(p).map_or(0xFFFF, |s| s.0).to_le_bytes());
    }
    for p in 0..MOST_PLAYERS {
        out.extend(start(p).map_or(0xFFFF, |s| s.1).to_le_bytes());
    }
    out.push((info.flags & 1) as u8);
    out.extend((0..MOST_PLAYERS).map(|p| players.get(p).map_or(0, |p| p.face)));

    let as_read = doc.original.version != 0
        && doc.original.ground_sum == doc.ground_sum()
        && !doc.original.areas.is_empty();
    let (list, area) = if as_read {
        let layer = (0..cells).map(|i| doc.get(Layer::Area, i)).collect();
        (doc.original.areas.clone(), layer)
    } else {
        areas(doc)
    };
    for n in 0..AREAS {
        let (kind, x, y, size) = list.get(n).copied().unwrap_or_default();
        out.push(kind);
        out.extend(x.to_le_bytes());
        out.extend(y.to_le_bytes());
        out.extend(size.to_le_bytes());
    }
    out.extend(0x2711u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());

    let mut objects: Vec<u16> = {
        let numbers: Vec<u16> = std::iter::once(0)
            .chain(doc.names.iter().map(|(_, n)| names::object_number(Game::S2, n).unwrap_or(0)))
            .collect();
        (0..cells).map(|i| numbers.get(doc.get(Layer::Object, i) as usize).copied().unwrap_or(0)).collect()
    };
    for p in 0..players.len() {
        if let Some(i) = start(p).and_then(|(x, y)| grid.index(x, y)) {
            objects[i] = HEADQUARTERS << 8 | p as u16;
        }
    }
    for n in 0..14 {
        let value = |i: usize| -> u8 {
            let get = |l: Layer| doc.get(l, i);
            match n {
                1 => (get(Layer::Ground) & 0x3F | get(Layer::Harbour).min(1) << 6 | (get(Layer::Marks) & 1) << 7) as u8,
                2 => (get(Layer::Ground2) & 0x3F | (get(Layer::Marks) >> 1 & 3) << 6) as u8,
                4 => objects[i] as u8,
                5 => (objects[i] >> 8) as u8,
                11 => resource_byte(get(Layer::Resource)),
                13 => area[i] as u8,
                _ => {
                    let plain = PLAIN.iter().find(|p| p.1 as usize == n);
                    plain.map_or(0, |p| get(p.0).min(255) as u8)
                }
            }
        };
        out.extend(0x2710u16.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend((cells as u32).to_le_bytes());
        out.extend((0..cells).map(value));
    }
    for t in doc.things.iter().filter(|t| t.kind == ThingKind::Animal) {
        let id = names::thing_number(Game::S2, ThingKind::Animal, doc.names.get(t.name));
        if let Some(id) = id.filter(|&id| id < 255) {
            out.push(id as u8);
            out.extend(t.x.to_le_bytes());
            out.extend(t.y.to_le_bytes());
        }
    }
    out.push(0xFF);
    out
}

pub(super) fn losses(doc: &Document, out: &mut Losses) {
    let info = &doc.info;
    out.many(Lost::Players(MOST_PLAYERS), info.players.len().saturating_sub(MOST_PLAYERS));
    out.many(Lost::Texts, info.texts.len());
    out.many(Lost::Setups, info.setups.len());
    out.many(Lost::Script, info.script.is_some() as usize);
    out.many(Lost::PlayerNames, info.players.iter().filter(|p| !p.name.is_empty()).count());
    let other = (info.mode, info.start_goods) != Default::default();
    out.many(Lost::Settings, other as usize);
    let texts = [(&info.title, 23), (&info.author, 19)];
    let unknown = |t: &str| t.chars().filter(|&c| encode_char(c).is_none()).count();
    out.many(Lost::Letters, texts.iter().map(|t| unknown(t.0)).sum());
    out.many(Lost::Length, texts.iter().filter(|t| t.0.chars().count() > t.1).count());
}
