// SPDX-License-Identifier: GPL-3.0-or-later

//! From the first copy to the last file that is gone, in a home that is made up. (Windows has its
//! own test with the real program: `.github/scripts/test-setup.ps1`.)
#![cfg(target_os = "linux")]

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use wusel_files::carry::{self, Plan, Watch};
use wusel_formats::home;
use wusel_setup::image::{self, Known, known};
use wusel_setup::{Goes, Installed, Trouble, Wish, copies_of, in_folder, install, installed, remove, remove_second};

fn all(folder: &Path) -> Vec<String> {
    fn walk(folder: &Path, top: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
            if e.is_dir() { walk(&e, top, out) } else { out.push(e.strip_prefix(top).unwrap().display().to_string()) }
        }
    }
    let mut out = Vec::new();
    walk(folder, folder, &mut out);
    out.sort();
    out
}

fn put(file: PathBuf) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, b"text").unwrap();
}

/// (one test: all of it looks at the same variables)
#[test]
fn there_and_gone_again() {
    let top = std::env::temp_dir().join(format!("wusel setup {}", std::process::id()));
    _ = fs::remove_dir_all(&top);
    let (anna, data) = (top.join("anna"), top.join("anna/.local/share/wusel-engine"));
    fs::create_dir_all(&anna).unwrap();
    // SAFETY: nothing else runs yet
    unsafe {
        std::env::set_var("HOME", &anna);
        std::env::remove_var("XDG_DATA_HOME");
        std::env::remove_var("XDG_CACHE_HOME");
        std::env::remove_var("WUSEL_HOME");
        // (the lists that a desktop makes of the entries are not ours)
        std::env::set_var("PATH", "");
    }
    assert_eq!(home::usual(), data);
    assert_eq!(installed(), None);

    // into a folder of its own
    let folder = in_folder(&anna.join("Spiele 100 %"));
    assert_eq!(folder, anna.join("Spiele 100 %/Wusel Engine"));
    let (told, once) = (Cell::new(0.0), Cell::new(true));
    let tell = |part| once.set(once.get() && part >= told.replace(part));
    let wish = Wish { folder: folder.clone(), portable: false, in_menu: true, on_desktop: false };
    let program = install(&wish, "0.5.1", &tell).unwrap();
    assert!(told.get() > 0.9 && once.get());
    assert_eq!(program, folder.join("wusel-engine"));
    let beside = ["LICENSE", "LICENSE-fonts", "NOTICE.md", "README.txt", "installed.json", "wusel-engine"];
    assert_eq!(all(&folder), beside);
    assert!(std::os::unix::fs::PermissionsExt::mode(&program.metadata().unwrap().permissions()) & 0o100 != 0);
    let share = |rest: String| format!(".local/share/{rest}");
    let symbols = ["16", "24", "32", "48", "64", "128", "256"].iter().flat_map(|n| ["save", "replay", "map", "match"].map(|kind| format!("icons/hicolor/{n}x{n}/mimetypes/io.github.wusel_engine.{kind}.png")));
    let others = ["applications/io.github.wusel_engine.desktop", "icons/hicolor/256x256/apps/io.github.wusel_engine.png", "mime/packages/io.github.wusel_engine.xml"];
    let mut entries: Vec<String> = others.map(String::from).into_iter().chain(symbols).map(share).collect();
    entries.sort();
    let mut made: Vec<String> = all(&anna).into_iter().filter(|f| f.starts_with(".local")).collect();
    made.sort();
    assert_eq!(made, entries);
    let there = installed().expect("the menu knows where");
    assert_eq!((there.folder.as_path(), there.version.as_str(), there.in_menu), (folder.as_path(), "0.5.1", true));

    // a newer one over it, without the entry
    assert_eq!(in_folder(&folder), folder, "it is the one already");
    install(&Wish { in_menu: false, ..wish.clone() }, "0.5.2", &|_| {}).unwrap();
    assert_eq!(all(&folder), beside);
    assert_eq!(all(&anna.join(".local")), [""; 0]);
    assert_eq!(installed(), None, "nothing tells about it");
    install(&wish, "0.5.2", &|_| {}).unwrap();

    // the desktop: what is new has been decided, what is from before the question has not, and no
    // update or setup over it changes that; the answer stays
    let decided = || Installed::read(&folder).unwrap().desktop_decided;
    assert!(decided());
    let mark = folder.join("installed.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&mark).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("desktop_decided").unwrap();
    fs::write(&mark, old.to_string()).unwrap();
    assert!(!decided());
    install(&wish, "0.5.2", &|_| {}).unwrap();
    assert!(!decided(), "nobody was asked");
    wusel_setup::decide_desktop(&folder, false).unwrap();
    install(&wish, "0.5.2", &|_| {}).unwrap();
    assert!(decided() && !installed().unwrap().on_desktop);

    // from a package it takes the library along that lies beside it, and nothing else; both go again
    let beside_us = |name: &str| std::env::current_exe().unwrap().with_file_name(name);
    for f in ["libwarpzone.so", "LICENSE-libwarpzone", "somebody's.txt"] {
        put(beside_us(f));
    }
    let elsewhere = Wish { folder: anna.join("package/Wusel Engine"), ..wish.clone() };
    install(&elsewhere, "0.5.2", &|_| {}).unwrap();
    for f in ["libwarpzone.so", "LICENSE-libwarpzone", "somebody's.txt"] {
        fs::remove_file(beside_us(f)).unwrap();
    }
    assert_eq!(all(&elsewhere.folder), ["LICENSE", "LICENSE-fonts", "LICENSE-libwarpzone", "NOTICE.md", "README.txt", "installed.json", "libwarpzone.so", "wusel-engine"]);
    assert!(!remove(&Installed::read(&elsewhere.folder).unwrap(), &data, Goes::default()).unwrap());
    assert!(!elsewhere.folder.exists());
    install(&wish, "0.5.2", &|_| {}).unwrap();

    // what an update brought, what is the player's, what can be made again
    wusel_setup::note_files(&folder, &["wusel-tool".into(), "extra/new.txt".into(), "README.txt".into()]);
    for f in ["wusel-tool", "extra/new.txt", "wusel-engine.old", "wusel-engine.1.old", "games/s4/map.map"] {
        put(folder.join(f));
    }
    for f in ["settings.cfg", "saves/a.s4ms", "saves/matches/1-sp0-Tal.wuselmatch", "cache/looks/x", "cache/map-copies/b.map", "map-copies/a.map", "running/1", "releases/0.4.1/program/x", "releases/0.4.1/release.json", "releases/0.4.2/program/x", "releases/0.4.2/home/saves/matches/b", "releases/0.4.3/home/maps/c", "releases/0.4.3/home/settings.cfg"] {
        put(data.join(f));
    }
    let there = installed().unwrap();
    let home::Lock::Ours(playing) = home::lock(&data.join("running/1")) else { panic!("not locked") };
    assert!(matches!(remove(&there, &data, Goes::default()), Err(Trouble::Running)));
    assert!(program.is_file() && data.join("cache/looks/x").is_file(), "nothing is gone while somebody plays");
    // another program that uses the same data, and asks for it itself
    assert!(matches!(remove_second(&there, &data, 2), Err(Trouble::Running)), "somebody else plays");
    remove_second(&there, &data, 1).unwrap();
    assert_eq!((all(&folder), installed()), (vec!["games/s4/map.map".into()], None));
    assert!(data.join("cache/looks/x").is_file() && data.join("releases/0.4.1/program/x").is_file(), "its data is in use");
    drop(playing);
    install(&wish, "0.5.2", &|_| {}).unwrap();
    let there = installed().unwrap();
    assert!(!remove(&there, &data, Goes::default()).unwrap());
    assert_eq!(all(&folder), ["games/s4/map.map"], "the player's own stays");
    // (maps of the editor that nobody has saved yet, also where they lay for a while)
    assert_eq!(all(&data), ["map-copies/a.map", "map-copies/b.map", "releases/0.4.2/home/saves/matches/b", "releases/0.4.3/home/maps/c", "releases/0.4.3/home/settings.cfg", "saves/a.s4ms", "saves/matches/1-sp0-Tal.wuselmatch", "settings.cfg"]);
    assert_eq!(installed(), None);

    // with everything; but never a folder that has another name
    install(&wish, "0.5.2", &|_| {}).unwrap();
    remove(&installed().unwrap(), &anna, Goes::ALL).unwrap();
    assert!(anna.is_dir());

    // copies of games are ours: they stay with the savegames and go with everything. What
    // somebody has put beside them does not.
    let original = anna.join("GOG Games/Siedler");
    put(original.join("Gfx/1.gfx"));
    let plan = Plan::new(&original, &["Gfx".into()]);
    let (copies_only, settings_only) = (Goes { copies: true, settings: false }, Goes { copies: false, settings: true });
    for (copies, goes) in [
        (folder.join("games"), Goes::default()),
        (folder.join("games"), settings_only),
        (folder.join("games"), copies_only),
        (folder.join("games"), Goes::ALL),
        (data.join("games"), Goes::ALL),
    ] {
        put(data.join("settings.cfg"));
        put(data.join("cache/looks/x"));
        put(home::usual_cache().join("looks/x"));
        put(home::usual_cache().join("map-copies/a.map"));
        install(&wish, "0.5.2", &|_| {}).unwrap();
        let copy = copies.join("The Settlers IV");
        if !copy.exists() {
            plan.carry(&copies, "IV", &copy, &Watch::default()).unwrap();
        }
        put(copies.join("unfinished/III/a"));
        put(copies.join("mine/map.map"));
        // what belongs to a game goes with it, and a folder that somebody has put there stays
        let (patch, theirs) = (copy.join("Plugins/HDPatch"), copies.join("The Settlers III"));
        if !patch.exists() {
            plan.carry(&copies, "HD", &patch, &Watch::default()).unwrap();
        }
        if !theirs.exists() {
            put(theirs.join("S3.exe"));
        }
        if carry::origin(&theirs).is_none() {
            carry::take_over(&theirs, &[("S3.exe".into(), carry::sum_of(&theirs.join("S3.exe"), &Watch::default()).unwrap())], &theirs, false).unwrap();
        }
        assert_eq!(copies_of(&installed().unwrap()).iter().map(|c| c.0.clone()).collect::<std::collections::BTreeSet<_>>(), [copy.clone(), patch.clone()].into());
        remove(&installed().unwrap(), &data, goes).unwrap();
        assert_eq!((copy.exists(), patch.exists()), (!goes.copies, !goes.copies), "{}", copy.display());
        assert!(theirs.join("S3.exe").is_file() && !data.join("cache").exists() && !home::usual_cache().exists());
        assert!(!copies.join("unfinished").exists() && copies.join("mine/map.map").is_file());
        assert_eq!((data.join("settings.cfg").exists(), data.join("map-copies/a.map").exists()), (!goes.settings, !goes.settings));
    }
    fs::remove_dir_all(data.join("games")).unwrap();
    assert!(original.join("Gfx/1.gfx").is_file());

    install(&wish, "0.5.2", &|_| {}).unwrap();
    remove(&installed().unwrap(), &data, Goes::ALL).unwrap();
    assert!(!data.exists());

    // everything in one folder
    let stick = top.join("stick");
    fs::create_dir_all(&stick).unwrap();
    let portable = Wish { folder: in_folder(&stick), portable: true, in_menu: true, on_desktop: true };
    assert_eq!(portable.folder, stick, "an empty one is taken as it is");
    install(&portable, "0.5.2", &|_| {}).unwrap();
    assert!(stick.join("portable").is_dir() && Installed::read(&stick).is_none());
    assert_eq!(all(&stick).len(), 5);
    assert_eq!(all(&anna.join(".local")), [""; 0], "and nothing elsewhere");

    // an AppImage lies where somebody has put it; only the menu knows it
    let image = anna.join("Spiele 100 %/Wusel \"Engine\".AppImage");
    put(image.clone());
    assert_eq!(known(&image), Known::No);
    image::refresh(&image);
    assert_eq!(all(&anna.join(".local")), [""; 0], "nobody has asked for it");
    image::put(&image).unwrap();
    assert_eq!(known(&image), Known::Ours);
    assert_eq!(all(&anna).iter().filter(|f| f.starts_with(".local")).collect::<Vec<_>>(), entries.iter().collect::<Vec<_>>());
    assert_eq!(installed(), None, "it is not installed");
    let entry = || fs::read_to_string(anna.join(&entries[0])).unwrap();
    assert!(entry().contains("\nIcon=io.github.wusel_engine\n") && entry().contains("/Wusel \\\\\"Engine\\\\\".AppImage\" %f\n"), "{}", entry());
    // a second one changes nothing as long as the first is there; one that was moved is found again
    let moved = anna.join("Wusel.AppImage");
    put(moved.clone());
    image::refresh(&moved);
    assert_eq!((known(&image), known(&moved)), (Known::Ours, Known::No));
    fs::remove_file(&image).unwrap();
    image::refresh(&moved);
    assert_eq!(known(&moved), Known::Ours);
    let as_it_was = entry();
    image::refresh(&moved);
    assert_eq!(entry(), as_it_was);
    image::take(&image).unwrap();
    assert_eq!(known(&moved), Known::Ours, "not of that file");
    image::take(&moved).unwrap();
    assert_eq!(all(&anna.join(".local")), [""; 0]);
    // the entry of an installed program, and one that another program has made
    install(&wish, "0.5.2", &|_| {}).unwrap();
    assert_eq!(known(&moved), Known::Others);
    let of_the_installed = entry();
    image::refresh(&moved);
    image::take(&moved).unwrap();
    assert_eq!(entry(), of_the_installed);
    remove(&installed().unwrap(), &data, Goes::ALL).unwrap();
    let theirs = anna.join(".local/share/applications/appimagekit_1-Wusel.desktop");
    put(theirs.clone());
    assert_eq!(known(&moved), Known::No);
    fs::write(&theirs, format!("[Desktop Entry]\nExec={} %f\n", moved.display())).unwrap();
    assert_eq!(known(&moved), Known::Others);

    // where nothing can be written
    assert!(matches!(install(&Wish { folder: "/proc/wusel".into(), ..portable }, "0.5.2", &|_| {}), Err(Trouble::Closed(..))));
    fs::remove_dir_all(&top).unwrap();
}
