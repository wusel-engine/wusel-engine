// SPDX-License-Identifier: GPL-3.0-or-later

//! Collections of maps that others keep, with an index of their own: a file
//! with name, place and SHA-256 of every map. It is read from where they keep
//! it, when the player opens the page, so that one can look for a map and see
//! which are here already. Nothing of it comes with the game.
//!
//! The maps themselves the player gets on their pages, unless whoever published
//! them on their authors' behalf said that a program may load them ([`Files`]).
//! Then those that were checked are loaded from the collection itself, from the
//! very state that was checked. A map that has come since, or has changed, has
//! no address before somebody checked it: `library/collection.py`.

use crate::entry::{Allowed, Entry, Get, Kind, Permission, Source, Words};
use crate::error::{Error, Result};
use crate::facts::hex;
use crate::http::{Client, Request};
use crate::index::{self, is_sha256};
use crate::update::{PAUSE, now, replace};
use crate::{address, known, names};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

/// One of them: its index is one list with an object for every map.
#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    /// Id of the known source. Also the key in [`crate::Index::sources`], the
    /// middle part of the ids, and the name of our copy of the index.
    pub key: String,
    /// `s3`, `s4`.
    pub game: String,
    pub source: Source,
    /// Address of the index.
    pub index: String,
    pub files: Option<Files>,
}

/// The maps of a collection that may be loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct Files {
    /// The folder of the state that was checked; ends with `/`.
    pub at: String,
    pub allowed: Allowed,
    /// [`Files::key`] of each, and its size.
    pub checked: Arc<HashMap<String, u64>>,
}

impl Files {
    /// Of the file with this hash at this place (as in an address).
    pub fn key(path: &str, sha256: &str) -> String {
        hex(&Sha256::digest(format!("{path} {}", sha256.to_ascii_lowercase())))
    }

    /// Lines with key and size.
    fn list(text: &str) -> HashMap<String, u64> {
        let of = |l: &str| l.split_once(' ').and_then(|(key, bytes)| Some((key.to_string(), bytes.parse().ok()?)));
        text.lines().filter(|l| !l.starts_with('#')).filter_map(of).collect()
    }

    fn get(&self, path: &str, sha256: &str) -> Option<Get> {
        let bytes = *self.checked.get(&Self::key(path, sha256))?;
        Some(Get { url: format!("{}{path}", self.at), bytes, sha256: sha256.to_ascii_lowercase(), ..Get::default() })
    }
}

/// What was checked, by the id of its source.
const CHECKED: [(&str, &str); 1] = [("su-s4", include_str!("../library/su-s4.txt"))];

/// The index alone, unpacked.
const MAX_INDEX: u64 = 16 << 20;
const MAX_MAPS: usize = 20_000;

/// Tags of the entries, for a filter.
pub const RANDOM: &str = "random";

/// The known sources that have such an index.
pub fn known() -> Vec<Collection> {
    let of = |k: &known::Known| {
        let index = k.index.clone()?;
        let host = index.strip_prefix("https://")?.split('/').next()?.to_string();
        let source = Source { name: k.name.clone(), page: k.page.clone(), hosts: vec![host], ..Source::default() };
        let files = k.files.as_ref().and_then(|f| {
            let list = CHECKED.iter().find(|c| c.0 == k.id)?.1;
            let allowed = Allowed { by: f.allowed_by.clone(), on: f.allowed_on.clone() };
            Some(Files { at: f.at.clone(), allowed, checked: Arc::new(Files::list(list)) })
        });
        Some(Collection { key: k.id.clone(), game: k.games.first()?.clone(), source, index, files })
    };
    known::all().iter().filter_map(of).collect()
}

/// What the indexes say about a map; the two we know have most names in common.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    #[serde(alias = "mapname")]
    name: String,
    #[serde(rename = "mapfolder")]
    folder: String,
    #[serde(rename = "mapgroup")]
    group: String,
    author: String,
    #[serde(rename = "created_at")]
    created: String,
    map_size: u32,
    max_players: u32,
    /// For the way to its page, and its place in the collection.
    #[serde(rename = "map_url")]
    map: String,
    #[serde(rename = "map_sha256")]
    sha256: String,
}

/// Reads an index; also returns what was left out and why.
pub fn read(c: &Collection, data: &[u8]) -> Result<(Vec<Entry>, Vec<String>)> {
    let lines: Vec<Value> = serde_json::from_slice(data).map_err(|e| Error::BrokenList(e.to_string()))?;
    if lines.len() > MAX_MAPS {
        return Err(Error::TooLarge);
    }
    let sources = [(c.key.clone(), c.source.clone())].into();
    let (mut out, mut left_out) = (Vec::with_capacity(lines.len()), Vec::new());
    for (n, line) in lines.into_iter().enumerate() {
        let made = serde_json::from_value::<Line>(line).map_err(|e| e.to_string());
        let name = made.as_ref().map_or_else(|_| n.to_string(), |l| index::clean(&l.name, 100));
        match made.and_then(|l| entry(c, &l)).and_then(|e| index::check(e, &sources, false)) {
            Ok(e) => out.push(e),
            Err(why) => left_out.push(format!("{name}: {why}")),
        }
    }
    distinct(&mut out);
    Ok((out, left_out))
}

fn entry(c: &Collection, l: &Line) -> std::result::Result<Entry, String> {
    if !is_sha256(&l.sha256) {
        return Err("no hash".into());
    }
    if by_the_makers(l) {
        return Err("it belongs to the game itself".into());
    }
    let (group, by) = group_and_collector(&l.group);
    let name = match names::safe(&l.name).replace('.', "-") {
        n if names::is_id_part(&n) => n,
        _ => format!("map-{}", crate::entry::short(&l.sha256)),
    };
    let upper = l.group.to_uppercase();
    let has = |word: &str| upper.contains(word);
    let random = has("RANDOM") && has("MIRRORED");
    let place = place_of(&c.source.page, &escaped(&l.map));
    let get = c.files.as_ref().zip(place.as_ref()).and_then(|(f, p)| f.get(&p.path, &l.sha256));
    Ok(Entry {
        id: format!("{}/{}/{name}", c.game, c.key),
        game: c.game.clone(),
        kind: Kind::Map,
        title: Words::name(l.name.trim()),
        authors: Some(l.author.trim()).filter(|a| !a.is_empty()).map(String::from).into_iter().collect(),
        authors_from: "page".into(),
        collected_by: by,
        group,
        licence: "not-stated".into(),
        permission: if get.is_some() { Permission::Yes } else { Permission::Open },
        allowed_by: c.files.as_ref().filter(|_| get.is_some()).map(|f| f.allowed.clone()),
        players: l.max_players.min(255) as u8,
        single_player: l.folder.eq_ignore_ascii_case("singleplayer"),
        width: l.map_size,
        height: l.map_size,
        date: date(&l.created),
        scripted: has("SCRIPTED"),
        tags: random.then(|| RANDOM.to_string()).into_iter().collect(),
        source: c.key.clone(),
        page: place.and_then(|p| p.page()).unwrap_or_else(|| c.source.page.clone()),
        get,
        known: vec![l.sha256.to_ascii_lowercase()],
        ..Entry::default()
    })
}

/// Two maps whose names differ only in what an id cannot say: both get a part of
/// their hash, so that the order in the index does not matter.
fn distinct(entries: &mut Vec<Entry>) {
    let mut count: HashMap<String, usize> = HashMap::new();
    entries.iter().for_each(|e| *count.entry(e.id.clone()).or_default() += 1);
    for e in entries.iter_mut().filter(|e| count[&e.id] > 1) {
        let hash = e.known.first().map(|h| crate::entry::short(h)).unwrap_or_default();
        e.id = format!("{}-{hash}", e.id);
    }
    // the very same line twice
    let mut seen = HashSet::new();
    entries.retain(|e| seen.insert(e.id.clone()));
}

/// Addresses with blanks and letters as people write them.
fn escaped(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for b in url.trim().bytes() {
        if b.is_ascii_graphic() && !b"\"'<>\\`^{|}#".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A file in the collection's own project on GitHub.
struct Its {
    /// `https://github.com/<who>/<what>`
    project: String,
    branch: String,
    path: String,
}

impl Its {
    /// Where a person sees the map.
    fn page(&self) -> Option<String> {
        Some(format!("{}/blob/{}/{}", self.project, self.branch, self.path)).filter(|p| address::is_page(p))
    }
}

/// `None`: it is somewhere else.
fn place_of(project: &str, url: &str) -> Option<Its> {
    let of = |text: &str, before: &str| text.strip_prefix(before).and_then(|t| t.split_once('/')).map(|(a, b)| (a.to_string(), b.to_string()));
    let (who, what) = of(project, "https://github.com/")?;
    let (from, rest) = of(url, "https://raw.githubusercontent.com/")?;
    let (from_what, rest) = of(&rest, "")?;
    let (branch, path) = of(&rest, "")?;
    let same = who.eq_ignore_ascii_case(&from) && what.trim_end_matches('/').eq_ignore_ascii_case(&from_what);
    same.then(|| Its { project: format!("https://github.com/{from}/{from_what}"), branch, path })
}

/// `NAME OF THE GROUP (Scripted) (by somebody)`: the name, and who put it together.
fn group_and_collector(text: &str) -> (String, Option<String>) {
    let text = index::clean(text, 120);
    let found = text.strip_suffix(')').and_then(|t| t.rsplit_once("(by "));
    match found {
        Some((name, by)) if !name.trim().is_empty() => (name.trim().to_string(), Some(by.trim().to_string())),
        _ => (text, None),
    }
}

/// `26.04.2024` as `2024-04-26`.
fn date(text: &str) -> Option<String> {
    let numbers: Vec<u32> = text.trim().split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let [d, m, y] = numbers[..] else { return None };
    ((1..=31).contains(&d) && (1..=12).contains(&m) && (1990..=2200).contains(&y)).then(|| format!("{y}-{m:02}-{d:02}"))
}

// ---- maps of the games themselves ----

/// Hashes of the maps that came with the games, and of their names with their sizes.
static OFFICIAL: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| include_str!("../library/official.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect());

/// Those are bought with the game and never offered here.
fn by_the_makers(l: &Line) -> bool {
    let author: String = l.author.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect();
    // packs begin the names of their maps with their own sign: `B02-`
    let sign = l.name.split_once('-').filter(|(s, _)| {
        let digits = s.trim_start_matches(|c: char| c.is_ascii_uppercase());
        digits.len() < s.len() && digits.bytes().all(|b| b.is_ascii_digit())
    });
    // their maps for one player, worked over by somebody: still theirs. (What players call a remaster
    // of a map of their own stands in other groups.)
    let group = l.group.to_uppercase();
    let reworked = group.contains("REMASTERED") && group.contains("SINGLEPLAYER");
    reworked
        || ["bluebyte", "ubisoft"].iter().any(|m| author.contains(m))
        || OFFICIAL.contains(format!("file {}", l.sha256.to_ascii_lowercase()).as_str())
        || [Some(l.name.as_str()), sign.map(|s| s.1)].into_iter().flatten().any(|n| OFFICIAL.contains(name_line(n, l.map_size).as_str()))
}

/// As `names_line` in `library/build.py`: letters and digits only, without
/// "for how many players".
fn name_line(title: &str, size: u32) -> String {
    let title = title.to_lowercase();
    let words = title.split(|c: char| !c.is_alphanumeric());
    let players = |w: &&str| w.strip_suffix("er").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let name: String = words.filter(|w| !players(w)).collect();
    format!("name {}", hex(&Sha256::digest(format!("{name} {size} {size}"))))
}

// ---- our copy of an index ----

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// The address the copy is from.
    url: String,
    tag: Option<String>,
    checked: u64,
}

pub(crate) struct Copies {
    pub folder: PathBuf,
}

impl Copies {
    fn paths(&self, c: &Collection) -> (PathBuf, PathBuf) {
        let of = |ending: &str| self.folder.join(format!("{}.{ending}", names::safe(&c.key)));
        (of("json"), of("state.json"))
    }

    fn state(&self, c: &Collection) -> State {
        let text = std::fs::read(self.paths(c).1).ok();
        text.and_then(|t| serde_json::from_slice(&t).ok()).filter(|s: &State| s.url == c.index).unwrap_or_default()
    }

    /// The index as it was loaded the last time, and when that was.
    pub fn open(&self, c: &Collection) -> Option<(Vec<Entry>, u64)> {
        let state = self.state(c);
        let data = std::fs::read(self.paths(c).0).ok().filter(|_| state.checked > 0)?;
        match read(c, &data) {
            Ok((entries, _)) => Some((entries, state.checked)),
            Err(e) => {
                log::warn!("the copy of {}: {e}", c.index);
                // load it anew
                _ = std::fs::remove_file(self.paths(c).1);
                None
            }
        }
    }

    /// Asks for a newer index if a day has passed, or `at_once`. `None`:
    /// nothing new.
    pub fn refresh(&self, client: &Client, c: &Collection, at_once: bool) -> Result<Option<Vec<Entry>>> {
        let (path, state_path) = self.paths(c);
        let state = self.state(c);
        let have = path.exists() && state.checked > 0;
        let clock = now();
        // a date in the future is a clock that was wrong
        if have && !at_once && state.checked <= clock && clock - state.checked < PAUSE {
            return Ok(None);
        }
        let unless = state.tag.as_deref().filter(|_| have);
        let found = client.small(Request { url: &c.index, hosts: &c.source.hosts, unless, from: None }, MAX_INDEX)?;
        let save = |tag: Option<String>| {
            let state = State { url: c.index.clone(), tag, checked: clock };
            replace(&state_path, &serde_json::to_vec(&state).unwrap_or_default())
        };
        let Some((data, tag)) = found else {
            save(state.tag.clone())?;
            return Ok(None);
        };
        let (entries, left_out) = read(c, &data)?;
        log::info!("{}: {} maps, {} left out", c.index, entries.len(), left_out.len());
        left_out.iter().take(5).for_each(|l| log::debug!("left out of the list: {l}"));
        replace(&path, &data)?;
        save(tag)?;
        Ok(Some(entries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HOST: &str = "https://raw.githubusercontent.com/somebody/maps/main";

    fn collection() -> Collection {
        let hosts = vec!["raw.githubusercontent.com".to_string()];
        let source = Source { name: "maps".into(), page: "https://github.com/somebody/maps".into(), hosts, ..Source::default() };
        Collection { key: "test".into(), game: "s4".into(), source, index: format!("{HOST}/index.json"), files: None }
    }

    fn sha(n: u8) -> String {
        hex(&[n; 32])
    }

    fn of(lines: Value) -> (Vec<Entry>, Vec<String>) {
        read(&collection(), lines.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn both_kinds_of_index() {
        let (all, left_out) = of(json!([
            {"map": "B01-Two Rivers-4er.map", "mapname": "B01-Two Rivers-4er", "mapfolder": "User", "mapgroup": "PACK 1 (Scripted) (by somebody)",
             "map_url": format!("{HOST}/Maps/B01-Two Rivers-4er.map"), "preview_url": format!("{HOST}/Maps/Previews/Zwölf.png"),
             "mapSize": 640, "defaultGoods": 3, "maxPlayers": 4, "map_sha256": sha(1)},
            {"name": "Zwölf", "author": " mapper ", "created_at": "26.04.2024", "mapSize": 768, "mapType": 0, "maxPlayers": 12,
             "map_url": format!("{HOST}/Zwölf/Zwölf.map"), "preview_url": format!("{HOST}/Zwölf/preview.png"), "map_sha256": sha(2)},
            {"mapname": "R-1", "mapfolder": "Singleplayer", "mapgroup": "RANDOM MIRRORED MAPS 6er", "map_url": format!("{HOST}/r.map"), "map_sha256": sha(3)},
        ]));
        assert_eq!((all.len(), left_out.len()), (3, 0), "{left_out:?}");
        let a = &all[0];
        assert_eq!((a.id.as_str(), a.players, a.width, a.scripted), ("s4/test/b01-two-rivers-4er", 4, 640, true));
        assert_eq!((a.group.as_str(), a.collected_by.as_deref()), ("PACK 1 (Scripted)", Some("somebody")));
        assert_eq!((a.page.as_str(), &a.known), ("https://github.com/somebody/maps/blob/main/Maps/B01-Two%20Rivers-4er.map", &vec![sha(1)]));
        let b = &all[1];
        assert_eq!((b.id.as_str(), b.authors.as_slice(), b.date.as_deref()), ("s4/test/zwolf", &["mapper".to_string()][..], Some("2024-04-26")));
        assert!(all[2].single_player && all[2].tags == [RANDOM] && !all[2].scripted);
        // only the pages: nobody has said that a program may load the files
        assert!(all.iter().all(|e| e.get.is_none() && e.preview.is_none() && !e.permission.to_download()));
    }

    /// Without a yes there is never an address, and with one only for what was checked.
    #[test]
    fn an_address_needs_a_yes_and_a_check() {
        let line = |name: &str, n: u8| json!({"name": name, "map_url": format!("{HOST}/Maps/{name}.map"), "map_sha256": sha(n).to_uppercase()});
        let text = json!([line("Two Rivers", 1), line("changed", 2), line("moved", 3), line("new", 4)]).to_string();
        let mut c = collection();
        assert!(read(&c, text.as_bytes()).unwrap().0.iter().all(|e| e.get.is_none() && e.allowed_by.is_none()));
        let list = [("Maps/Two%20Rivers.map", 1, 700), ("Maps/changed.map", 9, 700), ("Maps/old/moved.map", 3, 700)];
        let checked = list.map(|(path, n, bytes)| (Files::key(path, &sha(n)), bytes)).into();
        let allowed = Allowed { by: "its publisher".into(), on: "2026-12-26".into() };
        let at = "https://raw.githubusercontent.com/somebody/maps/0123abc/".to_string();
        c.files = Some(Files { at, allowed: allowed.clone(), checked: Arc::new(checked) });
        let all = read(&c, text.as_bytes()).unwrap().0;
        let get = all[0].get.as_ref().unwrap();
        assert_eq!(get.url, "https://raw.githubusercontent.com/somebody/maps/0123abc/Maps/Two%20Rivers.map");
        assert_eq!((get.bytes, get.sha256.as_str(), all[0].permission), (700, sha(1).as_str(), Permission::Yes));
        assert_eq!(all[0].allowed_by.as_ref(), Some(&allowed));
        assert!(all[1..].iter().all(|e| e.get.is_none() && e.allowed_by.is_none() && !e.permission.to_download()));
        // a yes says who and when
        for (by, on) in [("", "2026-12-26"), ("its publisher", "")] {
            c.files.as_mut().unwrap().allowed = Allowed { by: by.into(), on: on.into() };
            assert!(read(&c, text.as_bytes()).unwrap().0.iter().all(|e| e.get.is_none()), "{by}, {on}");
        }
    }

    #[test]
    fn what_was_checked() {
        for k in known() {
            let Some(files) = k.files else {
                assert_ne!(k.key, "su-s4", "its publisher said yes");
                continue;
            };
            // the maps for III: nobody was asked
            assert_eq!(k.key, "su-s4");
            // one fixed state of the project itself
            let commit = files.at.strip_prefix("https://raw.githubusercontent.com/settlers-united/s4-maps/").and_then(|c| c.strip_suffix('/')).unwrap();
            assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "{commit}");
            assert!(files.checked.len() > 1000 && files.checked.iter().all(|(key, bytes)| is_sha256(key) && (1..=index::MAX_MAP).contains(bytes)));
        }
        let lines = CHECKED.map(|(_, text)| text.lines().filter(|l| !l.starts_with('#')).count());
        assert_eq!(lines, CHECKED.map(|(_, text)| Files::list(text).len()), "a broken line, or one twice");
    }

    #[test]
    fn a_bad_line_costs_only_itself() {
        let good = |name: &str, n: u8| json!({"name": name, "map_url": format!("{HOST}/{n}.map"), "map_sha256": sha(n)});
        let (all, left_out) = of(json!([
            good("a.b", 1), good("a-b", 2), good("a-b", 2), good("...", 3), good("alone", 4), 7,
            {"name": "no hash", "map_url": format!("{HOST}/x.map")},
            {"name": "elsewhere", "map_url": "https://example.org/x.map", "map_sha256": sha(5)},
            {"name": "no address", "map_sha256": sha(6).to_uppercase()},
        ]));
        let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
        let (a, b) = (format!("s4/test/a-b-{}", &sha(1)[..12]), format!("s4/test/a-b-{}", &sha(2)[..12]));
        let three = format!("s4/test/map-{}", &sha(3)[..12]);
        assert_eq!(ids, [a.as_str(), &b, &three, "s4/test/alone", "s4/test/elsewhere", "s4/test/no-address"]);
        // a map that is somewhere else is found from the page of the collection
        assert!(all[4..].iter().all(|e| e.page == "https://github.com/somebody/maps"));
        assert_eq!(all[5].known, [sha(6)]);
        assert_eq!(left_out.len(), 2, "{left_out:?}");
        assert!(read(&collection(), b"{}").is_err() && read(&collection(), b"[").is_err());
    }

    #[test]
    fn never_the_maps_of_the_games() {
        let official = OFFICIAL.iter().find_map(|l| l.strip_prefix("file ")).unwrap();
        let line = |author: &str, sha: &str| json!([{"name": "x", "author": author, "map_url": format!("{HOST}/x.map"), "map_sha256": sha}]);
        assert_eq!(of(line("somebody", &sha(1))).0.len(), 1);
        for (author, hash) in [("Blue Byte", sha(1)), ("BlueByte GmbH", sha(1)), ("", official.to_uppercase())] {
            assert_eq!(of(line(author, &hash)).0.len(), 0, "{author} {hash}");
        }
        // worked over by somebody they are left out too, but not a player's new version of an own map
        let of_group = |name: &str, group: &str| {
            of(json!([{"mapname": name, "mapgroup": group, "map_url": format!("{HOST}/x.map"), "map_sha256": sha(1)}])).0.len()
        };
        assert_eq!(of_group("RM-Some-Remastered", "Remastered Singleplayer Maps"), 0);
        assert_eq!(of_group("B01-Some-Remastered-8er", "SOME MAP PACK 1 (by somebody)"), 1);
        // the same words as in `library/build.py`
        let by_hand = |name: &str| format!("name {}", hex(&Sha256::digest(name)));
        assert_eq!(name_line("Issos Brawl_4er", 512), by_hand("issosbrawl 512 512"));
        assert_eq!(name_line("Killer-8er", 640), by_hand("killer 640 640"));
    }

    #[test]
    fn dates() {
        assert_eq!(date("5.1.2021").as_deref(), Some("2021-01-05"));
        for bad in ["", "2021", "32.1.2021", "1.13.2021", "1.1.21", "a.b.c"] {
            assert_eq!(date(bad), None, "{bad}");
        }
    }
}
