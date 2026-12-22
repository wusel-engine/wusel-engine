// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of Settlers III. Only reading; a writer needs the parts kept in
//! [`Original`] and the fields noted below.

use crate::doc::*;
use crate::{Error, Result, names};
use wusel_formats_s3::map::{MapFile, MapVersion, StartGoods as S3Goods, part, types};

const RESOURCES: [Resource; 6] = [
    Resource::Fish, Resource::Coal, Resource::Iron, Resource::Gold, Resource::Gems, Resource::Sulfur,
];

pub fn read(data: Vec<u8>) -> Result<Document> {
    let map = MapFile::parse(data)?;
    let size = map.size()?;
    if size == 0 || size > MAX_SIDE as u32 {
        return Err(Error::Invalid(format!("impossible map size {size}")));
    }
    let mut doc = Document::blank(Game::S3, 0, size as u16, size as u16);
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
        let on_map = (p.start_x, p.start_y) != (0, 0) && p.start_x < size && p.start_y < size;
        doc.info.players.push(Player {
            start: on_map.then_some((p.start_x as u16, p.start_y as u16)),
            tribe: p.people.map_or_else(String::new, |t| names::tribe(Game::S3, t as u32)),
            name: p.name,
            face: 0,
        });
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
        put(&mut doc, ThingKind::Building, b.kind, (b.x, b.y), Some(b.player), 1, 0)?;
        let ranks = [("swordsman", b.swordsmen), ("bowman", b.bowmen), ("pikeman", b.pikemen)];
        for (soldier, counts) in ranks {
            for (rank, &n) in counts.iter().enumerate().filter(|c| *c.1 > 0) {
                let name = doc.names.add(&format!("s3:{soldier}_{}", rank + 1))?;
                if let Some(t) = doc.things.get_mut(before) {
                    t.garrison.push((name, n));
                }
            }
        }
    }
    for s in map.stacks()? {
        put(&mut doc, ThingKind::Goods, s.kind, (s.x, s.y), None, s.count, 0)?;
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
        // The head has 12 more bytes nobody knows, so it is kept as well.
        // Buildings and goods have a few unknown bits; they are lost.
        let known = [
            part::PLAYERS, part::AREA, part::SETTLERS, part::BUILDINGS, part::STACKS, part::QUEST_TEXT,
            part::QUEST_TIP,
        ];
        let last = map.parts.iter().rfind(|q| q.kind == p.kind).is_some_and(|q| q.offset == p.offset);
        let data = if known.contains(&p.kind) && last { None } else { Some(map.part_data(p)) };
        doc.original.parts.push(Part { kind: p.kind as u32, number: p.number, param: 0, data });
    }
    doc.original.version = if map.version == MapVersion::Amazons { 11 } else { 10 };
    doc.original.ground_sum = doc.ground_sum();
    doc.original.looks_sum = doc.looks_sum();
    Ok(doc)
}
