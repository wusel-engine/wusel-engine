// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of Widelands (`.wmf`). What the editor does not know (scripts,
//! pictures, objectives, what buildings are allowed) stays with the document
//! as whole files and is written back as it was.

use super::{Losses, Lost};
use crate::doc::*;
use crate::{Error, Result, wl};
use std::collections::BTreeMap;
use std::path::Path;
use wusel_formats_wl::Files;
use wusel_formats_wl::map::{self, Deposit, Immovable, Map};
use wusel_formats_wl::save::{MapFiles, WRITTEN, zip};

/// No map of the game has more.
const MOST_PLAYERS: usize = 16;

/// Its editor makes maps of these sizes only.
const SIDES: std::ops::RangeInclusive<u16> = 64..=512;
/// Where a map lies in the files.
const FOLDER: &str = "map";

/// Kinds of [`Part`]: a file by its name, a zero byte and its contents …
const FILE: u32 = 1;
/// … and the name of a resource of an add-on.
const RESOURCE: u32 = 2;

const RESOURCES: [(Resource, &str); 6] = [
    (Resource::Coal, "resource_coal"),
    (Resource::Gold, "resource_gold"),
    (Resource::Iron, "resource_iron"),
    (Resource::Stone, "resource_stones"),
    (Resource::Water, "resource_water"),
    (Resource::Fish, "resource_fish"),
];

/// Bits of [`Info::flags`]: the longest waterway, and how much neighbours may
/// differ in height when people dig.
const WATERWAY: u32 = 0xFFFF;
const SLOPE_AT: u32 = 16;
/// Of a new map.
pub const FLAGS: u32 = 5 << SLOPE_AT;

fn fine<T>(r: wusel_formats_wl::Result<T>) -> Result<T> {
    Ok(r?)
}

pub fn read(data: Vec<u8>) -> Result<Document> {
    let mut files = Files::new();
    fine(files.mount_zip(FOLDER, data))?;
    of_files(&files)
}

/// A map that lies there as a folder.
pub fn read_folder(path: &Path) -> Result<Document> {
    let mut files = Files::new();
    fine(files.mount(FOLDER, path))?;
    of_files(&files)
}

fn of_files(files: &Files) -> Result<Document> {
    let map = fine(Map::read(files, FOLDER))?;
    let mut kept = fine(files.all(FOLDER))?;
    WRITTEN.iter().for_each(|name| drop(kept.remove(*name)));
    document(&map, kept)
}

fn lines(text: &str) -> String {
    text.replace("<br>", "\n")
}

fn document(map: &Map, kept: MapFiles) -> Result<Document> {
    let info = &map.info;
    let theme = wl::THEMES.iter().position(|t| *t == info.theme).unwrap_or(0) as u8;
    let mut doc = Document::new_world(theme, info.width, info.height);
    let grid = doc.grid();
    let cells = doc.cells();
    if [map.heights.len(), map.terrains.len(), map.resources.len()].iter().any(|&n| n != cells) {
        return Err(Error::Invalid("a part of the map is missing".into()));
    }
    doc.set_layer(Layer::Height, map.heights.iter().map(|&h| h.into()).collect());

    // terrains of add-ons come after those everybody has
    let numbers: Vec<u16> = map.terrain_names.iter().map(|name| doc.terrain_number(name)).collect::<Result<_>>()?;
    // (the document's first triangle is the lower one)
    for (layer, n) in [(Layer::Ground, 1), (Layer::Ground2, 0)] {
        doc.set_layer(layer, map.terrains.iter().map(|t| numbers[usize::from(t[n])]).collect());
    }

    let mut parts = Vec::new();
    for (n, name) in map.resource_names.iter().enumerate() {
        if !RESOURCES.iter().any(|r| r.1 == name) {
            parts.push(Part { kind: RESOURCE, number: n as u16, param: 0, data: Some(name.clone().into_bytes()) });
        }
    }
    let resource = |d: &Option<Deposit>| {
        let Some(d) = d else { return 0 };
        let amount = d.amount.min(255) as u8;
        let name = map.resource_names.get(usize::from(d.resource)).map_or("", String::as_str);
        match RESOURCES.iter().find(|r| r.1 == name) {
            Some((kind, _)) => kind.value(amount),
            None => 0x8000 | (d.resource & 0x7F) << 8 | u16::from(amount),
        }
    };
    doc.set_layer(Layer::Resource, map.resources.iter().map(resource).collect());

    let mut objects = vec![0; cells];
    for i in &map.immovables {
        let name = map.immovable_names.get(usize::from(i.kind)).map_or("", String::as_str);
        let name = doc.names.add(&wl::full(name))?;
        let Some(at) = grid.index(i.place.0, i.place.1) else { continue };
        if i.owner == 0 && objects[at] == 0 {
            objects[at] = name;
        } else {
            // something of a player, or a second one at the same place
            doc.things.push(thing(ThingKind::Goods, name, i.place, i.owner));
        }
    }
    doc.set_layer(Layer::Object, objects);
    let mut animals = vec![0; cells];
    for &(kind, place) in &map.critters {
        let name = map.critter_names.get(usize::from(kind)).map_or("", String::as_str);
        let Some(at) = grid.index(place.0, place.1) else { continue };
        match wl::CRITTERS.iter().position(|c| *c == name) {
            Some(n) if animals[at] == 0 => animals[at] = n as u16 + 1,
            _ => {
                let name = doc.names.add(&wl::full(name))?;
                doc.things.push(thing(ThingKind::Animal, name, place, 0));
            }
        }
    }
    doc.set_layer(Layer::Animal, animals);
    if map.owners.len() == cells {
        doc.set_layer(Layer::Owner, map.owners.iter().map(|&o| o.into()).collect());
    }
    for &(x, y) in &map.port_spaces {
        if let Some(i) = grid.index(x, y) {
            doc.put(Layer::Harbour, i, 1);
        }
    }
    for &(x, y) in &map.valuable_places {
        if let Some(i) = grid.index(x, y) {
            doc.put(Layer::Marks, i, 1);
        }
    }

    doc.info.title = info.name.clone();
    doc.info.author = info.author.clone();
    for (kind, text) in [(TextKind::Description, &info.description), (TextKind::Tips, &info.hint)] {
        if !text.is_empty() {
            doc.info.texts.push(Text { kind, language: "*".into(), text: lines(text) });
        }
    }
    for (n, p) in info.players.iter().enumerate() {
        doc.info.players.push(Player {
            start: map.starting_positions.get(n).copied().flatten(),
            tribe: p.tribe.as_deref().map(wl::full).unwrap_or_default(),
            name: p.name.clone(),
            face: 0,
        });
    }
    doc.info.setups = info.teams.iter().map(|t| setup(t, info.players.len())).collect();
    doc.info.mode = mode(&kept);
    doc.info.flags = map.waterway_max_length.min(WATERWAY) | u32::from(map.max_height_difference) << SLOPE_AT;
    for (n, (name, data)) in kept.into_iter().enumerate() {
        let data = [name.as_bytes(), &[0], &data].concat();
        parts.push(Part { kind: FILE, number: n as u16, param: 0, data: Some(data) });
    }
    doc.original = Original { version: 1, parts, ..Original::default() };
    doc.original.ground_sum = land_sum(&doc);
    Ok(doc)
}

fn thing(kind: ThingKind, name: u16, (x, y): (u16, u16), owner: u8) -> Thing {
    Thing { kind, name, x, y, owner, amount: 1, garrison: Vec::new(), marks: 0 }
}

/// Players of the same team get the same number, those without a team one of
/// their own.
fn setup(teams: &[Vec<u8>], players: usize) -> Setup {
    let team_of = |p: usize| teams.iter().position(|t| t.iter().any(|&q| usize::from(q) == p));
    let mut next = teams.len() as u8;
    let place = |p: usize| match team_of(p) {
        Some(t) => (t as u8, slot::OPEN),
        None => {
            next += 1;
            (next - 1, slot::OPEN)
        }
    };
    Setup { name: String::new(), places: (0..players).map(place).collect() }
}

fn teams(setup: &Setup) -> Vec<Vec<u8>> {
    let mut out: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for (p, (team, _)) in setup.places.iter().enumerate() {
        out.entry(*team).or_default().push(p as u8);
    }
    out.into_values().filter(|t| t.len() > 1 || setup.places.len() < 3).collect()
}

/// Maps with a script tell a story.
fn mode(files: &MapFiles) -> Mode {
    if files.contains_key("scripting/multiplayer_init.lua") {
        Mode::Cooperation
    } else if files.contains_key("scripting/init.lua") {
        Mode::Mission
    } else {
        Mode::Conflict
    }
}

fn kept(doc: &Document) -> MapFiles {
    let files = doc.original.parts.iter().filter(|p| p.kind == FILE).filter_map(|p| p.data.as_deref());
    let file = |data: &[u8]| {
        let end = data.iter().position(|&b| b == 0)?;
        Some((String::from_utf8(data[..end].to_vec()).ok()?, data[end + 1..].to_vec()))
    };
    files.filter_map(file).collect()
}

/// Changes with everything that decides which land is worth something.
fn land_sum(doc: &Document) -> u32 {
    let layers = [Layer::Ground, Layer::Ground2, Layer::Height, Layer::Object, Layer::Harbour, Layer::Marks];
    let starts = doc.info.players.iter().filter_map(|p| p.start);
    starts.fold(doc.sum(&layers), |sum, (x, y)| {
        sum.wrapping_mul(0x0100_0193) ^ (u32::from(x) << 16 | u32::from(y))
    })
}

fn text(info: &Info, kind: TextKind) -> String {
    let all = || info.texts.iter().filter(|t| t.kind == kind && !t.text.trim().is_empty());
    let of = |language: &str| all().find(|t| t.language == language);
    let found = of("*").or_else(|| of("en")).or_else(|| all().next());
    found.map(|t| t.text.trim().replace('\n', "<br>")).unwrap_or_default()
}

/// Numbers for the names that are in use, in the order they come.
#[derive(Default)]
struct Used(Vec<String>);

impl Used {
    fn id(&mut self, name: &str) -> u16 {
        let at = self.0.iter().position(|n| n == name).unwrap_or_else(|| {
            self.0.push(name.to_owned());
            self.0.len() - 1
        });
        at as u16
    }
}

fn map(doc: &Document, old: &MapFiles) -> Map {
    let (w, h) = doc.size();
    let grid = doc.grid();
    let info = &doc.info;
    // what the editor does not show stays as it was in the file
    let mut files = Files::new();
    let before = files.mount_memory(FOLDER, old.clone()).and_then(|()| map::Info::read(&files, FOLDER)).ok();
    let is_new = before.is_none();
    let mut out = Map { info: before.unwrap_or_default(), ..Map::default() };
    let theme = wl::THEMES[usize::from(doc.landscape).min(3)];
    // (old maps do not say it, some have one of an add-on)
    let says = |t: &str| wl::THEMES.iter().position(|o| *o == t).unwrap_or(0);
    if is_new || says(&out.info.theme) != usize::from(doc.landscape) {
        out.info.theme = theme.into();
    }
    out.info.name = info.title.clone();
    out.info.author = info.author.clone();
    out.info.description = text(info, TextKind::Description);
    out.info.hint = text(info, TextKind::Tips);
    (out.info.width, out.info.height) = (w, h);
    let own = |name: &str| name.split_once(':').filter(|n| n.0 == Game::Widelands.prefix()).map(|n| n.1.to_owned());
    let most = info.players.len().min(MOST_PLAYERS);
    let old_players = std::mem::take(&mut out.info.players);
    out.info.players = (0..most)
        .map(|n| {
            let p = &info.players[n];
            map::Player { name: p.name.clone(), tribe: own(&p.tribe), ..old_players.get(n).cloned().unwrap_or_default() }
        })
        .collect();
    let as_before: Vec<Setup> = out.info.teams.iter().map(|t| setup(t, most)).collect();
    if as_before != info.setups {
        out.info.teams = info.setups.iter().map(teams).filter(|t| !t.is_empty()).collect();
    }
    if is_new {
        out.info.origin.creator = "Wusel Engine".into();
    }
    out.starting_positions = info.players[..most].iter().map(|p| p.start).collect();
    out.waterway_max_length = info.flags & WATERWAY;
    out.max_height_difference = (info.flags >> SLOPE_AT) as u8;

    let of = |l: Layer| doc.full_layer(l);
    out.heights = of(Layer::Height).iter().map(|&v| v.min(60) as u8).collect();
    let mut numbers: Vec<Option<u16>> = vec![None; doc.terrains.len()];
    let mut names = Used::default();
    let mut terrain = |id: u16| {
        let id = usize::from(id).min(doc.terrains.len().saturating_sub(1));
        *numbers[id].get_or_insert_with(|| names.id(&doc.terrains[id]))
    };
    let (first, second) = (of(Layer::Ground), of(Layer::Ground2));
    out.terrains = first.iter().zip(second.iter()).map(|(&down, &right)| [terrain(right), terrain(down)]).collect();
    out.terrain_names = names.0;

    let strange = |n: u16| {
        let part = doc.original.parts.iter().find(|p| p.kind == RESOURCE && p.number == n)?;
        String::from_utf8(part.data.clone()?).ok()
    };
    // (the original's editor lists all of them)
    let mut names = Used(RESOURCES.iter().map(|r| r.1.to_owned()).collect());
    let deposit = |&v: &u16| {
        let amount = u32::from(v & 0xFF);
        let name = match Resource::read(v) {
            Some((kind, _)) => RESOURCES.iter().find(|r| r.0 == kind)?.1.to_owned(),
            None if v & 0x8000 != 0 => strange(v >> 8 & 0x7F)?,
            None => return None,
        };
        Some(Deposit { resource: names.id(&name), amount, at_first: amount })
    };
    out.resources = of(Layer::Resource).iter().map(deposit).collect();
    out.resource_names = names.0;

    let mut names = Used::default();
    for (i, &v) in doc.layer(Layer::Object).iter().enumerate().filter(|v| *v.1 != 0) {
        if let Some(name) = own(doc.names.get(v)) {
            out.immovables.push(Immovable { kind: names.id(&name), place: grid.xy(i), owner: 0 });
        }
    }
    let mut animals = Used::default();
    for (i, &v) in doc.layer(Layer::Animal).iter().enumerate().filter(|v| *v.1 != 0) {
        if let Some(name) = wl::CRITTERS.get(usize::from(v) - 1) {
            out.critters.push((animals.id(name), grid.xy(i)));
        }
    }
    for t in &doc.things {
        let Some(name) = own(doc.names.get(t.name)) else { continue };
        match t.kind {
            ThingKind::Animal => out.critters.push((animals.id(&name), (t.x, t.y))),
            ThingKind::Goods => {
                let owner = if usize::from(t.owner) <= most { t.owner } else { 0 };
                out.immovables.push(Immovable { kind: names.id(&name), place: (t.x, t.y), owner });
            }
            _ => {}
        }
    }
    out.immovable_names = names.0;
    out.critter_names = animals.0;
    let marked = |l: Layer| {
        let set = doc.layer(l).iter().enumerate().filter(|v| *v.1 != 0);
        set.map(|(i, _)| grid.xy(i)).collect::<Vec<_>>()
    };
    if doc.layer(Layer::Owner).iter().any(|&o| o != 0) {
        out.owners = of(Layer::Owner).iter().map(|&o| if usize::from(o) <= most { o as u8 } else { 0 }).collect();
    }
    out.port_spaces = marked(Layer::Harbour);
    // the game works it out itself if the map does not say it
    if doc.original.ground_sum == land_sum(doc) {
        out.valuable_places = marked(Layer::Marks);
    }
    out
}

pub fn write(doc: &Document) -> Result<Vec<u8>> {
    let old = kept(doc);
    Ok(zip(&fine(map(doc, &old).write(&old))?))
}

/// For playing at once, without a file.
pub fn for_playing(doc: &Document) -> Map {
    map(doc, &kept(doc))
}

/// Things and grounds of other games are found by the caller.
pub(super) fn losses(doc: &Document, out: &mut Losses) {
    let info = &doc.info;
    let (w, h) = doc.size();
    if !SIDES.contains(&w) || !SIDES.contains(&h) || w % 16 != 0 || h % 16 != 0 {
        // (it is read all the same)
        out.many(Lost::Size(w, h), 1);
    }
    out.many(Lost::Players(MOST_PLAYERS), info.players.len().saturating_sub(MOST_PLAYERS));
    // (there is room for one of each kind)
    let more = |kind| info.texts.iter().filter(|t| t.kind == kind && !t.text.trim().is_empty()).count().saturating_sub(1);
    out.many(Lost::Texts, more(TextKind::Description) + more(TextKind::Tips));
    out.many(Lost::Script, usize::from(info.script.is_some()));
    out.many(Lost::Setups, info.setups.iter().filter(|s| !s.name.is_empty()).count());
    let settings = info.start_goods != StartGoods::Default || info.mode != mode(&kept(doc));
    out.many(Lost::Settings, usize::from(settings));
    out.many(Lost::Heights(60), doc.layer(Layer::Height).iter().filter(|&&h| h > 60).count());
}
