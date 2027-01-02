// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV with everything the History and Gold Editions contain.

use super::{Campaign, Difficulty, Kind, Mission, game, map_file, missing, mission};
use crate::{Language, Text, files::Files, texts::S4Texts};
use std::path::PathBuf;
use wusel_formats::cfg::{Config, Value};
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
    /// Who reads the briefing of mission `i` aloud: the player's language first, then what the plain
    /// folder has. That is German in the History Edition, which has the add-on in German only: nobody
    /// else hears it. In an edition with one language it is that one. The mission CDs have nothing.
    fn speech(&self, i: usize, language: Language, files: &mut Files) -> Option<PathBuf> {
        if !matches!(self.pack, Base | AddOn) {
            return None;
        }
        let mut has = |folder: &str| files.find(folder).is_some();
        let folders: &[&str] = match language {
            Language::German => &["Snd/CampaignDE", "Snd/Campaign"],
            _ if has("Snd/CampaignEN") && !has("Snd/CampaignDE") => &["Snd/CampaignEN"],
            _ => &["Snd/CampaignEN", "Snd/Campaign"],
        };
        // (the same names as the maps have)
        folders.iter().find_map(|f| files.find(&format!("{f}/{}{i:0digits$}.mp3", self.map, digits = self.digits)))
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
            m.speech = files.as_mut().and_then(|f| row.speech(i, language, f));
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
            difficulties: vec![Difficulty::Easy, Difficulty::Normal],
            missing: missing(&missions),
            missions,
            installed,
        });
    }
    list.push(tutorial(files, get, installed));
    list
}

/// What a lesson is called. The game itself only counts them, which says nothing to whoever looks for
/// the one about soldiers.
pub fn lesson(number: u32) -> Text {
    Text::numbered(format!("catalog-s4-lesson-{number}"), number)
}

/// Twelve lessons, free to choose.
fn tutorial(mut files: Option<&mut Files>, get: impl Fn(&str) -> Option<Text>, installed: bool) -> Campaign {
    let lessons = (1..=12usize).map(|i| {
        let map = map_file(&mut files, format!("Map/Tutorial/Tutorial{i:02}.map"));
        let mut m = mission(i, lesson(i as u32), map);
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

/// Which number of the original's file tells of which campaigns, four bits for each, the lowest first: as many
/// missions as were won, from the first on. `Data01` to `Data04` (the campaigns of the game itself) are locked in a way nobody here
/// knows; of `Data07` (The New World) it is not known whose bits are whose.
const ORIGINAL: [(&str, [&str; 5]); 2] = [
    ("Data05", ["md_dark", "md_conquer", "md_historical", "md_eco", "md_conflict"]),
    ("Data06", ["ao_roman", "ao_viking", "ao_maya", "ao_settle", "trojan"]),
];

/// The missions won in the original by the text of its file: campaign and mission id. `None`: that
/// is another file.
pub fn won_in_original(text: &str) -> Option<Vec<(String, String)>> {
    const SECTION: &str = "MISCDATA2";
    // (any file may be dropped here, and the reader of the game's own files cannot take "]" before "[")
    let lines: Vec<&str> = text.split(['\r', '\n']).filter(|l| !matches!((l.find('['), l.find(']')), (Some(a), Some(b)) if b < a)).collect();
    let mut file = Config::default();
    file.load_str(&lines.join("\n"), &Default::default(), Some(SECTION));
    file.sections.get(SECTION)?;
    let mut won = Vec::new();
    for (key, campaigns) in ORIGINAL {
        let Some(&Value::Int(all)) = file.get(SECTION, key) else { continue };
        for (i, id) in campaigns.into_iter().enumerate() {
            let last = (all as u32 >> (4 * i) & 15) as usize;
            let missions = ROWS.iter().find(|r| r.id == id).map_or(0, |r| r.count);
            won.extend((1..=last.min(missions)).map(|m| (format!("s4:{id}"), m.to_string())));
        }
    }
    Some(won)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_won_in_the_original() {
        // the Trojans' twelve and two of the Mayans; on the Mission CD all of the first, one conflict
        let file = |five: u32, six: u32| {
            let (five, six) = (five as i32, six as i32);
            format!("//\r\n// made by the game\r\n\r\n[MISCDATA2]\r\n{{\r\n    Data01 = 77\r\n    Data05 = {five}\r\n    Data06 = {six}\r\n    Data07 = 4369\r\n}}\r\n")
        };
        let of = |five, six| {
            let mut all = std::collections::BTreeMap::new();
            won_in_original(&file(five, six)).unwrap().into_iter().for_each(|(c, m)| all.entry(c).or_insert_with(Vec::new).push(m));
            all.into_iter().map(|(c, m)| format!("{c} {}", m.join(","))).collect::<Vec<_>>()
        };
        assert_eq!(of(0x1_0005, 0xc_0200), ["s4:ao_maya 1,2", "s4:md_conflict 1", "s4:md_dark 1,2,3,4,5", "s4:trojan 1,2,3,4,5,6,7,8,9,10,11,12"]);
        // the highest bit, which makes the number negative, only opens the bonus mission
        assert_eq!(of(0x8000_0010, 0), ["s4:md_conquer 1"]);
        // never more than there are
        assert_eq!(of(0xf000, 0x10_0000), ["s4:md_eco 1,2,3"]);
        assert!(of(0, 0).is_empty());
        for other in ["", "{}", "[GAMESETTINGS]\n{\n    Data05 = 5\n}\n"] {
            assert_eq!(won_in_original(other), None, "{other}");
        }
        // a broken one does no harm
        for line in ["]a[ = 1", "]ä[ = 1, 2", "Data05[ = 1", "Data05[-9999999999999] = 1", "Data05 = \"", "= = [ ]", "Data06 = 99999999999999999999"] {
            let broken = format!("[MISCDATA2]\n{{\n{line}\nData05 = 1\n}}\n");
            assert!(won_in_original(&broken).is_some(), "{line}");
            assert!(won_in_original(&broken.replace('\n', "\r")).is_some(), "{line}");
        }
        for (_, campaigns) in ORIGINAL {
            assert!(campaigns.iter().all(|id| ROWS.iter().any(|r| r.id == *id)));
        }
    }

    /// The player's language first; German for others only where nobody could know better.
    #[test]
    fn voices_of_every_edition() {
        let dir = std::env::temp_dir().join(format!("wusel-voices-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in [
            "he/Campaign/dark01.mp3", "he/Campaign/AO_maya1.mp3", "he/CampaignEN/dark01.mp3", "gold/Campaign/dark01.mp3", "gold/Campaign/AO_maya1.mp3",
            "ours/Campaign/dark01.mp3", "ours/Campaign/AO_maya1.mp3", "ours/CampaignDE/dark01.mp3", "ours/CampaignDE/AO_maya1.mp3",
        ] {
            let (copy, rest) = f.split_once('/').unwrap();
            let p = dir.join(copy).join("Snd").join(rest);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let of = |copy: &str, id: &str, language| {
            let row = ROWS.iter().find(|r| r.id == id).unwrap();
            let found = row.speech(1, language, &mut Files::new(&dir.join(copy)))?;
            Some(found.parent()?.file_name()?.to_str()?.to_owned())
        };
        let both = |copy, id| [Language::German, Language::English].map(|l| of(copy, id, l).unwrap_or_default());
        assert_eq!(both("he", "dark"), ["Campaign", "CampaignEN"]);
        assert_eq!(both("he", "ao_maya"), ["Campaign", ""]);
        assert_eq!(both("gold", "ao_maya"), ["Campaign", "Campaign"]);
        assert_eq!([both("ours", "dark"), both("ours", "ao_maya")], [["CampaignDE", "Campaign"]; 2]);
        assert_eq!(both("ours", "md_dark"), ["", ""]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
