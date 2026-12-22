// SPDX-License-Identifier: GPL-3.0-or-later

//! The library as the interface uses it.

mod common;

use common::*;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use wusel_catalog::Language;
use wusel_catalog::campaigns::MissionMap;
use wusel_library::widelands::{Origin, is_in};
use wusel_library::{Error, Library, Preview, State, Versions, unpack};
use wusel_match::GameId;

fn finished(library: &Library, id: &str) -> State {
    until("the end of a download", || {
        !matches!(library.state(id), State::Waiting | State::Loading { .. } | State::Unpacking { .. } | State::Checking)
    });
    library.state(id)
}

fn download(library: &Library, id: &str) -> State {
    assert!(library.download(id), "{id} can be loaded");
    finished(library, id)
}

/// Adds a file and waits for the answer.
fn add(library: &Library, path: &Path) -> Result<Vec<String>, Error> {
    library.add_file(path.to_path_buf());
    let mut answer = None;
    until("the added file", || {
        answer = library.take_added();
        answer.is_some()
    });
    let answer = answer.unwrap();
    assert_eq!(answer.path, path);
    answer.result
}

/// Nothing but finished folders: no parts, no work.
fn is_tidy(folder: &Folder) -> bool {
    folder.files().iter().all(|f| !f.contains(".work"))
}

#[test]
fn one_map_from_the_list_to_the_disk_and_away() {
    let (server, folder) = (Server::start(), Folder::new());
    let data = map("s4", "Two Rivers", 64);
    server.put("/x/Two%20Rivers.map", Page::of(data.clone()));
    let mut library = start(config(&folder, &list(&server, 1, vec![entry(&server, "s4/site/two-rivers", "Two Rivers", "/x/Two%20Rivers.map", &data)])));
    assert!(library.poll());
    assert_eq!(library.state("s4/site/two-rivers"), State::Available);
    assert_eq!(library.state("s4/site/nobody"), State::Unknown);
    assert!(!library.download("s4/site/nobody"));
    assert!(server.asked().is_empty(), "nothing is loaded before somebody wants it");

    assert_eq!(download(&library, "s4/site/two-rivers"), State::Installed);
    assert!(library.is_installed("s4/site/two-rivers") && library.poll());
    let installed = library.installed();
    let i = &installed[0];
    assert_eq!((installed.len(), i.version.as_str()), (1, &sha256(&data)[..12]));
    assert_eq!(folder.files(), [format!("library/s4/site/two-rivers/{}/entry.json", i.version), format!("library/s4/site/two-rivers/{}/two-rivers.map", i.version)]);
    let path = i.path(&i.maps[0]);
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert_eq!(library.map_folders(), [folder.0.join("library/s4")]);
    // for other lists: whose map is this?
    let owner = library.of_map(&path).unwrap();
    assert_eq!((owner.entry.credits().names().as_deref(), owner.entry.page()), (Some("Somebody"), Some("https://example.org/page")));
    assert!(library.of_map(Path::new("/elsewhere/x.map")).is_none());
    assert!(!library.download("s4/site/two-rivers"), "it is there");

    // the next start, with a list that no longer has it
    drop(library);
    let library = start(config(&folder, &list(&server, 2, vec![])));
    assert_eq!(library.state("s4/site/two-rivers"), State::Installed);
    assert_eq!(library.entry("s4/site/two-rivers").unwrap().authors, ["Somebody"]);
    library.remove("s4/site/two-rivers", Versions::All);
    until("removed", || library.installed().is_empty());
    until("an empty disk", || folder.files().is_empty());
    assert!(!folder.0.join("library/s4").exists());
}

#[test]
fn versions() {
    let (server, folder) = (Server::start(), Folder::new());
    let (old, new) = (map("s4", "A", 64), map("s4", "A", 65));
    server.put("/a.map", Page::of(old.clone()));
    let id = "s4/site/a";
    let library = start(config(&folder, &list(&server, 1, vec![entry(&server, id, "A", "/a.map", &old)])));
    download(&library, id);
    drop(library);

    // the site has a new one, but our list does not know it yet
    server.put("/a.map", Page::of(new.clone()));
    std::fs::rename(folder.0.join("library/s4"), folder.0.join("away")).unwrap();
    let library = start(config(&folder, &list(&server, 1, vec![entry(&server, id, "A", "/a.map", &old)])));
    assert_eq!(download(&library, id), State::Failed(Error::Changed));
    assert!(is_tidy(&folder) && !library.is_installed(id));
    drop(library);
    std::fs::rename(folder.0.join("away"), folder.0.join("library/s4")).unwrap();

    let library = start(config(&folder, &list(&server, 2, vec![entry(&server, id, "A", "/a.map", &new)])));
    assert_eq!(library.state(id), State::Update);
    assert!(library.is_installed(id), "the old one still works");
    assert_eq!(download(&library, id), State::Installed);
    assert_eq!(library.installed().len(), 2, "a saved game may need the old one");
    library.remove(id, Versions::Old);
    until("one is left", || library.installed().len() == 1);
    assert_eq!(library.installed()[0].version, sha256(&new)[..12]);
}

#[test]
fn a_broken_network_leaves_nothing_half() {
    let (server, folder) = (Server::start(), Folder::new());
    let archive = zip(&[("a.map", &big_map("s4", "A", 64, 100_000)), ("b/readme.txt", b"text")]);
    let id = "s4/site/a";
    let library = start(config(&folder, &list(&server, 1, vec![entry(&server, id, "A", "/a.zip", &archive)])));
    let page = Page { ranges: true, ..Page::of(archive.clone()).header("ETag", "\"1\"") };
    for cut in [0, 1, 100, 30_000, archive.len() / 2, archive.len() - 20_000] {
        // each time from the beginning, else the parts would add up to all of it
        server.put("/a.zip", Page { cut: Some(cut), ranges: false, ..page.clone() });
        assert!(matches!(download(&library, id), State::Failed(Error::NoConnection { .. })), "{cut}");
        assert!(library.installed().is_empty() && library.map_folders().is_empty());
        assert!(folder.files().iter().all(|f| f.starts_with("library/.work/parts/")), "{:?}", folder.files());
    }
    for status in [404, 429, 500, 403] {
        server.put("/a.zip", Page::status(status));
        assert!(matches!(download(&library, id), State::Failed(_)));
        assert!(library.installed().is_empty());
    }
    server.put("/a.zip", page);
    assert_eq!(download(&library, id), State::Installed);
    assert!(is_tidy(&folder), "{:?}", folder.files());
    assert_eq!(library.installed()[0].files, ["a.map", "b/readme.txt"]);
}

// only there can a test change the date of a folder
#[cfg(unix)]
#[test]
fn what_a_killed_game_left_behind() {
    let (server, folder) = (Server::start(), Folder::new());
    let days = |n: u64| std::time::SystemTime::now() - Duration::from_secs(n * 86_400);
    let left = |name: &str, age: u64| {
        let path = folder.file(&format!("library/.work/{name}"), b"half");
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(days(age)).unwrap();
        let top = path.parent().unwrap();
        if !top.ends_with("parts") {
            std::fs::File::open(top).unwrap().set_modified(days(age)).unwrap();
        }
    };
    [("7-1/a.map", 2), ("8-1/a.map", 0), ("parts/old.part", 8), ("parts/new.part", 3)].iter().for_each(|(n, age)| left(n, *age));
    let library = start(config(&folder, &list(&server, 1, vec![])));
    assert_eq!(folder.files(), ["library/.work/8-1/a.map", "library/.work/parts/new.part"]);
    assert!(library.installed().is_empty() && library.map_folders().is_empty(), "nothing of it counts as a map");
}

#[test]
fn bad_files_are_not_installed() {
    let (server, folder) = (Server::start(), Folder::new());
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("text", b"this is no map".to_vec()),
        ("saved", b"MZ\x90 a saved game with a program".to_vec()),
        ("evil", zip(&[("good.map", &map("s4", "A", 64)), ("../../../evil.map", b"x")])),
        ("empty", zip(&[("readme.txt", b"no map here")])),
        ("other-game", map("s3", "A", 64)),
        ("rar", b"Rar!\x1a\x07\0".to_vec()),
    ];
    let entries = files.iter().map(|(name, data)| entry(&server, &format!("s4/site/{name}"), name, &format!("/{name}.map"), data));
    let library = start(config(&folder, &list(&server, 1, entries.collect())));
    for (name, data) in &files {
        server.put(&format!("/{name}.map"), Page::of(data.clone()));
        let State::Failed(e) = download(&library, &format!("s4/site/{name}")) else { panic!("{name}") };
        let right = match *name {
            "text" | "other-game" => matches!(e, Error::NotAMap(_)),
            "saved" => e == Error::SavedGame,
            "evil" => matches!(e, Error::UnsafeArchive(_)),
            "empty" => e == Error::NoMap,
            _ => matches!(e, Error::SavedGame | Error::ForeignArchive(_)),
        };
        assert!(right, "{name}: {e:?}");
    }
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

#[test]
fn pause_cancel_and_one_at_a_time() {
    let (server, folder) = (Server::start(), Folder::new());
    let maps: Vec<Vec<u8>> = (0..3).map(|i| big_map("s4", "A", 64 + i, 300_000)).collect();
    let mut entries = Vec::new();
    for (i, data) in maps.iter().enumerate() {
        let path = format!("/{i}.map");
        server.put(&path, Page { slow: Duration::from_millis(8), ranges: true, ..Page::of(data.clone()).header("ETag", "\"1\"") });
        entries.push(entry(&server, &format!("s4/site/{i}"), "A", &path, data));
    }
    let library = start(config(&folder, &list(&server, 1, entries)));
    let ids = ["s4/site/0", "s4/site/1", "s4/site/2"];
    ids.iter().for_each(|id| assert!(library.download(id)));
    let loading = |id: &str| matches!(library.state(id), State::Loading { done, .. } if done > 0);
    until("the first one is loading", || loading(ids[0]));
    assert_eq!((library.state(ids[1]), library.state(ids[2])), (State::Waiting, State::Waiting));
    assert_eq!(server.asked().len(), 1, "one at a time from a site");
    library.pause(ids[0]);
    library.cancel(ids[2]);
    assert_eq!(library.state(ids[2]), State::Available);
    until("the second one is loading", || loading(ids[1]));
    let State::Paused { done, total } = library.state(ids[0]) else { panic!() };
    assert!(done > 0 && done < total && total == maps[0].len() as u64);
    library.cancel(ids[1]);
    assert_eq!(library.state(ids[1]), State::Available);
    server.asked();
    assert_eq!(download(&library, ids[0]), State::Installed);
    assert!(server.asked()[0].headers.contains_key("range"), "it went on where it was");
    // once more, right after a cancel
    assert_eq!(download(&library, ids[1]), State::Installed);
    library.download(ids[2]);
    until("loading", || loading(ids[2]));
    library.cancel(ids[2]);
    until("all is tidy", || is_tidy(&folder));
    assert_eq!(library.installed().len(), 2);

    // closing the game in the middle; the next time it goes on
    library.download(ids[2]);
    until("loading", || loading(ids[2]));
    let again = config(&folder, &list(&server, 1, vec![entry(&server, ids[2], "A", "/2.map", &maps[2])]));
    drop(library);
    server.asked();
    until("the file is free", || std::fs::read_dir(folder.0.join("library/.work")).unwrap().count() == 1);
    let library = start(again);
    assert_eq!(download(&library, ids[2]), State::Installed);
    assert!(server.asked().iter().all(|a| a.headers.contains_key("range")));
}

#[test]
fn files_of_the_player() {
    let (server, folder, from) = (Server::start(), Folder::new(), Folder::new());
    let (known, page_only) = (map("s4", "Known", 64), map("s4", "Only on its page", 128));
    let mut on_page = entry(&server, "s4/site/page", "Only on its page", "/p.map", &page_only);
    on_page["permission"] = json!("open");
    on_page["width"] = json!(128);
    on_page["height"] = json!(128);
    let archive = zip(&[("Mission.map", &map("s4", "", 32)), ("text.txt", b"1")]);
    let mut by_archive = entry(&server, "s4/site/archive", "Whole archive", "/w.map", b"x");
    by_archive.as_object_mut().unwrap().remove("get");
    by_archive["known"] = json!([sha256(&archive)]);
    let library = start(config(&folder, &list(&server, 1, vec![entry(&server, "s4/site/known", "Known", "/k.map", &known), on_page, by_archive])));
    assert_eq!(library.state("s4/site/page"), State::OnlyOnPage);
    assert!(!library.download("s4/site/page"));

    let added = add(&library, &from.file("some name.map", &known)).unwrap();
    assert_eq!((added, library.state("s4/site/known")), (vec!["s4/site/known".to_string()], State::Installed));
    // by title and size
    assert_eq!(add(&library, &from.file("x.zip", &zip(&[("deep/er/P.MAP", &page_only)]))).unwrap(), ["s4/site/page"]);
    assert_eq!(library.state("s4/site/page"), State::Installed);
    assert_eq!(library.entry("s4/site/page").unwrap().authors, ["Somebody"]);
    assert_eq!(add(&library, &from.file("w.zip", &archive)).unwrap(), ["s4/site/archive"]);
    // one nobody knows, twice, and another one with the same name
    let own = add(&library, &from.file("Meine Karte.map", &map("s3", "", 77))).unwrap();
    assert!(own[0].starts_with("s3/own/meine-karte-"), "{own:?}");
    assert_eq!(add(&library, &from.file("Meine Karte.map", &map("s3", "", 77))).unwrap(), own);
    assert_ne!(add(&library, &from.file("Meine Karte.map", &map("s3", "", 78))).unwrap(), own);
    let e = library.entry(&own[0]).unwrap();
    assert_eq!((e.title.show(Language::German), e.authors.len(), e.page(), e.width), ("Meine Karte", 0, None, 77));
    // several at once: each to its own entry
    let several = zip(&[("k.map", &known), ("p.map", &page_only), ("n.map", &map("s4", "New", 99)), ("readme.txt", b"hello")]);
    let mut ids = add(&library, &from.file("several.zip", &several)).unwrap();
    ids.sort();
    assert_eq!((ids.len(), ids[1].as_str(), ids[2].as_str()), (3, "s4/site/known", "s4/site/page"));
    let new = library.installed().iter().find(|i| i.entry.id == ids[0]).cloned().unwrap();
    assert_eq!(new.files, ["n.map", "readme.txt"]);

    for (name, data, right) in [
        ("a.exe", &b"MZ\x90"[..], Error::ForeignArchive(wusel_library::Foreign::Program)),
        ("a.map", b"MZ\x90", Error::SavedGame),
        ("a.7z", b"7z\xbc\xaf\x27\x1c", Error::ForeignArchive(wusel_library::Foreign::SevenZip)),
        ("a.rar", b"Rar!\x1a\x07", Error::ForeignArchive(wusel_library::Foreign::Rar)),
        ("a.png", b"\x89PNG", Error::NoMap),
        ("a.zip", &zip(&[("x.txt", b"1")]), Error::NoMap),
        ("b.zip", &zip(&[("x.map", b"MZ\x90")]), Error::SavedGame),
    ] {
        assert_eq!(add(&library, &from.file(name, data)), Err(right), "{name}");
    }
    assert!(matches!(add(&library, &from.0.join("not there.map")), Err(Error::Disk(_))));
    assert!(from.0.join("some name.map").exists(), "the player's own files stay where they are");
    assert!(is_tidy(&folder), "{:?}", folder.files());
    assert!(server.asked().is_empty());
}

#[test]
fn a_campaign_of_single_maps() {
    let (server, folder) = (Server::start(), Folder::new());
    let maps: Vec<Vec<u8>> = (1..=3).map(|i| map("s4", &format!("Map {i}"), 64)).collect();
    let mut entries: Vec<Value> = Vec::new();
    for (i, data) in maps.iter().enumerate() {
        let path = format!("/{i}.map");
        server.put(&path, Page::of(data.clone()));
        entries.push(entry(&server, &format!("s4/site/m{i}"), "M", &path, data));
    }
    let mut campaign = entry(&server, "s4/site/campaign", "The campaign", "/none", b"x");
    campaign.as_object_mut().unwrap().remove("get");
    campaign["kind"] = json!("campaign");
    campaign["missions"] = json!([
        {"id": "1", "map": "s4/site/m0", "title": {"en": "First", "de": "Erste"}, "task": {"en": "Win"}},
        {"id": "2", "map": "s4/site/m1"},
        {"id": "3", "map": "s4/site/m2", "after": ["1"]},
    ]);
    let mut only_page = campaign.clone();
    (only_page["id"], only_page["missions"]) = (json!("s4/site/only-page"), json!([]));
    entries.extend([campaign, only_page]);
    let library = start(config(&folder, &list(&server, 1, entries)));
    let id = "s4/site/campaign";
    let made = |games: &[GameId]| library.campaigns(Language::German, games).remove(0);
    let before = made(&[GameId::S4]);
    assert_eq!(library.campaigns(Language::German, &[GameId::S4]).len(), 1, "without its files the other one is only a page");
    assert_eq!((before.id.as_str(), before.missing.len(), before.ready()), ("library:s4/site/campaign", 3, false));
    assert_eq!(library.state(id), State::Available);

    server.put("/1.map", Page::status(503));
    assert!(matches!(download(&library, id), State::Failed(Error::Later { .. })));
    server.put("/1.map", Page::of(maps[1].clone()));
    assert_eq!(download(&library, id), State::Installed);
    let c = made(&[GameId::S4]);
    assert!(c.ready() && c.missing.is_empty());
    assert_eq!(c.missions.iter().map(|m| m.after.clone()).collect::<Vec<_>>(), [vec![], vec![0], vec![0]]);
    assert_eq!(c.missions[0].title, wusel_catalog::Text::Game("Erste".into()));
    assert!(c.missions.iter().all(|m| matches!(&m.map, MissionMap::File { path: Some(p), .. } if p.is_file())));
    assert!(!made(&[GameId::S2]).ready(), "without the game");
    library.remove(id, Versions::All);
    until("all are gone", || library.installed().is_empty());
}

#[test]
fn a_campaign_of_settlers_2() {
    let (server, folder, from) = (Server::start(), Folder::new(), Folder::new());
    let library = start(config(&folder, &list(&server, 1, vec![])));
    let (one, two) = (map("s2", "The landing", 64), map("s2", "The gate", 80));
    let archive = zip(&[
        ("WORLDS/MISS201.WLD", &two), ("WORLDS/MISS200.WLD", &one), ("RTX/MIS_0000.RTX", b"1"), ("RTX/MIS_0001.RTX", b"1"), ("SETUP.EXE", b"MZ"),
    ]);
    let id = add(&library, &from.file("Kampagne.zip", &archive)).unwrap().remove(0);
    let c = library.campaigns(Language::English, &[GameId::S2]).remove(0);
    assert_eq!((c.id, c.game, c.missions.len()), (format!("library:{id}"), GameId::S2, 2));
    assert_eq!(c.missions[0].title, wusel_catalog::Text::Game("The landing".into()));
    assert_eq!(c.missions[1].after, [0]);
    // two maps without scripts are two maps
    let id = add(&library, &from.file("maps.zip", &zip(&[("MISS200.WLD", &one), ("other.wld", &two)]))).unwrap().remove(0);
    assert!(library.campaigns(Language::English, &[GameId::S2]).iter().all(|c| !c.id.contains(&id)));
}

// ---- data of a free game ----

fn game(before: &str) -> Vec<(String, Vec<u8>)> {
    let files = ["data/tribes/initialization/a/init.lua", "data/world/init.lua", "data/scripting/x.lua", "data/txts/LICENSE.lua", "COPYING", "src/main.cc"];
    files.iter().map(|f| (format!("{before}/{f}"), format!("text of {f}").repeat(300).into_bytes())).collect()
}

fn packed_game(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    zip(&files.iter().map(|(n, d)| (n.as_str(), &d[..])).collect::<Vec<_>>())
}

fn data_entry(server: &Server, version: &str, archive: &[u8]) -> Value {
    let from = Folder::new();
    let file = from.file("a.zip", archive);
    let to = from.0.join("to");
    std::fs::create_dir(&to).unwrap();
    let keep = json!([{"from": format!("game-{version}/data/"), "to": "data/"}, {"from": format!("game-{version}/COPYING"), "to": "COPYING"}]);
    let parts: Vec<wusel_library::entry::Keep> = serde_json::from_value(keep.clone()).unwrap();
    let watch = wusel_library::download::Watch { stop: &Default::default(), progress: &|_, _| {} };
    let files = unpack::unpack(&file, &to, &parts, unpack::Limits::DATA, &watch).unwrap();
    let mut e = entry(server, "wl/official/game", "The game", "/tags/game.zip", archive);
    e["kind"] = json!("data");
    e["version"] = json!(version);
    e["source_code"] = json!("https://example.org/source");
    e["documents"] = json!(["COPYING", "data/txts/LICENSE.lua", "missing"]);
    e["get"]["keep"] = keep;
    e["get"]["contents"] = json!(unpack::contents_of(&files));
    e
}

#[test]
fn a_data_pack() {
    let (server, folder) = (Server::start(), Folder::new());
    let archive = packed_game(&game("game-1.9"));
    server.put("/tags/game.zip", Page { silent: true, ..Page::of(archive.clone()) });
    let id = "wl/official/game";
    let made = data_entry(&server, "1.9", &archive);
    let mut addon = entry(&server, "wl/addons/x", "An add-on", "/x/", b"");
    addon["kind"] = json!("add-on");
    addon["version"] = json!("2");
    addon["needs"] = json!(["wl:data", id]);
    let parts = [("x.wad/addon", &b"name=X"[..]), ("x.wad/a b.lua", b"lua"), ("x.wad/empty", b"")];
    addon["get"] = json!({"url": server.url("/x/"), "files": parts.iter().map(|(n, d)| json!({"name": n, "bytes": d.len(), "sha256": sha256(d)})).collect::<Vec<_>>()});
    server.put("/x/x.wad/addon", Page::of(parts[0].1));
    server.put("/x/x.wad/a%20b.lua", Page::of(parts[1].1));

    let library = start(config(&folder, &list(&server, 1, vec![made, addon.clone()])));
    assert!(library.widelands().is_empty());
    assert_eq!(library.state(id), State::Available);
    // the add-on brings the data along
    assert_eq!(download(&library, "wl/addons/x"), State::Installed);
    assert_eq!(finished(&library, id), State::Installed);
    assert!(is_tidy(&folder), "{:?}", folder.files());
    assert!(folder.0.join("data/wl/addons/x/2/x.wad/a b.lua").is_file() && folder.0.join("data/wl/addons/x/2/x.wad/empty").is_file());
    let there = library.widelands();
    assert_eq!((there.len(), there[0].origin, there[0].version.as_deref()), (1, Origin::Pack, Some("1.9")));
    assert_eq!(there[0].folder, folder.0.join("data/wl/official/game/1.9/data"));
    assert!(is_in(&there[0].folder));
    assert!(!folder.0.join("data/wl/official/game/1.9/src").exists(), "only the data");
    let pack = library.installed().iter().find(|i| i.entry.id == id).cloned().unwrap();
    let documents: Vec<String> = pack.documents().into_iter().map(|d| d.0).collect();
    assert_eq!(documents, ["SOURCE.txt", "COPYING", "data/txts/LICENSE.lua"]);
    let source = std::fs::read_to_string(pack.folder.join("SOURCE.txt")).unwrap();
    assert!(source.contains("Somebody") && source.contains("GPL-3.0") && source.contains("https://example.org/source"));
    assert!(library.map_folders().is_empty(), "nothing for the map lists");
    drop(library);

    // a newer version, packed anew by the server: other bytes, the same files
    let mut files = game("game-1.10");
    let made = data_entry(&server, "1.10", &packed_game(&files));
    files.reverse();
    server.put("/tags/game.zip", Page { silent: true, ..Page::of(packed_game(&files)) });
    let library = start(config(&folder, &list(&server, 2, vec![made.clone(), addon])));
    assert_eq!(library.state(id), State::Update);
    assert_eq!(download(&library, id), State::Installed);
    let versions: Vec<_> = library.widelands().iter().map(|d| d.version.clone().unwrap()).collect();
    assert_eq!(versions, ["1.10", "1.9"], "the newest first");
    library.remove(id, Versions::Old);
    until("one version", || library.widelands().len() == 1);
    library.remove(id, Versions::All);
    until("none", || library.widelands().is_empty());
    assert_eq!(library.state(id), State::Available);

    // the same with one changed file is not what was checked
    files.last_mut().unwrap().1.push(b'!');
    server.put("/tags/game.zip", Page { silent: true, ..Page::of(packed_game(&files)) });
    assert_eq!(download(&library, id), State::Failed(Error::Changed));
    assert!(library.widelands().is_empty() && is_tidy(&folder));
    drop(library);

    // somebody has the game itself
    let program = Folder::new();
    game("Game").iter().for_each(|(n, d)| _ = program.file(n, d));
    let mut config = config(&folder, &list(&server, 2, vec![made]));
    config.widelands_programs = vec!["/nowhere".into(), program.0.join("Game")];
    let library = start(config);
    let data = program.0.join("Game/data");
    assert_eq!(library.state(id), State::AlreadyThere(data.clone()));
    assert_eq!((library.widelands()[0].origin, library.widelands()[0].folder == data), (Origin::Program, true));
}

#[test]
fn pictures() {
    let (server, folder) = (Server::start(), Folder::new());
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 0, 0, 255]).unwrap();
    server.put("/p.png", Page::of(png.clone()));
    let mut e = entry(&server, "s4/site/a", "A", "/a.map", b"x");
    e["preview"] = json!({"from": "url", "url": server.url("/p.png"), "bytes": png.len(), "sha256": sha256(&png)});
    e["pictures"] = json!([e["preview"], {"from": "url", "url": server.url("/p.png"), "bytes": png.len(), "sha256": sha256(b"")}]);
    let without = entry(&server, "s4/site/b", "B", "/b.map", b"x");
    let library = start(config(&folder, &list(&server, 1, vec![e, without])));
    let get = |id: &str, number: usize| {
        until("a picture", || !matches!(library.picture(id, number, 20, 10), Preview::Drawing));
        library.picture(id, number, 20, 10)
    };
    for number in [0, 1] {
        let Preview::Ready(p) = get("s4/site/a", number) else { panic!() };
        assert_eq!((p.width, p.height, &p.rgba[..4]), (20, 10, &[255, 0, 0, 255][..]));
    }
    assert_eq!(server.asked().len(), 1, "loaded once, then kept");
    assert!(matches!(get("s4/site/a", 2), Preview::Missing), "another file than in the list");
    assert!(matches!(get("s4/site/a", 3), Preview::Missing));
    assert!(matches!(library.preview("s4/site/b", 20, 10), Preview::Missing));
}
