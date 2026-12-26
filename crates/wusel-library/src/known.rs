// SPDX-License-Identifier: GPL-3.0-or-later

//! What players can get elsewhere: graphics, maps, campaigns and add-ons made
//! by others. All of it stands in `library/known-sources.toml`, so that adding
//! something needs no code; the words at its top say how.

use crate::entry::{Licence, Permission, Words, licence_of};
use crate::unpack::safe_path;
use serde::Deserialize;
use std::sync::OnceLock;

/// What somebody gets there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    Pictures,
    Maps,
    Campaign,
    AddOns,
}

/// What to do to get it, in the words of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Open the page and load the file.
    Page,
    /// Look for a map there and load it.
    PageMap,
    /// The button "Code", then "Download ZIP".
    GithubZip,
    /// Put it into the game with its own installer.
    Installer,
    /// Unpack what is no archive we can open.
    Unpack,
    HandOver,
    OnePress,
    /// It is there already.
    Nothing,
}

/// The maps of a collection that a program may load: whoever published them on
/// their authors' behalf said so. Which ones, stands in `library/<id>.txt`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    /// The folder of one fixed state of the collection, the one that was checked.
    pub at: String,
    pub allowed_by: String,
    pub allowed_on: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    /// Never changes: files and progress of players refer to it.
    pub id: String,
    pub kind: Sort,
    /// `s1` … `s4`, `wl`.
    pub games: Vec<String>,
    /// As its makers write it.
    pub name: String,
    pub page: String,
    /// The site has no https.
    #[serde(default)]
    pub only_http: bool,
    /// Empty: nobody knows.
    #[serde(default)]
    pub people: Vec<String>,
    #[serde(default)]
    pub more_people: bool,
    pub licence: String,
    pub permission: Permission,
    /// Address of a list of its maps that its makers keep, with their hashes
    /// ([`crate::collections`]).
    #[serde(default)]
    pub index: Option<String>,
    /// Where the maps of that list may be loaded from.
    #[serde(default)]
    pub files: Option<Files>,
    /// Which source in the list of the library can be loaded with one press.
    #[serde(default)]
    pub one_press: Option<String>,
    #[serde(default)]
    pub built_in: bool,
    pub steps: Vec<Step>,
    pub about: Words,
    #[serde(default)]
    pub note: Words,
    #[serde(default)]
    pub languages: Vec<String>,

    // ---- how it is recognised ----
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub holds: Vec<String>,
    #[serde(default)]
    pub hashes: Vec<String>,
    #[serde(default)]
    pub leave_out: Vec<String>,
    /// The middle of ids in the list, besides its own id.
    #[serde(default)]
    pub parts: Vec<String>,

    // ---- campaigns ----
    #[serde(default)]
    pub maps: Vec<String>,
    /// The number of the first one in the names, if it is not 1.
    #[serde(default = "one")]
    pub first: u32,
    #[serde(default)]
    pub missions: usize,
    #[serde(default)]
    pub titles: Vec<String>,
    #[serde(default)]
    pub progress: Option<String>,
}

fn one() -> u32 {
    1
}

#[derive(Deserialize)]
struct List {
    source: Vec<Known>,
}

const TEXT: &str = include_str!("../library/known-sources.toml");

/// Reads such a list.
pub fn read(text: &str) -> Result<Vec<Known>, String> {
    toml::from_str::<List>(text).map(|l| l.source).map_err(|e| e.to_string())
}

/// All we know of, in the order of the file.
pub fn all() -> &'static [Known] {
    static ALL: OnceLock<Vec<Known>> = OnceLock::new();
    // (a test reads it, so a mistake never gets to players)
    ALL.get_or_init(|| read(TEXT).unwrap_or_else(|e| panic!("known-sources.toml: {e}")))
}

pub fn find(id: &str) -> Option<&'static Known> {
    all().iter().find(|k| k.id == id)
}

impl Known {
    /// The licence in a form the interface can put into words.
    pub fn licence(&self) -> Licence<'_> {
        licence_of(&self.licence)
    }

    /// Is this the middle of an id of something from here?
    pub fn owns(&self, part: &str) -> bool {
        self.id == part || self.parts.iter().any(|p| p == part)
    }

    /// The id of the campaign in the players' progress.
    pub fn progress_id(&self) -> String {
        self.progress.clone().unwrap_or_else(|| format!("{}/known/{}", self.games.first().map_or("s4", |g| g), self.id))
    }

    /// May the file with this path (below the pack) be seen?
    pub fn shows(&self, path: &str) -> bool {
        let path = safe_path(path);
        !path.split('/').any(|folder| self.leave_out.iter().any(|l| l == folder))
    }

    /// Which of the campaign's missions this is, from 1.
    pub fn mission(&self, path: &str) -> Option<u32> {
        let pattern = self.maps.iter().find(|p| path_fits(p, path))?;
        let (pattern, name) = (pattern.rsplit('/').next()?, safe_path(path));
        let at = pattern.find('?')?;
        // (what stands before the number has no `*`; a test looks at that)
        let digits = name.rsplit('/').next()?.get(at..)?;
        let digits = &digits[..digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len())];
        (digits.parse::<u32>().ok()? + 1).checked_sub(self.first).filter(|n| *n > 0)
    }
}

/// Which one a file is from, by what it is called, by its hash, or by what is
/// in it (paths with `/`).
pub fn recognise<'a>(name: &str, hash: Option<&str>, inside: impl Iterator<Item = &'a str> + Clone) -> Option<&'static Known> {
    let by_hash = |k: &&Known| hash.is_some_and(|h| k.hashes.iter().any(|x| x.eq_ignore_ascii_case(h)));
    let by_content = |k: &&Known| k.holds.iter().any(|p| inside.clone().any(|path| path_fits(p, path)));
    let name = crate::names::safe_file(name);
    let by_name = |k: &&Known| k.names.iter().any(|p| fits(p, &name));
    all().iter().find(by_hash).or_else(|| all().iter().find(by_content)).or_else(|| all().iter().find(by_name))
}

/// A pattern with `/` is about a path, from one of its folders on; one without
/// is about the name of the file. The path may be written in any way.
pub fn path_fits(pattern: &str, path: &str) -> bool {
    let path = safe_path(path);
    if !pattern.contains('/') {
        return fits(pattern, path.rsplit('/').next().unwrap_or(&path));
    }
    let starts = std::iter::once(0).chain(path.match_indices('/').map(|(i, _)| i + 1));
    starts.into_iter().any(|i| fits(pattern, &path[i..]))
}

/// `*` is anything, `?` one letter.
fn fits(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut i, mut j) = (0, 0);
    // where to go on if the last `*` has to take one letter more
    let mut back: Option<(usize, usize)> = None;
    while j < t.len() {
        if p.get(i) == Some(&'*') {
            back = Some((i + 1, j));
            i += 1;
        } else if p.get(i).is_some_and(|c| *c == '?' || *c == t[j]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some((after, from)) = back {
            (i, j) = (after, from + 1);
            back = Some((after, from + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        for (pattern, text, right) in [
            ("k01-al??-*.map", "k01-al01-die-piratenbrut.map", true),
            ("k01-al??-*.map", "k01-al1.map", false),
            ("*", "", true),
            ("a*b*c", "axxbyyc", true),
            ("a*b*c", "axxbyy", false),
            ("a?", "a", false),
            ("", "a", false),
            ("*winter*skin*", "s3-winter_skin.map", true),
        ] {
            assert_eq!(fits(pattern, text), right, "{pattern} {text}");
        }
        assert!(path_fits("k01-al??-*.map", "s4-maps-main/Maps/K01-AL01 - Die Piratenbrut.map"));
        assert!(path_fits("campaign_fanpaign/*/miss2??.wld", "RttR_Campaigns-master/Campaign_FANPaign/Basefiles/Data/MAPS/Miss200.wld"));
        assert!(!path_fits("campaign_fanpaign/*/miss2??.wld", "x/Campaign_2NDpaign/Basefiles/English/Data/Maps/Miss200.wld"));
        assert!(!path_fits("campaign_oktavianusreise/*/miss2??.wld", "Campaign_OktavianusReise/Basefiles/MAPS/MISS207_OLD.WLD"));
        // a long row of stars must not take for ever
        assert!(!fits(&"*a".repeat(40), &"b".repeat(4000)));
    }

    #[test]
    fn who_it_is_from() {
        let of = |name: &str, inside: &[&str]| recognise(name, None, inside.iter().copied()).map(|k| k.id.as_str());
        assert_eq!(of("s4-maps-main.zip", &[]), Some("su-s4"));
        assert_eq!(of("download.zip", &["s4-maps-main/Maps/#Global.json"]), Some("su-s4"));
        assert_eq!(of("Winter_Skin.map", &[]), Some("winter-skin"));
        assert_eq!(of("x", &["Plugins/HDPatch/paks/20/20-0.dds"]), Some("hd-patch"));
        assert_eq!(of("Meine Karte.map", &["a.map"]), None);
        let okta = "f01c6a08399e8965bf861be5eb5ff920c9974d61499c4d8622de5da65c254077";
        assert_eq!(recognise("x.zip", Some(okta), std::iter::empty()).map(|k| k.id.as_str()), Some("oktavianus-reise"));
        let rttr = find("rttr-campaigns").unwrap();
        assert!(!rttr.shows("RttR_Campaigns-master/NintendoDs/ExtractedMaps/x.swd") && !rttr.shows("Campaign_OriginalRoman/MISS200.WLD"));
        assert!(rttr.shows("RttR_Campaigns-master/ScriptedMaps/x.swd"));
    }
}
