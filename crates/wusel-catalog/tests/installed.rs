// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything with the installed games: folders from `WUSEL_DATA` (Settlers
//! IV) and `WUSEL_DATA_S1`, `_S2`, `_S3`, each of them one folder or several
//! as in `PATH`. A game without its variable is skipped.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_catalog::campaigns::{self, Kind};
use wusel_catalog::*;
use wusel_match::GameId;

fn games() -> Vec<(GameId, PathBuf)> {
    let variables =
        [(GameId::S1, "WUSEL_DATA_S1"), (GameId::S2, "WUSEL_DATA_S2"), (GameId::S3, "WUSEL_DATA_S3"), (GameId::S4, "WUSEL_DATA")];
    let set = variables.into_iter().filter(|(_, v)| {
        let set = std::env::var_os(v).is_some_and(|v| !v.is_empty());
        if !set {
            eprintln!("skipped: {v} is not set");
        }
        set
    });
    set.flat_map(|(g, v)| {
        let folders = wusel_match::files::folders(g);
        assert!(!folders.is_empty(), "{v} is not a folder of the game");
        folders.into_iter().map(move |f| (g, f))
    })
    .collect()
}

/// Every game once; then every further copy (Settlers II has several editions) alone.
fn sets() -> Vec<Vec<(GameId, PathBuf)>> {
    let mut sets = vec![Vec::<(GameId, PathBuf)>::new()];
    for (game, folder) in games() {
        if sets[0].iter().any(|(g, _)| *g == game) {
            sets.push(vec![(game, folder)]);
        } else {
            sets[0].push((game, folder));
        }
    }
    sets.retain(|s| !s.is_empty());
    sets
}

/// Older editions of Settlers II may lack the texts.
fn has_texts(game: GameId, folder: &Path) -> bool {
    game != GameId::S2 || folder.join("LOCA").is_dir() || folder.join("DATA/TXT/ONGAME.ENG").is_file()
}

/// The Gold Edition of Settlers IV has one language, its texts in an archive,
/// and not the missions that came with the later add-ons.
fn is_gold(game: GameId, folder: &Path) -> bool {
    game == GameId::S4 && !folder.join("Txt").is_dir()
}

/// Runs `check` for all of `list` on four threads.
fn each<T: Sync>(list: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(x) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(x);
                }
            });
        }
    });
}

#[test]
fn campaigns_have_files_and_texts() {
    for (game, folder) in games() {
        for language in [Language::English, Language::German, Language::French] {
            for c in campaigns::of(game, Some(&folder), language) {
                if is_gold(game, &folder) && c.missing.len() == c.missions.len() {
                    assert!(["s4:md2_", "s4:xmd3_"].iter().any(|n| c.id.starts_with(n)), "{}", c.id);
                    continue;
                }
                assert!(c.ready(), "{}: {:?} are missing", c.id, c.missing);
                // (the lessons of Settlers II are this program's: the game has none)
                let own_words = game == GameId::S1 || !has_texts(game, &folder) || c.id == "s2:tutorial";
                assert!(own_words || matches!(c.title, Text::Game(_)) || c.id.starts_with("s4:"), "{}", c.id);
                if !matches!(c.kind, Kind::Tutorial) && has_texts(game, &folder) {
                    let story = c.story.as_ref().map(|s| s.show(language)).unwrap_or_default();
                    assert!((30..600).contains(&story.chars().count()), "{} {language:?}: {story}", c.id);
                }
                for m in &c.missions {
                    let title = m.title.show(language);
                    assert!(!title.is_empty() && !title.contains("???") && !title.contains('\n'), "{} {}: {title}", c.id, m.id);
                    if matches!(game, GameId::S3 | GameId::S4) && c.kind != Kind::Tutorial {
                        let all = [&m.story, &m.task, &m.tips];
                        assert!(all.iter().all(|t| matches!(t, Some(Text::Game(_)))), "{} {}: {all:?}", c.id, m.id);
                        assert!(matches!(m.title, Text::Game(_)), "{} {}", c.id, m.id);
                    }
                }
            }
        }
    }
}

/// Briefings are read aloud in German and English, those of the add-on in German only.
#[test]
fn briefings_have_a_voice() {
    for (_, folder) in games().into_iter().filter(|(g, f)| *g == GameId::S4 && !is_gold(*g, f)) {
        for (language, many) in [(Language::German, &[Kind::Main, Kind::AddOn][..]), (Language::English, &[Kind::Main]), (Language::French, &[Kind::Main])] {
            for c in campaigns::of(GameId::S4, Some(&folder), language) {
                let spoken = c.missions.iter().filter(|m| m.speech.as_ref().is_some_and(|p| p.is_file())).count();
                let all = if many.contains(&c.kind) { c.missions.len() } else { 0 };
                assert_eq!(spoken, all, "{} {language:?}", c.id);
            }
        }
    }
}

/// Those of Settlers III are read in three languages, the mission CD's in none.
#[test]
fn briefings_of_three_have_a_voice() {
    for (_, folder) in games().into_iter().filter(|(g, f)| *g == GameId::S3 && !is_gold(*g, f)) {
        for language in [Language::German, Language::English, Language::French, Language::Polish] {
            for c in campaigns::of(GameId::S3, Some(&folder), language) {
                let spoken = c.missions.iter().filter(|m| m.speech.as_ref().is_some_and(|p| p.is_file())).count();
                let all = if matches!(c.kind, Kind::Main | Kind::AddOn) { c.missions.len() } else { 0 };
                assert_eq!(spoken, all, "{} {language:?}", c.id);
            }
        }
    }
}

/// Not every copy of Widelands' data has all scenarios.
#[test]
fn widelands_has_tutorials_and_campaigns() {
    let Some(folder) = std::env::var_os("WUSEL_DATA_WL").filter(|v| !v.is_empty()).and_then(|_| wusel_match::files::folder(GameId::Wl)) else {
        return eprintln!("skipped: WUSEL_DATA_WL is not set");
    };
    let [en, de] = [Language::English, Language::German].map(|l| campaigns::of(GameId::Wl, Some(&folder), l));
    let ids: Vec<&str> = en.iter().map(|c| &*c.id).collect();
    assert_eq!(ids, ["wl:tutorials", "wl:barbarians", "wl:empire", "wl:atlanteans", "wl:frisians", "wl:single"]);
    for (c, other) in en.iter().zip(&de) {
        assert!(c.installed && !c.missions.is_empty(), "{}", c.id);
        let story = |c: &campaigns::Campaign, l| c.story.as_ref().map(|t| t.show(l));
        assert_ne!(story(c, Language::English), story(other, Language::German), "{}", c.id);
        assert_eq!(c.difficulties.len(), if c.id == "wl:frisians" { 3 } else { 0 });
        for (i, m) in c.missions.iter().enumerate() {
            let row = c.kind == Kind::Main && i > 0;
            assert_eq!(m.after, if row { vec![i - 1] } else { Vec::new() }, "{}", m.id);
            assert!(m.path().is_none() || m.story.is_some(), "{}", m.id);
        }
    }
    let there = en.iter().flat_map(|c| &c.missions).filter(|m| m.path().is_some()).count();
    eprintln!("{there} scenarios are there");
}

#[test]
fn texts_are_in_the_players_language() {
    // the older editions of Settlers II have one or two languages, the Gold Edition of IV one
    let all_languages = |g: GameId, f: &Path| if g == GameId::S2 { f.join("LOCA").is_dir() } else { !is_gold(g, f) };
    for (game, folder) in games().into_iter().filter(|(g, f)| *g != GameId::S1 && all_languages(*g, f)) {
        let [en, de, fr] = [Language::English, Language::German, Language::French].map(|l| campaigns::of(game, Some(&folder), l));
        for (i, c) in en.iter().enumerate().filter(|(_, c)| c.kind != Kind::Tutorial) {
            for (j, m) in c.missions.iter().enumerate() {
                let others = [&de[i].missions[j], &fr[i].missions[j]];
                assert_eq!(others.map(|o| &o.id), [&m.id; 2]);
                // (texts of ours are told in the language of whoever reads them)
                if matches!(m.task, Some(Text::Game(_))) {
                    assert!(others.iter().all(|o| o.task != m.task), "{} {}: {:?}", c.id, m.id, m.task);
                }
            }
        }
        // a language the game does not have
        let thai = campaigns::of(game, Some(&folder), Language::Thai);
        assert_eq!(thai[0].missions[0].title, en[0].missions[0].title);
    }
}

/// The tribes in the tables are those of the first player in the map files.
#[test]
fn tribes_as_in_the_maps() {
    use wusel_formats_s3::contents::People;
    for (game, folder) in games() {
        for c in campaigns::of(game, Some(&folder), Language::English) {
            each(&c.missions, |m| {
                let Some(path) = m.path() else { return };
                let tribe = match game {
                    GameId::S3 => {
                        let map = wusel_formats_s3::map::MapFile::open(path).unwrap();
                        match map.players().unwrap()[0].people {
                            Some(People::Roman) | None => "roman",
                            Some(People::Egyptian) => "egyptian",
                            Some(People::Asian) => "asian",
                            Some(People::Amazon) => "amazon",
                        }
                    }
                    GameId::S4 => {
                        let map = wusel_formats::map::MapFile::open(path).unwrap();
                        ["roman", "viking", "maya", "dark", "trojan"][map.players().unwrap()[0].tribe as usize]
                    }
                    _ => return,
                };
                assert_eq!(m.tribe.as_deref(), Some(tribe), "{} {}", c.id, m.id);
            });
        }
    }
}

#[test]
fn all_maps_are_listed_and_remembered() {
    for games in sets() {
        listed_and_remembered(games);
    }
}

fn listed_and_remembered(games: Vec<(GameId, PathBuf)>) {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("installed_cache");
    _ = std::fs::remove_dir_all(&cache);
    let read = || {
        let mut list = MapList::start(Request {
            games: Some(games.clone()),
            cache: Some(cache.clone()),
            ..Request::new(Language::German)
        });
        list.wait();
        list.maps.sort_by_key(|m| (m.game, m.path().map(PathBuf::from)));
        list
    };
    let (first, second) = (read(), read());
    println!("first {:?}\nthen  {:?}", first.stats, second.stats);
    assert_eq!(first.broken, []);
    assert_eq!((first.stats.known, second.stats.known), (0, first.stats.files));
    assert_eq!(first.maps, second.maps);
    for (game, folder) in &games {
        let of_game: Vec<&MapEntry> = first.maps.iter().filter(|m| m.game == *game).collect();
        let files = of_game.iter().filter(|m| m.path().is_some()).count();
        println!("{game:?}: {files} maps");
        assert_eq!(of_game.len(), files + 1, "one entry for random maps");
        let least = match game {
            GameId::S1 => 30,
            GameId::S2 if games.len() == 1 => 0, // a copy with nothing but the graphics
            GameId::S2 => 30,
            _ => 90,
        };
        assert!(files >= least);
        for m in of_game.iter().filter(|m| m.path().is_some()) {
            assert!(m.land.is_some() && m.players > 0 && m.size_class().is_some(), "{m:?}");
        }
        // the maps have German names in the German editions only
        let german = folder.join("LOCA/GER").is_dir() || folder.join("DATA/MAPS3/AKARTE00.WLD").is_file();
        if *game == GameId::S2 && german {
            let shows = |n: &str| of_game.iter().any(|m| m.name.show(Language::German) == n);
            assert!(shows("Eichenwald") || shows("Der Eichenwald"), "{}: {:?}", folder.display(), of_game.iter().map(|m| m.name.show(Language::German)).collect::<Vec<_>>());
        }
    }
}

/// Heads and lands tell the same, and every map gives a picture.
#[test]
fn pictures_of_all_maps() {
    for games in sets() {
        pictures(games);
    }
}

fn pictures(games: Vec<(GameId, PathBuf)>) {
    let mut list = MapList::start(Request { games: Some(games.clone()), ..Request::new(Language::English) });
    list.wait();
    let mut paths: Vec<PathBuf> = list.maps.iter().filter_map(|m| m.path().map(PathBuf::from)).collect();
    for (game, folder) in &games {
        let all = campaigns::of(*game, Some(folder), Language::English);
        paths.extend(all.iter().flat_map(|c| &c.missions).filter_map(|m| m.path().map(PathBuf::from)));
    }
    println!("{} maps", paths.len());
    let off_land = AtomicUsize::new(0);
    each(&paths, |path| {
        let format = format_of(path, &FORMATS).unwrap_or_else(|| panic!("{}", path.display()));
        let head = (format.head)(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let ground = (format.ground)(path, true).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        // (two triangles for every node there)
        let points = if matches!(format.game, GameId::S1 | GameId::S2) { 2 } else { 1 };
        assert_eq!((ground.width, ground.height()), (head.width as usize * points, head.height as usize), "{}", path.display());
        assert!(ground.starts.len() <= head.players as usize, "{}", path.display());
        let p = ground.picture(240, 150);
        for s in &p.starts {
            let i = (s.y as usize).min(149) * 240 + (s.x as usize).min(239);
            assert!(p.rgba[i * 4 + 3] > 0, "{}: {s:?} is outside of the land", path.display());
            let cell = ground.starts.iter().find(|c| c.player == s.player).unwrap();
            let at = cell.y as usize * ground.width + cell.x as usize;
            if ground.cells[at].surface.is_water() {
                off_land.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    // Some missions have a player without a settlement.
    println!("{} start positions in the water", off_land.load(Ordering::Relaxed));
}

/// Maps that Settlers IV makes of a key: the list knows all about them without making them.
#[test]
fn maps_without_a_file() {
    if !games().iter().any(|(g, _)| *g == GameId::S4) {
        return;
    }
    each(&["RD_LSGN5SF0.s4world", "rd_90c70000.S4World"].map(PathBuf::from), |path| {
        let format = format_of(path, &FORMATS).unwrap();
        let head = (format.head)(path).unwrap();
        let ground = (format.ground)(path, true).unwrap();
        assert_eq!((format.game, format.source), (GameId::S4, "s4"));
        assert_eq!((ground.width, ground.height()), (head.width as usize, head.height as usize));
        assert_eq!(ground.starts.len(), usize::from(head.players));
        assert_eq!(head.name.unwrap().len(), 11);
        let p = whole(path, 480).unwrap();
        assert_eq!((p.width, p.height, p.starts.len()), (480, 277, ground.starts.len()));
    });
    let nothing = Path::new("RD_LSGN5SF1.s4world");
    assert!((format_of(nothing, &FORMATS).unwrap().head)(nothing).is_err());
}

/// The same in the manner of Settlers III, which needs no files of the game.
#[test]
fn maps_like_those_of_settlers_iii() {
    each(&["RD_701000.s3world", "rd_1g4000.S3World"].map(PathBuf::from), |path| {
        let format = format_of(path, &FORMATS).unwrap();
        let head = (format.head)(path).unwrap();
        let ground = (format.ground)(path, true).unwrap();
        assert_eq!((format.game, format.source), (GameId::S3, "s3"));
        assert_eq!((ground.width, ground.height()), (head.width as usize, head.height as usize));
        assert_eq!(ground.starts.len(), usize::from(head.players));
        assert_eq!(head.name.unwrap().len(), 9);
        let p = whole(path, 480).unwrap();
        assert_eq!((p.width, p.height, p.starts.len()), (480, 277, ground.starts.len()));
    });
    let nothing = Path::new("RD_LSGN5SF0.s3world");
    assert!((format_of(nothing, &FORMATS).unwrap().head)(nothing).is_err());
}

#[test]
fn descriptions() {
    for (game, folder) in games().into_iter().filter(|(g, _)| *g == GameId::S4) {
        let mut list = MapList::start(Request { games: Some(vec![(game, folder.clone())]), ..Request::new(Language::English) });
        list.wait();
        let mut found = 0;
        for m in &list.maps {
            if let Some(d) = describe(m, Some(&folder), Language::French) {
                assert!(!d.text.starts_with('$') && !d.title.contains('\n'), "{m:?} {d:?}");
                found += 1;
            }
        }
        println!("{found} of {} maps have a description", list.maps.len());
        assert!(found > 40);
    }
}

/// The briefing in the list is the page a mission of Settlers II begins with.
#[test]
fn settlers_2_missions_begin_as_the_list_says() {
    for (game, folder) in games() {
        if game != GameId::S2 || !has_texts(game, &folder) {
            continue;
        }
        for language in [Language::English, Language::German, Language::French] {
            let mut texts = MissionTexts::new(vec![folder.clone()], language);
            let all = campaigns::of(game, Some(&folder), language);
            for m in all.iter().filter(|c| c.kind != Kind::Tutorial).flat_map(|c| &c.missions) {
                let Some(script) = wusel_s2::campaign::find("s2:roman", &m.id) else { continue };
                let first = &script.events[0];
                let file = format!("MISS_{:03}", script.id.number);
                let mut get = |n| texts.get(&file, n).map(Text::Game);
                let page = first.text.and_then(&mut get);
                assert!(page.is_some() && m.story == page, "{folder:?} {language:?} {}: {page:?}", m.id);
                assert_eq!(m.task, first.text.and_then(|n| get(n + 1)), "{folder:?} {language:?} {}", m.id);
            }
        }
    }
}

/// With several copies of a game, what one lacks comes from another; the same map with a title in
/// another language is no other map.
#[test]
fn copies_of_a_game_together() {
    for g in [GameId::S2, GameId::S3, GameId::S4] {
        let copies = wusel_match::files::folders(g);
        if copies.len() < 2 {
            eprintln!("{g:?}: not twice here, not tested");
            continue;
        }
        let maps = wusel_match::lends::maps(g);
        maps.iter().for_each(|m| println!("{g:?}: {}", m.path.display()));
        assert!(maps.iter().all(|m| !m.path.starts_with(&copies[0]) && m.path.is_file()));
        for (copy, lent) in wusel_match::lends::lent(g, Language::German.number()) {
            println!("{g:?}: {} lends {lent:?}", copy.display());
        }
        let files = wusel_match::lends::files(g);
        assert!(files.iter().all(|f| !f.names.is_empty() && f.names.iter().all(|n| f.from.join(n).is_file())), "{files:?}");
        let mut list = MapList::start(Request::new(Language::German));
        list.wait();
        let read = |m: &wusel_match::lends::Map| list.maps.iter().any(|e| e.path() == Some(&m.path)) || list.broken.iter().any(|b| b.0 == m.path);
        assert!(maps.iter().all(read), "in the list, too");
    }
}
