// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III with the Mission CD and the Quest of the Amazons.

use super::{Campaign, Difficulty, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S3Texts};
use std::path::PathBuf;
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
    /// Who reads the briefings aloud: folder and beginning of the file's name, the mission's number follows. The
    /// mission CD has nobody.
    voice: Option<[&'static str; 2]>,
}

const ROWS: [Row; 8] = [
    Row { id: "roman", kind: Kind::Main, title: 215, briefing: 0, map: "S3/MIS_M/R/R", digits: 1, tribes: "r", count: 8, voice: Some(["S3/MIS_V/R", "SRGS"]) },
    Row { id: "egyptian", kind: Kind::Main, title: 216, briefing: 8, map: "S3/MIS_M/E/E", digits: 1, tribes: "e", count: 8, voice: Some(["S3/MIS_V/E", "SRGR"]) },
    Row { id: "asian", kind: Kind::Main, title: 217, briefing: 16, map: "S3/MIS_M/A/J", digits: 1, tribes: "a", count: 8, voice: Some(["S3/MIS_V/A", "SRGT"]) },
    Row { id: "cd_roman", kind: Kind::MissionCd, title: 287, briefing: 24, map: "S3MCD/MAP/MIS_M/R/R", digits: 1, tribes: "r", count: 8, voice: None },
    Row { id: "cd_egyptian", kind: Kind::MissionCd, title: 288, briefing: 32, map: "S3MCD/MAP/MIS_M/E/E", digits: 1, tribes: "e", count: 8, voice: None },
    Row { id: "cd_asian", kind: Kind::MissionCd, title: 289, briefing: 40, map: "S3MCD/MAP/MIS_M/A/J", digits: 1, tribes: "a", count: 8, voice: None },
    Row { id: "amazon", kind: Kind::AddOn, title: 347, briefing: 48, map: "S3QOTA/MIS_M/Z/Z", digits: 2, tribes: "z", count: 12, voice: Some(["S3QOTA/MIS_V/Z", "SPZB"]) },
    Row { id: "gods", kind: Kind::AddOn, title: 348, briefing: 60, map: "S3QOTA/MIS_M/G/G", digits: 2, tribes: "raeaearreara", count: 12, voice: Some(["S3QOTA/MIS_V/G", "SPGB"]) },
];

impl Row {
    /// The file with the briefing of mission `i` read aloud: the player's language first, English for everybody else,
    /// then what the plain folder has. That is German in the History Edition, with the others in folders of their own:
    /// nobody else hears it. In an edition with one language, as GOG's, it is that one.
    fn speech(&self, i: usize, language: Language, files: &mut Files) -> Option<PathBuf> {
        let [folder, name] = self.voice?;
        let mut has = |beside: &str| files.find(&format!("{folder}/{beside}")).is_some();
        let german = has("EN") && !has("DE");
        let places: &[&str] = match language {
            Language::German => &["DE/", ""],
            Language::French if german => &["FR/", "EN/"],
            Language::French => &["FR/", "EN/", ""],
            _ if german => &["EN/"],
            _ => &["EN/", ""],
        };
        places.iter().find_map(|place| files.find(&format!("{folder}/{place}{name}{i:02}.WAV")))
    }
}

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
            m.speech = files.as_mut().and_then(|f| row.speech(i, language, f));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice that is not on the list would be missing in every copy that the program makes of the game.
    #[test]
    fn copies_have_all_voices() {
        let voices: Vec<_> = ROWS.iter().filter_map(|r| r.voice).collect();
        assert_eq!(voices.len(), 5);
        for name in voices.iter().flat_map(|[folder, name]| ["", "DE/", "EN/", "FR/"].map(|l| format!("{folder}/{l}{name}01.WAV"))) {
            assert!(wusel_match::copies::is_needed(GameId::S3, &name), "{name}");
        }
    }

    /// The History Edition, one with a single language, and our copy of both.
    #[test]
    fn voices_of_every_edition() {
        let dir = std::env::temp_dir().join(format!("wusel-voices-3-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in ["he", "he/EN", "he/FR", "gog", "ours", "ours/DE", "ours/FR"] {
            let (copy, beside) = f.split_once('/').unwrap_or((f, ""));
            let folder = dir.join(copy).join("S3/MIS_V/R").join(beside);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("SRGS01.WAV"), b"").unwrap();
        }
        let of = |copy: &str, language| {
            let found = ROWS[0].speech(1, language, &mut Files::new(&dir.join(copy))).unwrap();
            found.parent().unwrap().file_name().unwrap().to_str().unwrap().to_owned()
        };
        let all = |copy| [Language::German, Language::English, Language::French, Language::Polish].map(|l| of(copy, l));
        assert_eq!(all("he"), ["R", "EN", "FR", "EN"]);
        assert_eq!(all("gog"), ["R"; 4]);
        assert_eq!(all("ours"), ["DE", "R", "FR", "R"]);
        assert_eq!(ROWS[3].speech(1, Language::German, &mut Files::new(&dir.join("he"))), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
