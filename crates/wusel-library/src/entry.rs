// SPDX-License-Identifier: GPL-3.0-or-later

//! The list and its entries. Fields this version does not know are kept, so
//! that `entry.json` of an installed map loses nothing.

use crate::facts::game_of;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use wusel_catalog::{Land, Language};
use wusel_match::GameId;

/// The newest layout of the list this version can read.
pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Index {
    /// Grows with every list, so that an old one never replaces a newer one.
    pub serial: u64,
    /// The day it was made: `2026-12-22`.
    pub built: String,
    /// Set in lists for tests, which hold addresses nobody has agreed to yet.
    pub not_for_publishing: Option<String>,
    pub sources: BTreeMap<String, Source>,
    pub entries: Vec<Entry>,
    /// The second file with all sketches.
    pub sketches: Option<Pin>,
}

/// Size and hash of a file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub bytes: u64,
    pub sha256: String,
}

/// A site or repository that entries come from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub name: String,
    pub page: String,
    /// Where files may come from. A bare name means HTTPS; `http://name` is
    /// for sites that have nothing else.
    pub hosts: Vec<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Map,
    Campaign,
    /// The files of a free game, such as Widelands.
    Data,
    /// An add-on for such a game.
    AddOn,
}

/// What the author or the site allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// The licence allows it.
    Licence,
    /// We asked, and they said yes.
    Yes,
    /// Nobody has asked yet, or there is no answer: only a link to the page.
    #[default]
    Open,
    /// They would rather not: only a link to the page.
    No,
}

impl Permission {
    pub fn to_download(self) -> bool {
        matches!(self, Permission::Licence | Permission::Yes)
    }
}

/// Who said yes, and when. The authors themselves, or whoever published their
/// work on their behalf.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    /// In general words, such as "the publisher of the collection": nobody's
    /// name without need.
    pub by: String,
    /// `2026-12-26`
    pub on: String,
}

/// The same words in several languages, by language tag. `und` = in no
/// particular language, such as a name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Words(pub BTreeMap<String, String>);

impl Words {
    pub fn name(text: impl Into<String>) -> Words {
        Words(BTreeMap::from([("und".to_string(), text.into())]))
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(|t| t.trim().is_empty())
    }

    /// In the player's language, else English, else whatever there is.
    pub fn show(&self, language: Language) -> &str {
        let of = |tag: &str| self.0.get(tag).map(String::as_str);
        let first = || self.0.values().next().map(String::as_str);
        of(language.tag()).or_else(|| of("en")).or_else(|| of("und")).or_else(first).unwrap_or("")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// `<game>/<source>/<name>`. Never changes and is never used again:
    /// progress and saved games may refer to it.
    pub id: String,
    /// `s2`, `s3`, `s4`, `wl`.
    pub game: String,
    pub kind: Kind,
    pub title: Words,
    /// Empty: nobody knows, and the interface says so.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// How we know: `file`, `page`, `source`, `hand`, `unknown`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub authors_from: String,
    /// The part of its collection it is in, as that calls it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Who put that together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collected_by: Option<String>,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub about: Words,
    /// The name of a licence (`GPL-3.0`), `not-stated`, or the author's words.
    pub licence: String,
    pub permission: Permission,
    /// For [`Permission::Yes`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_by: Option<Allowed>,
    /// 0: not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub players: u8,
    #[serde(skip_serializing_if = "is_false")]
    pub single_player: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub coop: bool,
    /// In points of its own game; 0: not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub width: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub height: u32,
    #[serde(deserialize_with = "known", skip_serializing_if = "Option::is_none")]
    pub land: Option<Land>,
    /// `2011-02-18`, or only a year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Add-ons (`s3:amazons`), data (`wl:data`) or ids of other entries.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub scripted: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Languages of the texts inside; empty: not known, or none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// Key in [`Index::sources`].
    pub source: String,
    /// The original page. Only the player's own files have none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub page: String,
    /// The same file is there, too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also_at: Vec<Place>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub get: Option<Get>,
    /// Hashes of files that are this map, to recognise what the player
    /// downloaded with a browser. No address, just a number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<Preview>,
    /// More of them, for the page of the entry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Preview>,
    /// Lists of ours it is on: `best-s4`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<String>,
    /// Numbers the source gives, such as downloads.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub stated: Map<String, Value>,
    /// Older ids of this entry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub same_as: Vec<String>,
    /// Not in the list unless asked for.
    #[serde(skip_serializing_if = "is_false")]
    pub hide: bool,
    /// The site has been away for a while.
    #[serde(skip_serializing_if = "is_false")]
    pub offline: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missions: Vec<MissionEntry>,

    // ---- data packs and add-ons ----
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// Where the source of exactly this version is, as the GPL wants it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_code: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unlocks: Vec<Unlock>,
    /// Files for the credits page, as they are called once installed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<String>,

    #[serde(flatten)]
    pub other: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub source: String,
    pub page: String,
}

/// What a data pack brings: `tribes`, `worlds`, `maps`, `campaigns`,
/// `music`, `sounds`, `add-ons`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Unlock {
    pub what: String,
    /// 0: not counted.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pack {
    /// The map itself.
    #[default]
    None,
    Zip,
}

/// Where the file is and which one was checked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Get {
    pub url: String,
    pub pack: Pack,
    /// The map in an archive of several, under its safe name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub bytes: u64,
    pub sha256: String,
    /// For archives a server makes anew for everybody, whose bytes may change
    /// while their contents do not: a number over the kept files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contents: Option<Contents>,
    /// Only these parts of the archive, with their names as they are. Empty:
    /// everything that belongs to a map, with safe names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<Keep>,
    /// Several files instead of one; then `url` is the folder they are in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<GetFile>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Keep {
    /// A file, or a folder with `/` at its end.
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GetFile {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

/// See [`crate::unpack::contents_of`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Contents {
    pub sha256: String,
    pub files: usize,
    /// Unpacked: the room needed on the disk.
    pub bytes: u64,
}

/// `from`: `sketch` (in the second file of the list) or `url` (only where the
/// licence or the site allows it).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preview {
    pub from: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub bytes: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sha256: String,
}

/// A mission of a campaign: a map of its own entry, or a file in the
/// campaign's archive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MissionEntry {
    pub id: String,
    pub title: Words,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub task: Words,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub story: Words,
    /// Id of the map's entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Settlers II: name of the mission's texts without ending (`miss_000`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texts: Option<String>,
    /// Missions of which one must be won before. Missing: the one before;
    /// empty: open from the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tribe: Option<String>,
}

fn is_false(b: &bool) -> bool {
    !b
}

fn is_zero<T: Default + PartialEq>(n: &T) -> bool {
    *n == T::default()
}

/// A value of a later version is as good as none.
fn known<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

/// The licence in a form the interface can put into words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Licence<'a> {
    /// A known licence by its short name.
    Named(&'a str),
    /// Nothing is said about it.
    NotStated,
    /// What the author wrote.
    Quoted(&'a str),
}

pub(crate) fn licence_of(text: &str) -> Licence<'_> {
    let text = text.trim();
    match text {
        "" | "not-stated" => Licence::NotStated,
        _ if text.len() <= 40 && !text.contains(' ') => Licence::Named(text),
        _ => Licence::Quoted(text),
    }
}

/// Who made it and where it is from: show all of it, in the size of the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Credits<'a> {
    /// Empty: say that the author is not known.
    pub authors: &'a [String],
    pub collected_by: Option<&'a str>,
    pub licence: Licence<'a>,
    /// For the button that opens the browser.
    pub page: Option<&'a str>,
    pub homepage: Option<&'a str>,
    pub source_code: Option<&'a str>,
}

impl Credits<'_> {
    /// The authors in one line, `None` if nobody knows them.
    pub fn names(&self) -> Option<String> {
        (!self.authors.is_empty()).then(|| self.authors.join(", "))
    }
}

impl Entry {
    /// `None` for a game this version cannot play.
    pub fn game_id(&self) -> Option<GameId> {
        game_of(&self.game)
    }

    /// Its page, checked: safe to hand to a browser.
    pub fn page(&self) -> Option<&str> {
        Some(self.page.as_str()).filter(|p| crate::address::is_page(p))
    }

    pub fn licence(&self) -> Licence<'_> {
        licence_of(&self.licence)
    }

    pub fn credits(&self) -> Credits<'_> {
        Credits {
            authors: &self.authors,
            collected_by: self.collected_by.as_deref(),
            licence: self.licence(),
            page: self.page(),
            homepage: self.homepage.as_deref().filter(|p| crate::address::is_page(p)),
            source_code: self.source_code.as_deref().filter(|p| crate::address::is_page(p)),
        }
    }

    /// Bytes to load.
    pub fn download_size(&self) -> u64 {
        let get = self.get.as_ref();
        get.map_or(0, |g| if g.files.is_empty() { g.bytes } else { g.files.iter().map(|f| f.bytes).sum() })
    }

    /// Bytes on the disk once installed, if they differ much from the download.
    pub fn unpacked_size(&self) -> Option<u64> {
        Some(self.get.as_ref()?.contents.as_ref()?.bytes)
    }

    /// The name of the folder for this version of the files.
    pub fn version_name(&self) -> String {
        let hash = || self.get.as_ref().map(|g| g.version_number());
        let named = self.version.as_deref().filter(|_| matches!(self.kind, Kind::Data | Kind::AddOn));
        let named = named.map(crate::names::safe).filter(|v| !v.is_empty());
        named.or_else(hash).unwrap_or_else(|| "1".into())
    }
}

impl Get {
    fn version_number(&self) -> String {
        if self.files.is_empty() {
            return short(&self.sha256);
        }
        use sha2::Digest;
        let mut hash = sha2::Sha256::new();
        for f in &self.files {
            hash.update(format!("{} {}\n", f.sha256, f.name));
        }
        short(&crate::facts::hex(&hash.finalize()))
    }
}

/// Enough of a hash to tell versions apart.
pub(crate) fn short(sha256: &str) -> String {
    sha256.chars().take(12).collect::<String>().to_lowercase()
}

impl Index {
    /// By id or one of its older ids.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        let exact = self.entries.iter().find(|e| e.id == id);
        exact.or_else(|| self.entries.iter().find(|e| e.same_as.iter().any(|s| s == id)))
    }

    pub fn source(&self, entry: &Entry) -> Option<&Source> {
        self.sources.get(&entry.source)
    }
}
