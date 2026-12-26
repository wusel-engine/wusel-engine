// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of known sources, `library/known-sources.toml`. If something here
//! fails after you have added one: the message says what to change.

use std::collections::HashSet;
use wusel_library::entry::Licence;
use wusel_library::known::{Sort, Step, all};
use wusel_library::{facts, names};

const LANGUAGES: [&str; 7] = ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"];
/// Other people own these addresses today, or their owners asked for it.
const NEVER: [&str; 2] = ["siedler-welt.de", "siedler-portal.de"];

#[test]
fn every_entry_is_complete() {
    let mut ids = HashSet::new();
    let mut progress = HashSet::new();
    for k in all() {
        let id = &k.id;
        assert!(ids.insert(id.clone()), "{id} is there twice");
        assert_eq!(names::safe(id), *id, "{id}: small letters, digits and `-`");
        assert!(!k.name.trim().is_empty() && !k.games.is_empty(), "{id} has no name or no game");
        assert!(k.games.iter().all(|g| facts::game_of(g).is_some()), "{id}: {:?}", k.games);
        for words in [&k.about, &k.note].into_iter().filter(|w| !w.0.is_empty()) {
            assert_eq!(words.0.keys().map(String::as_str).collect::<HashSet<_>>(), HashSet::from(LANGUAGES), "{id}: words in all languages");
            assert!(words.0.values().all(|t| (10..=400).contains(&t.chars().count())), "{id}: one or two sentences");
        }
        assert!(!k.about.is_empty(), "{id}: say what it is");
        assert!(!k.licence.is_empty(), "{id}: `not-stated` if nobody says it");
        if k.kind == Sort::Campaign {
            assert!(progress.insert(k.progress_id()), "{id}: two campaigns with the same progress");
            assert!(k.titles.is_empty() || k.titles.len() == k.missions, "{id}: {} titles", k.titles.len());
            for p in &k.maps {
                let name = p.rsplit('/').next().unwrap();
                assert!(name.contains("??") && !name.split("??").next().unwrap().contains('*'), "{id}: `??` is the number, with no `*` before it");
            }
        } else {
            assert!(k.maps.is_empty() && k.titles.is_empty() && k.missions == 0, "{id} is no campaign");
        }
        for p in k.names.iter().chain(&k.holds).chain(&k.maps) {
            assert_eq!(*p, p.to_lowercase(), "{id}: patterns are lower case");
        }
        assert!(k.hashes.iter().all(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())), "{id}: a SHA-256 has 64 digits");
    }
    assert!(ids.len() >= 40);
}

#[test]
fn we_link_and_load_nothing_without_a_licence() {
    for k in all() {
        let id = &k.id;
        let start = if k.only_http { "http://" } else { "https://" };
        assert!(k.page.starts_with(start) && wusel_library::address::is_page(&k.page), "{id}: {}", k.page);
        let page = k.page.to_lowercase();
        assert!(NEVER.iter().all(|n| !page.contains(n)), "{id}: we do not link there");
        // a page to look at, never the file itself
        let last = page.split(['?', '#']).next().unwrap().rsplit('/').next().unwrap();
        assert!([".zip", ".rar", ".7z", ".exe", ".map"].iter().all(|e| !last.ends_with(e)), "{id}: link to the page and not to the file");
        assert!(!page.contains("/download/") && !page.contains("/archive/refs/"), "{id}: link to the page and not to the file");

        let allowed = k.permission.to_download();
        assert!(!allowed || matches!(k.licence(), Licence::Named(_)) || k.permission == wusel_library::Permission::Yes, "{id}: a licence that allows it has a name");
        assert!(k.one_press.is_none() || allowed, "{id}: only what is allowed is loaded with one press");
        assert_eq!(k.steps.contains(&Step::OnePress), k.one_press.is_some(), "{id}: `one_press` and its step belong together");
        // (a list to look for maps in; loading them is something else)
        assert!(k.index.as_ref().is_none_or(|i| i.ends_with(".json") && k.kind == Sort::Maps && k.games.len() == 1), "{id}: a list of maps for one game");
        // files only of a collection with a list, from its own project, and somebody said yes on a day
        assert!(k.files.as_ref().is_none_or(|f| k.index.is_some() && f.at.ends_with('/') && !f.allowed_by.is_empty() && f.allowed_on.len() == 10), "{id}: who allowed it, and when?");
        assert_eq!(k.steps.contains(&Step::Nothing), k.built_in, "{id}: `built_in` and its step belong together");
        assert!(k.one_press.is_some() || k.built_in || k.steps.last() == Some(&Step::HandOver), "{id}: the last step is to hand it over");
    }
}

#[test]
fn a_broken_list_says_where() {
    let why = wusel_library::known::read("[[source]]\nid = \"x\"\nnmae = \"y\"\n").unwrap_err();
    assert!(why.contains("nmae") || why.contains("line"), "{why}");
}
