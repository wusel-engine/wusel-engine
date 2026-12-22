// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III with the Mission CD and the Quest of the Amazons.

use super::{Campaign, Difficulty, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S3Texts};
use wusel_match::GameId;

struct Row {
    id: &'static str,
    kind: Kind,
    /// Number of the title in the menu's texts.
    title: usize,
    /// Number of the first briefing; the others follow.
    briefing: usize,
    /// Map files: this and the mission's number.
    map: &'static str,
    /// Digits in the map's number.
    digits: usize,
    /// The player's people per mission; one letter stands for all.
    tribes: &'static str,
    count: usize,
}

const ROWS: [Row; 8] = [
    Row { id: "roman", kind: Kind::Main, title: 215, briefing: 0, map: "S3/MIS_M/R/R", digits: 1, tribes: "r", count: 8 },
    Row { id: "egyptian", kind: Kind::Main, title: 216, briefing: 8, map: "S3/MIS_M/E/E", digits: 1, tribes: "e", count: 8 },
    Row { id: "asian", kind: Kind::Main, title: 217, briefing: 16, map: "S3/MIS_M/A/J", digits: 1, tribes: "a", count: 8 },
    Row { id: "cd_roman", kind: Kind::MissionCd, title: 287, briefing: 24, map: "S3MCD/MAP/MIS_M/R/R", digits: 1, tribes: "r", count: 8 },
    Row { id: "cd_egyptian", kind: Kind::MissionCd, title: 288, briefing: 32, map: "S3MCD/MAP/MIS_M/E/E", digits: 1, tribes: "e", count: 8 },
    Row { id: "cd_asian", kind: Kind::MissionCd, title: 289, briefing: 40, map: "S3MCD/MAP/MIS_M/A/J", digits: 1, tribes: "a", count: 8 },
    Row { id: "amazon", kind: Kind::AddOn, title: 347, briefing: 48, map: "S3QOTA/MIS_M/Z/Z", digits: 2, tribes: "z", count: 12 },
    Row { id: "gods", kind: Kind::AddOn, title: 348, briefing: 60, map: "S3QOTA/MIS_M/G/G", digits: 2, tribes: "raeaearreara", count: 12 },
];

/// The tips stand this far behind the briefings.
const TIPS: usize = 72;

fn tribe(letter: u8) -> &'static str {
    match letter {
        b'r' => "roman",
        b'e' => "egyptian",
        b'a' => "asian",
        _ => "amazon",
    }
}

pub fn campaigns(mut files: Option<&mut Files>, language: Language) -> Vec<Campaign> {
    let texts = files.as_mut().map(|f| S3Texts::open(f, language));
    let texts = texts.as_ref();
    let installed = files.is_some();
    let campaign = |id: &str, kind, title, missions: Vec<Mission>| Campaign {
        id: format!("s3:{id}"),
        game: GameId::S3,
        source: "s3".into(),
        kind,
        pack: match kind {
            Kind::MissionCd => Some(Text::own("catalog-pack-mission-cd")),
            Kind::AddOn => Some(Text::own("catalog-pack-amazons")),
            _ => None,
        },
        title: game(texts.and_then(|t| t.menu(title))).unwrap_or(Text::own(format!("catalog-s3-{id}"))),
        story: None,
        tribe: None,
        difficulties: vec![Difficulty::Easy, Difficulty::Normal],
        missing: missing(&missions),
        missions,
        installed,
    };
    let mut list = Vec::new();
    for row in ROWS {
        let missions = (1..=row.count).map(|i| {
            let map = map_file(&mut files, format!("{}{i:0digits$}.MAP", row.map, digits = row.digits));
            let mut m = mission(i, Text::numbered("catalog-mission", i as u32), map);
            let entry = row.briefing + i - 1;
            if let Some(b) = texts.and_then(|t| t.briefing(entry)) {
                if !b.title.is_empty() {
                    m.title = Text::Game(b.title);
                }
                m.task = Some(Text::Game(b.task)).filter(|t| *t != Text::Game(String::new()));
                m.story = Some(Text::Game(b.story)).filter(|t| *t != Text::Game(String::new()));
            }
            m.tips = game(texts.and_then(|t| t.tips(entry + TIPS)));
            let letters = row.tribes.as_bytes();
            m.tribe = Some(tribe(letters[(i - 1) % letters.len()]).into());
            m
        });
        let mut c = campaign(row.id, row.kind, row.title, missions.collect());
        c.tribe = (row.tribes.len() == 1).then(|| c.missions[0].tribe.clone()).flatten();
        list.push(c);
    }
    let map = map_file(&mut files, "Map/TUTORIAL/T1.MAP".into());
    let mut lesson = mission(1, Text::own("catalog-s3-tutorial"), map);
    lesson.tribe = Some("roman".into());
    let mut tutorial = campaign("tutorial", Kind::Tutorial, 233, vec![lesson]);
    tutorial.missions[0].title = tutorial.title.clone();
    tutorial.difficulties.clear();
    tutorial.tribe = Some("roman".into());
    list.push(tutorial);
    list
}
