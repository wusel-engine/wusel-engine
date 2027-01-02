// SPDX-License-Identifier: GPL-3.0-or-later

//! What players hand over: archives and folders of every kind.

use crate::common::*;
use std::path::{Path, PathBuf};
use wusel_catalog::{Campaign, Language, Text};
use wusel_library::known::Sort;
use wusel_library::recognise::{Graphics, What};
use wusel_library::{Error, Got, Holding, Library, Order, candidates, download::Stop};
use wusel_match::GameId;

fn empty(folder: &Folder) -> Library {
    let server = Server::start();
    start(config(folder, &list(&server, 1, vec![])))
}

fn give(library: &Library, path: PathBuf) -> Result<Got, Error> {
    hand_over(library, Order { path, ..Order::default() })
}

fn copy(library: &Library, path: PathBuf) -> Result<Got, Error> {
    hand_over(library, Order { path, copy: true, ..Order::default() })
}

fn holding(library: &Library, id: &str) -> Holding {
    library.holdings().into_iter().find(|h| h.id == id).unwrap_or_else(|| panic!("{id}: {:?}", library.holdings()))
}

fn campaigns(library: &Library) -> Vec<Campaign> {
    library.campaigns(Language::German, &GameId::ALL)
}

fn title(c: &Campaign, n: usize) -> String {
    match &c.missions[n].title {
        Text::Game(t) => t.clone(),
        other => format!("{other:?}"),
    }
}

/// What Settlers IV's maps in a community archive look like.
fn su(maps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut files = vec![("s4-maps-main/Maps/#Global.json", &b"{}"[..]), ("s4-maps-main/README.md", b"hello")];
    files.extend_from_slice(maps);
    zip(&files)
}

#[test]
fn a_collection_and_its_newer_version() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let (a, b, c) = (map("s4", "", 64), map("s4", "", 65), map("s4", "", 66));
    let about = br#"{"author": "Somebody Else", "name": "x"}"#;
    let old = su(&[("s4-maps-main/Maps/Karte Eins/Karte Eins.map", &a), ("s4-maps-main/Maps/Karte Eins/meta.json", about), ("s4-maps-main/Maps/b.map", &b)]);
    let got = give(&library, from.file("s4-maps-main.zip", &old)).unwrap();
    assert_eq!((got.what, got.source.as_deref(), got.maps), (What::Maps, Some("su-s4"), 2));
    let h = holding(&library, &got.ids[0]);
    assert_eq!((h.source.as_str(), h.kind, h.game.as_str(), h.maps, h.watched, h.loaded), ("su-s4", Sort::Maps, "s4", 2, false, false));
    let installed = library.installed();
    let one = installed[0].maps.iter().find(|m| m.was == "Karte Eins").unwrap();
    assert_eq!(one.facts.author.as_deref(), Some("Somebody Else"));
    assert!(installed[0].entry.page.starts_with("https://"));

    let new = su(&[("s4-maps-main/Maps/Karte Eins/Karte Eins.map", &a), ("s4-maps-main/Maps/b.map", &b), ("s4-maps-main/Maps/c.map", &c)]);
    let again = give(&library, from.file("s4-maps-main (1).zip", &new)).unwrap();
    // (browsers number what they load twice, so it is told by its contents)
    assert_eq!(again.source.as_deref(), Some("su-s4"));
    let named = give(&library, from.file("more/s4-maps-main.zip", &new)).unwrap();
    assert_eq!(named.ids, got.ids, "the newer one takes the place of the older one");
    assert_eq!(library.installed().iter().filter(|i| i.entry.id == got.ids[0]).count(), 1);
    // another archive with the same name does not
    let other = su(&[("s4-maps-main/Maps/z.map", &map("s4", "", 99))]);
    let other = give(&library, from.file("other/s4-maps-main.zip", &other)).unwrap();
    assert_ne!(other.ids, got.ids);

    // off: still here, and seen nowhere
    let (places, without) = library.map_places();
    assert_eq!((places.len(), without.len()), (1, 0));
    library.switch("su-s4", false);
    until("it is off", || !library.is_on("su-s4"));
    assert!(library.map_places().1.iter().any(|f| f.ends_with("s4/su-s4")));
    library.switch("su-s4", true);
    until("it is on", || library.is_on("su-s4"));
    library.forget(&got.ids[0]);
    until("it is gone", || library.holdings().iter().all(|h| h.id != got.ids[0]));
    assert!(from.0.join("s4-maps-main.zip").is_file());
}

#[test]
fn archives_in_archives() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let inner = |n: u32| zip(&[("map.map", &map("s3", "", 60 + n)[..]), ("readme.txt", b"x")]);
    let (one, two, deep) = (inner(1), seven_zip(&[("../evil.map", &b"x"[..])]), zip(&[("x.zip", &inner(3)[..])]));
    let four = seven_zip(&[("Vier.map", &map("s3", "", 64)[..])]);
    let pack = zip(&[("maps/Insel der Winde.zip", &one[..]), ("maps/bad.7z", &two), ("maps/deep.zip", &deep), ("maps/vier.7z", &four), ("maps/broken.zip", b"PK\x03\x04no")]);
    let got = give(&library, from.file("Paket.zip", &pack)).unwrap();
    // the bad ones cost only themselves
    assert_eq!((got.what, got.maps), (What::Maps, 2));
    let i = library.installed()[0].clone();
    let files: Vec<&str> = i.maps.iter().map(|m| m.file.as_str()).collect();
    assert_eq!(files, ["maps/insel-der-winde/Insel der Winde.map", "maps/vier/Vier.map"]);
    assert!(folder.files().iter().all(|f| !f.ends_with(".zip") && !f.ends_with(".7z") && !f.contains(".work")), "{:?}", folder.files());
}

#[test]
fn folders_are_watched_where_they_are() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let maps = from.0.join("Meine Karten");
    from.file("Meine Karten/Alt/Berge.swd", &map("s2", "Berge", 64));
    from.file("Meine Karten/x.swd", &map("s2", "X", 64));
    from.file("Meine Karten/noch mehr.zip", b"PK");
    let got = give(&library, maps.clone()).unwrap();
    assert_eq!((got.what, got.maps, got.closed, got.ids.len()), (What::Maps, 2, 1, 0));
    assert_eq!(library.holdings().len(), 1);
    let h = library.holdings().remove(0);
    assert_eq!((h.watched, h.gone, h.maps, h.game.as_str(), h.source.as_str(), h.folder.clone()), (true, false, 2, "s2", "own", maps.clone()));
    assert_eq!(library.map_places().0, [maps.clone()]);
    assert_eq!(library.of_map(&maps.join("x.swd")).unwrap().entry.id, h.id);
    assert_eq!(folder.files(), ["library/sources.json"], "nothing is copied");
    // twice is once
    give(&library, maps.clone()).unwrap();
    assert_eq!(library.holdings().len(), 1);
    // the stick is pulled out, and it comes back
    std::fs::rename(&maps, from.0.join("away")).unwrap();
    library.switch("nobody", true);
    until("it is seen as gone", || library.holdings()[0].gone);
    assert!(campaigns(&library).is_empty());
    std::fs::rename(from.0.join("away"), &maps).unwrap();
    let id = library.holdings().remove(0).id;
    library.forget(&id);
    until("nobody watches it", || library.holdings().is_empty());
    assert!(maps.join("x.swd").is_file(), "the player's files stay");

    // or a copy, with what is in the archives
    from.file("Meine Karten/noch mehr.zip", &zip(&[("y.swd", &map("s2", "Y", 64)[..])]));
    let got = copy(&library, maps.clone()).unwrap();
    assert_eq!((got.maps, got.ids.len()), (3, 1));
    assert!(!holding(&library, &got.ids[0]).watched);
    // our own folders are here already
    assert_eq!(give(&library, folder.0.join("library")), Err(Error::AlreadyHere));
    assert_eq!(give(&library, folder.0.join("library/s2")), Err(Error::AlreadyHere));
    let nothing = from.file("letters/letter.odt", b"x");
    assert_eq!(give(&library, nothing.parent().unwrap().into()), Err(Error::Unknown));
}

#[test]
fn games_and_graphics() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    // a game in a folder stays there
    from.file("old/S2/DATA/MAP_0_Z.LST", b"x");
    from.file("old/S2/GFX/PALETTE/PAL5.BBM", b"x");
    let got = give(&library, from.0.join("old")).unwrap();
    assert_eq!((got.what, got.folder.unwrap(), got.ids.len()), (What::Game(GameId::S2), from.0.join("old/S2/"), 0));
    assert!(library.holdings().is_empty());
    // one in an archive is unpacked as it is
    let game = zip(&[("S3/GFX/Siedler3_00.f8007e01f.dat", &b"gfx"[..]), ("S3/Map/Karte.map", b"map"), ("S3/Setup.exe", b"MZ"), ("other/x.txt", b"x")]);
    let got = give(&library, from.file("Siedler3.zip", &game)).unwrap();
    assert_eq!(got.what, What::Game(GameId::S3));
    let at = got.folder.unwrap();
    assert!(at.starts_with(&folder.0) && at.join("GFX/Siedler3_00.f8007e01f.dat").is_file() && at.join("Map/Karte.map").is_file() && !at.join("x.txt").exists());
    assert_eq!(library.map_places().0.len(), 0, "its maps come with the game");

    // graphics, of which only the pictures are taken
    let ground = zip(&[("TEX_RUSTY_POLAR/TEX5.LBM", &b"new"[..]), ("TEX_RUSTY_POLAR/readme.exe", b"MZ"), ("other/TEX5.LBM", b"other")]);
    let got = give(&library, from.file("TEX_RUSTY_POLAR.zip", &ground)).unwrap();
    assert_eq!((got.what, got.source.as_deref()), (What::Graphics(Graphics::Ground), Some("rusty-polar")));
    let at = library.graphics(Graphics::Ground).remove(0);
    assert_eq!((std::fs::read(at.join("tex5.lbm")).unwrap(), at.join("readme.exe").exists()), (b"new".to_vec(), false));
    let single = give(&library, from.file("Siedler3_08.f8007e01f.dat", b"winter")).unwrap();
    assert_eq!(single.what, What::Graphics(Graphics::S3));
    assert_eq!(library.graphics(Graphics::S3), [single.folder.unwrap()]);
    let hd = from.file("s4/Plugins/HDPatch/paks/20/20-0.dds", b"dds");
    let got = give(&library, from.0.join("s4")).unwrap();
    assert_eq!((got.what, got.source.as_deref()), (What::Graphics(Graphics::Hd), Some("hd-patch")));
    assert_eq!(library.graphics(Graphics::Hd), [from.0.join("s4/Plugins/HDPatch/")]);
    library.switch("hd-patch", false);
    until("no graphics", || library.graphics(Graphics::Hd).is_empty());
    assert!(hd.is_file());
    // of an archive with all of it, its folders listed as well, only what is read is unpacked
    let all = zip(&[
        ("cursor/", &b""[..]),
        ("paks-lite/20/", b""),
        ("paks-lite/20/20-0.dds", b"dds"),
        ("settings/hd-settings.json", b"{}"),
        ("cursor/NORMAL.cur", b"arrow"),
        ("movies/ALL/intro.mp4", b"film"),
        ("HDPatch.asi", b"MZ"),
    ]);
    let got = give(&library, from.file("assets.zip", &all)).unwrap();
    assert_eq!((got.what, got.source.as_deref()), (What::Graphics(Graphics::Hd), Some("hd-patch")));
    let at = got.folder.unwrap();
    assert!(at.join("paks-lite/20/20-0.dds").is_file() && at.join("settings/hd-settings.json").is_file() && at.join("cursor/NORMAL.cur").is_file());
    assert!(at.join("movies/ALL/intro.mp4").is_file() && !at.join("HDPatch.asi").exists());
    // of the 10th Anniversary only the program stays out. Whose it is, is clear
    // however it is called, and it is no ground for the flat Settlers II
    let tenth = [
        ("app/data/settings/buildings.xml", &b"<x/>"[..]),
        ("app/data/character/a.xml", b"<x/>"),
        ("app/data/buildings/a.xml", b"<x/>"),
        ("app/data/scripts/effects/a.pfx", b"smoke"),
        ("app/data/Video/intro.wmv", b"film"),
        ("app/bin/game.dll", b"MZ"),
    ];
    let got = give(&library, from.file("x.zip", &zip(&tenth))).unwrap();
    assert_eq!((got.what, got.source.as_deref()), (What::Graphics(Graphics::Tenth), Some("s2-10th")));
    let at = got.folder.unwrap();
    assert!(["settings/buildings.xml", "scripts/effects/a.pfx", "Video/intro.wmv"].iter().all(|f| at.join(f).is_file()));
    assert!(!at.join("bin").exists() && !at.join("game.dll").exists());
    assert_eq!((library.graphics(Graphics::Tenth), library.graphics(Graphics::Ground).len()), (vec![at], 1));
    // the free trees and stones, in a folder that stays where it is
    from.file("nature/things/fir.glb", b"glTF");
    from.file("nature/ground/snow_02.colour.webp", b"RIFF");
    let got = give(&library, from.0.join("nature")).unwrap();
    assert_eq!((got.what, got.source.as_deref()), (What::Graphics(Graphics::Nature), Some("own-models")));
    assert_eq!(library.graphics(Graphics::Nature), [from.0.join("nature/")]);
    // a CD: one of its two files is enough, whatever else lies beside them, and it stays there
    from.file("downloads/x.map", b"map");
    let image = from.file("downloads/SETTLERS2.gog", b"image");
    assert_eq!(give(&library, image.clone()), Err(Error::Unknown), "nothing says where its tracks are");
    from.file("downloads/SETTLERS2.ins", b"sheet");
    let got = give(&library, image).unwrap();
    assert_eq!((got.what, got.ids.len()), (What::Music, 0));
    assert_eq!(library.music(GameId::S2), [from.0.join("downloads")]);
    // recordings, in an archive
    let rip = zip(&[("Rip/02.mp3", &b"mp3"[..]), ("Rip/03.ogg", b"ogg"), ("Rip/cover.exe", b"MZ")]);
    let got = give(&library, from.file("rip.zip", &rip)).unwrap();
    assert_eq!(got.what, What::Music);
    let at = got.folder.unwrap();
    assert!(at.starts_with(&folder.0) && at.join("02.mp3").is_file() && at.join("03.ogg").is_file() && !at.join("cover.exe").exists());
    assert!(library.music(GameId::S2).contains(&at) && library.graphics(Graphics::Ground).len() == 1);
    // instruments for the notes: a file, or one in an archive; not everything with this name
    let font = b"RIFF\x04\0\0\0sfbk";
    let got = give(&library, from.file("GM.sf2", font)).unwrap();
    assert_eq!((got.what, got.folder.unwrap().join("gm.sf2").is_file()), (What::Instruments, true));
    assert_eq!(give(&library, from.file("other.sf2", b"RIFF\x04\0\0\0WAVE")), Err(Error::Unknown));
    let got = give(&library, from.file("fonts.zip", &zip(&[("x/Big.sf3", &font[..]), ("x/demo.mp3", b"mp3")]))).unwrap();
    let at = got.folder.unwrap();
    assert!(at.join("Big.sf3").is_file() && !at.join("demo.mp3").exists());
    assert_eq!((library.instruments().len(), library.music(GameId::S2).len()), (2, 2));
    // an add-on without maps
    let addon = zip(&[("Zwerge.wad/addon", &b"name=Zwerge"[..]), ("Zwerge.wad/tribes/x.lua", b"x")]);
    assert_eq!(give(&library, from.file("Zwerge.zip", &addon)), Err(Error::AddOn));
}

#[test]
fn known_campaigns() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    // some of its missions, among other maps
    let (one, three) = (map("s4", "", 64), map("s4", "", 65));
    let pack = su(&[
        ("s4-maps-main/Maps/K01-AL03 - Die Sklaveninsel.map", &three), ("s4-maps-main/Maps/K01-AL01 - Die Piratenbrut.map", &one),
        ("s4-maps-main/Maps/another.map", &map("s4", "", 90)),
    ]);
    give(&library, from.file("s4-maps-main.zip", &pack)).unwrap();
    let c = campaigns(&library).remove(0);
    assert_eq!((c.id.as_str(), c.game, c.source.as_str(), c.missions.len(), c.missing.len()), ("library:s4/su/atlantis-lebt", GameId::S4, "s4", 10, 8));
    assert_eq!((title(&c, 0).as_str(), c.missions[2].id.as_str()), ("Die Piratenbrut", "3"));
    assert!(c.missions[2].path().is_some() && c.missions[1].path().is_none());
    // a missing one from somewhere else
    give(&library, from.file("K01-AL02 - Der Überfall.map", &map("s4", "", 66))).unwrap();
    assert_eq!(campaigns(&library).remove(0).missing.len(), 7);
    // the campaign is off, its maps are still maps
    library.switch("atlantis-lebt", false);
    until("no campaign", || campaigns(&library).is_empty());

    // one that only its entry knows
    let maps: Vec<(String, Vec<u8>)> = (1..=10u32).map(|n| (format!("Marcus_{n}_Kapitel {n}.map"), map("s3", "", 70 + n))).collect();
    let maps: Vec<(&str, &[u8])> = maps.iter().map(|(n, d)| (n.as_str(), &d[..])).collect();
    let path = from.file("download.zip", &zip(&maps));
    let got = hand_over(&library, Order { path, source: Some("marcus-aurelius".into()), copy: false }).unwrap();
    assert_eq!(got.source.as_deref(), Some("marcus-aurelius"));
    let c = campaigns(&library).remove(0);
    assert_eq!((c.id.as_str(), c.missions.len(), c.missing.len(), c.game), ("library:s3/siedler-maps/marcus-aurelius", 10, 0, GameId::S3));
    // in the order of the numbers and not of the letters
    assert!(c.missions[1].map.name.contains("marcus_2") && c.missions[9].map.name.contains("marcus_10"), "{:?}", c.missions[1]);
    assert_eq!(c.missions[9].after, [8]);
}

#[test]
fn packs_that_become_campaigns() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let maps = zip(&[("Krieg - 02 Der Fluss.map", &map("s4", "", 64)[..]), ("Krieg - 01 Am Meer.map", &map("s4", "", 65)), ("Krieg - 10 Ende.map", &map("s4", "", 66))]);
    let got = give(&library, from.file("Mein Krieg.zip", &maps)).unwrap();
    assert!(campaigns(&library).is_empty());
    library.is_campaign(&got.ids[0], true);
    until("a campaign", || !campaigns(&library).is_empty());
    let c = campaigns(&library).remove(0);
    assert_eq!((c.title.clone(), title(&c, 0), title(&c, 1), title(&c, 2)), (Text::Game("Mein Krieg".into()), "Am Meer".into(), "Der Fluss".into(), "Ende".into()));
    assert!(holding(&library, &got.ids[0]).campaign);
    library.is_campaign(&got.ids[0], false);
    until("none", || campaigns(&library).is_empty());
}

/// Several campaigns of Settlers II in one folder, in two languages, and what
/// the original brought is not shown.
#[test]
fn a_folder_with_campaigns() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let root = "RttR_Campaigns-master";
    let put = |name: &str, title: &str| from.file(&format!("{root}/{name}"), &map("s2", title, 64));
    for n in 0..10 {
        put(&format!("Campaign_FANPaign/Basefiles/Data/MAPS/Miss20{n}.wld"), &format!("Fan {n}"));
        for language in ["English", "German"] {
            put(&format!("Campaign_2NDpaign/Basefiles/{language}/Data/Maps/MISS20{n}.WLD"), &format!("{language} {n}"));
        }
        put(&format!("Campaign_Berciq/MISS21{n}.wld"), "x");
        put(&format!("Campaign_OriginalRoman/MISS20{n}.WLD"), "x");
    }
    put("Somebody/MAPS/MISS200.WLD", "Their first");
    from.file(&format!("{root}/Somebody/MISSIONS/MIS_0000.RTX"), b"1");
    for made in [give, copy] {
        let got = made(&library, from.0.join(root)).unwrap();
        assert_eq!((got.source.as_deref(), got.maps), (Some("rttr-campaigns"), 41));
        let all = campaigns(&library);
        let ids: Vec<&str> = all.iter().map(|c| c.id.as_str()).collect();
        let known = ["library:s2/rttr-campaigns/fanpaign", "library:s2/rttr-campaigns/2ndpaign", "library:s2/rttr-campaigns/roman-campaign-2"];
        assert_eq!((all.len(), &ids[..3]), (4, &known[..]), "{ids:?}");
        assert!(all.iter().all(|c| c.missing.is_empty() && c.missions[0].id == "1"));
        assert!(all[1].missions[0].map.name.to_lowercase().contains("german"));
        assert_eq!(all[3].missions.len(), 1);
        let h = library.holdings().remove(0);
        library.forget(&h.id);
        until("gone", || library.holdings().is_empty());
    }
}

#[test]
fn what_lies_in_the_downloads() {
    let from = Folder::new();
    from.file("letter.odt", b"private");
    from.file("photos.zip", &zip(&[("a.jpg", b"x")]));
    from.file("some.zip", &zip(&[("inner.zip", b"x")]));
    from.file("broken.zip", b"PK\x03\x04");
    from.file("s3-maps-main.zip", &zip(&[("s3-maps-main/x.zip", b"x")]));
    from.file("TEX5.LBM", b"x");
    from.file("game/DATA/MAP_0_Z.LST", b"x");
    from.file("game/GFX/PALETTE/PAL5.BBM", b"x");
    from.file("not a map.map", b"x");
    let all = candidates(&from.0, &Stop::default());
    // what was added is known again
    let folder = Folder::new();
    let library = empty(&folder);
    let ground = all.iter().find(|c| c.path.ends_with("TEX5.LBM")).unwrap();
    assert!(!library.has(ground));
    give(&library, ground.path.clone()).unwrap();
    assert!(all.iter().filter(|c| library.has(c)).map(|c| &c.path).eq([&ground.path]));
    let name = |p: &Path| p.file_name().unwrap().to_string_lossy().into_owned();
    let mut found: Vec<(String, What, Option<&str>)> = all.iter().map(|c| (name(&c.path), c.what, c.source.as_deref())).collect();
    found.sort_by_key(|f| f.0.clone());
    assert_eq!(found, [
        ("TEX5.LBM".into(), What::Graphics(Graphics::Ground), None),
        ("game".into(), What::Game(GameId::S2), None),
        ("s3-maps-main.zip".into(), What::Archives, Some("su-s3")),
    ]);
}

/// What people download from a shop: its files are read, nothing is started.
#[test]
fn the_setup_of_a_game() {
    use crate::maker::{Entry, Maker, Pack};
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let entries = [
        ("{app}\\DATA\\MAP_0_Z.LST", &b"list"[..]), ("{app}\\GFX\\PALETTE\\PAL5.BBM", b"colours"), ("{app}\\S2.EXE", b"MZ"),
        ("{app}\\DOSBOX\\dosbox.exe", b"MZ"), ("{app}\\goggame-1.info", b"{}"), ("{tmp}\\more.exe", b"MZ"),
        // for another language
        ("{app}\\data\\map_0_z.lst", b"another list"),
    ].map(|(n, b)| Entry::new(n, b));
    let (exe, beside) = Maker::new([5, 6, 2], Pack::Lzma2).make(&entries);
    assert!(beside.is_empty());
    let path = from.file("setup_the_settlers_2.exe", &exe);
    let found = candidates(&from.0, &Stop::default());
    assert!(matches!(&found[..], [c] if c.what == What::Game(GameId::S2) && c.path == path));
    let got = give(&library, path.clone()).unwrap();
    assert_eq!((got.what, got.ids.len()), (What::Game(GameId::S2), 1));
    let at = got.folder.unwrap();
    let mut files: Vec<_> = wusel_library::recognise::files_in(&at, &[]);
    // (without what the library writes about itself)
    files.retain(|f| !f.starts_with('.') && !f.ends_with(".toml") && !f.ends_with(".json") && f != wusel_library::store::SOURCE_FILE);
    files.sort();
    assert_eq!(files, ["DATA/MAP_0_Z.LST", "GFX/PALETTE/PAL5.BBM", "goggame-1.info"], "only what is read");
    assert_eq!(std::fs::read(at.join("DATA/MAP_0_Z.LST")).unwrap(), b"list");
    assert!(library.has(&found[0]) && path.is_file());

    // Settlers IV has maps with letters of its language
    let four = [("{app}\\GFX\\0.gfx", &b"pictures"[..]), ("{app}\\GFX\\0.pil", b"p"), ("{app}\\Map\\User\\Das Römerdorf.map", b"a map")].map(|(n, b)| Entry::new(n, b));
    let (exe, _) = Maker::new([5, 6, 2], Pack::Lzma2).make(&four);
    let got = give(&library, from.file("setup_the_settlers_4.exe", &exe)).unwrap();
    assert_eq!(got.what, What::Game(GameId::S4));
    assert_eq!(std::fs::read(got.folder.unwrap().join("Map/User/Das Römerdorf.map")).unwrap(), b"a map");

    // half of one, any other program, and one that is damaged
    let (exe, beside) = Maker { slices: Some(30), ..Maker::new([5, 6, 2], Pack::Not) }.make(&entries);
    assert!(beside.len() > 1);
    let half = from.file("half/setup.exe", &exe);
    assert_eq!(give(&library, half), Err(Error::Part("setup-1.bin".into())));
    let program = from.file("program.exe", b"MZ and more");
    assert_eq!(give(&library, program), Err(Error::ForeignArchive(wusel_library::Foreign::Program)));
    let (mut exe, _) = Maker::new([5, 6, 2], Pack::Not).make(&entries);
    let last = exe.len() - 200;
    exe.truncate(last);
    assert!(give(&library, from.file("short.exe", &exe)).is_err());
}

/// Not in the program at all: what could go wrong is found with the many.
#[test]
fn thousands_of_maps_from_five_sources() {
    let (folder, from) = (Folder::new(), Folder::new());
    let library = empty(&folder);
    let mut size = 0;
    let mut maps = |game: &str, start: &str| -> Vec<(String, Vec<u8>)> {
        let mut one = |n| {
            size += 1;
            (format!("{start}Karte Nummer {n}.map"), map(game, "", 64 + size))
        };
        (0..500).map(&mut one).collect()
    };
    let packed = |m: Vec<(String, Vec<u8>)>| zip(&m.iter().map(|(n, d)| (n.as_str(), &d[..])).collect::<Vec<_>>());
    let begin = std::time::Instant::now();
    let packs = [
        ("s4-maps-main.zip", packed(maps("s4", "s4-maps-main/Maps/"))),
        ("s3-maps-main.zip", packed(maps("s3", "s3-maps-main/Maps/"))),
        ("Turnier.zip", packed(maps("s4", "Turnier/"))),
        ("Alte Karten.zip", packed(maps("s3", ""))),
    ];
    for (name, data) in &packs {
        let got = give(&library, from.file(name, data)).unwrap();
        assert_eq!((got.maps, got.ids.len()), (500, 1), "{name}");
    }
    for (name, data) in maps("s4", "Ordner/") {
        from.file(&name, &data);
    }
    assert_eq!(give(&library, from.0.join("Ordner")).unwrap().maps, 500);
    println!("2500 maps in {:?}", begin.elapsed());
    assert_eq!(library.holdings().iter().map(|h| h.maps).sum::<usize>(), 2500);
    let begin = std::time::Instant::now();
    assert!(campaigns(&library).is_empty());
    let some = library.installed()[2].clone();
    assert!(library.of_map(&some.path(&some.maps[77])).is_some());
    println!("campaigns and one map in {:?}", begin.elapsed());
    assert!(begin.elapsed().as_secs() < 2);
}
