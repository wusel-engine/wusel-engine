// SPDX-License-Identifier: GPL-3.0-or-later

//! Community campaigns in the form of `wusel-catalog`, so that the campaign
//! screen and the progress file treat them like the games' own.

use crate::entry::{Entry, MissionEntry, Words};
use crate::store::Installed;
use std::path::PathBuf;
use wusel_catalog::campaigns::{self, Campaign, Mission, MissionMap};
use wusel_catalog::{Language, Text};
use wusel_match::GameId;

/// What [`Campaign::source`] and the beginning of [`Campaign::id`] say.
pub const SOURCE: &str = "library";

/// The id in the progress file; never changes, as entries keep their ids.
pub fn campaign_id(entry: &str) -> String {
    format!("{SOURCE}:{entry}")
}

/// The entry of a campaign made here.
pub fn entry_id(campaign: &Campaign) -> Option<&str> {
    campaign.id.strip_prefix(SOURCE)?.strip_prefix(':')
}

/// The missions: as the entry lists them, else as Settlers II's files are
/// named. Empty if it is no campaign.
pub fn missions(entry: &Entry, installed: Option<&Installed>) -> Vec<MissionEntry> {
    if !entry.missions.is_empty() {
        return entry.missions.clone();
    }
    installed.map(settlers_2).unwrap_or_default()
}

/// Settlers II finds a campaign by its names: `MISS200.WLD` is the map of
/// mission 0, `MIS_0000.RTX` its script, `MISS_000.GER` its texts.
fn settlers_2(installed: &Installed) -> Vec<MissionEntry> {
    if installed.entry.game != "s2" {
        return Vec::new();
    }
    let number = |file: &str| {
        let stem = file.rsplit('/').next()?.strip_suffix(".wld")?.strip_prefix("miss")?;
        stem.parse::<u32>().ok().filter(|n| (200..300).contains(n)).map(|n| n - 200)
    };
    let mut maps: Vec<(u32, &str)> = installed.maps.iter().filter_map(|m| Some((number(&m.file)?, m.file.as_str()))).collect();
    maps.sort();
    let scripted = maps.iter().any(|(n, _)| {
        let script = format!("mis_{n:04}.rtx");
        installed.files.iter().any(|f| f.rsplit('/').next() == Some(&script))
    });
    if !scripted {
        return Vec::new();
    }
    let title = |file: &str| installed.maps.iter().find(|m| m.file == file).and_then(|m| m.facts.title.clone());
    let mission = |(n, file): (u32, &str)| MissionEntry {
        id: (n + 1).to_string(),
        title: title(file).map(Words::name).unwrap_or_default(),
        file: Some(file.to_string()),
        texts: Some(format!("miss_{n:03}")),
        ..MissionEntry::default()
    };
    maps.into_iter().map(mission).collect()
}

/// `installed`: of the campaign itself, if its maps come in one archive;
/// `map_of`: the file of another entry, if it is installed.
pub(crate) fn campaign(
    entry: &Entry,
    installed: Option<&Installed>,
    map_of: impl Fn(&str) -> Option<PathBuf>,
    language: Language,
    games: &[GameId],
) -> Option<Campaign> {
    let game = entry.game_id()?;
    let list = missions(entry, installed);
    if list.is_empty() {
        // of some we know only the page until the player adds the files
        return None;
    }
    let words = |w: &Words| (!w.is_empty()).then(|| Text::Game(w.show(language).to_string()));
    let ids: Vec<&str> = list.iter().map(|m| m.id.as_str()).collect();
    let mission = |(i, m): (usize, &MissionEntry)| {
        let (name, path) = match (&m.map, &m.file) {
            (Some(id), _) => (id.clone(), map_of(id)),
            (None, Some(f)) => (f.clone(), installed.filter(|i| i.files.contains(f)).map(|i| i.folder.join(f))),
            (None, None) => (m.id.clone(), None),
        };
        let texts = m.texts.as_ref().zip(installed).and_then(|(stem, i)| {
            let endings = if language == Language::German { ["ger", "eng"] } else { ["eng", "ger"] };
            endings.iter().find_map(|e| i.texts.get(&format!("{stem}.{e}")))
        });
        let after = match &m.after {
            None if i == 0 => Vec::new(),
            None => vec![i - 1],
            Some(after) => after.iter().filter_map(|a| ids.iter().position(|id| id == a)).filter(|&a| a != i).collect(),
        };
        Mission {
            id: m.id.clone(),
            title: words(&m.title).unwrap_or_else(|| Text::numbered("catalog-chapter", i as u32 + 1)),
            story: words(&m.story).or_else(|| texts.and_then(|t| t.story.clone()).map(Text::Game)),
            task: words(&m.task).or_else(|| texts.and_then(|t| t.task.clone()).map(Text::Game)),
            tips: None,
            tribe: m.tribe.clone(),
            map: MissionMap::File { name, path },
            after,
            place: None,
        }
    };
    let missions: Vec<Mission> = list.iter().enumerate().map(mission).collect();
    let missing = missions.iter().filter_map(|m| match &m.map {
        MissionMap::File { name, path: None } => Some(name.clone()),
        _ => None,
    });
    Some(Campaign {
        id: campaign_id(&entry.id),
        game,
        source: SOURCE.into(),
        kind: campaigns::Kind::AddOn,
        pack: None,
        title: Text::Game(entry.title.show(language).to_string()),
        story: words(&entry.about),
        tribe: None,
        difficulties: Vec::new(),
        missing: missing.collect(),
        missions,
        installed: games.contains(&game),
    })
}
