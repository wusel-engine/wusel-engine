// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the list. It is signed, but built from what others wrote, so
//! everything is checked again. One bad entry costs that entry only.

use crate::entry::{Entry, FORMAT, Get, Index, Kind, Pin, Preview, Source, Words};
use crate::error::{Error, Result};
use crate::{address, names};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;

/// Packed and unpacked size of the list, and entries in it.
pub const MAX_PACKED: u64 = 8 << 20;
const MAX_TEXT: u64 = 64 << 20;
const MAX_ENTRIES: usize = 50_000;

/// The largest file a map or campaign may have, packed or not.
pub const MAX_MAP: u64 = 32 << 20;
pub const MAX_ARCHIVE: u64 = 64 << 20;
/// The same for the data of a whole game.
pub const MAX_DATA: u64 = 1 << 30;
/// An add-on made of single files.
const MAX_FILES: usize = 500;

/// Lists that are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// What players get. Addresses count only with a permission.
    Published,
    /// Also lists marked "not for publishing", with all their addresses.
    Tests,
}

/// Reads the packed list; also returns what was left out and why.
pub fn read(packed: &[u8], trust: Trust) -> Result<(Index, Vec<String>)> {
    let broken = |e: &dyn std::fmt::Display| Error::BrokenList(e.to_string());
    if packed.len() as u64 > MAX_PACKED {
        return Err(Error::TooLarge);
    }
    let mut text = Vec::new();
    flate2::read::GzDecoder::new(packed).take(MAX_TEXT + 1).read_to_end(&mut text).map_err(|e| broken(&e))?;
    if text.len() as u64 > MAX_TEXT {
        return Err(Error::TooLarge);
    }
    let mut all: Map<String, Value> = serde_json::from_slice(&text).map_err(|e| broken(&e))?;
    drop(text);
    match all.get("format").and_then(Value::as_u64) {
        Some(f) if f > FORMAT as u64 => return Err(Error::NewerList),
        Some(1..) => {}
        _ => return Err(broken(&"no format")),
    }
    let mut take = |key: &str| all.remove(key).unwrap_or(Value::Null);
    let not_for_publishing = match take("not_for_publishing") {
        Value::Null => None,
        why => Some(why.as_str().unwrap_or("not for publishing").to_string()),
    };
    if not_for_publishing.is_some() && trust == Trust::Published {
        return Err(broken(&"it is not for publishing"));
    }
    let sources: BTreeMap<String, Source> = serde_json::from_value(take("sources")).map_err(|e| broken(&e))?;
    let sketches: Option<Pin> = serde_json::from_value(take("sketches")).unwrap_or_default();
    let serial = take("serial").as_u64().unwrap_or(0);
    let built = clean(take("built").as_str().unwrap_or_default(), 10);
    let Value::Array(list) = take("entries") else { return Err(broken(&"no entries")) };
    if list.len() > MAX_ENTRIES {
        return Err(Error::TooLarge);
    }

    let (mut entries, mut left_out) = (Vec::with_capacity(list.len()), Vec::new());
    let mut ids = HashSet::new();
    let free = not_for_publishing.is_some();
    for (i, value) in list.into_iter().enumerate() {
        let id = value.get("id").and_then(Value::as_str).unwrap_or("?").chars().take(100).collect::<String>();
        let entry = serde_json::from_value::<Entry>(value).map_err(|e| e.to_string());
        match entry.and_then(|e| check(e, &sources, free)) {
            Ok(e) if ids.insert(e.id.clone()) => entries.push(e),
            Ok(_) => left_out.push(format!("{id}: twice")),
            Err(why) => left_out.push(format!("{id} (number {i}): {why}")),
        }
    }
    Ok((Index { serial, built, not_for_publishing, sources, entries, sketches }, left_out))
}

/// Puts texts right and refuses what must not be used.
pub(crate) fn check(mut e: Entry, sources: &BTreeMap<String, Source>, all_addresses: bool) -> std::result::Result<Entry, String> {
    let parts: Vec<&str> = e.id.split('/').collect();
    if parts.len() != 3 || !parts.iter().all(|p| names::is_id_part(p)) || parts[0] != e.game || parts[1] == OWN {
        return Err("impossible id".into());
    }
    tidy(&mut e);
    if e.title.is_empty() {
        return Err("no title".into());
    }
    let source = sources.get(&e.source).ok_or("unknown source")?;
    if !address::is_page(&e.page) {
        return Err("no page".into());
    }
    e.also_at.retain(|p| address::is_page(&p.page));
    // a licence with a name, or somebody who said yes
    let said = !matches!(e.licence.as_str(), "" | "not-stated") || e.allowed_by.as_ref().is_some_and(|a| !a.by.is_empty() && !a.on.is_empty());
    if !all_addresses && !(e.permission.to_download() && said) {
        e.get = None;
    }
    if let Some(get) = &mut e.get {
        check_get(get, e.kind, &source.hosts)?;
    }
    let picture = |p: &Preview| address::allowed(&p.url, &source.hosts) && is_sha256(&p.sha256) && p.bytes <= MAX_PICTURE;
    e.preview = e.preview.take().filter(|p| p.from != "url" || picture(p));
    e.pictures.retain(|p| p.from == "url" && picture(p));
    e.pictures.truncate(20);
    e.known.retain(|h| is_sha256(h));
    e.documents.retain(|d| d.split('/').all(names::is_portable));
    if e.missions.len() > 200 {
        return Err("too many missions".into());
    }
    let mut seen = HashSet::new();
    if e.missions.iter().any(|m| m.id.is_empty() || m.id.len() > 40 || !seen.insert(&m.id)) {
        return Err("missions without an id of their own".into());
    }
    Ok(e)
}

pub(crate) const MAX_PICTURE: u64 = 8 << 20;

/// The part of an id for the player's own files.
pub const OWN: &str = "own";

fn check_get(get: &mut Get, kind: Kind, hosts: &[String]) -> std::result::Result<(), String> {
    if !address::allowed(&get.url, hosts) {
        return Err(format!("address not of its source: {}", get.url));
    }
    let most = match (kind, get.pack) {
        (Kind::Data, _) => MAX_DATA,
        (Kind::AddOn, _) => MAX_DATA / 4,
        (_, crate::entry::Pack::None) => MAX_MAP,
        (_, crate::entry::Pack::Zip) => MAX_ARCHIVE,
    };
    if get.files.is_empty() {
        if !is_sha256(&get.sha256) || get.bytes == 0 {
            return Err("size or hash is missing".into());
        }
    } else {
        let portable = |f: &crate::entry::GetFile| f.name.split('/').all(names::is_portable) && is_sha256(&f.sha256);
        if get.files.len() > MAX_FILES || !get.files.iter().all(portable) || !get.url.ends_with('/') {
            return Err("impossible files".into());
        }
    }
    let bytes = get.files.iter().try_fold(get.bytes, |sum, f| sum.checked_add(f.bytes));
    if bytes.is_none_or(|b| b > most) {
        return Err("too large".into());
    }
    let inside = |k: &crate::entry::Keep| k.to.trim_end_matches('/').split('/').all(names::is_portable);
    if !get.keep.iter().all(|k| inside(k) && k.from.ends_with('/') == k.to.ends_with('/') && !k.from.is_empty()) {
        return Err("impossible parts".into());
    }
    if get.contents.as_ref().is_some_and(|c| !is_sha256(&c.sha256) || c.files > 60_000 || c.bytes > 4 * MAX_DATA) {
        return Err("impossible contents".into());
    }
    if get.file.as_ref().is_some_and(|f| !f.split('/').all(names::is_portable)) {
        return Err("impossible file name".into());
    }
    get.sha256.make_ascii_lowercase();
    Ok(())
}

pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Texts of strangers go to the screen: no control characters, nothing that
/// turns the direction of writing around, no endless ones.
fn tidy(e: &mut Entry) {
    let words = |w: &mut Words, most: usize| w.0.values_mut().for_each(|t| *t = clean(t, most));
    words(&mut e.title, 120);
    words(&mut e.about, 2000);
    e.authors.truncate(30);
    e.authors.iter_mut().for_each(|a| *a = clean(a, 80));
    e.authors.retain(|a| !a.is_empty());
    e.collected_by = e.collected_by.take().map(|c| clean(&c, 120)).filter(|c| !c.is_empty());
    e.group = clean(&e.group, 120);
    e.licence = clean(&e.licence, 400);
    for m in &mut e.missions {
        words(&mut m.title, 120);
        words(&mut m.task, 4000);
        words(&mut m.story, 8000);
    }
}

pub(crate) fn clean(text: &str, most: usize) -> String {
    let bad = |c: char| c.is_control() && c != '\n' || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    text.chars().filter(|&c| !bad(c)).take(most).collect::<String>().trim().to_string()
}
