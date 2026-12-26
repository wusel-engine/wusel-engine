// SPDX-License-Identifier: GPL-3.0-or-later

//! Community campaigns in the form of `wusel-catalog`, so that the campaign
//! screen and the progress file treat them like the games' own.

use crate::entry::{Entry, MissionEntry, Words};
use crate::facts::{game_name, game_of};
use crate::kept::Kept;
use crate::known::{self, Known, Sort};
use crate::store::{Installed, InstalledMap, MissionTexts, before};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use wusel_catalog::campaigns::{self, Campaign, Mission, MissionMap};
use wusel_catalog::{Language, Text};
use wusel_match::GameId;

/// The beginning of [`Campaign::id`]; [`Campaign::source`] is its game, so
/// that it stands among those of its own.
pub const SOURCE: &str = "library";

/// The id in the progress file; never changes, as entries keep their ids.
pub fn campaign_id(entry: &str) -> String {
    format!("{SOURCE}:{entry}")
}

/// The entry of a campaign made here.
pub fn entry_id(campaign: &Campaign) -> Option<&str> {
    campaign.id.strip_prefix(SOURCE)?.strip_prefix(':')
}

/// Is this a mission of a campaign, by its name alone?
pub(crate) fn is_mission(file: &str) -> bool {
    settlers_2_number(file).is_some() || known::all().iter().any(|k| k.mission(file).is_some())
}

/// Settlers II finds a campaign by its names: `MISS200.WLD` is the map of
/// mission 0, `MIS_0000.RTX` its script, `MISS_000.GER` its texts.
fn settlers_2_number(file: &str) -> Option<u32> {
    let name = file.rsplit('/').next()?.to_ascii_lowercase();
    let stem = name.strip_suffix(".wld")?.strip_prefix("miss")?;
    stem.parse::<u32>().ok().filter(|n| (200..300).contains(n)).map(|n| n - 200)
}

/// A mission by its number, and where it is.
type Found<'a> = BTreeMap<u32, (&'a Installed, &'a InstalledMap)>;

/// The campaigns among all maps that are here: those we know by the names of
/// their missions or because they were handed over from their entry, those of
/// Settlers II with their scripts, and packs that the player calls one.
pub(crate) fn of_maps(installed: &[&Installed], kept: &Kept, language: Language, games: &[GameId]) -> Vec<Campaign> {
    let mut out = Vec::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    for k in known::all().iter().filter(|k| k.kind == Sort::Campaign && kept.is_on(&k.id)) {
        let (found, all) = missions_of(k, installed, language);
        if found.is_empty() {
            continue;
        }
        // (the copy in another language is not a campaign of its own)
        taken.extend(all);
        let most = found.keys().max().map_or(0, |n| *n as usize).max(k.missions);
        let missions = (1..=most as u32).map(|n| match found.get(&n) {
            Some((i, m)) => {
                let title = k.titles.get(n as usize - 1).cloned().or_else(|| m.facts.title.clone());
                mission(i, m, n, title, language)
            }
            // it is not here, but it is known that there is one
            None => {
                let title = k.titles.get(n as usize - 1).cloned();
                let map = MissionMap { name: title.clone().unwrap_or_else(|| n.to_string()), path: None };
                blank(n, title, map)
            }
        });
        let about = Text::Game(k.about.show(language).to_string());
        let game = k.games.first().map_or("", |g| g);
        out.extend(put_together(&k.progress_id(), game, &k.name, Some(about), missions.collect(), games));
    }
    for i in installed {
        let rest = |m: &&InstalledMap| !taken.contains(&i.path(m));
        if kept.campaigns.contains(&i.entry.id) {
            let mut maps: Vec<&InstalledMap> = i.maps.iter().filter(rest).filter(|m| m.facts.game == i.entry.game).collect();
            maps.sort_by_key(|m| in_order(&m.file));
            let titles = titles(&maps);
            let missions = maps.iter().zip(titles).zip(1..).map(|((m, t), n)| mission(i, m, n, t, language)).collect();
            out.extend(put_together(&i.entry.id, &i.entry.game, i.entry.title.show(language), None, missions, games));
            continue;
        }
        let mut folders: BTreeMap<&str, BTreeMap<u32, &InstalledMap>> = BTreeMap::new();
        for m in i.maps.iter().filter(rest).filter(|_| i.entry.game == "s2") {
            if let Some(n) = settlers_2_number(&m.file) {
                folders.entry(before(&m.file)).or_default().insert(n, m);
            }
        }
        folders.retain(|at, maps| maps.keys().any(|n| near(i, at, &format!("mis_{n:04}.rtx")).is_some()));
        let only = folders.len() == 1;
        for (at, maps) in folders {
            let missions = maps.into_iter().map(|(n, m)| mission(i, m, n + 1, m.facts.title.clone(), language)).collect();
            // (in a pack of several the folder says which one it is)
            let folder = at.trim_end_matches('/');
            let id = if only { i.entry.id.clone() } else { format!("{}/{}", i.entry.id, crate::unpack::safe_path(folder).replace('/', "-")) };
            let title = if only { i.entry.title.show(language) } else { folder };
            out.extend(put_together(&id, "s2", title, None, missions, games));
        }
    }
    out
}

/// The missions of a known campaign, wherever they are. Of several copies the
/// fullest one counts, then the one in the player's language; what it lacks
/// may come from the others. And the maps of all copies.
fn missions_of<'a>(k: &Known, installed: &[&'a Installed], language: Language) -> (Found<'a>, Vec<PathBuf>) {
    let mut groups: Vec<Found> = Vec::new();
    if k.maps.is_empty() {
        for i in installed.iter().filter(|i| i.entry.source == k.id) {
            let mut maps: Vec<&InstalledMap> = i.maps.iter().filter(|m| k.games.contains(&m.facts.game)).collect();
            maps.sort_by_key(|m| in_order(&m.file));
            groups.push((1..).zip(maps.into_iter().map(|m| (*i, m))).collect());
        }
    } else {
        for i in installed.iter().filter(|i| k.games.contains(&i.entry.game)) {
            let mut folders: BTreeMap<&str, Found> = BTreeMap::new();
            for m in &i.maps {
                if let Some(n) = k.mission(&m.file) {
                    folders.entry(before(&m.file)).or_default().insert(n, (*i, m));
                }
            }
            groups.extend(folders.into_values());
        }
    }
    let all = groups.iter().flat_map(|g| g.values().map(|(i, m)| i.path(m))).collect();
    let speaks = |g: &Found| {
        let words: &[&str] = if language == Language::German { &["german", "deutsch"] } else { &["english"] };
        let path = g.values().next().map_or(String::new(), |(_, m)| m.file.to_ascii_lowercase());
        words.iter().any(|w| path.contains(w))
    };
    groups.sort_by_key(|g| std::cmp::Reverse((g.len(), speaks(g), g.values().map(|(i, _)| i.installed).max())));
    let mut out = Found::new();
    for (n, m) in groups.into_iter().flatten() {
        out.entry(n).or_insert(m);
    }
    (out, all)
}

/// `10` comes after `9`.
fn in_order(path: &str) -> Vec<(u64, String)> {
    let low = path.to_lowercase();
    let mut out = vec![(0u64, String::new())];
    for c in low.chars() {
        let last = out.len() - 1;
        match c.to_digit(10) {
            Some(d) if out[last].1.is_empty() => out[last].0 = out[last].0.saturating_mul(10).saturating_add(d.into()),
            Some(d) => out.push((d.into(), String::new())),
            None => out[last].1.push(c),
        }
    }
    out
}

/// Titles for maps that have none: the names of their files without what all
/// of them begin with.
fn titles(maps: &[&InstalledMap]) -> Vec<Option<String>> {
    let names: Vec<String> = maps.iter().map(|m| m.was.replace('_', " ")).collect();
    let first = names.first().map_or("", |n| n);
    let same = |n: &str| first.chars().zip(n.chars()).take_while(|(a, b)| a == b).count();
    let most = if names.len() > 1 { names.iter().map(|n| same(n)).min().unwrap_or(0) } else { 0 };
    // (never in the middle of a word)
    let word = first.chars().take(most).collect::<Vec<_>>();
    let most = word.iter().rposition(|c| !c.is_alphabetic()).map_or(0, |i| i + 1);
    let rest = |n: &String| {
        let rest: String = n.chars().skip(most).collect();
        let rest = rest.trim_start_matches(|c: char| !c.is_alphabetic()).trim();
        (rest.chars().count() > 2).then(|| rest.to_string())
    };
    maps.iter().zip(&names).map(|(m, n)| m.facts.title.clone().or_else(|| rest(n))).collect()
}

/// The file with this name that lies nearest to a folder.
fn near<'a>(i: &'a Installed, folder: &str, name: &str) -> Option<&'a String> {
    let together = |f: &str| f.bytes().zip(folder.bytes()).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    let same = i.files.iter().filter(|f| f.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case(name)));
    same.max_by_key(|f| together(f))
}

fn mission(i: &Installed, m: &InstalledMap, number: u32, title: Option<String>, language: Language) -> Mission {
    let texts = settlers_2_number(&m.file).map(|n| format!("miss_{n:03}")).and_then(|stem| texts(i, before(&m.file), &stem, language));
    Mission {
        story: texts.and_then(|t| t.story.clone()).map(Text::Game),
        task: texts.and_then(|t| t.task.clone()).map(Text::Game),
        ..blank(number, title, MissionMap { name: m.file.clone(), path: Some(i.path(m)) })
    }
}

fn blank(number: u32, title: Option<String>, map: MissionMap) -> Mission {
    let title = title.map_or_else(|| Text::numbered("catalog-chapter", number), Text::Game);
    Mission { id: number.to_string(), title, story: None, task: None, tips: None, speech: None, tribe: None, map, after: Vec::new(), place: None }
}

/// Settlers II's words for a mission, in the player's language if they are there.
fn texts<'a>(i: &'a Installed, folder: &str, stem: &str, language: Language) -> Option<&'a MissionTexts> {
    let endings = if language == Language::German { ["ger", "eng"] } else { ["eng", "ger"] };
    endings.iter().find_map(|e| i.texts.get(&near(i, folder, &format!("{stem}.{e}"))?.to_ascii_lowercase()))
}

/// Each mission is open once the one before it is won; those of Settlers II
/// from the start.
fn put_together(id: &str, game: &str, title: &str, story: Option<Text>, mut missions: Vec<Mission>, games: &[GameId]) -> Option<Campaign> {
    let game = game_of(game)?;
    if missions.is_empty() {
        return None;
    }
    if game == GameId::S2 {
        // (without its script it may well be that nobody can win one)
        missions.iter_mut().for_each(|m| m.tips = Some(Text::own("catalog-without-script")));
    } else {
        missions.iter_mut().enumerate().for_each(|(n, m)| m.after = n.checked_sub(1).into_iter().collect());
    }
    Some(Campaign {
        id: campaign_id(id),
        game,
        source: game_name(game).into(),
        kind: campaigns::Kind::AddOn,
        pack: None,
        title: Text::Game(title.to_string()),
        story,
        tribe: None,
        difficulties: Vec::new(),
        missing: missions.iter().filter(|m| m.path().is_none()).map(|m| m.map.name.clone()).collect(),
        missions,
        installed: games.contains(&game),
    })
}

/// A campaign whose missions stand in its entry.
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
    let list = &entry.missions;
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
        let texts = m.texts.as_ref().zip(installed).and_then(|(stem, i)| texts(i, m.file.as_deref().map_or("", before), stem, language));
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
            speech: None,
            tribe: m.tribe.clone(),
            map: MissionMap { name, path },
            after,
            place: None,
        }
    };
    let missions: Vec<Mission> = list.iter().enumerate().map(mission).collect();
    let missing = missions.iter().filter(|m| m.path().is_none()).map(|m| m.map.name.clone());
    Some(Campaign {
        id: campaign_id(&entry.id),
        game,
        source: game_name(game).into(),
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
