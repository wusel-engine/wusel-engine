// SPDX-License-Identifier: GPL-3.0-or-later

//! The maps for free play, and what a list shows about them.

use crate::{Language, Text, files::Files, fold, format::is_own, texts::S4Texts};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use wusel_map::doc::{Document, TextKind};
use wusel_match::{GameId, lends, setup::MapData};

/// The kind of land that covers most of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Land {
    Green,
    Desert,
    Winter,
    Swamp,
    Wasteland,
    Dark,
}

impl Land {
    pub const ALL: [Land; 6] = [Land::Green, Land::Desert, Land::Winter, Land::Swamp, Land::Wasteland, Land::Dark];

    pub fn text(self) -> Text {
        Text::own(match self {
            Land::Green => "catalog-land-green",
            Land::Desert => "catalog-land-desert",
            Land::Winter => "catalog-land-winter",
            Land::Swamp => "catalog-land-swamp",
            Land::Wasteland => "catalog-land-wasteland",
            Land::Dark => "catalog-land-dark",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapEntry {
    /// Whose rules it is played with.
    pub game: GameId,
    /// Where it comes from, see [`crate::Format::source`].
    pub source: String,
    pub what: What,
    pub name: Text,
    /// What else it is called, in its file or by the game: matches on it, and so their savegames, may
    /// know it by one of these. In the form of [`plain`].
    pub titles: Vec<String>,
    pub author: Option<String>,
    /// In points of its own game; Settlers II's are four times as wide as
    /// those of III and IV, see [`MapEntry::extent`]. 0 for random maps.
    pub width: u32,
    pub height: u32,
    /// Start positions; the most a random map can have.
    pub players: u8,
    /// `None` until the background thread has looked at the land, and for
    /// random maps.
    pub land: Option<Land>,
    /// There is a sea ([`crate::Ground::sea`]); `None` as with `land`.
    pub sea: Option<bool>,
    /// For one person, against the computer or a task.
    pub single_player: bool,
    /// People together against computer players.
    pub coop: bool,
    /// It has a goal, a script or a text of its own: it may want something else than to defeat
    /// everybody. Not known of all kinds of maps.
    pub asks: bool,
    /// See [`crate::Head::needs`].
    pub needs: Option<String>,
    /// Made for "The New World", the second Mission CD of Settlers IV, whether that is there or not.
    pub new_world: bool,
    /// From a folder for the player's maps, not one of the game's own.
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    File(PathBuf),
    Random(RandomMaps),
}

/// The choices for a random map.
#[derive(Debug, Clone, PartialEq)]
pub struct RandomMaps {
    /// Widths to choose from; empty = this engine makes no random maps for
    /// this game yet, so show the entry as "to come" or not at all.
    pub sizes: Vec<u32>,
    pub players: RangeInclusive<u8>,
    /// The map is a number the player can type or get by chance: this many
    /// digits, each from 1 to 8 (Settlers I).
    pub digits: Option<u8>,
}

impl MapEntry {
    pub fn path(&self) -> Option<&Path> {
        match &self.what {
            What::File(p) => Some(p),
            What::Random(_) => None,
        }
    }

    /// Width and height so that maps of all games can be compared: in points
    /// of Settlers III and IV. A headquarters covers about 3 points in II and
    /// 12 in IV.
    pub fn extent(&self) -> (u32, u32) {
        let k = if matches!(self.game, GameId::S1 | GameId::S2 | GameId::Wl) { 4 } else { 1 };
        (self.width * k, self.height * k)
    }
}

/// The entry for random maps of a game.
pub fn random_maps(game: GameId) -> MapEntry {
    let most = wusel_game::MAX_PLAYERS as u8;
    let maps = match game {
        GameId::S1 => RandomMaps { sizes: (1..=8).collect(), players: 1..=4, digits: Some(16) },
        // what `wusel_game::randmap::Params` accepts
        GameId::S4 => RandomMaps { sizes: (256..=1024).step_by(64).collect(), players: 1..=most, digits: None },
        GameId::S2 => RandomMaps { sizes: Vec::new(), players: 1..=most, digits: None },
        GameId::S3 => RandomMaps { sizes: Vec::new(), players: 1..=most, digits: None },
        GameId::Wl => RandomMaps { sizes: Vec::new(), players: 1..=most, digits: None },
    };
    let source = match game {
        GameId::S1 => "s1",
        GameId::S2 => "s2",
        GameId::S3 => "s3",
        GameId::S4 => "s4",
        GameId::Wl => "wl",
    };
    MapEntry {
        game,
        source: source.into(),
        name: Text::own(if game == GameId::S1 { "catalog-random-world" } else { "catalog-random-map" }),
        titles: Vec::new(),
        author: None,
        width: 0,
        height: 0,
        players: *maps.players.end(),
        what: What::Random(maps),
        land: None,
        sea: None,
        single_player: false,
        coop: false,
        asks: false,
        needs: None,
        new_world: false,
        own: false,
    }
}

/// Folders with a game's maps for free play; the last one is for the
/// player's own.
pub(crate) fn folders(game: GameId, files: &mut Files) -> Vec<(PathBuf, bool)> {
    lends::map_folders(game).iter().filter_map(|&(name, own)| Some((files.find(name)?, own))).collect()
}

/// What a map says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Description {
    /// Often nicer than the file's name.
    pub title: String,
    pub text: String,
    pub tips: String,
}

/// Reads a map's description (not part of the list: it needs the whole file).
/// `folder`: where Settlers IV is; some of its maps only name a text of the
/// game. `None` if the map has none or cannot be read.
pub fn describe(map: &MapEntry, folder: Option<&Path>, language: Language) -> Option<Description> {
    // (what is made from a key has nothing to say)
    let path = map.path().filter(|p| wusel_mapkeys::MapKey::from_path(p).is_none())?;
    let german = language == Language::German;
    let texts = || Some(S4Texts::open(&mut Files::new(folder?), language));
    let d = match map.source.as_str() {
        "s4" if is_own(path) => match MapData::open(map.game, path).ok()? {
            MapData::S4(file) => s4_description(&file, german, texts),
            _ => return None,
        },
        _ if is_own(path) => drawn_description(&wusel_map::file::load(path).ok()?, language),
        "s3" => {
            let file = wusel_formats_s3::map::MapFile::open(path).ok()?;
            let text = |t: Option<String>| crate::texts::tidy(&t.unwrap_or_default());
            Description { title: String::new(), text: text(file.quest_text()), tips: text(file.quest_tip()) }
        }
        "wl" => {
            let info = wl_info(path).ok()?;
            Description { title: String::new(), text: crate::texts::tidy(&info.description), tips: crate::texts::tidy(&info.hint) }
        }
        "s4" => {
            let file = wusel_formats::map::MapFile::open(path).ok()?;
            s4_description(&file, german, texts)
        }
        _ => return None,
    };
    (d != Description::default()).then_some(d)
}

/// The texts of a map of the editor: in the player's language, else for everybody, else any.
fn drawn_description(doc: &Document, language: Language) -> Description {
    let of = |kind: TextKind| {
        let all = || doc.info().texts.iter().filter(|t| t.kind == kind && !t.text.trim().is_empty());
        let found = [language.tag(), "*", "en"].into_iter().find_map(|l| all().find(|t| t.language == l));
        crate::texts::tidy(found.or_else(|| all().next()).map_or("", |t| &t.text))
    };
    Description { title: String::new(), text: of(TextKind::Description), tips: of(TextKind::Tips) }
}

/// What a map of Widelands says about itself: a folder, or one packed as a file.
pub(crate) fn wl_info(path: &Path) -> wusel_formats_wl::Result<wusel_formats_wl::map::Info> {
    let mut files = wusel_formats_wl::Files::new();
    files.mount("map", path)?;
    wusel_formats_wl::map::Info::read(&files, "map")
}

/// One of the texts in a map of Settlers IV.
pub(crate) fn s4_words(file: &wusel_formats::map::MapFile, kind: u32) -> String {
    let chunk = file.chunk(kind).filter(|c| c.unpacked_len.unwrap_or(0) < 1 << 20);
    let data = chunk.and_then(|c| file.unpack(c).ok()).unwrap_or_default();
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    encoding_rs::WINDOWS_1252.decode(&data[..end]).0.trim().to_string()
}

/// `$NAME$` in place of a text: the game has it as `NAME_DESC`.
pub(crate) fn s4_key(text: &str) -> Option<String> {
    let key = text.strip_prefix('$')?.strip_suffix('$')?;
    Some(format!("{}_DESC", key.strip_suffix("_DESC").unwrap_or(key)))
}

/// The title in such a text: `title@subtitle@text`.
pub(crate) fn s4_title(text: &str) -> Option<String> {
    text.split_once('@').map(|t| plain(t.0)).filter(|t| !t.is_empty())
}

/// A name to compare with others: on one line, with single spaces.
pub fn plain(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Settlers IV: German texts in parts 11 and 12, the others in 14 and 15.
/// `$NAME$` in part 11 stands for the game's texts `NAME_DESC` and
/// `NAME_TIPS`. A text can be `title@subtitle@text`.
fn s4_description(
    file: &wusel_formats::map::MapFile,
    german: bool,
    texts: impl FnOnce() -> Option<S4Texts>,
) -> Description {
    let part = |kind: u32| s4_words(file, kind);
    let first = part(11);
    let (mut text, mut tips) = if german { (first.clone(), part(12)) } else { (part(14), part(15)) };
    if let Some(name) = first.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        let base = name.strip_suffix("_DESC").unwrap_or(name);
        let texts = texts();
        let named = |end: &str| texts.as_ref()?.get(&format!("{base}_{end}"));
        text = named("DESC").unwrap_or(if text == first { String::new() } else { text });
        tips = named("TIPS").unwrap_or(tips);
    }
    let parts: Vec<&str> = text.splitn(3, '@').map(str::trim).collect();
    let (title, text) = match parts[..] {
        [title, sub, body] if sub.is_empty() => (title, body.to_string()),
        [title, sub, body] => (title, format!("{sub}\n\n{body}")),
        [title, body] => (title, body.to_string()),
        _ => ("", text.clone()),
    };
    // some titles go on in a second line
    let (title, more) = title.split_once(['\r', '\n']).unwrap_or((title, ""));
    let text = format!("{more}\n\n{text}");
    Description { title: title.trim().to_string(), text: crate::texts::tidy(&text), tips: crate::texts::tidy(&tips) }
}

/// The name a list shows: the title in the file, in the player's language if
/// the game translates it, else the file's name.
pub(crate) fn display_name(title: Option<&str>, path: &Path, names: &std::collections::HashMap<String, String>) -> String {
    match title {
        Some(t) => names.get(&fold(t)).cloned().unwrap_or_else(|| t.to_string()),
        None => path.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ").trim().to_string(),
    }
}
