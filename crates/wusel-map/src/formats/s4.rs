// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of Settlers IV.
//!
//! A map file is a list of parts. The ones the editor understands become
//! part of the document, the others are kept and written back. Two things are
//! worked out again when a map is written: the light and blocked ground (kept
//! up to date while editing) and the preview picture, but only if the map
//! looks different from when it was read.

use super::{Losses, Lost, text};
use crate::doc::*;
use crate::picture::{self, Layout};
use crate::{Error, Result, names};
use std::borrow::Cow;
use std::collections::BTreeMap;
use wusel_formats::checksum::checksum;
use wusel_formats::crypt::AraCrypt;
use wusel_formats::map::{MapFile, Source, kind, write_map};

/// Ends the file.
const END: u32 = 0;
const PART_HEAD: usize = 24;
/// Descriptions and tips: German, and every other language.
const DESCRIPTION_OTHER: u32 = 14;
const TIPS_OTHER: u32 = 15;
const SCRIPT: u32 = 16;
/// Versions of the editor and its data.
const VERSIONS: u32 = 66;
/// Vehicles have the numbers of settlers from here on.
const VEHICLES: u16 = 200;
/// The first kind of soldier in a building's list.
const SOLDIERS: u16 = 29;
/// Use the textures of the second mission CD.
const OTHER_TEXTURES: u32 = 0x200;
/// Format version of new files, that of the shipped maps.
const VERSION: u32 = 31;
const NEW_PILE: u16 = 254;
pub const MOST_PLAYERS: usize = 8;
/// The original refuses longer texts.
const LONGEST_TEXT: usize = 8192;
const PREVIEW: usize = 256;
/// Bytes of a player in the list of players.
const PLAYER: usize = 45;

/// By the number in the upper half of a point's resource byte.
const RESOURCES: [Resource; 6] = [
    Resource::Fish, Resource::Coal, Resource::Iron, Resource::Gold, Resource::Sulfur, Resource::Stone,
];

/// The order of parts in shipped maps.
const ORDER: [u32; 15] = [
    VERSIONS, kind::GENERAL, kind::PLAYERS, kind::TEAMS, kind::PREVIEW, kind::OBJECTS, kind::LANDSCAPE,
    kind::SETTLERS, kind::BUILDINGS, kind::STACKS, kind::QUEST_TEXT, DESCRIPTION_OTHER, kind::QUEST_TIP,
    TIPS_OTHER, SCRIPT,
];

const TEXTS: [(u32, TextKind, &str); 4] = [
    (kind::QUEST_TEXT, TextKind::Description, "de"),
    (kind::QUEST_TIP, TextKind::Tips, "de"),
    (DESCRIPTION_OTHER, TextKind::Description, "*"),
    (TIPS_OTHER, TextKind::Tips, "*"),
];

fn resource(byte: u8) -> u16 {
    match (RESOURCES.get(byte as usize >> 4), byte) {
        (_, 0) => 0,
        (Some(r), _) => r.value(byte & 15),
        (None, _) => 0x8000 | byte as u16,
    }
}

fn resource_byte(value: u16) -> u8 {
    if value & 0x8000 != 0 {
        return value as u8;
    }
    let Some((r, amount)) = Resource::read(value) else { return 0 };
    let kind = RESOURCES.iter().position(|&x| x == r);
    kind.map_or(0, |k| (k as u8) << 4 | amount.min(15))
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u16(&self, at: usize) -> u16 {
        self.0.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&self, at: usize) -> u32 {
        self.u16(at) as u32 | (self.u16(at + 2) as u32) << 16
    }
}

pub fn read(data: Vec<u8>) -> Result<Document> {
    let map = MapFile::parse(data)?;
    if map.source != Source::Map {
        return Err(Error::Invalid("this is a saved game, not a map".into()));
    }
    // damaged maps say so here, before anything is made of them
    if let Some(c) = map.chunks.iter().find(|c| !map.chunk_checksum_ok(c)) {
        return Err(Error::Invalid(format!("the map file is damaged (part {})", c.kind)));
    }
    let limit = |c: &wusel_formats::map::Chunk| c.unpacked_len.unwrap_or(0) <= 64 << 20;
    if !map.chunks.iter().all(limit) || map.chunks.len() > 1000 {
        return Err(Error::Invalid("the map file is damaged".into()));
    }
    let general = map.chunk(kind::GENERAL).map(|c| map.unpack(c)).transpose()?;
    let general = general.ok_or_else(|| Error::Invalid("the map has no head".into()))?;
    let head = Bytes(&general);
    let (size, flags) = (head.u16(12), head.u16(20) as u32);
    // (the maps of the game are square, see `for_playing`)
    let high = match head.u16(14) {
        0 => size,
        h => h,
    };
    if size == 0 || size > MAX_SIDE || high > MAX_SIDE {
        return Err(Error::Invalid(format!("impossible map size {size}×{high}")));
    }
    let landscape = (flags & OTHER_TEXTURES != 0) as u8;
    let mut doc = Document::blank(Game::S4, landscape, size, high);
    doc.info.flags = flags;
    doc.info.mode = match head.u32(0) {
        1 => Mode::Mission,
        2 => Mode::Cooperation,
        _ => Mode::Conflict,
    };
    doc.info.start_goods = match head.u32(8) {
        1 => StartGoods::Few,
        2 => StartGoods::Medium,
        3 => StartGoods::Many,
        _ => StartGoods::Default,
    };
    let mut seen = Vec::new();
    for c in &map.chunks {
        let data = map.unpack(c)?;
        let mut part = Part { kind: c.kind, number: c.subtype, param: c.param, data: None };
        // of two parts of the same kind the first counts
        if seen.contains(&(c.kind, c.subtype)) && c.kind < 512 {
            part.data = Some(data);
        } else if !read_part(&mut doc, c.kind, c.subtype, &data)? {
            part.data = Some(data);
        }
        seen.push((c.kind, c.subtype));
        doc.original.parts.push(part);
    }
    if let Some(data) = end_value(&map) {
        doc.original.parts.push(Part { kind: END, number: 0, param: 0, data: Some(data) });
    }
    for needed in [kind::OBJECTS, kind::LANDSCAPE] {
        if !seen.contains(&(needed, 0)) {
            return Err(Error::Invalid("the map has no ground".into()));
        }
    }
    let count = head.u32(4) as usize;
    if doc.info.players.len() > count {
        doc.info.players.truncate(count.max(1));
    }
    let descriptions = doc.info.texts.iter().filter(|t| t.kind == TextKind::Description);
    let title = descriptions.filter_map(|t| title_of(&t.text)).last().unwrap_or_default();
    doc.info.title = title.to_owned();
    doc.original.version = map.version;
    doc.original.ground_sum = doc.ground_sum();
    doc.original.looks_sum = doc.looks_sum();
    Ok(doc)
}

/// Descriptions have the form `title@second title@text`.
fn title_of(description: &str) -> Option<&str> {
    let title = description.split_once('@')?.0.trim();
    (!title.is_empty()).then_some(title)
}

/// Takes a part into the document; `false` if it has to be kept as it is.
fn read_part(doc: &mut Document, part: u32, number: u16, data: &[u8]) -> Result<bool> {
    let cells = doc.cells();
    let (w, h) = (doc.w, doc.h);
    let mut names = std::mem::take(&mut doc.names);
    // looks up every kind of name only once
    let mut known: BTreeMap<(ThingKind, u16), u16> = BTreeMap::new();
    let mut name = |kind: ThingKind, id: u16| -> Result<u16> {
        if let Some(&n) = known.get(&(kind, id)) {
            return Ok(n);
        }
        let n = names.add(&names::thing(Game::S4, kind, id))?;
        known.insert((kind, id), n);
        Ok(n)
    };
    let mut done = true;
    match (part, number) {
        (kind::GENERAL, 0) => {}
        (kind::PLAYERS, 0) => {
            for r in data.chunks_exact(PLAYER).take(MAX_PLAYERS) {
                let b = Bytes(r);
                let (tribe, x, y) = (b.u32(0), b.u32(4), b.u32(8));
                let on_map = (x, y) != (0, 0) && x < w as u32 && y < h as u32;
                doc.info.players.push(Player {
                    start: on_map.then_some((x as u16, y as u16)),
                    tribe: if tribe == 255 { String::new() } else { names::tribe(Game::S4, tribe) },
                    name: text::decode(&r[12..]),
                    face: 0,
                });
            }
        }
        (kind::TEAMS, n) if n as usize == doc.info.setups.len() && data.len() >= 33 => {
            let (pairs, _) = data[33..].as_chunks::<2>();
            doc.info.setups.push(Setup {
                name: text::decode(&data[..33]),
                places: pairs.iter().map(|p| (p[0], p[1])).collect(),
            });
        }
        (kind::OBJECTS, 0) => {
            if data.len() < cells * 4 {
                return Err(Error::Invalid("the map ends too early".into()));
            }
            // object numbers by first appearance, so the table stays small
            let mut numbers = [None; 256];
            let mut objects = vec![0u16; cells];
            for (o, r) in objects.iter_mut().zip(data.chunks_exact(4)) {
                let id = r[0] as usize;
                if id != 0 {
                    *o = match numbers[id] {
                        Some(n) => n,
                        None => {
                            let n = names.add(&names::object(Game::S4, id as u16))?;
                            numbers[id] = Some(n);
                            n
                        }
                    };
                }
            }
            let layer = |f: fn(&[u8]) -> u16| data.chunks_exact(4).take(cells).map(f).collect::<Vec<u16>>();
            doc.set_layer(Layer::Object, objects);
            doc.set_layer(Layer::Owner, layer(|r| r[1] as u16));
            doc.set_layer(Layer::Blocked, layer(|r| r[2] as u16));
            doc.set_layer(Layer::Resource, layer(|r| resource(r[3])));
        }
        (kind::LANDSCAPE, 0) => {
            if data.len() < cells * 4 {
                return Err(Error::Invalid("the map ends too early".into()));
            }
            let layer = |f: fn(&[u8]) -> u16| data.chunks_exact(4).take(cells).map(f).collect::<Vec<u16>>();
            doc.set_layer(Layer::Height, layer(|r| r[0] as u16));
            doc.set_layer(Layer::Ground, layer(|r| r[1] as u16));
            doc.set_layer(Layer::Light, layer(|r| r[2] as u16 & 15));
            doc.set_layer(Layer::Dark, layer(|r| r[2] as u16 >> 6 & 1));
            doc.set_layer(Layer::Marks, layer(|r| r[2] as u16 & 0xB0 | (r[3] as u16 ^ 0x40) << 8));
        }
        (kind::SETTLERS, 0) => {
            for r in data.chunks_exact(6) {
                let b = Bytes(r);
                let id = r[4] as u16;
                let (kind, id) = match id.checked_sub(VEHICLES) {
                    Some(v) => (ThingKind::Vehicle, v),
                    None => (ThingKind::Settler, id),
                };
                let name = name(kind, id)?;
                let (x, y, owner) = (b.u16(0), b.u16(2), r[5]);
                doc.things.push(Thing { kind, name, x, y, owner, amount: 1, garrison: Vec::new(), marks: 0 });
            }
        }
        (kind::BUILDINGS, 0) => {
            for r in data.chunks_exact(20).filter(|r| r[4] != 0) {
                let b = Bytes(r);
                let mut garrison = Vec::new();
                for (k, &n) in r[7..16].iter().enumerate() {
                    if n > 0 {
                        garrison.push((name(ThingKind::Settler, SOLDIERS + k as u16)?, n));
                    }
                }
                doc.things.push(Thing {
                    kind: ThingKind::Building,
                    name: name(ThingKind::Building, r[4] as u16)?,
                    x: b.u16(0),
                    y: b.u16(2),
                    owner: r[5],
                    amount: r[6],
                    garrison,
                    marks: b.u16(16),
                });
            }
        }
        (kind::STACKS, 0) => {
            for r in data.chunks_exact(8) {
                let b = Bytes(r);
                doc.things.push(Thing {
                    kind: ThingKind::Goods,
                    name: name(ThingKind::Goods, r[4] as u16)?,
                    x: b.u16(0),
                    y: b.u16(2),
                    owner: 0,
                    amount: r[5],
                    garrison: Vec::new(),
                    marks: b.u16(6),
                });
            }
        }
        (SCRIPT, 0) => {
            let source = text::decode(data);
            done = !source.trim().is_empty();
            if done {
                doc.info.script = Some(Script { game: Game::S4, language: "lua3.2".into(), source });
            }
        }
        (part, 0) if TEXTS.iter().any(|t| t.0 == part) => {
            let (_, kind, language) = TEXTS[TEXTS.iter().position(|t| t.0 == part).unwrap_or(0)];
            let text = text::decode(data);
            done = !text.trim().is_empty();
            if done {
                doc.info.texts.push(Text { kind, language: language.into(), text });
            }
        }
        _ => done = false,
    }
    doc.names = names;
    // the game has no use for what stands outside of the map
    doc.things.retain(|t| t.x < w && t.y < h);
    if doc.things.len() > MAX_THINGS {
        return Err(Error::TooMany("things on the map"));
    }
    Ok(done)
}

fn version(doc: &Document) -> u32 {
    if doc.original.version == 0 { VERSION } else { doc.original.version }
}

/// The map file with all parts packed, as the original game writes it. The
/// map list of the original reads no others. Players whose tribe it does not
/// know choose one.
pub fn write(doc: &Document) -> Vec<u8> {
    let mut parts = chunks(doc);
    for part in parts.iter_mut().filter(|p| p.0 == kind::PLAYERS) {
        for player in part.3.chunks_exact_mut(PLAYER) {
            if names::S4_OWN_TRIBES.contains(&u32::from(player[0])) && player[1..4] == [0; 3] {
                player[0] = 255;
            }
        }
    }
    if !parts.iter().any(|p| p.0 == END) {
        parts.push((END, 0, 0, vec![0; 4]));
    }
    let mut body = Vec::new();
    for (kind, number, param, data) in parts {
        let packed = wusel_lzhl::compress(&data);
        let mut head = Vec::with_capacity(PART_HEAD);
        head.extend((kind as u16).to_le_bytes());
        head.extend(number.to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((checksum(&packed) as u32).to_le_bytes());
        head.extend(0u32.to_le_bytes());
        head.extend(param.to_le_bytes());
        body.extend(AraCrypt::decrypt_map(&head));
        body.extend(packed);
    }
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend((checksum(&body) as u32).to_le_bytes());
    out.extend(version(doc).to_le_bytes());
    out.extend(body);
    out
}

/// Without packing: much faster, and enough for this engine. Also with more
/// players than the game knows.
pub fn write_unpacked(doc: &Document) -> Vec<u8> {
    let mut parts = parts(doc, MAX_PLAYERS);
    parts.retain(|p| p.0 != END);
    write_map(version(doc), &parts)
}

/// What the last part of the file holds: four bytes without a known meaning.
fn end_value(map: &MapFile) -> Option<Vec<u8>> {
    let at = map.chunks.last().map(|c| c.offset + c.packed_len)?;
    let head = AraCrypt::decrypt_map(map.data.get(at..at + PART_HEAD)?);
    let head = Bytes(&head);
    let packed = map.data.get(at + PART_HEAD..)?.get(..head.u32(4) as usize)?;
    if head.u32(0) != END || head.u32(8) != 4 {
        return None;
    }
    wusel_formats::compress::decompress(packed, 4).ok()
}

/// The parts of the map file: kind, number, parameter and contents. The last
/// may be of kind 0, the end of the file.
pub fn chunks(doc: &Document) -> Vec<(u32, u16, i32, Vec<u8>)> {
    parts(doc, MOST_PLAYERS)
}

fn parts(doc: &Document, most: usize) -> Vec<(u32, u16, i32, Vec<u8>)> {
    let info = &doc.info;
    let same_look = doc.looks_sum() == doc.original.looks_sum;
    let has_text = |part: u32| {
        let text = TEXTS.iter().any(|t| t.0 == part && written(info, t.1, t.2).is_some());
        text || part == SCRIPT && info.script.as_ref().is_some_and(|s| !s.is_own())
    };
    let mut out: Vec<(u32, u16, i32, Vec<u8>)> = Vec::new();
    for p in &doc.original.parts {
        // the file's own bytes count until the document has something better
        let better = if p.kind == kind::PREVIEW { !same_look } else { has_text(p.kind) };
        if let Some(data) = p.data.as_ref().filter(|_| !better) {
            out.push((p.kind, p.number, p.param, data.clone()));
        } else if let Some((param, data)) = part(doc, p.kind, p.number, most) {
            out.push((p.kind, p.number, param, data));
        }
    }
    let was_there = |kind, n| doc.original.parts.iter().any(|p| (p.kind, p.number) == (kind, n));
    let new = doc.original.version == 0;
    for kind in ORDER {
        // old maps lack parts that the game does not need
        let needed = match kind {
            VERSIONS | kind::PREVIEW => new,
            DESCRIPTION_OTHER | TIPS_OTHER | SCRIPT | kind::QUEST_TEXT | kind::QUEST_TIP => new || has_text(kind),
            _ => true,
        };
        let numbers = if kind == kind::TEAMS { info.setups.len().clamp(1, 10) as u16 } else { 1 };
        for n in (0..numbers).filter(|&n| needed && !was_there(kind, n)) {
            out.extend(part(doc, kind, n, most).map(|(param, data)| (kind, n, param, data)));
        }
    }
    out.sort_by_key(|p| p.0 == END);
    out
}

/// A part made from the document; `None` if the map does not need it.
fn part(doc: &Document, part: u32, number: u16, most: usize) -> Option<(i32, Vec<u8>)> {
    let info = &doc.info;
    let players = info.players.len().min(most);
    let of = |k: &[ThingKind]| doc.things.iter().filter(|t| k.contains(&t.kind)).collect::<Vec<&Thing>>();
    let was_there = doc.original.parts.iter().any(|p| p.kind == part);
    let number_of = |t: &Thing| {
        let name = doc.names.get(t.name);
        names::thing_number(Game::S4, t.kind, name).filter(|&n| n <= 255)
    };
    let mut out = Vec::new();
    let param = match part {
        VERSIONS => {
            out.extend(10u16.to_le_bytes());
            out.resize(20, 0);
            0
        }
        kind::GENERAL => {
            let start = match info.start_goods {
                StartGoods::Few => 1,
                StartGoods::Default | StartGoods::Medium => 2,
                StartGoods::Many => 3,
            };
            out.extend((info.mode as u32).to_le_bytes());
            out.extend((players as u32).to_le_bytes());
            out.extend(u32::to_le_bytes(start));
            out.extend(doc.w.to_le_bytes());
            if doc.h != doc.w {
                out.extend(doc.h.to_le_bytes());
            }
            out.resize(20, 0);
            let textures = if doc.landscape != 0 { OTHER_TEXTURES } else { 0 };
            out.extend(((info.flags & !OTHER_TEXTURES | textures) as u16).to_le_bytes());
            out.resize(24, 0);
            0
        }
        kind::PLAYERS => {
            for p in &info.players[..players] {
                let tribe = if p.tribe.is_empty() { None } else { names::tribe_number(Game::S4, &p.tribe) };
                let (x, y) = p.start.unwrap_or((0, 0));
                out.extend(tribe.unwrap_or(255).to_le_bytes());
                out.extend((x as u32).to_le_bytes());
                out.extend((y as u32).to_le_bytes());
                out.extend(field(&p.name, 33));
            }
            players as i32
        }
        kind::TEAMS => {
            let own = Setup { name: String::new(), places: (0..players).map(|p| (p as u8, 0)).collect() };
            let setup = if number == 0 && info.setups.is_empty() { &own } else { info.setups.get(number as usize)? };
            out.extend(field(&setup.name, 33));
            for p in 0..players {
                let (team, slot) = setup.places.get(p).copied().unwrap_or((p as u8, 0));
                out.extend([team, slot]);
            }
            players as i32
        }
        kind::PREVIEW => {
            out = preview(doc);
            PREVIEW as i32
        }
        kind::OBJECTS => {
            let numbers: Vec<u8> = std::iter::once(0)
                .chain(doc.names.iter().map(|(_, n)| {
                    names::object_number(Game::S4, n).and_then(|n| n.try_into().ok()).unwrap_or(0)
                }))
                .collect();
            for i in 0..doc.cells() {
                out.extend([
                    numbers.get(doc.get(Layer::Object, i) as usize).copied().unwrap_or(0),
                    doc.get(Layer::Owner, i).min(255) as u8,
                    doc.get(Layer::Blocked, i) as u8,
                    resource_byte(doc.get(Layer::Resource, i)),
                ]);
            }
            doc.w as i32
        }
        kind::LANDSCAPE => {
            for i in 0..doc.cells() {
                let marks = doc.get(Layer::Marks, i);
                let dark = (doc.get(Layer::Dark, i) != 0) as u8 * 0x40;
                out.extend([
                    doc.get(Layer::Height, i).min(255) as u8,
                    doc.get(Layer::Ground, i) as u8,
                    doc.get(Layer::Light, i).min(15) as u8 | dark | marks as u8 & 0xB0,
                    (marks >> 8) as u8 ^ 0x40,
                ]);
            }
            doc.w as i32
        }
        kind::SETTLERS => {
            for t in of(&[ThingKind::Settler, ThingKind::Vehicle]) {
                let Some(n) = number_of(t) else { continue };
                let id = if t.kind == ThingKind::Vehicle { n + VEHICLES } else { n };
                out.extend(t.x.to_le_bytes());
                out.extend(t.y.to_le_bytes());
                out.extend([id.min(255) as u8, t.owner]);
            }
            (out.len() / 6) as i32
        }
        kind::BUILDINGS => {
            for t in of(&[ThingKind::Building]) {
                let Some(n) = number_of(t).filter(|&n| n != 0) else { continue };
                let mut soldiers = [0u8; 9];
                for &(name, count) in &t.garrison {
                    let id = names::thing_number(Game::S4, ThingKind::Settler, doc.names.get(name));
                    if let Some(s) = id.and_then(|n| soldiers.get_mut((n as usize).wrapping_sub(SOLDIERS as usize))) {
                        *s = count;
                    }
                }
                out.extend(t.x.to_le_bytes());
                out.extend(t.y.to_le_bytes());
                out.extend([n as u8, t.owner, t.amount]);
                out.extend(soldiers);
                out.extend(t.marks.to_le_bytes());
                out.extend([0, 0]);
            }
            (out.len() / 20) as i32
        }
        kind::STACKS => {
            for t in of(&[ThingKind::Goods]) {
                let Some(n) = number_of(t) else { continue };
                out.extend(t.x.to_le_bytes());
                out.extend(t.y.to_le_bytes());
                out.extend([n as u8, t.amount]);
                out.extend(if t.marks == 0 { NEW_PILE } else { t.marks }.to_le_bytes());
            }
            (out.len() / 8) as i32
        }
        SCRIPT => {
            let script = info.script.as_ref().filter(|s| s.game == Game::S4 && !s.is_own());
            out = text::encode(script.map_or(" ", |s| &s.source));
            out.push(0);
            0
        }
        _ => {
            let (_, kind, language) = *TEXTS.iter().find(|t| t.0 == part)?;
            out = text::encode(written(info, kind, language).as_deref().unwrap_or(" "));
            out.truncate(LONGEST_TEXT);
            out.push(0);
            0
        }
    };
    // Empty lists only where the file had them. A map with a list of settlers
    // or buildings gives nobody the usual ones at the start.
    let list = matches!(part, kind::SETTLERS | kind::BUILDINGS | kind::STACKS);
    (!(list && param == 0) || was_there).then_some((param, out))
}

/// The text for German, or for every other language: English if there is no
/// text for all.
fn text_for<'a>(info: &'a Info, kind: TextKind, language: &str) -> Option<&'a str> {
    let find = |l: &str| info.texts.iter().find(|t| t.kind == kind && t.language == l);
    let other = || if language == "*" { find("en") } else { None };
    find(language).or_else(other).map(|t| t.text.as_str())
}

/// The same with a new title of the map: the files have no other place for it.
fn written<'a>(info: &'a Info, kind: TextKind, language: &str) -> Option<Cow<'a, str>> {
    let text = text_for(info, kind, language);
    let title = if kind == TextKind::Description { new_title(info) } else { None };
    let Some(title) = title else { return text.map(Cow::Borrowed) };
    let text = text.unwrap_or_default();
    let more = text.split_once('@').map_or_else(|| format!("@{text}"), |t| t.1.to_owned());
    Some(format!("{title}@{more}").into())
}

/// The title, if the descriptions have another one and it can stand there.
fn new_title(info: &Info) -> Option<String> {
    let title = info.title.replace('@', " ").trim().to_owned();
    let descriptions = || info.texts.iter().filter(|t| t.kind == TextKind::Description).map(|t| t.text.trim());
    let there = descriptions().filter_map(title_of).any(|t| t == info.title.trim());
    // `$NAME$` stands for a text of the game
    let fixed = descriptions().any(|t| t.len() > 1 && t.starts_with('$') && t.ends_with('$'));
    (!title.is_empty() && !there && !fixed && text::unknown(&title) == 0).then_some(title)
}

/// A text in a field of fixed length that ends with a zero byte.
fn field(s: &str, len: usize) -> Vec<u8> {
    let mut out = text::encode(s);
    out.truncate(len - 1);
    out.resize(len, 0);
    out
}

/// 256×256 pixels of 5 bits per colour. The game shows only the low four of
/// each, and that is what the shipped maps hold.
fn preview(doc: &Document) -> Vec<u8> {
    let p = picture::render(doc, PREVIEW, Layout::Square);
    let mut out = Vec::with_capacity(PREVIEW * PREVIEW * 2);
    for y in 0..PREVIEW {
        for x in 0..PREVIEW {
            let [r, g, b] = p.at(x * p.width / PREVIEW, y * p.height / PREVIEW).map(|c| c as u16 >> 4);
            out.extend((r << 10 | g << 5 | b).to_le_bytes());
        }
    }
    out
}

/// Buildings have numbers for these only.
pub(super) fn is_soldier(name: &str) -> bool {
    names::thing_number(Game::S4, ThingKind::Settler, name).is_some_and(|n| (SOLDIERS..SOLDIERS + 9).contains(&n))
}

pub(super) fn losses(doc: &Document, out: &mut Losses) {
    if doc.w != doc.h || doc.w < 32 {
        out.fatal(Lost::Size(doc.w, doc.h));
    }
    let info = &doc.info;
    out.many(Lost::Players(MOST_PLAYERS), info.players.len().saturating_sub(MOST_PLAYERS));
    out.many(Lost::Setups, info.setups.len().saturating_sub(10));
    // the title is the first part of the description, or else the name of the file
    let mut titles = info.texts.iter().filter(|t| t.kind == TextKind::Description).filter_map(|t| title_of(&t.text)).peekable();
    let other = !info.title.is_empty() && titles.peek().is_some() && !titles.any(|t| t == info.title);
    out.many(Lost::Title, (other && new_title(info).is_none()) as usize);
    out.many(Lost::Author, !info.author.is_empty() as usize);
    // only texts for German and for all others have a place
    let used: Vec<&str> = TEXTS.iter().filter_map(|t| text_for(info, t.1, t.2)).collect();
    let kept = |t: &&Text| used.iter().any(|u| std::ptr::eq(*u, t.text.as_str()));
    out.many(Lost::Texts, info.texts.iter().filter(|t| !kept(t)).count());
    let script = info.script.as_ref();
    let foreign = |s: &&Script| s.game != Game::S4 || s.language != "lua3.2";
    out.many(Lost::Script, script.filter(foreign).is_some() as usize);
    let names = info.players.iter().map(|p| &p.name).chain(info.setups.iter().map(|s| &s.name));
    let short: Vec<&str> = names.map(String::as_str).collect();
    let source = script.filter(|s| !s.is_own()).map(|s| s.source.as_str());
    out.many(Lost::Letters, short.iter().chain(&used).chain(&source).map(|t| text::unknown(t)).sum());
    let long = short.iter().filter(|t| t.chars().count() > 32).count()
        + used.iter().filter(|t| t.chars().count() > LONGEST_TEXT).count();
    out.many(Lost::Length, long);
}
