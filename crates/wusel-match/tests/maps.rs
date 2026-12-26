//! Matches on maps of every installed game. A game without files is skipped.

use std::path::PathBuf;
use wusel_match::chronicle::Number;
use wusel_match::setup::{Device, MapData, S2_NATIONS, S3_PEOPLES, Setup, Tribe, WL_TRIBES, Wish};
use wusel_match::{GameId, Match, Order, Rulebook, files};

/// Some map for several players.
fn map_of(game: GameId) -> Option<PathBuf> {
    let folder = files::folder(game).or_else(|| {
        eprintln!("skipped: no {}", game.title());
        None
    })?;
    let (place, ending) = match game {
        // (it has no files of maps)
        GameId::S1 => return Some("8667715887436237-3.s1world".into()),
        GameId::S2 => ("DATA/MAPS3", "wld"),
        GameId::S3 => ("Map/MULTI", "map"),
        GameId::S4 => ("Map/Multiplayer", "map"),
        GameId::Wl => ("maps", "wmf"),
    };
    let mut maps: Vec<PathBuf> = Vec::new();
    let mut folders = vec![folder.join(place)];
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).ok()?.flatten().map(|e| e.path()) {
            // (one of Widelands can be a folder)
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
                maps.push(p);
            } else if p.is_dir() {
                folders.push(p);
            }
        }
    }
    maps.sort();
    maps.into_iter().find(|p| MapData::open(game, p).is_ok())
}

/// The tribe with this number, or the only one.
fn number(game: GameId, wanted: u8) -> u8 {
    if game == GameId::S1 { 0 } else { wanted }
}

fn begin(game: GameId, book: &Rulebook, options: &[(String, i32)]) -> Option<(Match, Setup)> {
    let path = map_of(game)?;
    let map = MapData::open(game, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    for local in 0..2 {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        s.apply(0, Wish::Tribe { local, tribe: Some(Tribe { game, number: number(game, 1 + local) }) });
    }
    s.apply(0, Wish::Color { local: 0, color: 5 });
    s.options = options.to_vec();
    // the second player with the pictures of the other game, where there are any
    if let Some((guise, _)) = s.guises(2).into_iter().find(|(g, _)| s.place(2).unwrap().tribe.unwrap().can_look_like(*g)) {
        let tribe = s.place(2).unwrap().tribe;
        assert!(s.apply(0, Wish::Guise { local: 1, tribe, guise: Some(guise) }));
    }
    assert_eq!((s.players(), s.games(), s.problems()), (vec![1, 2], vec![game], vec![]), "{path:?}");
    println!("{}", path.display());
    Some((s.begin(&map, Some(&path), book, 7).unwrap(), s))
}

#[test]
fn a_match_of_every_game() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    let book = Rulebook { s4, wl: None };
    for game in GameId::ALL {
        let Some((mut a, setup)) = begin(game, &book, &[]) else { continue };
        if game == GameId::S1 {
            // everybody chooses the place of his castle
            for player in 1..=2 {
                let at = a.s2().unwrap().best_castle().unwrap();
                a.step(&[(player, wusel_s2::commands::Command::PlaceCastle { at }.into())]);
            }
        }
        assert_eq!(a.games(), [game]);
        assert_eq!(a.players() as usize, setup.places.len());
        let ordered = order(&mut a);
        for _ in 0..200 {
            a.step(&[]);
        }
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        assert_eq!((b.color(1), b.color(2)), (5, setup.places[1].color), "the colours go along");
        assert_eq!((b.guise(1), b.guise(2)), (None, setup.places[1].guise), "and whose pictures they have");
        assert_eq!(b.guise(2).is_some(), matches!(game, GameId::S3 | GameId::S4));
        for _ in 0..100 {
            a.step(&[]);
            b.step(&[]);
        }
        let castles = if game == GameId::S1 { 2 } else { 0 };
        assert_eq!((a.state_hash(), a.tick()), (b.state_hash(), 300 + ordered + castles));
        // how everybody was doing goes along as well
        assert_eq!(a.chronicle(), b.chronicle());
        for number in [Number::Land, Number::Settlers, Number::Soldiers] {
            let at_start = a.chronicle().curve(2, number).next();
            // (in the first game nobody has a castle yet)
            let some = game == GameId::S1 || at_start.is_some_and(|(_, n)| n > 0);
            assert!(some && at_start.is_some_and(|(minute, _)| minute == 0), "{game:?} {number:?}: {at_start:?}");
            assert!(a.samples()[1][number as usize] > 0, "{game:?} {number:?}");
        }
        assert!(!a.defeated(1) && !a.defeated(2));
        let tribe = Tribe { game, number: 1 };
        match game {
            GameId::S1 => assert_eq!(a.tribe(1), Tribe { game, number: 0 }),
            GameId::S2 => assert_eq!(a.s2().unwrap().players[0].nation, S2_NATIONS[tribe.number as usize]),
            GameId::S3 => assert_eq!(a.s3().unwrap().players[0].people, S3_PEOPLES[tribe.number as usize]),
            GameId::Wl => assert_eq!(a.wl().unwrap().tribe(1).name, WL_TRIBES[tribe.number as usize]),
            _ => assert_eq!(a.s4().unwrap().tribe_of(1), 1),
        }
    }
}

/// Player 1 orders something his game can do; returns the ticks used.
fn order(m: &mut Match) -> u32 {
    let before = m.state_hash();
    let mut other = m.clone();
    let order: Order = if let Some(g) = m.s2() {
        let mut probe = g.clone();
        let at = wusel_s2::opening::build_near_headquarters(&mut probe, 0, wusel_s2::data::BuildingType::Woodcutter);
        wusel_s2::commands::Command::Build { building: wusel_s2::data::BuildingType::Woodcutter, at: at.unwrap() }.into()
    } else if let Some(g) = m.s3() {
        let kind = wusel_s3::kinds::BuildingKind::Lumberjack;
        let at = g.read().and_then(|w| wusel_s3::opening::best_site(w, 0, kind)).unwrap();
        wusel_s3::command::Command::Build { kind, at }.into()
    } else if let Some(g) = m.wl() {
        let house = g.things().find(|(id, t)| t.owner == 1 && g.as_building(*id).is_some()).unwrap().0;
        let flag = g.as_building(house).unwrap().flag;
        wusel_wl::Order::Scout(flag).into()
    } else {
        wusel_game::game::Command::Wander { player: 1, on: true }.into()
    };
    m.step(&[(1, order)]);
    other.step(&[]);
    assert!(m.state_hash() != other.state_hash() && m.state_hash() != before);
    1
}

/// The host's options are the rules the match begins with, and it can tell
/// them afterwards.
#[test]
fn options_reach_the_rules() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    let book = Rulebook { s4, wl: None };
    for game in GameId::ALL {
        let chosen = wusel_options::Preset::builtin(2).rules(&[game.into()]);
        let mut odd = chosen.clone();
        for key in ["open_map", "catapult_limit", "woodcutter_range", "no_defeat", "settler_limit"] {
            if let Some((_, v)) = odd.iter_mut().find(|(k, _)| k == key) {
                *v = 1;
            }
        }
        for options in [&[][..], &chosen, &odd] {
            let Some((m, _)) = begin(game, &book, options) else { continue };
            let own = wusel_match::options::of(&m);
            // (Widelands has none yet)
            assert!(!own.is_empty() || game == GameId::Wl);
            for (key, v) in &own {
                assert_eq!(*v, wusel_options::value_in(options, key), "{game:?}: {key}");
            }
            let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
            assert_eq!(wusel_match::options::of(&again), own, "in a savegame");
        }
    }
}

/// Tribes of Settlers II and III can play on maps of Settlers IV, and all three on maps of
/// Settlers III, but nobody else beside those of Settlers II on its maps yet. (Widelands' tribes
/// have them to themselves: `wl_on_s2.rs`.)
#[test]
fn what_can_be_mixed() {
    let Some(path) = map_of(GameId::S2) else { return };
    let map = MapData::open(GameId::S2, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", GameId::ALL.to_vec()).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    assert!(!s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game: GameId::S4, number: 0 }) }));
    s.begin(&map, None, &Rulebook::default(), 1).unwrap();
    let Some(path) = map_of(GameId::S4) else { return };
    let map = MapData::open(GameId::S4, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", GameId::ALL.to_vec()).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    let rules = wusel_game::rules::Rules::load(&files::folder(GameId::S4).unwrap(), true).unwrap();
    let book = Rulebook { s4: Some(std::sync::Arc::new(rules)), wl: None };
    let mut try_with = |game| {
        if s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game, number: 0 }) }) {
            let m = s.begin(&map, Some(&path), &book, 1).unwrap();
            assert!(m.mixed().is_some() && m.games().contains(&game), "{game:?}");
        }
    };
    [GameId::S2, GameId::S3].into_iter().for_each(&mut try_with);
    let Some(path) = map_of(GameId::S3) else { return };
    let map = MapData::open(GameId::S3, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", GameId::ALL.to_vec()).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game: GameId::S4, number: 0 }) }));
    assert_eq!(s.begin(&map, Some(&path), &book, 1).unwrap().games(), [GameId::S4]);
}

/// A match of tribes of Settlers II or III and IV on a map of the latter.
fn mixed(book: &Rulebook, game: GameId) -> Option<Match> {
    let path = map_of(GameId::S4)?;
    let map = MapData::open(GameId::S4, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", GameId::ALL.to_vec()).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game, number: 0 }) }).then_some(())?;
    s.begin(&map, Some(&path), book, 1).ok().filter(|m| m.mixed().is_some())
}

/// What the stored layouts say is what a real match writes, byte for byte: that lets later
/// versions convert it. With `WUSEL_SAVE_FIXTURE=1` the states are kept in the folder
/// `WUSEL_MATCH_FIXTURES` (they hold data of the games' maps, so they never go into the
/// repository); do that for every release.
#[test]
fn stored_layouts_are_true() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    let book = Rulebook { s4, wl: None };
    let folder = std::env::var_os("WUSEL_MATCH_FIXTURES").map(PathBuf::from);
    let all = GameId::ALL.into_iter().map(|g| (format!("{g:?}"), begin(g, &book, &[]).map(|b| b.0)));
    let mut wrong = Vec::new();
    for (name, m) in all.chain([("mixed".to_owned(), mixed(&book, GameId::S2)), ("mixed3".to_owned(), mixed(&book, GameId::S3))]) {
        let Some(mut m) = m else { continue };
        if name == "S1" {
            for player in 1..=2 {
                let at = m.s2().unwrap().best_castle().unwrap();
                m.step(&[(player, wusel_s2::commands::Command::PlaceCastle { at }.into())]);
            }
        }
        order(&mut m);
        for _ in 0..2000 {
            m.step(&[]);
        }
        let mut same = |history: &wusel_layout::History, body: &[u8]| {
            let layout = history.current().registry();
            match history.convert(body, &layout, &layout) {
                Ok(again) if again == body => println!("{name}, {}: ok", history.root),
                Ok(_) => wrong.push(format!("{name}, {}: other bytes", history.root)),
                Err(e) => wrong.push(format!("{name}, {}: {e}", history.root)),
            }
        };
        if let Some(g) = m.s2() {
            let file = g.save().unwrap();
            same(&wusel_s2::save_layout::HISTORY, &file[4..file.len() - 8]);
        }
        if let Some(g) = m.s3() {
            same(&wusel_s3::save_layout::HISTORY, &g.save()[14..]);
        }
        if let Some(g) = m.wl() {
            let file = g.save();
            let mut body = &file[4..];
            let _: (u64, Vec<Vec<String>>) = bincode::deserialize_from(&mut body).unwrap();
            same(&wusel_wl::save_layout::HISTORY, body);
        }
        let extras = m.extras();
        same(&wusel_match::save_layout::BESIDE, &extras[4..extras.len() - 8]);
        if let Some(folder) = folder.as_ref().filter(|_| std::env::var_os("WUSEL_SAVE_FIXTURE").is_some()) {
            std::fs::create_dir_all(folder).unwrap();
            // (the formats of the game's state and of what is beside it: samples of older
            // ones must stay)
            let state = m.to_bytes();
            let game = u32::from_le_bytes(state[9..13].try_into().unwrap());
            let beside = wusel_match::save_layout::SAVE_FORMAT;
            std::fs::write(folder.join(format!("{}-f{game}-{beside}-{name}.bin", env!("CARGO_PKG_VERSION"))), state).unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// All savegames that were kept load and go on, see [`stored_layouts_are_true`].
#[test]
fn savegames_of_every_version_load() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    let book = Rulebook { s4, wl: None };
    let folder = std::env::var_os("WUSEL_MATCH_FIXTURES").map(PathBuf::from);
    let kept = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path());
    let (mut wrong, mut files, mut curves) = (Vec::new(), 0, 0);
    for path in kept {
        files += 1;
        let mut m = match Match::from_bytes(&std::fs::read(&path).unwrap(), &book) {
            Ok(m) => m,
            Err(e) => {
                wrong.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        // (its name says the format: <version>-f<of the game>-<of the match>-<game>)
        let format = path.file_name().and_then(|n| n.to_str()?.split('-').nth(2)?.parse::<u32>().ok()).unwrap_or(0);
        let seen = |n: Number| (1..=m.players()).map(|p| m.chronicle().curve(p, n).count()).sum::<usize>();
        if format < 10 && seen(Number::Land) > 0 {
            curves += 1;
            assert_eq!([Number::Strength, Number::Weapons, Number::Lost].map(seen), [0; 3], "{} did not know them", path.display());
        }
        for _ in 0..500 {
            m.step(&[]);
        }
        let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
        assert_eq!(again.state_hash(), m.state_hash(), "{}", path.display());
        println!("{}: ok", path.display());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(files == 0 || curves > 0, "none of them has curves");
}

/// Options with another balancing are in the match, stay in its savegame, and nothing of them is
/// there when they are off.
#[test]
fn the_other_balancing_travels_with_the_match() {
    use wusel_match::stats::bases;
    let Some(folder) = files::folder(GameId::S3) else { return };
    let path = folder.join("Map/MULTI/384-2-Artokia.map");
    let map = MapData::open(GameId::S3, &path).unwrap();
    let begin = |options: &[&str]| {
        let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S3]).unwrap();
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        s.options.extend(options.iter().map(|o| (o.to_string(), 1)));
        s.begin(&map, Some(&path), &Rulebook::default(), 7).unwrap()
    };
    assert!(begin(&[]).s3().unwrap().base().is_empty());
    for (option, base) in bases(GameId::S3) {
        let mut m = begin(&[option]);
        assert_eq!(m.s3().unwrap().base(), &base, "{option}");
        for _ in 0..100 {
            m.step(&[]);
        }
        let mut again = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
        assert_eq!(again.s3().unwrap().base(), &base, "{option}");
        for m in [&mut m, &mut again] {
            (0..100).for_each(|_| m.step(&[]));
        }
        assert_eq!(again.state_hash(), m.state_hash(), "{option}");
    }
}

/// The campaigns of Settlers IV have three levels, with computer players of that level; at the third
/// they start with more on top. The scripts know the first two.
#[test]
fn a_mission_of_settlers_iv_has_three_levels() {
    let Some(folder) = files::folder(GameId::S4) else { return };
    let book: Rulebook = std::sync::Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap()).into();
    let begin = |path: &PathBuf, difficulty: u8| {
        let map = MapData::open(GameId::S4, path).unwrap();
        let mut s = Setup::for_map(&map, "Mission", "Host", files::installed()).unwrap();
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        s.set_mission(&map, "s4:roman", "1", difficulty).unwrap();
        s.begin(&map, Some(path), &book, 7).unwrap()
    };
    // (what the scripts are told, the level of each player, who starts with more)
    let of = |m: &Match| {
        let g = m.s4().unwrap();
        let players = 1..=g.players.len() as u8;
        let more: Vec<bool> = players.clone().map(|p| m.computer(p).is_some_and(|c| c.head().is_some())).collect();
        (g.script.setup.difficulty, players.map(|p| m.ai_level(p)).collect::<Vec<_>>(), more)
    };
    // (some have nobody to fight)
    let mut maps: Vec<PathBuf> = std::fs::read_dir(folder.join("Map/Campaign")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "map")).collect();
    maps.sort();
    let plays = |p: &&PathBuf| of(&begin(p, 0)).1.iter().any(|level| *level > 0);
    let path = maps.iter().find(plays).expect("a mission with computer players");
    let [easy, normal, hard] = [0, 1, 2].map(|d| of(&begin(path, d)));
    let at = |level: u8| easy.1.iter().map(|l| l * level).collect::<Vec<_>>();
    assert_eq!((easy.0, normal.0, hard.0), (0, 1, 1));
    assert_eq!((&easy.1, &normal.1, &hard.1), (&at(1), &at(2), &at(3)));
    assert!(!easy.2.contains(&true) && !normal.2.contains(&true));
    assert_eq!(hard.2, at(3).iter().map(|l| *l > 0).collect::<Vec<_>>());
    let mut m = begin(path, 2);
    (0..50).for_each(|_| m.step(&[]));
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(of(&again), hard);
    [&mut m, &mut again].into_iter().for_each(|m| (0..50).for_each(|_| m.step(&[])));
    assert_eq!(again.state_hash(), m.state_hash());
}

/// All missions of Settlers II begin with their script, some of Settlers III
/// with their goals, and everybody in them plays the first player.
#[test]
fn missions_begin() {
    let start = |path: &PathBuf, game, campaign: &str, mission: &str| {
        let map = MapData::open(game, path).unwrap();
        let mut s = Setup::for_map(&map, mission, "Host", files::installed()).unwrap();
        for local in 0..2 {
            s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        }
        s.set_mission(&map, campaign, mission, 0).unwrap();
        // (a mission has the original numbers, whatever is chosen)
        s.options.push(("mono_economy".into(), 1));
        assert!(s.people.iter().all(|p| p.place == Some(1)) && s.places.iter().all(|p| p.fixed));
        let mut m = s.begin(&map, Some(path), &Rulebook::default(), 7).unwrap();
        for _ in 0..50 {
            m.step(&[]);
        }
        assert_eq!(s.places.len(), m.players() as usize, "{path:?}");
        m
    };
    if let Some(folder) = files::folder(GameId::S2) {
        for mission in wusel_s2::campaign::missions() {
            let campaign = wusel_s2::campaign::Campaign::ALL.into_iter().find(|c| c.missions().iter().any(|m| m.id == mission.id));
            let m = start(&wusel_formats_s2::resolve(&folder, mission.map), GameId::S2, campaign.unwrap().name(), mission.name);
            assert_eq!(m.s2().unwrap().mission.as_ref().unwrap().id, mission.id);
        }
    }
    if let Some(folder) = files::folder(GameId::S3) {
        let mut files: Vec<PathBuf> = Vec::new();
        for place in std::fs::read_dir(folder.join("Map")).unwrap().flatten() {
            files.extend(std::fs::read_dir(place.path()).into_iter().flatten().flatten().map(|e| e.path()));
        }
        files.sort();
        let single = |p: &&PathBuf| matches!(MapData::open(GameId::S3, p), Ok(MapData::S3(m)) if m.info().is_ok_and(|i| i.single_player));
        let some: Vec<_> = files.iter().filter(single).step_by(8).collect();
        assert!(some.len() > 1, "missions of Settlers III");
        for path in some {
            assert!(start(path, GameId::S3, "s3:any", "1").s3().unwrap().base().is_empty());
        }
    }
}

/// A mission made by players: who plays stands in its map.
#[test]
fn a_mission_of_a_fan() {
    let Some(folder) = files::folder(GameId::S2) else { return };
    let path = wusel_formats_s2::resolve(&folder, "DATA/MAPS/MISS203.WLD");
    let map = MapData::open(GameId::S2, &path).unwrap();
    let mut s = Setup::for_map(&map, "mission", "host", vec![GameId::S2]).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "Anna".into(), device: Device::Mouse });
    assert!(s.set_mission(&map, "s2:nobody", "1", 0).is_err());
    s.set_mission(&map, "library:s2/own/mine", "4", 0).unwrap();
    // (the map names its three characters; computer players for them come with the program)
    let MapData::S2(file) = &map else { unreachable!() };
    let nations: Vec<_> = (0..3).map(|i| wusel_s2::campaign::Character::numbered(file.header.faces[i]).unwrap().nation()).collect();
    let tribes: Vec<_> = s.places.iter().map(|p| S2_NATIONS[usize::from(p.tribe.unwrap().number)]).collect();
    assert_eq!(tribes, nations);
    assert!(s.people.iter().all(|p| p.place == Some(1)) && s.places.iter().all(|p| p.fixed));
    let mut m = s.begin(&map, Some(&path), &Rulebook::default(), 7).unwrap();
    for _ in 0..50 {
        m.step(&[]);
    }
    assert!(m.s2().unwrap().mission.is_none() && !m.defeated(1));
}

/// All missions and training worlds of the first game begin and run.
#[test]
fn missions_of_the_first_game() {
    for (campaign, count) in [("s1:missions", 30), ("s1:training", 6)] {
        for mission in 1..=count {
            // (the numbers are the catalogue's; one world is as good as another here)
            let world = map_or_world(campaign, mission);
            let data = MapData::open(GameId::S1, &world).unwrap();
            let mut setup = Setup::for_map(&data, "a world", "Host", vec![GameId::S1]).unwrap();
            setup.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
            setup.set_mission(&data, campaign, &mission.to_string(), 0).unwrap();
            let mut m = setup.begin(&data, Some(&world), &Rulebook::default(), 1).unwrap();
            for _ in 0..50 {
                m.step(&[]);
            }
            assert_eq!(m.games(), [GameId::S1]);
            let game = m.s2().unwrap();
            use wusel_s2::settings::Objective;
            let alone = campaign == "s1:training" && mission < 6;
            assert_eq!(matches!(game.settings.objective, Objective::Task(_)), alone);
            assert_eq!(game.players.len() == 1, alone, "{campaign} {mission}");
            let castle = |p: u8| game.players[usize::from(p)].hq.is_some();
            // Nobody else is there to place the castle of a computer player; here none is registered.
            assert_eq!(castle(0), campaign == "s1:missions" && mission >= 10, "{campaign} {mission}");
        }
    }
}

/// Whatever is chosen beside it, the first mission begins with the goods and people of the original,
/// and so does its opponent: with every preset, start goods, somebody who helps, out of a savegame.
#[test]
fn the_first_mission_has_the_goods_of_the_original() {
    use wusel_s2::commands::Command;
    use wusel_s2::data::{Good, Job};
    use wusel_s2::first::Level;
    // As the castle's window shows them in the original right after the castle was placed.
    const GOODS: [(Good, u32); 26] = [
        (Good::Wood, 7), (Good::Boards, 140), (Good::Boat, 8), (Good::Stones, 70), (Good::Coal, 75), (Good::IronOre, 25),
        (Good::Iron, 95), (Good::Gold, 9), (Good::Coins, 5), (Good::Shovel, 14), (Good::Hammer, 36), (Good::Axe, 12),
        (Good::Saw, 11), (Good::Scythe, 7), (Good::PickAxe, 28), (Good::Tongs, 7), (Good::Cleaver, 4), (Good::RodAndLine, 7),
        (Good::Sword, 147), (Good::ShieldRomans, 147), (Good::Fish, 19), (Good::Ham, 7), (Good::Meat, 18), (Good::Grain, 35),
        (Good::Flour, 9), (Good::Bread, 18),
    ];
    const PEOPLE: [(Job, u32); 11] = [
        (Job::Helper, 5), (Job::Private, 3), (Job::Planner, 1), (Job::Builder, 1), (Job::Woodcutter, 1), (Job::Carpenter, 1),
        (Job::Stonemason, 1), (Job::Miner, 2), (Job::Fisher, 1), (Job::Metalworker, 1), (Job::Geologist, 2),
    ];
    let world = map_or_world("s1:missions", 1);
    let data = MapData::open(GameId::S1, &world).unwrap();
    let begin = |preset: usize, goods: u8, difficulty: u8, guests: u32| {
        let mut s = Setup::for_map(&data, "a world", "Host", vec![GameId::S1]).unwrap();
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        for n in 1..=guests {
            s.add_machine(n, "Guest");
            s.apply(n, Wish::Join { local: 0, name: format!("G{n}"), device: Device::Mouse });
        }
        s.goods = goods;
        s.set_mission(&data, "s1:missions", "1", difficulty).unwrap();
        s.set_options(wusel_options::Preset::builtin(preset).rules(&[wusel_options::Game::S1]));
        assert_eq!(s.places.len(), 2);
        s.begin(&data, Some(&world), &Rulebook::default(), 1).unwrap()
    };
    let check = |mut m: Match, why: &str| {
        let at = m.s2().unwrap().best_castle().unwrap();
        m.step(&[(1, Command::PlaceCastle { at }.into())]);
        let g = m.s2().unwrap();
        let there = GOODS.map(|(good, _)| (good, g.goods_in_warehouses(0, good)));
        assert_eq!(there, GOODS, "{why}");
        let people = Job::ALL.into_iter().map(|j| (j, g.people_in_warehouses(0, j))).filter(|p| p.1 > 0);
        let mut people: Vec<_> = people.collect();
        people.sort_by_key(|p| p.0 as usize);
        let mut wanted = PEOPLE.to_vec();
        wanted.sort_by_key(|p| p.0 as usize);
        assert_eq!(people, wanted, "{why}");
        let level = |n: usize| g.players[n].first.map(|f| f.level);
        assert_eq!(level(0), Some(Level { supplies: 35, growth: 30 }), "{why}");
        assert_eq!(level(1), Some(Level { supplies: 5, growth: 30 }), "{why}");
        assert_eq!(g.settings.objective, wusel_s2::settings::Objective::Superiority, "{why}");
    };
    for preset in 0..3 {
        for goods in 1..=3 {
            check(begin(preset, goods, 0, 0), &format!("preset {preset}, start goods {goods}"));
        }
        check(begin(preset, 2, 1, 0), &format!("preset {preset}, harder"));
        check(begin(preset, 2, 0, 1), &format!("preset {preset}, with a guest"));
        let saved = begin(preset, 2, 0, 0).to_bytes();
        check(Match::from_bytes(&saved, &Rulebook::default()).unwrap(), &format!("preset {preset}, out of a savegame"));
    }
}

fn map_or_world(campaign: &str, mission: usize) -> PathBuf {
    use wusel_formats_s1::map::{Size, World};
    use wusel_formats_s1::mission::{MISSIONS, TRAINING};
    let number = if campaign == "s1:training" { TRAINING[mission - 1] } else { MISSIONS[mission - 1].map };
    World { number, size: Size::MISSION }.path()
}

/// Broken copies of small maps of the third game, on the way every match begins: it begins on
/// what can be read, or says why not. Nothing panics. (Its own tests break more of a map.)
#[test]
fn matches_on_damaged_maps_of_the_third_game() {
    use wusel_formats_s3::map::MapFile;
    let Some(folder) = files::folder(GameId::S3) else { return };
    let mut maps: Vec<PathBuf> = Vec::new();
    let mut folders = vec![folder.join("Map")];
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) {
                maps.push(p);
            }
        }
    }
    maps.sort_by_key(|p| (std::fs::metadata(p).map_or(0, |m| m.len()), p.clone()));
    let try_it = |data: Vec<u8>| -> Result<(), String> {
        let map = MapData::S3(Box::new(MapFile::parse(data).map_err(|e| e.to_string())?));
        let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S3])?;
        for local in 0..2 {
            s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        }
        let mut m = s.begin(&map, None, &Rulebook::default(), 7)?;
        for _ in 0..60 {
            m.step(&[]);
        }
        Ok(())
    };
    let (mut began, mut reasons) = (0, std::collections::BTreeSet::new());
    for path in maps.iter().take(12) {
        let good = std::fs::read(path).unwrap();
        let mut dice = good.len() as u64;
        let mut next = |below: usize| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (dice >> 33) as usize % below.max(1)
        };
        for n in 0..8 {
            let mut data = good.clone();
            if n == 0 {
                data.truncate(next(good.len()));
            }
            // the first bytes hold the sizes, offsets and players
            let end = if n < 4 { data.len().min(3000) } else { data.len() };
            for _ in 0..n {
                let at = next(end);
                data[at] = next(256) as u8;
            }
            match std::panic::catch_unwind(|| try_it(data)) {
                Ok(Ok(())) => began += 1,
                Ok(Err(why)) => drop(reasons.insert(why)),
                Err(_) => panic!("{} {n}", path.display()),
            }
        }
    }
    eprintln!("{began} began, the others: {reasons:#?}");
    assert!(began > 0 && reasons.iter().all(|r| r.len() > 12), "{began} {reasons:?}");
}
