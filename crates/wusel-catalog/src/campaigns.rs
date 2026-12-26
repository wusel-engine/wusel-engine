// SPDX-License-Identifier: GPL-3.0-or-later

//! The campaigns of all games, as equals.

mod s1;
mod s2;
mod s3;
pub(crate) mod s4;
mod wl;

use crate::{Language, Text, files::Files, texts::opening};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use wusel_match::{GameId, lends};

/// What part of its game a campaign is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Main,
    AddOn,
    MissionCd,
    Tutorial,
    /// Missions that tell no story together.
    Single,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn text(self) -> Text {
        Text::own(match self {
            Difficulty::Easy => "catalog-difficulty-easy",
            Difficulty::Normal => "catalog-difficulty-normal",
            Difficulty::Hard => "catalog-difficulty-hard",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// `s2:roman`, `s4:trojan`. Never changes: progress files use it.
    pub id: String,
    /// Whose rules it is played with.
    pub game: GameId,
    /// Where it comes from: `s1` to `s4` for the games themselves.
    pub source: String,
    pub kind: Kind,
    /// The add-on or CD, if it has a name. Show it with the title: several of
    /// Settlers IV's campaigns are just called "Roman campaign".
    pub pack: Option<Text>,
    pub title: Text,
    /// A few sentences.
    pub story: Option<Text>,
    /// The player's people: `roman`, `viking`, `maya`, `trojan`, `dark`,
    /// `egyptian`, `asian`, `amazon`; Widelands' `barbarians`, `empire`,
    /// `atlanteans`, `frisians`. `None` if it changes, see
    /// [`Mission::tribe`], or if the game has only one.
    pub tribe: Option<String>,
    /// What the original lets the player choose; empty = no choice.
    pub difficulties: Vec<Difficulty>,
    pub missions: Vec<Mission>,
    /// Is the game there at all?
    pub installed: bool,
    /// Files that are not there, named as in the game's folder.
    pub missing: Vec<String>,
}

impl Campaign {
    /// All its files are there.
    pub fn ready(&self) -> bool {
        self.installed && self.missing.is_empty()
    }

    pub fn mission(&self, id: &str) -> Option<&Mission> {
        self.missions.iter().find(|m| m.id == id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mission {
    /// `1`, `2` … or a name such as `europe`; never changes, unique in its
    /// campaign.
    pub id: String,
    pub title: Text,
    /// What happened so far.
    pub story: Option<Text>,
    /// What to do.
    pub task: Option<Text>,
    pub tips: Option<Text>,
    /// Somebody reads the story aloud: the file with that, in the player's language.
    pub speech: Option<PathBuf>,
    pub tribe: Option<String>,
    pub map: MissionMap,
    /// Missions (numbers in [`Campaign::missions`]) of which one must be won
    /// to open this one; empty = open from the start. In a campaign told in a
    /// row this is the mission before.
    pub after: Vec<usize>,
    /// Place on the campaign's picture (Settlers II's world: 640 x 480).
    pub place: Option<(u16, u16)>,
}

/// The file of a mission, or what stands for it (Settlers I, [`crate::worlds`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionMap {
    pub name: String,
    /// `None` if the file is missing.
    pub path: Option<PathBuf>,
}

impl Mission {
    pub fn path(&self) -> Option<&Path> {
        self.map.path.as_deref()
    }
}

/// The campaigns of all games, with the folders [`wusel_match::files`] finds.
/// Reads text files and looks for the maps, about 0.1 s for all games, nearly
/// all of it for the names of Settlers IV's texts: call it once and when the
/// language changes, not per frame.
pub fn all(language: Language) -> Vec<Campaign> {
    let games = GameId::ALL.into_iter();
    let mut all: Vec<Campaign> = games.flat_map(|g| of(g, wusel_match::files::folder(g).as_deref(), language)).collect();
    // what the copy in use lacks, another one may have
    for c in all.iter_mut().filter(|c| !c.missing.is_empty()) {
        for m in c.missions.iter_mut().filter(|m| m.map.path.is_none()) {
            m.map.path = lends::mission(c.game, &m.map.name);
        }
        c.missing = missing(&c.missions);
    }
    all
}

/// The campaigns of one game; `folder` = `None`: it is not installed.
pub fn of(game: GameId, folder: Option<&Path>, language: Language) -> Vec<Campaign> {
    let mut files = folder.map(Files::new);
    let files = files.as_mut();
    let mut list = match game {
        GameId::S1 => s1::campaigns(files),
        GameId::S2 => s2::campaigns(files, language),
        GameId::S3 => s3::campaigns(files, language),
        GameId::S4 => s4::campaigns(files, language),
        GameId::Wl => wl::campaigns(files, language),
    };
    for c in &mut list {
        // The story so far is the best introduction to a campaign.
        if c.story.is_none()
            && let Some(Text::Game(first)) = c.missions.first().and_then(|m| m.story.as_ref())
        {
            c.story = Some(Text::Game(opening(first, 260)));
        }
    }
    list
}

/// The campaign and mission of a map file, by its name: `roman01.map`.
pub fn of_map<'a>(campaigns: &'a [Campaign], map: &Path) -> Option<(&'a Campaign, &'a Mission)> {
    let stem = map.file_stem()?.to_string_lossy().to_lowercase();
    let file = |m: &Mission| Path::new(&m.map.name).file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == stem);
    // the whole path if we have it: names could repeat between games
    let exact = campaigns.iter().find_map(|c| Some((c, c.missions.iter().find(|m| m.path() == Some(map))?)));
    exact.or_else(|| campaigns.iter().find_map(|c| Some((c, c.missions.iter().find(|m| file(m))?))))
}

/// The parts all builders share. Missions told in a row; others change `after`.
fn mission(number: usize, title: Text, map: MissionMap) -> Mission {
    Mission {
        id: number.to_string(),
        title,
        story: None,
        task: None,
        tips: None,
        speech: None,
        tribe: None,
        map,
        after: if number > 1 { vec![number - 2] } else { Vec::new() },
        place: None,
    }
}

fn map_file(files: &mut Option<&mut Files>, name: String) -> MissionMap {
    let path = files.as_mut().and_then(|f| f.find(&name));
    MissionMap { name, path }
}

fn game(text: Option<String>) -> Option<Text> {
    text.map(Text::Game)
}

fn missing(missions: &[Mission]) -> Vec<String> {
    let names = missions.iter().filter_map(|m| match &m.map {
        MissionMap { name, path: None } => Some(name.clone()),
        _ => None,
    });
    names.collect()
}
