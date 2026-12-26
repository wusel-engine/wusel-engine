// SPDX-License-Identifier: GPL-3.0-or-later

//! A collection with an index of its own: looking for a map in it, and seeing
//! which of its maps are here already.

use crate::common;
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;
use wusel_library::collections::{self, Collection, Files};
use wusel_library::entry::Allowed;
use wusel_library::{Error, Library, Order, Preview, State};
use wusel_match::GameId;

const INDEX: &str = "/maps/index.json";

/// The one for Settlers IV, with an index on this computer.
fn collection(server: &Server) -> Collection {
    let mut c = collections::known().into_iter().find(|c| c.game == "s4").unwrap();
    (c.index, c.source.hosts) = (server.url(INDEX), server.hosts());
    c
}

fn library(server: &Server, folder: &Folder) -> Library {
    let mut config = config(folder, &list(server, 1, vec![]));
    config.collections = vec![collection(server)];
    start(config)
}

fn line(name: &str, data: &[u8]) -> Value {
    json!({
        "mapname": name, "map": format!("{name}.map"), "mapfolder": "User", "mapgroup": "A PACK (by somebody)", "mapSize": 64, "maxPlayers": 4,
        "map_url": format!("https://raw.githubusercontent.com/settlers-united/s4-maps/main/Maps/{name}.map"), "map_sha256": sha256(data),
    })
}

fn publish(server: &Server, lines: &[Value], tag: &str) {
    server.put(INDEX, Page::of(json!(lines).to_string()).header("ETag", tag));
}

fn refresh(library: &Library, at_once: bool) {
    library.refresh(at_once);
    until("the answer", || !library.status().refreshing);
}

#[test]
fn from_its_own_address_and_only_when_wanted() {
    let (server, folder) = (Server::start(), Folder::new());
    let data = map("s4", "Two Rivers", 64);
    publish(&server, &[line("Two Rivers", &data), line("Other", b"x")], "\"1\"");
    let first = library(&server, &folder);
    assert!(first.index().entries.is_empty() && server.asked().is_empty(), "nothing is loaded before somebody opens the page");

    refresh(&first, false);
    let index = first.index();
    assert_eq!((index.entries.len(), first.status().problem), (2, None));
    let e = index.get("s4/su-s4/two-rivers").unwrap();
    assert_eq!((e.group.as_str(), e.collected_by.as_deref()), ("A PACK", Some("somebody")));
    assert_eq!(e.page, "https://github.com/settlers-united/s4-maps/blob/main/Maps/Two%20Rivers.map");
    assert_eq!(index.source(e).unwrap().page, "https://github.com/settlers-united/s4-maps");
    assert_eq!(server.asked().len(), 1, "the index and nothing else");

    // only its page: neither the map nor a picture of it is loaded
    assert_eq!(first.state(&e.id), State::OnlyOnPage);
    assert!(!first.download(&e.id) && !first.has_preview(&e.id));
    assert!(matches!(first.preview(&e.id, 4, 4), Preview::Missing));
    assert!(server.asked().is_empty());

    // the next start has it without a question, and asks once a day
    drop(first);
    let second = library(&server, &folder);
    assert_eq!(second.index().entries.len(), 2);
    refresh(&second, false);
    assert!(server.asked().is_empty());
    // the button asks at once; the site says that nothing is new
    refresh(&second, true);
    let asked = server.asked();
    assert_eq!((asked.len(), asked[0].headers.get("if-none-match").map(String::as_str)), (1, Some("\"1\"")));
    // nobody has this game, or wants the maps of others: it is as if there were none
    second.collect_for(vec![GameId::S3]);
    refresh(&second, true);
    assert!(second.index().entries.is_empty() && server.asked().is_empty());
    second.collect_for(vec![GameId::S3, GameId::S4]);
    assert_eq!(second.index().entries.len(), 2);
}

#[test]
fn what_goes_wrong_is_said_and_costs_nothing() {
    let (server, folder) = (Server::start(), Folder::new());
    let library = library(&server, &folder);
    server.put(INDEX, Page::status(429).header("Retry-After", "30"));
    refresh(&library, false);
    assert!(matches!(library.status().problem, Some(Error::Later { seconds: Some(30), .. })));
    publish(&server, &[line("One", b"1"), line("Two", b"2")], "\"1\"");
    refresh(&library, false);
    assert_eq!((library.index().entries.len(), library.status().problem), (2, None));
    // a broken index never replaces a good one
    server.put(INDEX, Page::of("[{"));
    refresh(&library, true);
    assert!(matches!(library.status().problem, Some(Error::BrokenList(_))));
    assert_eq!(library.index().entries.len(), 2);
}

#[test]
fn the_same_file_under_another_name() {
    let (server, folder) = (Server::start(), Folder::new());
    let data = map("s4", "Two Rivers", 64);
    publish(&server, &[line("Two Rivers", &data), line("Other", b"x")], "\"1\"");
    let library = library(&server, &folder);
    refresh(&library, false);
    let mine = folder.file("mine/what I call it.map", &data);
    let same_name = folder.file("mine/Other.map", b"not the same");
    library.compare(vec![same_name, mine.clone()]);
    until("the files are read", || library.state("s4/su-s4/two-rivers") != State::OnlyOnPage);
    assert_eq!(library.state("s4/su-s4/two-rivers"), State::AlreadyThere(mine));
    assert!(library.has_preview("s4/su-s4/two-rivers"), "a picture of the player's own map");
    assert_eq!(library.state("s4/su-s4/other"), State::OnlyOnPage, "a name says nothing");
}

/// Its publisher said yes: what was checked is loaded from the state that was checked, and from nowhere else.
#[test]
fn loaded_from_the_collection_itself() {
    let (server, folder) = (Server::start(), Folder::new());
    let maps = ["Two Rivers", "Changed", "New"].map(|n| map("s4", n, 64));
    publish(&server, &["B01-Two Rivers", "Changed", "New"].iter().zip(&maps).map(|(n, m)| line(n, m)).collect::<Vec<_>>(), "\"1\"");
    let mut c = collection(&server);
    let checked = [("Maps/B01-Two%20Rivers.map", &maps[0]), ("Maps/Changed.map", &maps[1])];
    c.files = Some(Files {
        at: server.url("/0123abc/"),
        allowed: Allowed { by: "the publisher of the collection".into(), on: "2026-12-26".into() },
        checked: Arc::new(checked.map(|(path, m)| (Files::key(path, &sha256(m)), m.len() as u64)).into()),
    });
    let mut config = config(&folder, &list(&server, 1, vec![]));
    config.collections = vec![c];
    let library = start(config);
    refresh(&library, false);
    let state = |name: &str| library.state(&format!("s4/su-s4/{name}"));
    assert_eq!(["b01-two-rivers", "changed", "new"].map(state), [State::Available, State::Available, State::OnlyOnPage]);
    server.asked();

    server.put("/0123abc/Maps/B01-Two%20Rivers.map", Page::of(maps[0].clone()));
    // something else is there than what was checked
    let other = vec![b'x'; maps[1].len()];
    server.put("/0123abc/Maps/Changed.map", Page::of(other));
    assert!(library.download("s4/su-s4/b01-two-rivers") && library.download("s4/su-s4/changed") && !library.download("s4/su-s4/new"));
    until("both are done", || !library.is_loading());
    assert_eq!((state("b01-two-rivers"), state("changed"), state("new")), (State::Installed, State::Failed(Error::Changed), State::OnlyOnPage));
    assert!(server.asked().iter().all(|a| a.path.starts_with("/0123abc/Maps/")), "nothing from elsewhere");
    let installed = library.installed();
    let i = &installed[0];
    assert_eq!((installed.len(), i.maps[0].file.as_str(), i.entry.collected_by.as_deref()), (1, "B01-Two Rivers.map", Some("somebody")));
    assert_eq!(std::fs::read(i.path(&i.maps[0])).unwrap(), maps[0]);
    assert_eq!(i.entry.allowed_by.as_ref().map(|a| a.on.as_str()), Some("2026-12-26"));
    // the broken one has left nothing behind, and the good one is where the list of all maps looks
    let files = || folder.files().into_iter().filter(|f| !f.contains("/.list/")).collect::<Vec<_>>();
    let there = files();
    assert_eq!(there.iter().filter(|f| f.contains("b01-two-rivers")).count(), 2, "the map and its entry: {there:?}");
    assert!(there.iter().all(|f| !f.contains("changed") && !f.contains("/.work/")), "{there:?}");
    assert!(library.map_folders().iter().any(|f| i.path(&i.maps[0]).starts_with(f)));
    // the whole group once more: only what is missing is asked for
    server.put("/0123abc/Maps/Changed.map", Page::of(maps[1].clone()));
    assert!(!library.download("s4/su-s4/b01-two-rivers") && library.download("s4/su-s4/changed"));
    until("the other one", || !library.is_loading());
    assert_eq!((state("changed"), library.installed().len()), (State::Installed, 2));
    assert_eq!(server.asked().iter().map(|a| a.path.as_str()).collect::<Vec<_>>(), ["/0123abc/Maps/Changed.map"]);
    assert!(!library.download("s4/su-s4/b01-two-rivers") && !library.download("s4/su-s4/changed") && server.asked().is_empty());
}

/// Somebody has loaded a map on its page, and later the whole collection.
#[test]
fn what_the_player_hands_over_is_there_at_once() {
    let (server, folder) = (Server::start(), Folder::new());
    let maps: Vec<Vec<u8>> = (0..4).map(|n| map("s4", &format!("Map {n}"), 64)).collect();
    let lines: Vec<Value> = maps.iter().enumerate().map(|(n, m)| line(&format!("Name {n}"), m)).collect();
    publish(&server, &lines, "\"1\"");
    let library = library(&server, &folder);
    refresh(&library, false);
    let state = |n: usize| library.state(&format!("s4/su-s4/name-{n}"));

    // one map, dropped on the window: it is known by its hash
    let one = folder.file("downloads/download(3).map", &maps[1]);
    let got = hand_over(&library, Order { path: one, ..Order::default() }).unwrap();
    assert_eq!(got.ids, ["s4/su-s4/name-1"]);
    assert_eq!([0, 1, 2, 3].map(state), [State::OnlyOnPage, State::Installed, State::OnlyOnPage, State::OnlyOnPage]);
    assert_eq!(library.installed()[0].entry.collected_by.as_deref(), Some("somebody"));
    // the list of maps calls it what its file is called: not "download(3)"
    assert_eq!(library.installed()[0].maps[0].file, "Name 1.map");

    // all of them as GitHub packs them; they stay together, and one is a map nobody knows
    let new = map("s4", "New", 64);
    let files: Vec<(String, &[u8])> = maps.iter().enumerate().skip(1).map(|(n, m)| (format!("s4-maps-main/Maps/Name {n}.map"), &m[..])).collect();
    let mut files: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (n.as_str(), *d)).collect();
    files.push(("s4-maps-main/Maps/New.map", &new));
    let path = folder.file("downloads/s4-maps-main.zip", &zip(&files));
    let got = hand_over(&library, Order { path, ..Order::default() }).unwrap();
    assert_eq!((got.ids.len(), got.maps, got.source.as_deref()), (1, 4, Some("su-s4")));
    assert_eq!((state(0), state(1)), (State::OnlyOnPage, State::Installed));
    for n in [2, 3] {
        let State::AlreadyThere(at) = state(n) else { panic!("{n}: {:?}", state(n)) };
        assert!(at.ends_with(format!("s4-maps-main/maps/Name {n}.map")), "{}", at.display());
        assert_eq!(std::fs::read(at).unwrap(), maps[n]);
    }
    // the collection has another map under a name now
    let mut lines = lines;
    lines[1] = line("Name 1", b"newer");
    publish(&server, &lines, "\"2\"");
    refresh(&library, true);
    assert_eq!((state(1), state(2) == State::OnlyOnPage), (State::Update, false));
}
