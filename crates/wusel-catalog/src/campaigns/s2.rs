// Copyright (C) 2024 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// The table of continents is ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settlers II: ten chapters of the Romans, the Mission CD's nine
//! continents, and lessons that are this program's own.

use super::{Campaign, Kind, Mission, MissionMap, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S2Texts};
use wusel_formats_s2::map::Header;
use wusel_match::{GameId, setup::lessons};

/// Where the game's picture of the world, which is 512 by 340 large, begins on the land that is shown.
/// (There is less sea around it than on the page of the game: names have more room.)
pub const WORLD_AT: (u16, u16) = (20, 36);

/// Of every continent: the name of its map, its place on that picture, and roughly what is part of it.
type Continent = (&'static str, (u16, u16), &'static [(u16, u16)]);

const CONTINENTS: [Continent; 9] = [
    ("europe", (243, 97), &[(210, 60), (250, 48), (290, 62), (286, 100), (264, 130), (208, 128)]),
    ("namerica", (55, 78), &[(4, 12), (60, 10), (132, 38), (102, 78), (98, 108), (76, 120), (92, 158), (60, 144), (14, 92)]),
    ("samerica", (122, 193), &[(80, 160), (120, 156), (172, 186), (150, 232), (114, 280), (102, 274), (100, 226), (77, 194)]),
    ("green", (166, 36), &[(132, 6), (206, 4), (200, 52), (158, 84), (144, 76)]),
    ("africa", (241, 176), &[(190, 144), (224, 130), (284, 134), (322, 160), (320, 184), (280, 245), (236, 256), (214, 206), (187, 176)]),
    ("nasia", (366, 87), &[(292, 64), (410, 40), (470, 48), (486, 80), (456, 90), (456, 120), (290, 120), (287, 100)]),
    ("sasia", (375, 145), &[(290, 121), (456, 121), (440, 160), (440, 196), (412, 206), (390, 170), (338, 206), (323, 184), (322, 158), (286, 134)]),
    ("japan", (486, 136), &[(484, 98), (498, 110), (492, 146), (450, 170), (444, 160), (476, 130)]),
    ("austra", (441, 264), &[(402, 244), (440, 238), (476, 232), (486, 270), (470, 294), (402, 286)]),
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
    let on_page = |(x, y): (u16, u16)| (x + WORLD_AT.0, y + WORLD_AT.1);
    let world = CONTINENTS.iter().zip(1..).map(|(&(id, place, outline), i)| Mission {
        id: id.into(),
        after: Vec::new(),
        place: Some(on_page(place)),
        outline: outline.iter().copied().map(on_page).collect(),
        ..mission(
            i,
            // the maps' titles are German in every edition
            Text::own(format!("catalog-s2-world-{id}")),
            map_file(&mut files, format!("DATA/MAPS2/{}.WLD", id.to_uppercase())),
        )
    });
    let mut world: Vec<Mission> = world.collect();
    for m in &mut world {
        let others = head_of(m).map_or(0, |h| h.players.saturating_sub(1));
        m.task = (others > 0).then(|| Text::numbered(if others == 1 { "catalog-s2-world-task-one" } else { "catalog-s2-world-task" }, others.into()));
    }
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
    vec![roman, world, tutorial(installed)]
}

/// Free to choose. Their lands are drawn when a lesson begins, but the game's pictures are needed.
fn tutorial(installed: bool) -> Campaign {
    let missions = (1..=lessons::COUNT).map(|i| {
        let path = lessons::path(i);
        let map = MissionMap { name: path.display().to_string(), path: installed.then_some(path) };
        Mission {
            task: Some(Text::own(format!("catalog-s2-lesson-{i}-task"))),
            after: Vec::new(),
            tribe: Some("roman".into()),
            ..mission(i, Text::numbered(format!("catalog-s2-lesson-{i}"), i as u32), map)
        }
    });
    let missions: Vec<Mission> = missions.collect();
    Campaign {
        id: lessons::CAMPAIGN.into(),
        game: GameId::S2,
        source: "s2".into(),
        kind: Kind::Tutorial,
        pack: None,
        title: Text::own("catalog-s2-tutorial"),
        story: Some(Text::own("catalog-s2-tutorial-story")),
        tribe: Some("roman".into()),
        difficulties: Vec::new(),
        missing: missing(&missions),
        missions,
        installed,
    }
}

fn title_in(mission: &Mission) -> Option<String> {
    let title = head_of(mission)?.title;
    (!title.trim().is_empty()).then(|| title.trim().to_string())
}

fn head_of(mission: &Mission) -> Option<Header> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(mission.path()?).ok()?.take(4096).read_to_end(&mut head).ok()?;
    Header::read(&mut wusel_formats_s2::reader::Reader::new(&head)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(all: &[(u16, u16)], (x, y): (f32, f32)) -> bool {
        let of = |n: usize| (f32::from(all[n].0), f32::from(all[n].1));
        (0..all.len()).filter(|n| {
            let (a, b) = (of(*n), of((n + 1) % all.len()));
            (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0
        }).count() % 2 == 1
    }

    /// Everything of the world is on the land that is shown, and each continent has its own part of it.
    #[test]
    fn continents_have_their_own_ground() {
        let land = super::super::LAND;
        for (id, place, outline) in CONTINENTS {
            assert!(outline.iter().chain([&place]).all(|p| p.0 + WORLD_AT.0 < land.0 && p.1 + WORLD_AT.1 < land.1), "{id}");
            let at = (f32::from(place.0) + 0.5, f32::from(place.1) + 0.5);
            let whose: Vec<_> = CONTINENTS.iter().filter(|c| inside(c.2, at)).map(|c| c.0).collect();
            assert_eq!(whose, [id]);
        }
    }
}
