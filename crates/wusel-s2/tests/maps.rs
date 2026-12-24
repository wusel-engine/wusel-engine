// SPDX-License-Identifier: GPL-3.0-or-later

//! The maps of the original game. `WUSEL_DATA_S2` names the folder of the game, or several
//! as in `PATH`; without it these tests do nothing.

use std::path::{Path, PathBuf};
use wusel_formats_s2::Map;
use wusel_formats_s2::map::Layer;
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job, Nation, Quality};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::ground::{Ground, ResourceKind};
use wusel_s2::notes::{Message, Note};
use wusel_s2::object::{Blocking, Kind};
use wusel_s2::opening::{Economy, Invasion, build_near_headquarters};
use wusel_s2::settings::{Control, Exploration, Objective, Options, Pace, PlayerSetup, Settings};

fn roots() -> Vec<PathBuf> {
    let Some(var) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    std::env::split_paths(&var).collect()
}

/// One of the maps by its place in the game's folder. The editions name some of them
/// differently.
fn map(names: &[&str]) -> Option<Map> {
    let roots = roots();
    let mut paths = roots.iter().flat_map(|root| names.iter().map(|name| wusel_formats_s2::resolve(root, name)));
    let path = paths.find(|path| path.is_file());
    if path.is_none() {
        eprintln!("skipped: no {names:?}");
    }
    path.map(|path| Map::open(&path).expect("a map of the game"))
}

fn find_maps(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let map = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("swd") || e.eq_ignore_ascii_case("wld"));
        if path.is_dir() {
            // one edition has a damaged map between the texts, where the game never looks
            if !path.ends_with("DATA/TXT") {
                find_maps(&path, found);
            }
        } else if map {
            found.push(path);
        }
    }
}

/// All different maps; every `of`th from `part` on, so that tests can share the work.
fn maps(part: usize, of: usize) -> Vec<(String, Map)> {
    let mut found = Vec::new();
    for root in roots() {
        let before = found.len();
        find_maps(&root, &mut found);
        assert!(found.len() > before, "no maps in {root:?}");
        found[before..].sort();
    }
    // the editions share most of them
    let mut known = std::collections::BTreeSet::new();
    found.retain(|path| known.insert(std::fs::read(path).expect("a map of the game")));
    let share = found.into_iter().skip(part).step_by(of);
    share.map(|path| (path.display().to_string(), Map::open(&path).expect("a map of the game"))).collect()
}

fn everybody(map: &Map) -> Vec<PlayerSetup> {
    let nations = [Nation::Africans, Nation::Japanese, Nation::Romans, Nation::Vikings];
    (0..map.start_positions().len()).map(|i| PlayerSetup::human(nations[i % 4])).collect()
}

#[track_caller]
fn sound(state: &State, what: &str) {
    let faults = state.check();
    assert!(faults.is_empty(), "{what}, frame {}:\n{}", state.now(), faults.join("\n"));
}

/// Every map loads with all its players and runs for a while.
fn all_load(part: usize) {
    for (name, map) in maps(part, 3) {
        let settings = Settings { seed: part as u64 + 1, exploration: Exploration::FogOfWarExplored, ..Default::default() };
        let mut state = State::from_map(&map, &everybody(&map), settings).unwrap_or_else(|e| panic!("{name}: {e}"));
        sound(&state, &name);
        for player in 0..state.players.len() as u8 {
            for typ in [BuildingType::Woodcutter, BuildingType::Quarry, BuildingType::Farm] {
                build_near_headquarters(&mut state, player, typ);
            }
        }
        for _ in 0..2000 {
            state.step();
        }
        sound(&state, &name);
    }
}

#[test]
fn all_maps_load_1() {
    all_load(0);
}

#[test]
fn all_maps_load_2() {
    all_load(1);
}

#[test]
fn all_maps_load_3() {
    all_load(2);
}

/// One map of the Gold Edition has its headers two bytes too late, over the first two heights.
/// The reader takes two bytes away at the end of the heights instead, which moves all of them
/// by two nodes; the later edition of the game has the file in order. This puts the headers
/// where they belong.
fn repaired(path: &str) -> Option<Map> {
    const HEADERS: usize = 2342;
    let mut data = std::fs::read(path).ok()?;
    if data.get(HEADERS..HEADERS + 4)? != [0, 0, 0x11, 0x27] {
        return None;
    }
    data.copy_within(HEADERS + 2..HEADERS + 28, HEADERS);
    Map::parse(&data).ok()
}

/// The map files hold the building quality as the original editor worked it out. Ours is the
/// same but for three known reasons, all of them taken over from Return to the Roots.
#[test]
fn quality_is_the_same_as_in_the_original() {
    /// Water with rocks in it: the editor keeps buildings and flags away from it.
    const REEF: u8 = 19;
    /// A decoration that gets in the way in the editor only.
    const ROCK: (u8, u8) = (0xC8, 0x2B);
    let (mut nodes, mut other) = (0u32, 0u32);
    for (name, map) in maps(0, 1) {
        let map = repaired(&name).unwrap_or(map);
        // Nobody plays, so the land is as it was in the editor.
        let nobody = PlayerSetup { control: Control::Nobody, ..PlayerSetup::human(Nation::Romans) };
        let state = State::from_map(&map, &[nobody], Settings::default()).unwrap();
        let size = state.world.size();
        let touches = |p: Pt, terrain: u8| {
            let [w, nw, ne, ..] = size.neighbours(p);
            let at = |p: Pt| map.terrains(p.x, p.y);
            [at(p).0, at(p).1, at(w).1, at(nw).0, at(nw).1, at(ne).0].contains(&terrain)
        };
        let is_rock = |p: Pt| (map.at(Layer::ObjectType, p.x, p.y), map.at(Layer::ObjectIndex, p.x, p.y)) == ROCK;
        for p in size.points() {
            let original = match map.at(Layer::BuildingQuality, p.x, p.y) & 7 {
                0 => Quality::Nothing,
                1 => Quality::Flag,
                2 => Quality::Hut,
                3 => Quality::House,
                4 => Quality::Castle,
                _ => Quality::Mine,
            };
            let ours = match state.calc_quality(p) {
                Quality::Harbor => Quality::Castle,
                quality => quality,
            };
            nodes += 1;
            if ours == original {
                continue;
            }
            other += 1;
            let around = size.neighbours(p);
            let flag = around[Dir::SE as usize];
            let beside_decoration = (original, ours) == (Quality::Castle, Quality::House)
                && around[..3].iter().any(|&n| state.blocking(n) == Blocking::Single);
            let near_reef = touches(p, REEF) || touches(flag, REEF);
            let near_rock = is_rock(p) || is_rock(flag);
            assert!(beside_decoration || near_reef || near_rock, "{name}: {p:?} is {ours:?}, was {original:?}");
        }
    }
    println!("{other} of {nodes} nodes differ");
    assert!(other * 500 <= nodes);
}

/// A scripted opening on the first map: the sites are supplied from the headquarters over
/// roads, and two runs are the same to the last bit.
#[test]
fn an_opening_runs_twice_the_same() {
    let Some(map) = map(&["DATA/MAPS/MISS200.WLD"]) else { return };
    let order = [
        BuildingType::Woodcutter,
        BuildingType::Forester,
        BuildingType::Sawmill,
        BuildingType::Woodcutter,
        BuildingType::Storehouse,
    ];
    let play = || {
        let mut state = State::from_map(&map, &everybody(&map), Settings::default()).unwrap();
        let sites = order.map(|typ| build_near_headquarters(&mut state, 0, typ).expect("room for a building"));
        let mut hashes = Vec::new();
        for frame in 1..=20_000 {
            state.step();
            if frame % 500 == 0 {
                sound(&state, "the opening");
                hashes.push(state.hash());
            }
            if frame == 12_000 {
                // One building goes again, together with its flag and road.
                let _ = state.command(0, &Command::DestroyBuilding { at: sites[3] });
            }
        }
        for (typ, at) in order.into_iter().zip(sites).filter(|&(_, at)| at != sites[3]) {
            let id = state.building_at(at).unwrap_or_else(|| panic!("{typ:?} was not finished"));
            assert_eq!(state.building(id).typ, typ);
            assert!(typ.is_warehouse() || state.building(id).has_worker(), "nobody works in the {typ:?}");
        }
        assert!(state.building_at(sites[3]).is_none());
        (hashes, state)
    };
    let (first, state) = play();
    let (second, _) = play();
    assert_eq!(first, second);
    let idle = |job| state.objects().filter(|(_, o)| matches!(&o.kind, Kind::Figure(f) if f.job == job)).count();
    assert_eq!(idle(Job::Builder), 0, "the builders are home again");
}

/// An hour of three players with everything from the woodcutter to the mint, on a map with ore
/// next to the headquarters. Answers with the hashes on the way and the goods they made.
/// `reload`: saved and loaded again every so many frames.
fn economy(map: &Map, reload: Option<u32>) -> (Vec<u64>, Vec<Vec<Good>>) {
    let players = [Nation::Romans, Nation::Vikings, Nation::Japanese].map(PlayerSetup::human);
    let mut state = State::from_map(map, &players, Settings::default()).unwrap();
    let mut economies = [0, 1, 2].map(Economy::new);
    let mut hashes = Vec::new();
    let mut made = vec![Vec::new(); players.len()];
    for frame in 1..=60_000 {
        state.step();
        for note in state.take_notes() {
            if let Note::Produced { player, good, .. } = note {
                made[usize::from(player)].push(good.counted());
            }
        }
        if frame % 200 == 0 {
            for economy in &mut economies {
                economy.go_on(&mut state);
            }
            sound(&state, "the economy");
        }
        if frame % 5000 == 0 {
            hashes.push(state.hash());
        }
        if reload.is_some_and(|n| frame % n == 0) {
            state = State::load(&state.save().unwrap()).unwrap();
        }
    }
    (hashes, made)
}

#[test]
fn an_economy_makes_everything() {
    let Some(map) = &map(&["DATA/MAPS3/AKARTE07.WLD", "DATA/MAPS3/OMAP07.WLD"]) else { return };
    let [first, second, reloaded] = std::thread::scope(|scope| {
        [None, None, Some(7001)].map(|n| scope.spawn(move || economy(map, n))).map(|run| run.join().unwrap())
    });
    assert_eq!(first, second, "two runs");
    assert_eq!(first, reloaded, "saved and loaded on the way");
    use Good as G;
    let count = |made: &[Good], good| made.iter().filter(|&&g| g == good).count();
    // What everybody has room for, and what the three have made together.
    for (player, made) in first.1.iter().enumerate() {
        for good in [G::Wood, G::Boards, G::Water] {
            assert!(count(made, good) >= 40, "player {player}: {} {good:?}", count(made, good));
        }
    }
    let made = first.1.concat();
    let tools = made.iter().filter(|g| g.is_tool() && **g != G::Boat).count();
    let goods = Good::ALL.into_iter().filter(|&g| count(&made, g) > 0);
    println!("{tools} tools; {}", goods.map(|g| format!("{} {g:?}", count(&made, g))).collect::<Vec<_>>().join(", "));
    assert!(tools >= 3, "{tools} tools");
    for (good, least) in [
        (G::Sword, 5), (G::ShieldRomans, 5), (G::Beer, 8), (G::Coins, 5), (G::Iron, 15), (G::IronOre, 10), (G::Coal, 15),
        (G::Gold, 5), (G::Grain, 20), (G::Flour, 5), (G::Bread, 5), (G::Meat, 20),
    ] {
        assert!(count(&made, good) >= least, "{} {good:?}", count(&made, good));
    }
}

/// What came of a war.
#[derive(Debug, Default, PartialEq)]
struct War {
    hashes: Vec<u64>,
    fights: usize,
    /// By player.
    captured: [u32; 2],
    defeated: Option<u8>,
    won: wusel_s2::Players,
    frames: u32,
}

/// Two players with full stores build towards each other and attack until one has nothing
/// left. `reload`: saved and loaded again every now and then, above all during fights.
fn war(map: &Map, reload: bool) -> War {
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let settings = Settings { objective: Objective::TotalDomination, ..Settings::default() };
    let mut state = State::from_map(map, &players, settings).unwrap();
    // The first has more and better soldiers.
    for (player, soldiers) in [[60, 30, 20], [50, 15, 0]].into_iter().enumerate() {
        let hq = state.building_at(state.players[player].hq.unwrap()).unwrap();
        let ranks = [Job::Private, Job::Sergeant, Job::General];
        let people: Vec<_> = ranks.into_iter().zip(soldiers).chain([(Job::Builder, 5), (Job::Helper, 50)]).collect();
        state.add_to_stock(hq, &[(Good::Boards, 200), (Good::Stones, 200), (Good::Coins, 20)], &people);
    }
    let sides = [Invasion { player: 0, enemy: 1 }, Invasion { player: 1, enemy: 0 }];
    let mut war = War::default();
    let mut known = std::collections::BTreeSet::new();
    let mut in_fights = 0;
    while war.won.is_empty() && state.now() < 100_000 {
        state.step();
        let frame = state.now();
        for note in state.take_notes() {
            match note {
                Note::Message { player, message: Message::Captured(_), .. } => war.captured[usize::from(player)] += 1,
                Note::Defeated { player } => war.defeated = Some(player),
                Note::Won { players } => war.won = players,
                _ => {}
            }
        }
        let fighting = |state: &State| state.objects().any(|(_, o)| matches!(o.kind, Kind::Fight(_)));
        known.extend(state.objects().filter(|(_, o)| matches!(o.kind, Kind::Fight(_))).map(|(id, _)| id));
        if frame % 200 == 0 {
            for side in sides {
                side.go_on(&mut state);
            }
            sound(&state, "the war");
        }
        if frame % 1000 == 0 {
            war.hashes.push(state.hash());
        }
        if reload && (frame % 1009 == 0 || frame % 97 == 0 && fighting(&state)) {
            in_fights += u32::from(fighting(&state));
            state = State::load(&state.save().unwrap()).unwrap();
        }
    }
    sound(&state, "after the war");
    war.fights = known.len();
    war.frames = state.now();
    println!("{} fights, {:?} captured, {} frames, loaded in {in_fights} fights", war.fights, war.captured, war.frames);
    assert!(!reload || in_fights >= 20);
    war
}

#[test]
fn a_war_has_a_winner() {
    let Some(map) = &map(&["DATA/MAPS4/KARTE02.WLD", "DATA/MAPS4/MAP02.WLD"]) else { return };
    let [first, second, reloaded] = std::thread::scope(|scope| {
        [false, false, true].map(|reload| scope.spawn(move || war(map, reload))).map(|run| run.join().unwrap())
    });
    assert_eq!(first, second, "two runs");
    assert_eq!(first, reloaded, "saved and loaded on the way");
    assert_eq!((first.defeated, first.won.iter().collect::<Vec<_>>()), (Some(1), vec![0]), "{first:?}");
    assert!(first.fights >= 20 && first.captured[0] >= 2, "{first:?}");
}

/// Saving and loading in the middle does not change what comes.
#[test]
fn a_saved_match_goes_on_the_same() {
    for (name, map) in maps(1, 12) {
        let mut state = State::from_map(&map, &everybody(&map), Settings::default()).unwrap();
        for player in 0..state.players.len() as u8 {
            build_near_headquarters(&mut state, player, BuildingType::Sawmill);
            build_near_headquarters(&mut state, player, BuildingType::Farm);
        }
        for round in 0..4 {
            for _ in 0..777 {
                state.step();
            }
            let saved = state.save().unwrap();
            let mut loaded = State::load(&saved).unwrap();
            assert_eq!(loaded.hash(), state.hash(), "{name}");
            for _ in 0..500 {
                state.step();
                loaded.step();
            }
            assert_eq!(loaded.hash(), state.hash(), "{name}: round {round}");
            state = loaded;
        }
    }
}

/// The start positions can be drawn by lot; everybody gets another one, none is lost.
#[test]
fn start_positions_can_be_mixed() {
    for (name, map) in maps(2, 9) {
        let play = |random_start| {
            let settings = Settings { random_start, ..Settings::default() };
            let state = State::from_map(&map, &everybody(&map), settings).unwrap();
            state.players.iter().map(|p| p.hq.unwrap()).collect::<Vec<Pt>>()
        };
        let (mut fixed, mut mixed) = (play(false), play(true));
        fixed.sort_by_key(|p| (p.y, p.x));
        mixed.sort_by_key(|p| (p.y, p.x));
        assert_eq!(fixed, mixed, "{name}");
    }
}

/// Wells find water where the map file says so, and nowhere else; at the pace of Return to the
/// Roots the ground alone decides.
#[test]
fn wells_find_water_where_the_map_has_it() {
    let mut dry = 0;
    for (name, map) in maps(0, 7) {
        let start = |pace| {
            let options = Options { pace, ..Options::default() };
            State::from_map(&map, &everybody(&map), Settings { options, ..Settings::default() }).unwrap()
        };
        let [original, roots] = [Pace::Original, Pace::Roots].map(start);
        let points: Vec<Pt> = original.world.size().points().collect();
        if !points.iter().any(|p| map.has_water(p.x, p.y)) {
            continue;
        }
        let water = |state: &State, p: Pt| {
            let found = state.world.land.resource(p);
            found.kind == ResourceKind::Water && found.amount > 0
        };
        for &p in &points {
            assert_eq!(water(&original, p), map.has_water(p.x, p.y), "{name}: {p:?}");
        }
        dry += points.iter().filter(|&&p| water(&roots, p) && !water(&original, p)).count();
    }
    assert!(roots().is_empty() || dry > 0);
}
