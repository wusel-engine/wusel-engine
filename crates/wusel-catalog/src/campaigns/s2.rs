// Copyright (C) 2024 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// The table of continents is ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settlers II: ten chapters of the Romans, and the Mission CD's nine
//! continents.

use super::{Campaign, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S2Texts};
use wusel_formats_s2::map::Header;
use wusel_match::GameId;

const CONTINENTS: [(&str, (u16, u16)); 9] = [
    ("europe", (243, 97)),
    ("namerica", (55, 78)),
    ("samerica", (122, 193)),
    ("green", (166, 36)),
    ("africa", (241, 176)),
    ("nasia", (366, 87)),
    ("sasia", (375, 145)),
    ("japan", (486, 136)),
    ("austra", (441, 264)),
];

pub fn campaigns(mut files: Option<&mut Files>, language: Language) -> Vec<Campaign> {
    let mut texts = S2Texts::new(language);
    let mut get = |files: &mut Option<&mut Files>, file: &str, entry| game(texts.get(files.as_mut()?, file, entry));
    let mut chapters = Vec::new();
    for i in 1..=10usize {
        let map = map_file(&mut files, format!("DATA/MAPS/MISS{}.WLD", 199 + i));
        let mut m = mission(i, Text::numbered("catalog-chapter", i as u32), map);
        // An installation without texts still has a title in the map file.
        let title = get(&mut files, "ONGAME", 399 + i).or_else(|| game(title_in(&m)));
        m.title = title.unwrap_or(m.title);
        let file = format!("MISS_{i:03}");
        // The last chapter begins with its third page.
        let first = if i == 10 { 4 } else { 0 };
        m.story = get(&mut files, &file, first);
        m.task = get(&mut files, &file, first + 1);
        m.tribe = Some("roman".into());
        chapters.push(m);
    }
    let world = CONTINENTS.iter().zip(1..).map(|(&(id, place), i)| Mission {
        id: id.into(),
        after: Vec::new(),
        place: Some(place),
        ..mission(
            i,
            // the maps' titles are German in every edition
            Text::own(format!("catalog-s2-world-{id}")),
            map_file(&mut files, format!("DATA/MAPS2/{}.WLD", id.to_uppercase())),
        )
    });
    let world: Vec<Mission> = world.collect();
    let installed = files.is_some();
    let mut campaign = |id: &str, kind, entry, missions: Vec<Mission>| Campaign {
        id: format!("s2:{id}"),
        game: GameId::S2,
        source: "s2".into(),
        kind,
        pack: (kind == Kind::MissionCd).then(|| Text::own("catalog-pack-mission-cd")),
        title: get(&mut files, "ONGAME", entry).unwrap_or(Text::own(format!("catalog-s2-{id}"))),
        story: None,
        tribe: (id == "roman").then(|| "roman".into()),
        difficulties: Vec::new(),
        missing: missing(&missions),
        missions,
        installed,
    };
    let roman = campaign("roman", Kind::Main, 341, chapters);
    let mut world = campaign("world", Kind::MissionCd, 573, world);
    world.story = Some(Text::own("catalog-s2-world-story"));
    vec![roman, world]
}

fn title_in(mission: &Mission) -> Option<String> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(mission.path()?).ok()?.take(4096).read_to_end(&mut head).ok()?;
    let title = Header::read(&mut wusel_formats_s2::reader::Reader::new(&head)).ok()?.title;
    (!title.trim().is_empty()).then(|| title.trim().to_string())
}
