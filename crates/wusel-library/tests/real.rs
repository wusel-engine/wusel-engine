// SPDX-License-Identifier: GPL-3.0-or-later

//! With real files. Nothing here runs by itself:
//!
//! - `WUSEL_LIBRARY_ONLINE=<list for tests>`: loads ten maps of each source
//!   from the internet and looks for them with `wusel-catalog`.
//! - `WUSEL_LIBRARY_COLLECTIONS=1`: reads the indexes of the collections as
//!   the game does.
//! - `WUSEL_LIBRARY_PACK=<archive>`: installs Widelands' data as the built-in
//!   list describes it, from a server on this computer.
//! - `WUSEL_LIBRARY_ADD=<files>` (a list as in `PATH`): adds them as a player
//!   would.

use crate::common;
use common::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_catalog::{Language, MapList, Request};
use wusel_library::{Config, Library, State, Trust, facts, index};
use wusel_match::GameId;

fn variable(name: &str) -> Option<String> {
    let value = std::env::var(name).ok().filter(|v| !v.is_empty());
    if value.is_none() {
        eprintln!("skipped: {name} is not set");
    }
    value
}

fn wait(library: &Library, id: &str) -> State {
    let begin = Instant::now();
    loop {
        match library.state(id) {
            State::Waiting | State::Loading { .. } | State::Unpacking { .. } | State::Checking => {}
            state => return state,
        }
        assert!(begin.elapsed() < Duration::from_secs(300), "{id}: too slow");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What the catalogue finds in the folders of the library.
fn in_the_catalogue(library: &Library) -> Vec<wusel_catalog::MapEntry> {
    let request = Request { games: Some(Vec::new()), own_folders: library.map_folders(), ..Request::new(Language::English) };
    let mut list = MapList::start(request);
    list.wait();
    assert!(list.broken.is_empty(), "{:?}", list.broken);
    list.maps.iter().filter(|m| m.path().is_some()).cloned().collect()
}

#[test]
fn collections_as_they_are_today() {
    if variable("WUSEL_LIBRARY_COLLECTIONS").is_none() {
        return;
    }
    let folder = Folder::new();
    let mut config = Config::new(&folder.0);
    config.collections = wusel_library::collections::known();
    let library = start(config);
    library.refresh(false);
    until("the indexes", || !library.status().refreshing);
    assert_eq!(library.status().problem, None);
    let index = library.index();
    for source in wusel_library::collections::known() {
        let all: Vec<_> = index.entries.iter().filter(|e| e.source == source.key).collect();
        let count = |f: &dyn Fn(&wusel_library::Entry) -> bool| all.iter().filter(|e| f(e)).count();
        println!(
            "{}: {} maps, {} groups, {} scripted, {} by chance, {} for one player, {} with a name of their author",
            source.key,
            all.len(),
            all.iter().map(|e| &e.group).collect::<std::collections::BTreeSet<_>>().len(),
            count(&|e| e.scripted),
            count(&|e| !e.tags.is_empty()),
            count(&|e| e.single_player),
            count(&|e| !e.authors.is_empty()),
        );
        assert!(all.len() > 100 && all.iter().all(|e| !e.credits().names().unwrap_or_default().contains("Blue Byte")));
        assert!(all.iter().all(|e| e.get.is_none() && e.page.starts_with(&source.source.page)), "only pages, and only its own");
    }
}

#[test]
fn ten_maps_of_each_source() {
    let Some(path) = variable("WUSEL_LIBRARY_ONLINE") else { return };
    let folder = Folder::new();
    let mut config = Config::new(&folder.0);
    config.built_in = (std::fs::read(path).unwrap().into(), Vec::new().into());
    config.trust = Trust::Tests;
    let library = start(config);
    let index = library.index();
    let mut wanted = Vec::new();
    for source in ["s25maps", "su-s4", "su-s3"] {
        // the small ones, not to load more than needed
        let mut maps: Vec<_> = index.entries.iter().filter(|e| e.source == source && e.get.is_some() && e.missions.is_empty()).collect();
        maps.sort_by_key(|e| e.download_size());
        assert!(maps.len() >= 10, "{source}: {}", maps.len());
        wanted.extend(maps.into_iter().take(10).map(|e| e.id.clone()));
    }
    wanted.iter().for_each(|id| assert!(library.download(id)));
    for id in &wanted {
        assert_eq!(wait(&library, id), State::Installed, "{id}");
    }
    let installed = library.installed();
    let bytes: u64 = installed.iter().map(|i| i.bytes).sum();
    let listed = in_the_catalogue(&library);
    for i in installed.iter() {
        let path = i.path(&i.maps[0]);
        let e = listed.iter().find(|m| m.path() == Some(&path)).unwrap_or_else(|| panic!("{} is not listed", i.entry.id));
        println!("{:40} {:28} {}x{}, {} players", i.entry.id, i.entry.title.show(Language::English), e.width, e.height, e.players);
        assert_eq!((e.width, e.height), (i.entry.width, i.entry.height), "{}", i.entry.id);
    }
    println!("{} maps, {bytes} bytes, {} in the catalogue", installed.len(), listed.len());
    assert_eq!((installed.len(), listed.len()), (30, 30));
}

#[test]
fn widelands_data() {
    let Some(path) = variable("WUSEL_LIBRARY_PACK") else { return };
    let (server, folder) = (Server::start(), Folder::new());
    let built_in = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/built-in/index.json.gz")).unwrap();
    let (index, _) = index::read(&built_in, Trust::Published).unwrap();
    let entry = index.get("wl/official/widelands").unwrap();
    let mut value = serde_json::to_value(entry).unwrap();
    value["get"]["url"] = server.url("/widelands.zip").into();
    value["source"] = "site".into();
    server.put("/widelands.zip", Page { silent: true, ..Page::of(std::fs::read(path).unwrap()) });
    let mut config = config(&folder, &list(&server, 1, vec![value]));
    config.widelands_given = Vec::new();
    let library = start(config);
    let begin = Instant::now();
    assert!(library.download(&entry.id));
    assert_eq!(wait(&library, &entry.id), State::Installed);
    let data = library.widelands()[0].clone();
    println!("installed in {:?}: {}", begin.elapsed(), data.folder.display());
    let pack = library.installed()[0].clone();
    assert_eq!(pack.documents().len(), entry.documents.len() + 1, "all documents are there: {:?}", pack.documents());
    if let Some(keep) = variable("WUSEL_LIBRARY_KEEP") {
        std::fs::rename(&pack.folder, keep).unwrap();
    }
}

#[test]
fn added_by_hand() {
    let Some(files) = variable("WUSEL_LIBRARY_ADD") else { return };
    let folder = Folder::new();
    let mut config = Config::new(&folder.0);
    config.check = Arc::new(facts::read);
    let library = start(config);
    for path in std::env::split_paths(&files) {
        library.add_file(path.clone());
        let mut answer = None;
        until("the added file", || {
            answer = library.take_added();
            answer.is_some()
        });
        println!("{}: {:?}", path.display(), answer.unwrap().result);
    }
    for c in library.campaigns(Language::German, &GameId::ALL).iter().filter(|c| c.ready()) {
        println!("{} ({}): {} missions", c.id, c.title.show(Language::German), c.missions.len());
        for m in &c.missions {
            println!("  {} {} after {:?}, task: {:?}", m.id, m.title.show(Language::German), m.after, m.task.as_ref().map(|t| t.show(Language::German).chars().take(70).collect::<String>()));
        }
    }
}
