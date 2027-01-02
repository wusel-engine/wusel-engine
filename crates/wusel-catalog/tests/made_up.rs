// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything with files made here, without any game.

use std::path::{Path, PathBuf};
use wusel_catalog::campaigns::{self, Difficulty, Kind, of_map};
use wusel_catalog::*;
use wusel_match::GameId;

/// An empty folder of this test's own.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, data: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, data).unwrap();
    path
}

/// Settlers II: water around an island of the terrain `ground`, two players.
fn s2_map(title: &str, landscape: u8, ground: u8, w: u16, h: u16) -> Vec<u8> {
    let mut f = b"WORLD_V1.0".to_vec();
    let mut name = title.as_bytes().to_vec();
    name.resize(20, 0);
    f.extend(name);
    f.extend([w.to_le_bytes(), h.to_le_bytes()].concat());
    f.extend([landscape, 2]);
    let mut author = b"Somebody".to_vec();
    author.resize(20, 0);
    f.extend(author);
    f.extend([0xFF; 28]); // headquarters, not used
    f.extend([0; 8]);
    f.extend([0; 250 * 9]);
    f.extend(0x2711u16.to_le_bytes());
    f.extend([0; 4]);
    f.extend([w.to_le_bytes(), h.to_le_bytes()].concat());
    for layer in 0..14 {
        f.extend(0x2710u16.to_le_bytes());
        f.extend([0; 4]);
        f.extend([w.to_le_bytes(), h.to_le_bytes(), 1u16.to_le_bytes()].concat());
        f.extend((w as u32 * h as u32).to_le_bytes());
        for y in 0..h {
            for x in 0..w {
                let land = (w / 4..w * 3 / 4).contains(&x) && (h / 4..h * 3 / 4).contains(&y);
                let start = [(w / 4, h / 4), (w / 2, h / 2)].iter().position(|&p| p == (x, y));
                f.push(match (layer, start) {
                    (1 | 2, _) => if land { ground } else { 5 },
                    (4, Some(player)) => player as u8,
                    (5, Some(_)) => 0x80,
                    _ => 0,
                });
            }
        }
    }
    f.push(0xFF);
    f
}

/// Settlers III: parts with encrypted contents.
fn s3_map(version: u32, single: bool, size: u32, ground: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let words = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let mut players = Vec::new();
    for i in 0..2 {
        players.extend(words(&[i, size / 4, size / 2 + i]));
        players.extend([0; 33]);
    }
    let mut area = words(&[size]);
    for y in 0..size {
        for x in 0..size {
            area.extend([20, ground(x, y), 0, 255, 0, 0]);
        }
    }
    let mut f = words(&[0, version]);
    for (kind, plain) in [(1u16, words(&[single as u32, 2, 2, 0, 0, 0])), (6, area), (2, players)] {
        f.extend(kind.to_le_bytes());
        f.extend([0, 0]);
        f.extend((plain.len() as u32 + 8).to_le_bytes());
        let mut key = kind as u8;
        f.extend(plain.iter().map(|&p| {
            let b = p ^ key;
            key = key << 1 ^ p;
            b
        }));
    }
    f
}

/// Settlers IV; `control`: who plays each place.
fn s4_map(version: u32, kind: u32, flags: u16, control: &[u8], size: u16, ground: impl Fn(u16, u16) -> u8) -> Vec<u8> {
    let mut general = vec![0u8; 24];
    general[0..4].copy_from_slice(&kind.to_le_bytes());
    general[4] = control.len() as u8;
    general[8] = 2;
    general[12..14].copy_from_slice(&size.to_le_bytes());
    general[0x14..0x16].copy_from_slice(&flags.to_le_bytes());
    let mut players = Vec::new();
    for i in 0..control.len() as u32 {
        players.extend([255u32, size as u32 / 2, 10 + i * 10].iter().flat_map(|v| v.to_le_bytes()));
        players.extend([0; 33]);
    }
    let mut teams = vec![0u8; 0x21];
    for (i, c) in control.iter().enumerate() {
        teams.extend([i as u8, *c]);
    }
    let cells = |f: &dyn Fn(u16, u16) -> [u8; 4]| {
        (0..size).flat_map(|y| (0..size).flat_map(move |x| f(x, y))).collect::<Vec<u8>>()
    };
    let land = cells(&|x, y| [10, ground(x, y), 8, 0]);
    let trees = cells(&|x, y| [if (x, y) == (5, 5) { 3 } else { 0 }, 0, 0, 0]);
    wusel_formats::map::write_map(
        version,
        &[
            (1, 0, 0, general),
            (6, 0, size.into(), trees),
            (13, 0, size.into(), land),
            (2, 0, 0, players),
            (3, 0, 0, teams),
            (14, 0, 0, b"The title@A line@The text\r\nwith two lines\0".to_vec()),
            (15, 0, 0, b"A tip\0".to_vec()),
        ],
    )
}

fn pixel(p: &Picture, x: f32, y: f32) -> [u8; 4] {
    let i = (y as usize * p.width as usize + x as usize) * 4;
    p.rgba[i..i + 4].try_into().unwrap()
}

fn read(dir: &Path, cache: Option<&Path>) -> MapList {
    let request = Request {
        games: Some(Vec::new()),
        own_folders: vec![dir.to_path_buf()],
        cache: cache.map(Into::into),
        ..Request::new(Language::English)
    };
    let mut list = MapList::start(request);
    list.wait();
    list
}

fn by_name<'a>(list: &'a MapList, name: &str) -> &'a MapEntry {
    let found = list.maps.iter().find(|m| m.name == Text::Game(name.into()));
    found.unwrap_or_else(|| panic!("no map {name} in {:?}", list.maps))
}

#[test]
fn heads_of_all_formats() {
    let dir = folder("heads");
    write(&dir, "a/ICE.SWD", &s2_map("Cold Island", 2, 8, 64, 32));
    write(&dir, "a/b/amazons.map", &s3_map(11, true, 64, |_, _| 64));
    write(&dir, "old_one.MAP", &s3_map(10, false, 64, |x, _| if x < 30 { 16 } else { 0 }));
    write(&dir, "alone.map", &s4_map(31, 1, 0, &[1, 2, 2], 64, |_, _| 16));
    write(&dir, "together.map", &s4_map(40, 2, 0, &[1, 1, 2], 64, |_, _| 81));
    write(&dir, "new.edm", &s4_map(31, 0, 0x203, &[1, 0, 0, 0], 64, |_, _| 128));
    let list = read(&dir, None);
    assert_eq!((list.maps.len(), &list.broken[..], list.done), (6, &[][..], true));
    assert_eq!(list.stats.files, 6);

    let m = by_name(&list, "Cold Island");
    assert_eq!((m.game, m.source.as_str(), m.author.as_deref()), (GameId::S2, "s2", Some("Somebody")));
    assert_eq!((m.width, m.height, m.players, m.land, m.own), (64, 32, 2, Some(Land::Winter), true));
    assert_eq!((m.extent(), m.size_class()), ((256, 128), Some(SizeClass::Small)));
    let m = by_name(&list, "amazons");
    assert_eq!((m.game, m.width, m.players, m.land), (GameId::S3, 64, 2, Some(Land::Desert)));
    assert_eq!((m.single_player, m.needs.as_deref()), (true, Some("s3:amazons")));
    let m = by_name(&list, "old one");
    assert_eq!((m.game, m.single_player, m.needs.as_deref(), m.land), (GameId::S3, false, None, Some(Land::Green)));
    let m = by_name(&list, "alone");
    assert_eq!((m.game, m.players, m.single_player, m.coop), (GameId::S4, 3, true, false));
    let m = by_name(&list, "together");
    assert_eq!((m.single_player, m.coop, m.needs.as_deref(), m.land), (false, true, Some("s4:add-on"), Some(Land::Swamp)));
    let m = by_name(&list, "new");
    assert_eq!((m.players, m.needs.as_deref(), m.new_world, m.land), (4, Some("s4:new-world"), true, Some(Land::Winter)));

    // (those of Settlers IV here have a text, the others nothing of their own)
    let asks: Vec<_> = ["Cold Island", "amazons", "old one", "alone", "together", "new"].map(|n| by_name(&list, n).asks).into();
    assert_eq!(asks, [false, false, false, true, true, true]);

    let d = describe(by_name(&list, "alone"), None, Language::French).unwrap();
    assert_eq!((d.title.as_str(), d.tips.as_str()), ("The title", "A tip"));
    assert_eq!(d.text, "A line\n\nThe text\nwith two lines");
    assert_eq!(describe(by_name(&list, "Cold Island"), None, Language::French), None);
}

/// Whoever saves a map in the editor finds it in the list, whichever game it is for.
#[test]
fn maps_of_the_editor() {
    use wusel_map::doc::{Document, Game, Player, Text as Words, TextKind};
    let dir = folder("editor");
    let all = [(Game::S1, GameId::S1), (Game::S2, GameId::S2), (Game::S3, GameId::S3), (Game::S4, GameId::S4), (Game::Widelands, GameId::Wl)];
    for (ground, _) in all {
        let mut e = wusel_map::edit::Editor::new(Document::new(ground, 0, 64, 64).unwrap());
        e.edit_info("test", |i| {
            i.title = format!("Hills of {}", ground.prefix());
            i.author = "Somebody".into();
            i.players = vec![Player { start: Some((20, 20)), ..Player::default() }, Player { start: Some((40, 44)), ..Player::default() }];
            let text = |language: &str, text: &str| Words { kind: TextKind::Description, language: language.into(), text: text.into() };
            i.texts = vec![text("*", "Two hills"), text("de", "Zwei Hügel")];
        });
        wusel_map::file::save(e.doc(), &dir.join(format!("{}.wuselmap", ground.prefix()))).unwrap();
    }
    let list = read(&dir, None);
    assert_eq!((list.maps.len(), &list.broken[..]), (5, &[][..]));
    for (ground, game) in all {
        let m = by_name(&list, &format!("Hills of {}", ground.prefix()));
        assert_eq!((m.game, m.width, m.height, m.players, m.author.as_deref(), m.own), (game, 64, 64, 2, Some("Somebody"), true));
        assert!(m.land.is_some(), "{game:?}");
        let path = m.path().unwrap();
        let picture = preview(path, 100, 100).unwrap();
        assert_eq!(picture.starts.len(), 2, "{game:?}");
        let text = |l| describe(m, None, l).unwrap().text;
        assert_eq!((text(Language::German), text(Language::French)), ("Zwei Hügel".into(), "Two hills".into()), "{game:?}");
    }

    // the file for the original game lies beside it: the one that was written last is listed
    let (own, original) = (dir.join("s3.wuselmap"), dir.join("s3.map"));
    write(&dir, "s3.map", &s3_map(10, false, 64, |_, _| 16));
    let from = std::fs::metadata(&own).unwrap().modified().unwrap();
    for (later, listed) in [(10, &original), (-10, &own)] {
        let when = if later > 0 { from + std::time::Duration::from_secs(10) } else { from - std::time::Duration::from_secs(10) };
        std::fs::File::options().write(true).open(&original).unwrap().set_modified(when).unwrap();
        let list = read(&dir, None);
        let of_s3: Vec<_> = list.maps.iter().filter(|m| m.game == GameId::S3).filter_map(|m| m.path()).collect();
        assert_eq!((list.maps.len(), of_s3), (5, vec![listed.as_path()]));
    }
}

#[test]
fn damaged_files_are_named_and_do_no_harm() {
    let dir = folder("damaged");
    let good = [
        ("s2.wld", s2_map("X", 0, 8, 16, 16)),
        ("s3.map", s3_map(10, false, 32, |_, _| 16)),
        ("s4.map", s4_map(31, 0, 0, &[1, 1], 32, |_, _| 16)),
    ];
    for (name, data) in &good {
        // Cut off or changed anywhere: a result or an error, never a crash.
        for n in 0..60 {
            let mut d = data.clone();
            let at = d.len() * n / 60;
            if n % 2 == 0 {
                d.truncate(at);
            } else {
                let end = (at + 4).min(d.len());
                d[at..end].fill(0xFF);
                d[n] ^= 0x5A;
            }
            write(&dir, &format!("{n:02}{name}"), &d);
        }
    }
    write(&dir, "empty.map", b"");
    write(&dir, "text.wld", b"no map at all");
    write(&dir, "readme.txt", b"not looked at");
    let list = read(&dir, None);
    assert_eq!(list.stats.files, 182);
    assert!(list.maps.len() > 30 && list.broken.len() > 20, "{} {}", list.maps.len(), list.broken.len());
    for m in &list.maps {
        _ = preview(m.path().unwrap(), 40, 30);
        _ = describe(m, None, Language::German);
    }
    assert!(preview(&dir.join("empty.map"), 10, 10).is_err());
    assert!(preview(&dir.join("not there.map"), 10, 10).is_err());
}

#[test]
fn second_start_uses_the_cache() {
    let (dir, cache) = (folder("cached"), folder("cache"));
    for i in 0..5 {
        write(&dir, &format!("map{i}.map"), &s3_map(10, false, 64, move |_, _| if i == 0 { 64 } else { 16 }));
    }
    write(&dir, "bad.wld", b"WORLD_V1.0 and nothing more");
    let sorted = |l: &MapList| {
        let mut maps = l.maps.clone();
        maps.sort_by_key(|m| m.path().map(PathBuf::from));
        (maps, l.broken.clone())
    };
    let first = read(&dir, Some(&cache));
    assert_eq!((first.stats.files, first.stats.known, first.maps.len(), first.broken.len()), (6, 0, 5, 1));
    let second = read(&dir, Some(&cache));
    assert_eq!(second.stats.known, 6);
    assert_eq!(sorted(&first), sorted(&second));

    // a changed, a new and a deleted file
    write(&dir, "map1.map", &s3_map(10, false, 32, |_, _| 128));
    write(&dir, "map9.map", &s3_map(10, false, 64, |_, _| 16));
    std::fs::remove_file(dir.join("map2.map")).unwrap();
    let third = read(&dir, Some(&cache));
    assert_eq!((third.stats.files, third.stats.known, third.maps.len()), (6, 4, 5));
    assert_eq!((by_name(&third, "map1").width, by_name(&third, "map1").land), (32, Some(Land::Winter)));

    // a damaged file of results costs time, nothing else
    for text in ["{\"version\":1,\"files\":{\"x\":", "[]", "{\"version\":77,\"files\":{}}"] {
        std::fs::write(cache.join("maps.json"), text).unwrap();
        let l = read(&dir, Some(&cache));
        assert_eq!((l.stats.known, l.maps.len()), (0, 5));
        assert_eq!(sorted(&l), sorted(&third));
    }
}

#[test]
fn results_come_while_reading() {
    let dir = folder("polled");
    for i in 0..80 {
        write(&dir, &format!("{i}.map"), &s3_map(10, false, 32, |_, _| 16));
    }
    let request = Request { games: Some(vec![]), own_folders: vec![dir.clone(), dir.clone()], ..Request::new(Language::German) };
    let mut list = MapList::start(request);
    let begin = std::time::Instant::now();
    while !list.done && begin.elapsed().as_secs() < 30 {
        let before = list.maps.len();
        if !list.poll() {
            assert_eq!(list.maps.len(), before);
            std::thread::yield_now();
        }
    }
    // the folder was given twice, the maps are there once
    assert_eq!((list.done, list.maps.len()), (true, 80));
    assert!(list.maps.iter().all(|m| m.land == Some(Land::Green)));
    assert!(!list.poll());
    // giving up early ends the thread and waits for nothing
    drop(MapList::start(Request { games: Some(vec![]), own_folders: vec![dir], ..Request::new(Language::German) }));
}

/// A source that is switched off lies in the folder of the others.
#[test]
fn folders_that_are_left_out() {
    let dir = folder("left_out");
    for f in ["su/a.map", "su/deep/er/and/deeper/still/deeper/b.map", "own/c.map"] {
        write(&dir, f, &s3_map(10, false, 32, |_, _| 16));
    }
    let read = |without: Vec<PathBuf>| {
        let mut list = MapList::start(Request { games: Some(vec![]), own_folders: vec![dir.clone()], without, ..Request::new(Language::German) });
        list.wait();
        list.maps.len()
    };
    assert_eq!(read(vec![]), 3);
    assert_eq!(read(vec![dir.join("su"), dir.join("nowhere")]), 1);
    assert_eq!(read(vec![dir.join("su/deep")]), 2);
}

/// A map of a kind this crate does not know: a folder with one file in it.
#[test]
fn another_format_needs_no_new_types() {
    let dir = folder("other_format");
    write(&dir, "Lake.pond/size", &[9, 7]);
    write(&dir, "plain.map", &s3_map(10, false, 32, |_, _| 16));
    let format = Format {
        game: GameId::S2,
        source: "ponds",
        endings: &["pond"],
        fits: |first| first.is_empty(),
        head: |path| {
            let size = std::fs::read(path.join("size")).map_err(|e| e.to_string())?;
            Ok(Head { width: size[0].into(), height: size[1].into(), players: 3, ..Head::default() })
        },
        ground: |_, _| {
            let ice = Cell { surface: Surface::Ice, ..Cell::default() };
            Ok(Ground { width: 9, cells: vec![ice; 63], grid: Grid::Square, starts: vec![], shelf: 2, relief: 0.1 })
        },
    };
    let mut request = Request { games: Some(vec![]), own_folders: vec![dir], ..Request::new(Language::English) };
    request.formats.push(format);
    let mut list = MapList::start(request);
    list.wait();
    assert_eq!(list.maps.len(), 2);
    let m = by_name(&list, "Lake");
    assert_eq!((m.source.as_str(), m.width, m.height, m.land), ("ponds", 9, 7, Some(Land::Winter)));
}

#[test]
fn pictures() {
    let dir = folder("pictures");
    let island = |x: u32, y: u32| if (16..48).contains(&x) && (16..48).contains(&y) { 16 } else { 0 };
    let s2 = write(&dir, "a.wld", &s2_map("A", 0, 8, 32, 32));
    let s3 = write(&dir, "b.map", &s3_map(10, false, 64, island));
    let s4 = write(&dir, "c.map", &s4_map(31, 0, 0, &[1, 1], 64, |x, y| island(x.into(), y.into())));
    let mut green = Vec::new();
    for path in [&s2, &s3, &s4] {
        let ground = (format_of(path, &FORMATS).unwrap().ground)(path, true).unwrap();
        assert_eq!(ground.starts.len(), 2);
        for (w, h) in [(300, 200), (40, 200), (1, 1), (1024, 1024), (5000, 3)] {
            let p = ground.picture(w, h);
            assert_eq!((p.width, p.height), (w.min(1024), h.min(1024)));
            assert_eq!(p.rgba.len(), (p.width * p.height * 4) as usize);
            for s in &p.starts {
                assert!((0.0..=p.width as f32).contains(&s.x) && (0.0..=p.height as f32).contains(&s.y), "{s:?}");
            }
        }
        // as wide as the land: land in the middle, sea at the edge
        let p = ground.picture(400, (400.0 / ground.aspect()).round() as u32);
        let (middle, edge) = (pixel(&p, 200.0, p.height as f32 / 2.0), pixel(&p, 200.0, 2.0));
        assert!(middle[1] > middle[2] && middle[3] == 255, "{path:?} {middle:?}");
        assert!(edge[2] > edge[1] && edge[3] == 255, "{path:?} {edge:?}");
        green.push(middle);
        let opaque = p.rgba.chunks(4).filter(|c| c[3] > 0).count();
        let share = opaque as f32 / (p.width * p.height) as f32;
        assert!(share > 0.6, "{path:?}: {share} of the picture is land or sea");
    }
    // one look: the same meadow has the same colour in III and IV
    assert_eq!(green[1], green[2]);

    // The first player of the Settlers II map starts at its island's corner.
    let ground = (FORMATS[0].ground)(&s2, true).unwrap();
    let p = ground.picture(650, (650.0 / ground.aspect()) as u32);
    let s = p.starts[0];
    let around = |dx: f32, dy: f32| pixel(&p, s.x + dx, s.y + dy);
    assert!(around(40.0, 40.0)[1] > around(40.0, 40.0)[2]);
    assert!(around(-60.0, -60.0)[2] > around(-60.0, -60.0)[1]);
    // The corners of a skewed map are clear.
    let p = preview(&s3, 300, 200).unwrap();
    assert_eq!(pixel(&p, 2.0, 40.0)[3], 0);
    assert_eq!(pixel(&p, 297.0, 160.0)[3], 0);
    // A random map has no file.
    let params = wusel_game::randmap::Params { size: 256, ..Default::default() };
    let p = preview(Path::new(&wusel_game::randmap::name_of(&params)), 200, 120).unwrap();
    assert_eq!(p.starts.len(), 2);
}

/// A pond, or the water around the land of a map, is no sea; whoever wants to play with ships would be disappointed.
#[test]
fn what_a_sea_is() {
    use wusel_catalog::{Cell, Grid, Ground, Surface};
    let of = |water: usize, surface| {
        let cells = (0..1000).map(|n| Cell { surface: if n < water { surface } else { Surface::Grass }, ..Cell::default() }).collect();
        Ground { width: 50, cells, grid: Grid::Square, starts: Vec::new(), shelf: 0, relief: 0.0 }
    };
    assert!(of(300, Surface::Water).sea() && !of(60, Surface::Water).sea() && !of(300, Surface::Moor).sea());
}

#[test]
fn searching_and_sorting() {
    let map = |game: GameId, name: &str, size: u32, players: u8, land| MapEntry {
        name: Text::Game(name.into()),
        what: What::File(format!("/maps/{players}_file.map").into()),
        width: size,
        height: size,
        players,
        land,
        ..random_maps(game)
    };
    let mut maps = vec![
        map(GameId::S4, "Insel 10", 512, 4, Some(Land::Green)),
        map(GameId::S2, "Große Ägäis", 160, 6, Some(Land::Desert)),
        map(GameId::S3, "insel 2", 768, 2, None),
        map(GameId::S2, "\"Eiland\"", 64, 2, Some(Land::Winter)),
        random_maps(GameId::S4),
        random_maps(GameId::S1),
    ];
    maps[1].author = Some("Zoë".into());
    (maps[0].sea, maps[1].sea) = (Some(true), Some(false));
    let all = Filter { language: Language::German, ..Filter::default() };
    let names = |ids: Vec<usize>| ids.into_iter().map(|i| maps[i].name.show(Language::German)).collect::<Vec<_>>();
    assert_eq!(
        names(find(&maps, &all, SortBy::Name, false)),
        ["\"Eiland\"", "Große Ägäis", "insel 2", "Insel 10", "Zufällige Weltnummer", "Zufallskarte"]
    );
    let text = |t: &str| names(find(&maps, &Filter { text: t.into(), ..all.clone() }, SortBy::Name, false));
    assert_eq!(text("INSEL"), ["insel 2", "Insel 10"]);
    assert_eq!(text("agais gross"), ["Große Ägäis"]);
    assert_eq!(text("zoe"), ["Große Ägäis"]);
    assert_eq!(text("4_file"), ["Insel 10"]);
    assert_eq!(text("zufall"), ["Zufällige Weltnummer", "Zufallskarte"]);
    assert!(text("nothing").is_empty());
    let by = |f: Filter, by, down| find(&maps, &f, by, down);
    let games = Filter { games: vec![GameId::S2], ..all.clone() };
    // 160 x 160 of Settlers II are 640 x 640 of the others
    assert_eq!(by(games, SortBy::Size, true), [1, 3]);
    assert_eq!(by(Filter { sizes: vec![SizeClass::Large], ..all.clone() }, SortBy::Size, false), [5, 4, 1, 2]);
    assert_eq!(by(Filter { players: Some(4..=6), ..all.clone() }, SortBy::Players, false), [0, 5, 1, 4]);
    assert_eq!(by(Filter { lands: vec![Land::Winter], games: vec![GameId::S2, GameId::S3], ..all.clone() }, SortBy::Name, false), [3]);
    // a map nobody has looked at yet is in neither, a random one can have a sea
    assert_eq!(by(Filter { sea: Some(true), ..all.clone() }, SortBy::Name, false), [0, 5, 4]);
    assert_eq!(by(Filter { sea: Some(false), ..all }, SortBy::Name, false), [1, 5, 4]);
    assert_eq!(fold("ÄÖÜ Straße Łódź É e\u{301}"), "aou strasse lodz e e");
}

#[test]
fn all_campaigns_without_any_game() {
    let counts = [
        (GameId::S1, vec![("s1:missions", 30), ("s1:training", 6)]),
        (GameId::S2, vec![("s2:roman", 10), ("s2:world", 9), ("s2:tutorial", 8)]),
        (
            GameId::S3,
            vec![
                ("s3:roman", 8),
                ("s3:egyptian", 8),
                ("s3:asian", 8),
                ("s3:cd_roman", 8),
                ("s3:cd_egyptian", 8),
                ("s3:cd_asian", 8),
                ("s3:amazon", 12),
                ("s3:gods", 12),
                ("s3:tutorial", 1),
            ],
        ),
        (
            GameId::S4,
            vec![
                ("s4:roman", 3),
                ("s4:viking", 3),
                ("s4:maya", 3),
                ("s4:dark", 12),
                ("s4:trojan", 12),
                ("s4:ao_roman", 4),
                ("s4:ao_viking", 4),
                ("s4:ao_maya", 4),
                ("s4:ao_settle", 4),
                ("s4:md_dark", 5),
                ("s4:md_historical", 5),
                ("s4:md_conquer", 5),
                ("s4:md_eco", 3),
                ("s4:md_conflict", 3),
                ("s4:md_bonus", 1),
                ("s4:md2_roman", 5),
                ("s4:md2_viking", 5),
                ("s4:md2_trojan", 5),
                ("s4:md2_maya", 5),
                ("s4:xmd3_roman", 4),
                ("s4:xmd3_viking", 4),
                ("s4:xmd3_trojan", 4),
                ("s4:xmd3_maya", 4),
                ("s4:tutorial", 12),
            ],
        ),
    ];
    for (game, counts) in counts {
        let list = campaigns::of(game, None, Language::German);
        // These ids are in players' progress files: they must never change.
        let found: Vec<(&str, usize)> = list.iter().map(|c| (c.id.as_str(), c.missions.len())).collect();
        assert_eq!(found, counts);
        for c in &list {
            assert!(!c.ready() && !c.installed && !c.missing.is_empty(), "{}", c.id);
            let title = c.title.show(Language::German);
            assert!(!title.is_empty() && !title.starts_with("catalog-"), "{title}");
            let mut ids: Vec<&str> = c.missions.iter().map(|m| m.id.as_str()).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), c.missions.len());
            for (i, m) in c.missions.iter().enumerate() {
                assert!(!m.title.show(Language::Russian).starts_with("catalog-"), "{:?}", m.title);
                assert!(m.after.iter().all(|&a| a < i), "{} {}", c.id, m.id);
                assert_eq!(m.path(), None);
                assert!(game != GameId::S1 || wusel_catalog::worlds::path(&m.map.name[..16], 3).is_some_and(|p| p.to_str() == Some(&m.map.name)));
            }
        }
    }
}

#[test]
fn a_few_files_of_a_game() {
    let dir = folder("some_files");
    write(&dir, "data/Maps/miss200.wld", &s2_map("I - The Start", 0, 8, 16, 16));
    write(&dir, "DATA/MAPS2/JAPAN.WLD", &s2_map("J", 0, 8, 16, 16));
    let list = campaigns::of(GameId::S2, Some(&dir), Language::English);
    let roman = &list[0];
    // two folders of the same name in different case: either is found
    // (the lessons need no files of their own)
    assert!(list[2].ready());
    let found: usize = list[..2].iter().map(|c| c.missions.iter().filter(|m| m.path().is_some()).count()).sum();
    assert!(roman.installed && !roman.ready() && found >= 1);
    if roman.missions[0].path().is_some() {
        assert_eq!(roman.missions[0].title, Text::Game("I - The Start".into()));
    }
    assert_eq!(roman.missions[1].title, Text::numbered("catalog-chapter", 2));
    assert_eq!(roman.missing.len() + list[1].missing.len(), 19 - found);
}

#[test]
fn missions_open_in_a_row_or_by_choice() {
    let s4 = campaigns::of(GameId::S4, None, Language::English);
    let dark = s4.iter().find(|c| c.id == "s4:dark").unwrap();
    let mut p = Progress::default();
    let open = |p: &Progress| p.open_missions(dark).iter().filter(|&&o| o).count();
    assert_eq!((open(&p), p.next_mission(dark)), (1, Some(0)));
    assert!(p.won("s4:dark", "1", Win::default()));
    assert!(!p.won("s4:dark", "1", Win::default()));
    assert_eq!((open(&p), p.next_mission(dark)), (2, Some(1)));
    // a win further on (from another device) opens everything before it
    p.won("s4:dark", "5", Win::default());
    assert_eq!(p.open_missions(dark)[..7], [true, true, true, true, true, true, false]);
    assert_eq!(p.next_mission(dark), Some(1));
    // what somebody opened is open, and nothing more; it is kept, also on another device
    p.open_anyway("s4:dark", ["9".into()]);
    assert_eq!(p.open_missions(dark)[6..], [false, false, true, false, false, false]);
    assert!(p.win("s4:dark", "9").is_none() && p.next_mission(dark) == Some(1));
    let mut other = Progress::parse(&p.to_text()).unwrap();
    assert_eq!(other, p);
    other.open_anyway("s4:dark", ["12".into()]);
    p.merge(other);
    assert_eq!(p.open_missions(dark)[6..], [false, false, true, false, false, true]);

    let world = &campaigns::of(GameId::S2, None, Language::English)[1];
    assert_eq!(world.kind, Kind::MissionCd);
    assert_eq!(p.open_missions(world), [true; 9]);
    let (c, m) = of_map(&s4, Path::new("/somewhere/ao_TROJAN07.map")).unwrap();
    assert_eq!((c.id.as_str(), m.id.as_str()), ("s4:trojan", "7"));
    assert!(of_map(&s4, Path::new("other.map")).is_none());
}

/// Every lesson of Settlers II and IV says what it is about, in every language, with its number.
#[test]
fn lessons_have_names() {
    for language in [Language::English, Language::German, Language::French, Language::Spanish, Language::Russian, Language::Chinese] {
        for (game, id) in [(GameId::S2, "s2:tutorial"), (GameId::S4, "s4:tutorial")] {
            let all = campaigns::of(game, None, language);
            let c = all.iter().find(|c| c.id == id).unwrap();
            let names: Vec<String> = c.missions.iter().map(|m| m.title.show(language)).collect();
            for (i, name) in names.iter().enumerate() {
                let (count, about) = name.split_once(" · ").unwrap_or_else(|| panic!("{language:?}: {name}"));
                assert!(count.ends_with(&format!(" {}", i + 1)) && !about.is_empty(), "{language:?}: {name}");
                assert!(names.iter().filter(|n| n.ends_with(&format!(" · {about}"))).count() == 1, "{language:?}: {name} twice");
            }
        }
    }
    assert_eq!(campaigns::lesson(8).show(Language::German), "Tutorial 8 · Soldaten");
}

/// Missions in no order (the lessons): after one of them comes the next, not the first again.
#[test]
fn after_a_lesson_comes_the_next() {
    let s4 = campaigns::of(GameId::S4, None, Language::English);
    let mut c = s4.iter().find(|c| c.id == "s4:dark").unwrap().clone();
    let mut p = Progress::default();
    // (in a row it is always the one that follows, also when that one is won)
    p.won(&c.id, "3", Win::default());
    assert_eq!((p.mission_after(&c, "2"), p.mission_after(&c, "12")), (Some(2), Some(0)));
    c.missions.iter_mut().for_each(|m| m.after.clear());
    assert_eq!((p.mission_after(&c, "2"), p.mission_after(&c, "5")), (Some(3), Some(5)));
    p.won(&c.id, "12", Win::default());
    assert_eq!((p.mission_after(&c, "12"), p.mission_after(&c, "none")), (Some(0), None));
}

#[test]
fn progress_is_kept_whatever_is_in_the_file() {
    let dir = folder("progress");
    let text = r#"{
        "version": 9, "last": "wl:frisians", "theme": {"a": [1, 2]},
        "campaigns": {
            "s4:roman": {"last": "2", "difficulty": "nightmare", "note": "mine",
                "won": {"1": {"difficulty": "easy", "at": 5, "medal": "gold"}, "2": "yes", "3": {"seconds": "many"}}},
            "wl:frisians": {"won": {"fri01": {}}},
            "s3:roman": 7
        }}"#;
    std::fs::write(dir.join("campaigns.json"), text).unwrap();
    let (mut p, damage) = Progress::open(&dir);
    assert_eq!(damage, None);
    assert_eq!(p.win("s4:roman", "1"), Some(&p.campaigns["s4:roman"].won["1"]));
    assert_eq!((p.win("s4:roman", "2"), p.win("wl:frisians", "fri01").is_some()), (None, true));
    p.started("s4:roman", "2", Some(Difficulty::Normal), 100);
    p.won("s4:roman", "2", Win::new(Some(Difficulty::Normal), Some(200), Some(90)));
    p.save(&dir).unwrap();

    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("campaigns.json")).unwrap()).unwrap();
    assert_eq!((&v["version"], &v["theme"]["a"][1]), (&9.into(), &2.into()));
    let roman = &v["campaigns"]["s4:roman"];
    assert_eq!((&roman["note"], &roman["difficulty"]), (&"mine".into(), &"normal".into()));
    assert_eq!((&roman["won"]["1"]["medal"], &roman["won"]["3"]["seconds"]), (&"gold".into(), &"many".into()));
    assert_eq!((&roman["won"]["2"]["seconds"], &v["campaigns"]["s3:roman"]), (&90.into(), &7.into()));
    assert_eq!(Progress::open(&dir), (p.clone(), None));

    // Half a file: the copy from before the last save is used.
    p.won("s4:roman", "3", Win::default());
    p.save(&dir).unwrap();
    std::fs::write(dir.join("campaigns.json"), "{\"version\": 1, \"camp").unwrap();
    let (back, damage) = Progress::open(&dir);
    assert!(damage.unwrap().from_backup);
    assert!(back.win("s4:roman", "2").is_some() && back.win("s4:roman", "3").is_none());
    assert!(dir.join("campaigns.damaged.json").exists());
    // saving now must not put the damage into the good copy
    back.save(&dir).unwrap();
    assert_eq!(Progress::open(&dir), (back, None));
    assert_eq!(Progress::open(&folder("no_progress")), (Progress::default(), None));
}

#[test]
fn earlier_progress_is_taken_over() {
    let dir = folder("earlier");
    let old = "# Wusel Engine campaign progress: won missions\nwon = roman01\nwon = ao_trojan12\r\nwon = md_bonus\n\
               won = mcd2_maya5\nwon = Tutorial03\nwon = my own map\nwon = \nnonsense\n";
    std::fs::write(dir.join("progress.cfg"), old).unwrap();
    let (p, _) = Progress::open(&dir);
    for (campaign, mission) in [
        ("s4:roman", "1"),
        ("s4:trojan", "12"),
        ("s4:md_bonus", "1"),
        ("s4:md2_maya", "5"),
        ("s4:tutorial", "3"),
        ("s4:other", "my own map"),
    ] {
        assert!(p.win(campaign, mission).is_some(), "{campaign} {mission}");
    }
    assert_eq!(p.campaigns.len(), 6);
    // Again after the first save: a better win stays.
    let mut p = p;
    p.won("s4:roman", "1", Win::new(Some(Difficulty::Normal), Some(7), Some(60)));
    p.save(&dir).unwrap();
    assert_eq!(Progress::open(&dir).0, p);
    assert_eq!(p.import_old(old), 0);

    // Every map of every Settlers IV campaign has a place.
    for c in campaigns::of(GameId::S4, None, Language::English) {
        for m in &c.missions {
            let stem = Path::new(&m.map.name).file_stem().unwrap().to_string_lossy().to_lowercase();
            let mut p = Progress::default();
            assert_eq!(p.import_old(&format!("won = {stem}\n")), 1);
            assert!(p.win(&c.id, &m.id).is_some(), "{stem}");
        }
    }
}

#[test]
fn two_devices() {
    let win = |d, at, s| Win::new(d, Some(at), Some(s));
    let (mut a, mut b) = (Progress::default(), Progress::default());
    a.started("s2:roman", "2", None, 10);
    a.won("s2:roman", "1", win(None, 9, 500));
    a.won("s4:roman", "1", win(Some(Difficulty::Easy), 1, 100));
    b.started("s4:roman", "3", Some(Difficulty::Normal), 20);
    b.won("s4:roman", "1", win(Some(Difficulty::Normal), 2, 300));
    b.won("s2:roman", "1", win(None, 3, 400));
    let mut ab = a.clone();
    ab.merge(b.clone());
    assert_eq!(ab.last.as_deref(), Some("s4:roman"));
    // harder counts more than faster
    assert_eq!(ab.win("s4:roman", "1"), Some(&win(Some(Difficulty::Normal), 2, 300)));
    assert_eq!(ab.win("s2:roman", "1"), Some(&win(None, 9, 400)));
    assert_eq!(ab.campaigns["s4:roman"].last.as_deref(), Some("3"));
    let mut ba = b;
    ba.merge(a);
    assert_eq!(ab, ba);
}

/// A text file of Settlers II: a table of offsets, then the texts.
fn s2_texts(texts: &[&str]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut offsets = Vec::new();
    for text in texts {
        offsets.push((texts.len() * 4 + data.len()) as u32);
        data.extend([text.as_bytes(), &[0]].concat());
    }
    let size = (texts.len() * 4 + data.len()) as u32;
    let mut out = [&[0xE7, 0xFD][..], &(texts.len() as u16).to_le_bytes(), &1u16.to_le_bytes(), &size.to_le_bytes()].concat();
    out.extend(offsets.iter().flat_map(|o| o.to_le_bytes()));
    out.extend(data);
    out
}

/// The player's language counts more than which copy of the game is in use.
#[test]
fn mission_texts_of_several_editions() {
    let dir = folder("mission-texts");
    write(&dir, "none/DATA/MAPS/MISS200.WLD", b"");
    write(&dir, "old/DATA/TXT/MISS_001.GER", &s2_texts(&["Eins", "Zwei", "Drei"]));
    write(&dir, "new/LOCA/ENG/MISS_001.ENG", &s2_texts(&["One@@@@next", " ", "Three"]));
    write(&dir, "new/LOCA/FRE/MISS_001.ENG", &s2_texts(&["Un"]));
    let editions: Vec<_> = ["none", "old", "new"].iter().map(|f| dir.join(f)).collect();
    let get = |language, number| MissionTexts::new(editions.clone(), language).get("MISS_001", number);
    assert_eq!(get(Language::English, 0).as_deref(), Some("One\n\nnext"));
    assert_eq!(get(Language::German, 0).as_deref(), Some("Eins"));
    assert_eq!(get(Language::French, 0).as_deref(), Some("Un"));
    assert_eq!(get(Language::French, 2).as_deref(), Some("Three"));
    assert_eq!(get(Language::English, 1).as_deref(), Some("Zwei"));
    assert_eq!(get(Language::English, 3), None);
    assert_eq!(MissionTexts::new(Vec::new(), Language::English).get("ONGAME", 422), None);
}

/// Every mission of Settlers II in the list has its script, and the other way round.
#[test]
fn settlers_2_missions_have_scripts() {
    let campaigns = campaigns::of(GameId::S2, None, Language::English);
    let mut count = 0;
    for campaign in campaigns.iter().filter(|c| c.kind != Kind::Tutorial) {
        for m in &campaign.missions {
            let script = wusel_s2::campaign::find(&campaign.id, &m.id);
            let script = script.unwrap_or_else(|| panic!("{} {} has no script", campaign.id, m.id));
            assert!(m.map.name == script.map, "{} {}", campaign.id, m.id);
            count += 1;
        }
    }
    assert_eq!(count, wusel_s2::campaign::missions().count());
}

/// The wall of peace on a map of Settlers IV: where it stands in the picture, and what it leaves to each side.
#[test]
fn a_map_with_a_wall() {
    // (they begin below each other, ten rows apart)
    let path = write(&folder("walls"), "four.map", &s4_map(31, 0, 0, &[1, 1, 1, 1], 64, |_, _| 16));
    let (one, two) = (Some((1, 0)), Some((2, 1)));
    let w = walled(&path, &[one, None, None, two], 1024, 1024).unwrap();
    let share: Vec<(u8, u8, bool, bool)> = w.parts.iter().map(|p| (p.side, p.share, p.split, p.no_stone)).collect();
    assert!(matches!(share[..], [(1, a, false, false), (2, b, false, false)] if (99..=101).contains(&(a + b)) && a < b), "{share:?}");
    let light = |p: &Picture, x: f32, y: f32| pixel(p, x, y)[..3].iter().zip([255u8, 236, 150]).all(|(c, l)| c.abs_diff(l) < 4);
    let (a, b) = (&w.picture.starts[0], &w.picture.starts[3]);
    assert!(light(&w.picture, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
    assert!(!light(&w.picture, a.x, a.y) && !light(&w.picture, b.x, b.y));
    // the land of each side has a little of its colour
    let plain = preview(&path, 1024, 1024).unwrap();
    assert_ne!(pixel(&plain, a.x, a.y), pixel(&w.picture, a.x, a.y));
    // who begins by turns is split
    let w = walled(&path, &[one, two, one, two], 640, 480).unwrap();
    assert_eq!(w.parts.iter().map(|p| (p.side, p.split)).collect::<Vec<_>>(), [(1, true), (2, true)]);
    // two allies, and one place more in the list than the map has: no wall
    let w = walled(&path, &[one, one, None, None, two], 640, 480).unwrap();
    assert!(w.parts.is_empty());
    assert_eq!(w.picture, preview(&path, 640, 480).unwrap());
}
