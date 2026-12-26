// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of Settlers III, read and written with `wusel_formats_s3::map`. What
//! nobody knows the meaning of is written back as it was.

use super::{Losses, Lost};
use crate::doc::*;
use crate::picture::{self, Layout};
use crate::{Error, Result, names};
use wusel_formats_s3::contents::People;
use wusel_formats_s3::map::{
    self as s3, MapBuilding, MapFile, MapInfo, MapSettler, MapStack, MapVersion, PlayerKind, StartGoods as S3Goods, TeamPlace,
    TeamSetup, part, types, write as to,
};

const RESOURCES: [Resource; 6] = [
    Resource::Fish, Resource::Coal, Resource::Iron, Resource::Gold, Resource::Gems, Resource::Sulfur,
];

/// Each in three ranks, as in the file.
const SOLDIERS: [&str; 3] = ["swordsman", "bowman", "pikeman"];
/// Points on a side of the preview.
const PREVIEW: usize = 256;
/// The order of the parts in a new file, that of the shipped maps.
const ORDER: [u16; 11] = [
    part::MAP_INFO, part::PLAYERS, part::TEAMS, part::PREVIEW, part::AREA, part::SETTLERS, part::BUILDINGS, part::STACKS,
    part::WIN_CONDITIONS, part::QUEST_TEXT, part::QUEST_TIP,
];
const MOST_SETUPS: usize = 10;
const MOST_PLAYERS: usize = 20;

/// The unknown bytes of a pile of goods, so that 0 is the usual.
fn pile_marks(b: [u8; 2]) -> u16 {
    u16::from_le_bytes(b) ^ u16::from_le_bytes(MapStack::USUAL)
}

pub fn read(data: Vec<u8>) -> Result<Document> {
    let map = MapFile::parse(data)?;
    let (size, high) = map.sides()?;
    let possible = 1..=u32::from(MAX_SIDE);
    if !possible.contains(&size) || !possible.contains(&high) {
        return Err(Error::Invalid(format!("impossible map size {size}×{high}")));
    }
    let mut doc = Document::blank(Game::S3, 0, size as u16, high as u16);
    let (w, h) = (doc.w, doc.h);
    let info = map.info()?;
    doc.info.mode = if info.single_player { Mode::Mission } else { Mode::Conflict };
    doc.info.start_goods = match info.start_goods {
        S3Goods::Low => StartGoods::Few,
        S3Goods::Medium => StartGoods::Medium,
        S3Goods::High => StartGoods::Many,
    };
    if info.player_count as usize > MAX_PLAYERS {
        return Err(Error::TooMany("players"));
    }
    for p in map.players()? {
        let on_map = (p.start_x, p.start_y) != (0, 0) && p.start_x < size && p.start_y < high;
        doc.info.players.push(Player {
            start: on_map.then_some((p.start_x as u16, p.start_y as u16)),
            tribe: p.people.map(|t| t as u32).or(p.guest.map(u32::from)).map_or_else(String::new, |t| names::tribe(Game::S3, t)),
            name: p.name,
            face: 0,
        });
    }

    for t in map.team_setups()? {
        let place = |p: &TeamPlace| {
            let slot = match p.player {
                PlayerKind::Anybody => slot::OPEN,
                PlayerKind::Human => slot::HUMAN,
                PlayerKind::Computer => slot::COMPUTER,
            };
            (p.team, slot)
        };
        doc.info.setups.push(Setup { places: t.places.iter().map(place).collect(), name: t.name });
    }

    let area = map.area()?;
    let mut numbers = [None; 256];
    let mut objects = Vec::with_capacity(area.tiles.len());
    for t in &area.tiles {
        let id = t.object as usize;
        objects.push(match (id, numbers[id]) {
            (0, _) => 0,
            (_, Some(n)) => n,
            _ => {
                let n = doc.names.add(&names::object(Game::S3, id as u16))?;
                numbers[id] = Some(n);
                n
            }
        });
    }
    doc.set_layer(Layer::Object, objects);
    let resource = |kind: u8, amount: u8| match (types::Resource::from_map_id(kind), kind, amount) {
        (_, 0, 0) => 0,
        (Some(_), ..) => RESOURCES[kind as usize].value(amount),
        (None, ..) => 0x8000 | (kind as u16) << 4 | amount as u16,
    };
    doc.set_layer(Layer::Height, area.tiles.iter().map(|t| t.height as u16).collect());
    doc.set_layer(Layer::Ground, area.tiles.iter().map(|t| t.landscape as u16).collect());
    doc.set_layer(Layer::Owner, area.tiles.iter().map(|t| t.owner.map_or(0, |p| p as u16 + 1)).collect());
    doc.set_layer(Layer::Blocked, area.tiles.iter().map(|t| t.accessible as u16).collect());
    let resources = area.tiles.iter().map(|t| resource(t.resource, t.resource_amount));
    doc.set_layer(Layer::Resource, resources.collect());

    let on_map = |x: u16, y: u16| x < w && y < h;
    let put = |doc: &mut Document, kind, id: u8, (x, y): (u16, u16), player: Option<u8>, amount, marks| {
        // some shipped maps list things outside of the map
        if !on_map(x, y) {
            return Ok::<_, Error>(());
        }
        let name = doc.names.add(&names::thing(Game::S3, kind, id as u16))?;
        let owner = player.map_or(0, |p| p.saturating_add(1));
        doc.things.push(Thing { kind, name, x, y, owner, amount, garrison: Vec::new(), marks });
        Ok(())
    };
    for s in map.settlers()? {
        put(&mut doc, ThingKind::Settler, s.kind, (s.x, s.y), Some(s.player), 1, 0)?;
    }
    for b in map.buildings()? {
        let before = doc.things.len();
        put(&mut doc, ThingKind::Building, b.kind, (b.x, b.y), Some(b.player), b.manned.into(), b.unknown.into())?;
        for (soldier, counts) in SOLDIERS.into_iter().zip([b.swordsmen, b.bowmen, b.pikemen]) {
            for (rank, &n) in counts.iter().enumerate().filter(|c| *c.1 > 0) {
                let name = doc.names.add(&format!("s3:{soldier}_{}", rank + 1))?;
                if let Some(t) = doc.things.get_mut(before) {
                    t.garrison.push((name, n));
                }
            }
        }
    }
    for s in map.stacks()? {
        put(&mut doc, ThingKind::Goods, s.kind, (s.x, s.y), None, s.count, pile_marks(s.unknown))?;
    }
    if doc.things.len() > MAX_THINGS {
        return Err(Error::TooMany("things on the map"));
    }
    for (kind, text) in [(TextKind::Description, map.quest_text()), (TextKind::Tips, map.quest_tip())] {
        if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
            doc.info.texts.push(Text { kind, language: "*".into(), text });
        }
    }

    for p in &map.parts {
        let last = map.parts.iter().rfind(|q| q.kind == p.kind).is_some_and(|q| q.offset == p.offset);
        let text = |kind| doc.info.texts.iter().any(|t| t.kind == kind);
        let known = match p.kind {
            part::MAP_INFO | part::PLAYERS | part::AREA | part::SETTLERS | part::BUILDINGS | part::STACKS => last,
            part::QUEST_TEXT => last && text(TextKind::Description),
            part::QUEST_TIP => last && text(TextKind::Tips),
            part::TEAMS => true,
            _ => false,
        };
        let data = if known { None } else { Some(map.part_data(p)) };
        doc.original.parts.push(Part { kind: p.kind as u32, number: p.number, param: 0, data });
    }
    doc.original.version = if map.version == MapVersion::Amazons { 11 } else { 10 };
    doc.original.ground_sum = doc.ground_sum();
    doc.original.looks_sum = doc.looks_sum();
    Ok(doc)
}

/// `quick`: for playing at once, without the preview, and with any number of
/// players.
pub fn write(doc: &Document, quick: bool) -> Vec<u8> {
    let same_look = doc.looks_sum() == doc.original.looks_sum;
    let mut parts: Vec<(u16, u16, Vec<u8>)> = Vec::new();
    for p in &doc.original.parts {
        let kind = p.kind as u16;
        // the file's own bytes count until the document has something better
        let better = match kind {
            part::PREVIEW => !same_look,
            part::QUEST_TEXT => text_for(&doc.info, TextKind::Description).is_some(),
            part::QUEST_TIP => text_for(&doc.info, TextKind::Tips).is_some(),
            _ => false,
        };
        match p.data.as_ref().filter(|_| !better) {
            Some(data) => parts.push((kind, p.number, data.clone())),
            None => parts.extend(made(doc, kind, p.number, quick).map(|data| (kind, p.number, data))),
        }
    }
    let was_there = |kind, n| doc.original.parts.iter().any(|p| (p.kind, p.number) == (u32::from(kind), n));
    for kind in ORDER {
        let numbers = if kind == part::TEAMS { doc.info.setups.len().clamp(1, MOST_SETUPS) as u16 } else { 1 };
        for n in (0..numbers).filter(|&n| !was_there(kind, n)) {
            let at = parts.len();
            // the other choices of teams stand behind the first
            let at = if kind == part::TEAMS { parts.iter().rposition(|p| p.0 == kind).map_or(at, |i| i + 1) } else { at };
            if let Some(data) = made(doc, kind, n, quick) {
                parts.insert(at, (kind, n, data));
            }
        }
    }
    // only maps with the add-on know the Amazons
    let amazons = doc.original.version == 11 || doc.info.players.iter().any(|p| people(&p.tribe) == Some(People::Amazon));
    to::file(if amazons { MapVersion::Amazons } else { MapVersion::Original }, &parts)
}

fn people(tribe: &str) -> Option<People> {
    match names::tribe_number(Game::S3, tribe).filter(|_| !tribe.is_empty())? {
        0 => Some(People::Roman),
        1 => Some(People::Egyptian),
        2 => Some(People::Asian),
        3 => Some(People::Amazon),
        _ => None,
    }
}

/// A part made from the document; `None` if the map does not need it.
fn made(doc: &Document, kind: u16, number: u16, quick: bool) -> Option<Vec<u8>> {
    let info = &doc.info;
    let players = &info.players[..info.players.len().min(if quick { MAX_PLAYERS } else { MOST_PLAYERS })];
    let was_there = doc.original.parts.iter().any(|p| p.kind == u32::from(kind));
    let all = |k: ThingKind| {
        doc.things.iter().filter(move |t| t.kind == k).filter_map(move |t| {
            let n = names::thing_number(Game::S3, k, doc.names.get(t.name))?;
            Some((t, u8::try_from(n).ok()?))
        })
    };
    // (nobody has neither settlers nor buildings)
    let owned = |k: ThingKind| all(k).filter(|t| t.0.owner > 0);
    // a list without entries only where the file had it
    let list = |empty: bool, data: Vec<u8>| (!empty || was_there).then_some(data);
    match kind {
        part::MAP_INFO => Some(to::info(&MapInfo {
            single_player: info.mode == Mode::Mission,
            player_count: players.len() as u32,
            start_goods: match info.start_goods {
                StartGoods::Few => S3Goods::Low,
                StartGoods::Default | StartGoods::Medium => S3Goods::Medium,
                StartGoods::Many => S3Goods::High,
            },
        })),
        part::PLAYERS => {
            let one = |p: &Player| {
                let (x, y) = p.start.unwrap_or_default();
                // (the original does not know them)
                let guest = names::tribe_number(Game::S3, &p.tribe).filter(|n| quick && !p.tribe.is_empty() && (4..=31).contains(n));
                s3::Player { people: people(&p.tribe), guest: guest.map(|n| n as u8), start_x: x.into(), start_y: y.into(), name: p.name.clone() }
            };
            Some(to::players(&players.iter().map(one).collect::<Vec<_>>()))
        }
        part::TEAMS => {
            // everybody for themselves
            let own = Setup { name: String::new(), places: Vec::new() };
            let setup = if number == 0 && info.setups.is_empty() { &own } else { info.setups.get(usize::from(number))? };
            let place = |p: usize| {
                let (team, who) = setup.places.get(p).copied().unwrap_or((p as u8, slot::OPEN));
                let player = match who {
                    slot::HUMAN => PlayerKind::Human,
                    slot::COMPUTER => PlayerKind::Computer,
                    _ => PlayerKind::Anybody,
                };
                TeamPlace { team, player }
            };
            Some(to::team_setup(&TeamSetup { name: setup.name.clone(), places: (0..players.len()).map(place).collect() }))
        }
        part::PREVIEW => (!quick).then(|| {
            let p = picture::render(doc, PREVIEW, Layout::Square);
            let at = |i: usize| p.at(i % PREVIEW * p.width / PREVIEW, i / PREVIEW * p.height / PREVIEW);
            to::preview(PREVIEW as u16, &(0..PREVIEW * PREVIEW).map(at).collect::<Vec<_>>())
        }),
        part::AREA => {
            let objects: Vec<u8> = std::iter::once(0)
                .chain(doc.names.iter().map(|(_, n)| names::object_number(Game::S3, n).and_then(|n| n.try_into().ok()).unwrap_or(0)))
                .collect();
            let tile = |i: usize| {
                let (resource, resource_amount) = match doc.get(Layer::Resource, i) {
                    raw @ 0x8000.. => ((raw >> 4) as u8 & 15, raw as u8 & 15),
                    v => {
                        let known = Resource::read(v).and_then(|(r, n)| Some((RESOURCES.iter().position(|x| *x == r)?, n)));
                        known.map_or((0, 0), |(r, n)| (r as u8, n.min(15)))
                    }
                };
                s3::Tile {
                    height: doc.get(Layer::Height, i).min(255) as u8,
                    landscape: doc.get(Layer::Ground, i) as u8,
                    object: objects.get(usize::from(doc.get(Layer::Object, i))).copied().unwrap_or(0),
                    owner: (doc.get(Layer::Owner, i) as u8).checked_sub(1),
                    accessible: (doc.get(Layer::Blocked, i) & !(blocked::SLOW | blocked::NEAR_OBJECT)) as u8,
                    resource,
                    resource_amount,
                }
            };
            Some(to::area(&s3::Area { size: doc.w.into(), height: doc.h.into(), tiles: (0..doc.cells()).map(tile).collect() }))
        }
        part::SETTLERS => {
            let all: Vec<_> = owned(ThingKind::Settler).map(|(t, kind)| MapSettler { player: t.owner - 1, kind, x: t.x, y: t.y }).collect();
            list(all.is_empty(), to::settlers(&all))
        }
        part::BUILDINGS => {
            let one = |(t, kind): (&Thing, u8)| {
                let mut soldiers = [[0; 3]; 3];
                for (name, count) in &t.garrison {
                    if let Some((s, rank)) = rank(doc.names.get(*name)) {
                        soldiers[s][rank] = (*count).min(15);
                    }
                }
                let [swordsmen, bowmen, pikemen] = soldiers;
                let manned = t.amount > 0 && soldiers != [[0; 3]; 3];
                MapBuilding { player: t.owner - 1, kind, x: t.x, y: t.y, swordsmen, bowmen, pikemen, manned, unknown: t.marks as u8 & 15 }
            };
            let all: Vec<_> = owned(ThingKind::Building).map(one).collect();
            list(all.is_empty(), to::buildings(&all))
        }
        part::STACKS => {
            let one = |(t, kind): (&Thing, u8)| {
                let unknown = (t.marks ^ u16::from_le_bytes(MapStack::USUAL)).to_le_bytes();
                MapStack { x: t.x, y: t.y, kind, count: t.amount, unknown }
            };
            let all: Vec<_> = all(ThingKind::Goods).map(one).collect();
            list(all.is_empty(), to::stacks(&all))
        }
        part::QUEST_TEXT => text_for(info, TextKind::Description).map(|t| to::text(&t.text)),
        part::QUEST_TIP => text_for(info, TextKind::Tips).map(|t| to::text(&t.text)),
        _ => None,
    }
}

/// `s3:swordsman_2`: which soldier, and the rank from 0.
pub(super) fn rank(name: &str) -> Option<(usize, usize)> {
    let (soldier, rank) = name.strip_prefix("s3:")?.rsplit_once('_')?;
    let rank = rank.parse::<usize>().ok()?.checked_sub(1).filter(|r| *r < 3)?;
    Some((SOLDIERS.iter().position(|s| *s == soldier)?, rank))
}

/// There is room for one: that for all languages, or English.
fn text_for(info: &Info, kind: TextKind) -> Option<&Text> {
    let mut all = info.texts.iter().filter(|t| t.kind == kind);
    let find = |l: &str| info.texts.iter().find(|t| t.kind == kind && t.language == l);
    find("*").or_else(|| find("en")).or_else(|| all.next())
}

pub(super) fn losses(doc: &Document, out: &mut Losses) {
    if doc.w != doc.h || doc.w < 32 {
        out.fatal(Lost::Size(doc.w, doc.h));
    }
    let info = &doc.info;
    out.many(Lost::Players(MOST_PLAYERS), info.players.len().saturating_sub(MOST_PLAYERS));
    out.many(Lost::Setups, info.setups.len().saturating_sub(MOST_SETUPS));
    // (the title is the name of the file)
    out.many(Lost::Author, !info.author.is_empty() as usize);
    out.many(Lost::Settings, (info.mode == Mode::Cooperation) as usize);
    out.many(Lost::Script, info.script.is_some() as usize);
    let used: Vec<&Text> = [TextKind::Description, TextKind::Tips].into_iter().filter_map(|k| text_for(info, k)).collect();
    out.many(Lost::Texts, info.texts.len() - used.len());
    let names = info.players.iter().map(|p| p.name.as_str()).chain(info.setups.iter().map(|s| s.name.as_str()));
    let short: Vec<&str> = names.collect();
    let letters = short.iter().copied().chain(used.iter().map(|t| t.text.as_str()));
    out.many(Lost::Letters, letters.flat_map(str::chars).filter(|c| !to::has_letter(*c)).count());
    out.many(Lost::Length, short.iter().filter(|t| t.chars().count() > 32).count());
}
