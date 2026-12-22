// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests on the real maps. They need the game: `WUSEL_DATA_S3` names its
//! folder. Without it they are skipped.

use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_formats_s3::map::MapFile;
use wusel_s3::building::Part;
use wusel_s3::geo::at;
use wusel_s3::ground::Standing;
use wusel_s3::kinds::{BuildingKind, Good, MovableKind, People, SoldierClass};
use wusel_s3::load::{Setup, start};
use wusel_s3::notify::Notice;
use wusel_s3::opening::{self, Settlement};
use wusel_s3::state::State;
use wusel_s3::timer::SLICE;
use wusel_s3::battle;

fn maps() -> Option<Vec<PathBuf>> {
    let Some(folder) = std::env::var_os(DATA_VARIABLE) else {
        eprintln!("skipped: {DATA_VARIABLE} is not set");
        return None;
    };
    let mut maps = Vec::new();
    collect(Path::new(&folder), &mut maps);
    maps.sort();
    assert!(!maps.is_empty(), "no maps in the folder {DATA_VARIABLE} names");
    Some(maps)
}

fn collect(folder: &Path, maps: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, maps);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) {
            maps.push(path);
        }
    }
}

fn check(state: &mut State, name: &str) {
    state.with(|w| {
        for m in w.s.movables.iter().filter(|m| m.visible) {
            assert_eq!(w.g.standing(m.pos), Standing::Own(m.id), "{name}: {:?} at {:?}", m.kind, m.pos);
        }
        for (_, o) in w.s.economy.offers.iter() {
            assert!(o.promised <= o.amount && w.has_good(o.at, o.good), "{name}: {o:?}");
        }
        for b in w.s.buildings.iter() {
            assert_eq!(w.building_at(b.pos), Some(b.id), "{name}");
        }
    });
}

/// Loads every fourth map, lets it run for a while, saves and loads it.
fn load_all(part: usize) {
    let Some(maps) = maps() else { return };
    let (mut movables, mut buildings, mut left_out, mut count) = (0, 0, 0, 0);
    let (mut soldiers, mut on_map) = (0, 0);
    for path in maps.iter().skip(part).step_by(4) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let map = MapFile::open(path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let setup = Setup::of_map(&map).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (mut state, left) = start(&map, &setup).unwrap_or_else(|e| panic!("{name}: {e}"));
        movables += state.movables.len();
        buildings += state.buildings.len();
        left_out += left.iter().filter(|l| !matches!(l.0, "tree" | "stone")).count();
        let (inside, wanted) = garrisons(&map, &state);
        soldiers += inside;
        on_map += wanted;
        count += 1;
        check(&mut state, &name);
        for _ in 0..200 {
            state.step();
        }
        check(&mut state, &name);
        let mut loaded = State::load(&state.save()).unwrap_or_else(|e| panic!("{name}: {e}"));
        for _ in 0..40 {
            state.step();
            loaded.step();
        }
        assert_eq!(state.hash(), loaded.hash(), "{name}: differs after loading");
    }
    println!("{count} maps: {buildings} buildings, {movables} movables, no room for {left_out}");
    println!("{soldiers} soldiers in towers; {on_map} in the files");
}

/// Checks that whom the map puts into a tower is there as far as the places go,
/// and one soldier if the map puts nobody there. Returns how many are inside
/// and how many of the map there were.
fn garrisons(map: &MapFile, state: &State) -> (usize, usize) {
    let (mut inside, mut wanted) = (0, 0);
    let of_map = map.buildings().unwrap();
    let sum = |ranks: &[&[u8]]| ranks.iter().flat_map(|r| r.iter()).map(|&n| n as usize).sum::<usize>();
    for b in state.buildings.iter().filter(|b| b.kind.is_military()) {
        let Part::Tower(tower) = &b.part else { panic!("{:?}", b.kind) };
        let places = |class| b.data().garrison.iter().filter(|g| g.class == class).count();
        let o = of_map.iter().find(|o| at(o.x as i32, o.y as i32) == b.pos);
        let foot = o.map_or(0, |o| sum(&[&o.swordsmen, &o.pikemen]));
        let bowmen = o.map_or(0, |o| sum(&[&o.bowmen]));
        let fit = foot.min(places(SoldierClass::Infantry)) + bowmen.min(places(SoldierClass::Bowman));
        assert_eq!(tower.soldiers().count(), fit.max(1), "{:?} at {:?}", b.kind, b.pos);
        inside += fit.max(1);
        wanted += foot + bowmen;
    }
    (inside, wanted)
}

#[test]
fn every_map_loads_1() {
    load_all(0);
}

#[test]
fn every_map_loads_2() {
    load_all(1);
}

#[test]
fn every_map_loads_3() {
    load_all(2);
}

#[test]
fn every_map_loads_4() {
    load_all(3);
}

/// Twenty minutes with the first houses on a map for several players.
fn play(path: &Path, seed: u64) -> (State, Vec<u64>) {
    let map = MapFile::open(path).unwrap();
    let mut setup = Setup::of_map(&map).unwrap();
    setup.seed = seed;
    let (mut state, _) = start(&map, &setup).unwrap();
    let count = state.players.len() as u8;
    for player in 0..count {
        let places = opening::play(&mut state, player, &opening::FIRST);
        assert!(places.iter().all(|p| p.is_some()), "player {player}: {places:?}");
    }
    let mut hashes = Vec::new();
    for minute in 0..20 {
        for _ in 0..60 * 40 {
            state.step();
        }
        check(&mut state, &format!("minute {minute}"));
        hashes.push(state.hash());
    }
    (state, hashes)
}

#[test]
fn an_opening_runs_the_same_twice() {
    let Some(maps) = maps() else { return };
    let path = maps.iter().find(|p| p.ends_with("448-4-Utopia.map")).expect("a map of the game");
    let (a, b) = std::thread::scope(|s| {
        let other = s.spawn(|| play(path, 5));
        (play(path, 5), other.join().unwrap())
    });
    assert_eq!(a.1, b.1);
    let (mut state, _) = a;
    for player in 0..state.players.len() as u8 {
        let count = |s: &mut State, kind| s.with(|w| w.count_buildings(player, kind)).unwrap();
        for kind in opening::FIRST {
            let wanted = opening::FIRST.iter().filter(|&&k| k == kind).count();
            assert_eq!(count(&mut state, kind), wanted, "player {player}: {kind:?}");
        }
        assert_eq!(count(&mut state, BuildingKind::Tower), 1);
        let made = |good: Good| state.players[player as usize].statistics.produced[good.index()];
        assert!(made(Good::Trunk) > 5 && made(Good::Plank) > 5 && made(Good::Stone) > 5, "player {player}");
        let workers = |s: &mut State, kind| s.with(|w| w.count_movables(player, kind)).unwrap();
        assert_eq!(workers(&mut state, MovableKind::Lumberjack), 2);
        assert_eq!(workers(&mut state, MovableKind::Sawmiller), 1);
    }
}

/// Nine minutes of war between four players with a thousand soldiers, almost
/// half of them on one side.
fn fight(path: &Path, save: bool) -> (State, Vec<u64>, usize) {
    let map = MapFile::open(path).unwrap();
    let mut setup = Setup::of_map(&map).unwrap();
    setup.seed = 9;
    let (mut state, _) = start(&map, &setup).unwrap();
    let muster = |state: &mut State, players: &[u8], count| {
        for &player in players {
            assert_eq!(state.with(|w| battle::muster(w, player, count)), Some(count));
        }
    };
    muster(&mut state, &[0, 1, 3], 180);
    muster(&mut state, &[2], 460);
    let (mut hashes, mut conquered) = (Vec::new(), 0);
    for half_minute in 0..18 {
        battle::march(&mut state);
        for _ in 0..30 * 40 {
            state.step();
        }
        let notices = state.take_notices();
        conquered += notices.iter().filter(|n| matches!(n, Notice::TowerConquered { .. })).count();
        if save && half_minute % 4 == 3 {
            state = State::load(&state.save()).unwrap();
        }
        check(&mut state, &format!("half minute {half_minute}"));
        hashes.push(state.hash());
    }
    (state, hashes, conquered)
}

#[test]
fn a_battle_runs_the_same_twice() {
    let Some(maps) = maps() else { return };
    let path = maps.iter().find(|p| p.ends_with("448-4-Utopia.map")).expect("a map of the game");
    let (a, b) = std::thread::scope(|s| {
        // saving and loading in between makes no difference
        let other = s.spawn(|| fight(path, true));
        (fight(path, false), other.join().unwrap())
    });
    assert_eq!(a.1, b.1);
    let kills: Vec<u32> = a.0.players.iter().map(|p| p.statistics.kills).collect();
    println!("killed {kills:?}, {} towers conquered, {} movables", a.2, a.0.movables.len());
    assert!(kills.iter().sum::<u32>() > 500 && a.2 > 0, "{kills:?}, {} towers conquered", a.2);
}

const MINUTE: u32 = 60_000 / SLICE;

/// Lets everybody build and work for some minutes.
fn settle(state: &mut State, settlements: &mut [Settlement], minutes: std::ops::Range<u32>) {
    for minute in minutes {
        for tick in 0..MINUTE {
            if (tick * SLICE).is_multiple_of(Settlement::PERIOD) {
                settlements.iter_mut().for_each(|s| s.turn(state));
            }
            state.step();
        }
        check(state, &format!("minute {minute}"));
    }
}

/// The four peoples build everything they know. It has to work together, from
/// the tree to the sword, and go on the same way after loading.
#[test]
fn a_whole_economy() {
    let Some(maps) = maps() else { return };
    let path = maps.iter().find(|p| p.ends_with("Krakula.map")).expect("a map of the game");
    let mut setup = Setup::of_map(&MapFile::open(path).unwrap()).unwrap();
    for (seat, people) in setup.seats.iter_mut().flatten().zip(People::ALL.iter().copied()) {
        seat.people = people;
    }
    let (mut state, _) = start(&MapFile::open(path).unwrap(), &setup).unwrap();
    let players = state.players.iter().enumerate();
    let mut settlements: Vec<_> = players.map(|(i, p)| Settlement::new(i as u8, p.people)).collect();
    settle(&mut state, &mut settlements, 0..30);
    let (mut loaded, mut others) = (State::load(&state.save()).unwrap(), settlements.clone());
    std::thread::scope(|s| {
        s.spawn(|| settle(&mut loaded, &mut others, 30..45));
        settle(&mut state, &mut settlements, 30..45);
    });
    assert_eq!(state.hash(), loaded.hash());

    let made = |goods: &[Good]| -> u32 {
        let all = state.players.iter().flat_map(|p| goods.iter().map(|g| p.statistics.produced[g.index()]));
        all.sum()
    };
    use Good::*;
    let raw = [Trunk, Stone, Coal, IronOre, GoldOre, Crop, Water, Fish];
    for good in raw.into_iter().chain([Plank, Flour, Bread, Pig, Meat, Iron, Gold]) {
        assert!(made(&[good]) > 0, "no {good:?}");
    }
    assert!(made(&Good::TOOLS) > 0, "no tools");
    assert!(made(&Good::WEAPONS) > 0, "no weapons");
    for player in &state.players {
        assert!(player.statistics.produced[Iron.index()] > 5, "{:?}", player.people);
    }
}
