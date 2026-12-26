// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV with everything the History and Gold Editions contain.

use super::{Campaign, Difficulty, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S4Texts};
use wusel_match::GameId;

struct Row {
    id: &'static str,
    pack: Pack,
    /// Name of the title in the game's texts; "" = the game has no name for
    /// it, or the same one as for another campaign.
    title: &'static str,
    /// Map files: this and the mission's number.
    map: &'static str,
    /// Digits in the map's number; 0 = no number.
    digits: usize,
    /// What the names of the missions' texts begin with.
    texts: &'static str,
    /// The player's tribe per mission; one letter stands for all.
    tribes: &'static str,
    count: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Pack {
    Base,
    AddOn,
    MissionCd,
    NewWorld,
    Great,
}

use Pack::*;

#[rustfmt::skip]
const ROWS: [Row; 23] = [
    row("roman", Base, "GUI_CAPTION_MENU_CAMPAIGN_ROMAN_1ST", "roman", 2, "ROMANS", "r", 3),
    row("viking", Base, "GUI_CAPTION_MENU_CAMPAIGN_VIKING_1ST", "viking", 2, "VIKINGS", "v", 3),
    row("maya", Base, "GUI_CAPTION_MENU_CAMPAIGN_MAYA_1ST", "maya", 2, "MAYANS", "m", 3),
    row("dark", Base, "GUI_S_LT_DARKTRIBE_TT", "dark", 2, "DARK", "rrvvrmmrmvvm", 12),
    row("trojan", AddOn, "AO_CAPTION_TROJAN_MENU_TT", "AO_trojan", 2, "AO_TROJAN", "t", 12),
    row("ao_roman", AddOn, "AO_CAPTION_ROMAN_MENU_TT", "AO_roman", 1, "AO_ROMAN", "r", 4),
    row("ao_viking", AddOn, "AO_CAPTION_VIKING_MENU_TT", "AO_Viking", 1, "AO_VIKING", "v", 4),
    row("ao_maya", AddOn, "AO_CAPTION_MAYAN_MENU_TT", "AO_maya", 1, "AO_MAYAN", "m", 4),
    row("ao_settle", AddOn, "AO_CAPTION_SETTLE_MENU_TT", "AO_settle", 1, "AO_SETTLE", "rtmv", 4),
    row("md_dark", MissionCd, "MD_CAPTION_DARK_MENU", "MD_roman", 1, "MD_DARK", "r", 5),
    row("md_historical", MissionCd, "MD_CAPTION_HISTORICAL_MENU", "MD_maya", 1, "MD_HISTORICAL", "m", 5),
    row("md_conquer", MissionCd, "MD_CAPTION_CONQUER_MENU", "MD_viking", 1, "MD_CONQUER", "v", 5),
    row("md_eco", MissionCd, "", "MD_settle", 1, "MD_ECO", "rmv", 3),
    row("md_conflict", MissionCd, "", "MD_conflict", 1, "MD_CONFLICT", "rmv", 3),
    row("md_bonus", MissionCd, "MD_B_CAPTION_MENU_BONUS_TT", "MD_Bonus", 0, "MD_BONUS", "r", 1),
    row("md2_roman", NewWorld, "MD2_CAPTION_ROMAN", "MCD2_roman", 1, "MD2_ROMAN", "r", 5),
    row("md2_viking", NewWorld, "MD2_CAPTION_VIKING", "MCD2_viking", 1, "MD2_VIKING", "v", 5),
    row("md2_trojan", NewWorld, "MD2_CAPTION_TROJAN", "MCD2_trojan", 1, "MD2_TROJAN", "t", 5),
    row("md2_maya", NewWorld, "MD2_CAPTION_MAYAN", "MCD2_maya", 1, "MD2_MAYAN", "m", 5),
    row("xmd3_roman", Great, "", "XMD3_roman", 1, "XMD3_ROMAN", "r", 4),
    row("xmd3_viking", Great, "", "XMD3_viking", 1, "XMD3_VIKING", "v", 4),
    row("xmd3_trojan", Great, "", "XMD3_trojan", 1, "XMD3_TROJAN", "t", 4),
    row("xmd3_maya", Great, "", "XMD3_maya", 1, "XMD3_MAYAN", "m", 4),
];

#[allow(clippy::too_many_arguments)]
const fn row(
    id: &'static str,
    pack: Pack,
    title: &'static str,
    map: &'static str,
    digits: usize,
    texts: &'static str,
    tribes: &'static str,
    count: usize,
) -> Row {
    Row { id, pack, title, map, digits, texts, tribes, count }
}

fn tribe(letter: u8) -> &'static str {
    match letter {
        b'r' => "roman",
        b'v' => "viking",
        b'm' => "maya",
        _ => "trojan",
    }
}

impl Row {
    /// Who reads the briefing of mission `i` aloud. The add-on has that in German only, and the
    /// mission CDs have nothing.
    fn speech(&self, i: usize, language: Language) -> Option<String> {
        let folder = match (self.pack, language) {
            (Base | AddOn, Language::German) => "Campaign",
            (Base, _) => "CampaignEN",
            _ => return None,
        };
        // (the same names as the maps have)
        Some(format!("Snd/{folder}/{}{i:0digits$}.mp3", self.map, digits = self.digits))
    }

    fn map_name(&self, i: usize) -> String {
        match self.digits {
            0 => format!("Map/Campaign/{}.map", self.map),
            digits => format!("Map/Campaign/{}{i:0digits$}.map", self.map),
        }
    }

    /// Names of title, task, story and tips of mission `i`.
    fn text_names(&self, i: usize) -> [String; 4] {
        // the only campaign whose texts have several beginnings
        let starts = match self.texts {
            "DARK" => ["DARK_TITLE", "DARKTR_BRIEFING", "DARKTRIBE_STORY", "DARKTRIBE_TIPS"].map(String::from),
            t => ["TITLE", "BRIEFING", "STORY", "TIPS"].map(|part| format!("{t}_{part}")),
        };
        starts.map(|s| format!("{s}_{i:02}"))
    }
}

pub fn campaigns(mut files: Option<&mut Files>, language: Language) -> Vec<Campaign> {
    let texts = files.as_mut().map(|f| S4Texts::open(f, language));
    let get = |name: &str| game(texts.as_ref()?.get(name));
    let installed = files.is_some();
    let mut list = Vec::new();
    for row in ROWS {
        let missions = (1..=row.count).map(|i| {
            let map = map_file(&mut files, row.map_name(i));
            let mut m = mission(i, Text::numbered("catalog-mission", i as u32), map);
            let [title, task, story, tips] = row.text_names(i);
            m.title = get(&title).unwrap_or(m.title);
            m.task = get(&task);
            m.story = get(&story);
            m.tips = get(&tips);
            m.speech = row.speech(i, language).and_then(|name| files.as_mut()?.find(&name));
            let letters = row.tribes.as_bytes();
            m.tribe = Some(tribe(letters[(i - 1) % letters.len()]).into());
            m
        });
        let missions: Vec<Mission> = missions.collect();
        let (kind, name, key) = match row.pack {
            Base => (Kind::Main, "", ""),
            AddOn => (Kind::AddOn, "AO_CAPTION_MENU_TT", "catalog-pack-add-on"),
            MissionCd if row.count == 1 => (Kind::Single, "MD_CAPTION_MENU", "catalog-pack-mission-cd"),
            MissionCd => (Kind::MissionCd, "MD_CAPTION_MENU", "catalog-pack-mission-cd"),
            NewWorld => (Kind::MissionCd, "MD2_CAPTION_MENU_MAIN_MISSION_CD2", "catalog-pack-new-world"),
            Great => (Kind::MissionCd, "XMD3_BUTTON_MAINMENU", "catalog-pack-great"),
        };
        list.push(Campaign {
            id: format!("s4:{}", row.id),
            game: GameId::S4,
            source: "s4".into(),
            kind,
            pack: (row.pack != Base).then(|| get(name).unwrap_or(Text::own(key))),
            title: get(row.title).unwrap_or(Text::own(format!("catalog-s4-{}", row.id))),
            story: None,
            tribe: (row.tribes.len() == 1).then(|| tribe(row.tribes.as_bytes()[0]).into()),
            // (the original has two; the third is ours)
            difficulties: vec![Difficulty::Easy, Difficulty::Normal, Difficulty::Hard],
            missing: missing(&missions),
            missions,
            installed,
        });
    }
    list.push(tutorial(files, get, installed));
    list
}

/// Twelve lessons, free to choose.
fn tutorial(mut files: Option<&mut Files>, get: impl Fn(&str) -> Option<Text>, installed: bool) -> Campaign {
    let lessons = (1..=12usize).map(|i| {
        let map = map_file(&mut files, format!("Map/Tutorial/Tutorial{i:02}.map"));
        let mut m = mission(i, Text::numbered("catalog-mission", i as u32), map);
        let title = if i == 12 { "GUI_S4S_TTORIAL_12_TT".to_string() } else { format!("GUI_S4S_TTORIAL{i}_TT") };
        m.title = get(&title).unwrap_or(m.title);
        m.task = get(&format!("GUI_S4S_TTEXP{i}_TT"));
        m.after.clear();
        // two lessons are about the other tribes
        m.tribe = Some(tribe(match i {
            9 => b'm',
            10 => b'v',
            _ => b'r',
        }).into());
        m
    });
    let missions: Vec<Mission> = lessons.collect();
    Campaign {
        id: "s4:tutorial".into(),
        game: GameId::S4,
        source: "s4".into(),
        kind: Kind::Tutorial,
        pack: None,
        title: get("GUI_CAPTION_MENU_TUTORIAL").unwrap_or(Text::own("catalog-s4-tutorial")),
        story: missions[0].task.clone(),
        tribe: None,
        difficulties: Vec::new(),
        missing: missing(&missions),
        missions,
        installed,
    }
}

/// What this engine stored a won mission as before: the map's name in lower
/// case. Campaign and mission id.
pub fn of_stored_name(stem: &str) -> Option<(String, String)> {
    let stem = stem.to_lowercase();
    let same = |name: String| name.rsplit('/').next().unwrap_or("").to_lowercase() == format!("{stem}.map");
    for row in ROWS {
        if let Some(i) = (1..=row.count).find(|&i| same(row.map_name(i))) {
            return Some((format!("s4:{}", row.id), i.to_string()));
        }
    }
    let lesson: u32 = stem.strip_prefix("tutorial")?.parse().ok()?;
    (1..=12).contains(&lesson).then(|| ("s4:tutorial".into(), lesson.to_string()))
}
