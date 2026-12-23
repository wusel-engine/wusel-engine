// SPDX-License-Identifier: GPL-3.0-or-later

//! The finished list that comes with the game, or another one named by
//! `WUSEL_LIBRARY_INDEX`: what must never be published is not in it.

use std::collections::{HashMap, HashSet};
use wusel_library::{Kind, Trust, index, sketch};

fn official() -> HashSet<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/library/official.txt")).unwrap();
    let lines: HashSet<String> = text.lines().filter_map(|l| l.strip_prefix("file ")).map(String::from).collect();
    assert!(lines.len() > 300, "the hashes of the official maps are missing");
    lines
}

#[test]
fn the_list_can_be_published() {
    let path = std::env::var("WUSEL_LIBRARY_INDEX").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/built-in/index.json.gz").into());
    let (index, left_out) = index::read(&std::fs::read(&path).unwrap(), Trust::Published).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    assert!(!index.entries.is_empty() && index.serial > 0 && index.not_for_publishing.is_none());

    let official = official();
    let mut ids = HashSet::new();
    let mut hashes: HashMap<&str, &str> = HashMap::new();
    for e in &index.entries {
        let id = e.id.as_str();
        // the reader left out doubles already; older ids count, too
        assert!(ids.insert(id) && e.same_as.iter().all(|old| ids.insert(old)), "{id}: twice");
        // who made it, or that nobody knows; under which terms; where it is
        assert!(!e.authors.is_empty() || e.authors_from == "unknown", "{id}: no word about its author");
        assert!(!e.licence.is_empty() && e.credits().page.is_some(), "{id}: licence or page is missing");
        assert!(index.source(e).is_some_and(|s| !s.name.is_empty()), "{id}: no source");
        for a in &e.authors {
            let a: String = a.to_lowercase().split_whitespace().collect();
            assert!(!a.contains("bluebyte") && !a.contains("ubisoft"), "{id}: an official map");
        }
        let all = e.known.iter().chain(e.get.as_ref().map(|g| &g.sha256)).map(String::as_str);
        for hash in all.filter(|h| !h.is_empty()) {
            assert!(!official.contains(hash), "{id}: an official map");
            let other = hashes.insert(hash, id);
            assert!(other.is_none_or(|o| o == id), "{id} and {other:?} are the same file");
        }
        if e.get.is_some() {
            assert!(e.permission.to_download(), "{id}: nobody allowed the download");
            assert!(e.licence != "not-stated" || e.permission == wusel_library::Permission::Yes, "{id}: which licence?");
        }
        if e.kind == Kind::Data {
            assert!(e.source_code.is_some() && e.version.is_some() && !e.documents.is_empty(), "{id}: what its licence asks for");
        }
        for m in e.missions.iter().filter_map(|m| m.map.as_deref()) {
            assert!(index.get(m).is_some(), "{id}: its map {m} is missing");
        }
    }
}

#[test]
fn every_sketch_can_be_drawn() {
    let read = |name: &str| std::fs::read(format!("{}/built-in/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (index, _) = index::read(&read("index.json.gz"), Trust::Published).unwrap();
    let data = read("sketches.json.gz");
    let pin = index.sketches.as_ref().unwrap();
    use sha2::Digest;
    assert_eq!(pin.sha256, wusel_library::facts::hex(&sha2::Sha256::digest(&data)), "the two files do not belong together");
    let sketches = sketch::read_all(&data).unwrap();
    // (the list that comes with the game has only free game data at the moment)
    for (id, text) in &sketches {
        assert!(index.get(id).is_some(), "{id}: no entry");
        let picture = sketch::Sketch::from_text(text).unwrap_or_else(|| panic!("{id}: broken")).picture(60, 40);
        assert!(picture.rgba.chunks(4).any(|p| p[3] == 255), "{id}: empty");
    }
}
