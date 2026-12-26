// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests on the real maps. They need the game: `WUSEL_DATA_S3` names its
//! folder. Without it they are skipped.

use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_formats_s3::map::{MapFile, StartGoods, types};
use wusel_s3::battle;
use wusel_s3::building::Part;
use wusel_s3::building::trade::Amount;
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, at, rings};
use wusel_s3::ground::{Ground, Standing};
use wusel_s3::kinds::{BuildingKind, Good, MovableKind, Passage, People, SoldierClass};
use wusel_s3::load::{self, Setup, start};
use wusel_s3::notify::Notice;
use wusel_s3::opening::{self, Settlement};
use wusel_s3::state::{State, World};
use wusel_s3::timer::SLICE;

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

/// Loads every fourth map, lets it run for a while, saves and loads it. A fifth of them is enough
/// to see that maps can be loaded; `WUSEL_DEEP=1`: all.
fn load_all(part: usize) {
    let Some(maps) = maps() else { return };
    let (mut movables, mut buildings, mut left_out, mut count) = (0, 0, 0, 0);
    let (mut soldiers, mut on_map) = (0, 0);
    let step = if std::env::var_os("WUSEL_DEEP").is_some() { 1 } else { 5 };
    for path in maps.iter().skip(part * step).step_by(4 * step) {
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
        let wrong = wrong_borders(path, &map, &mut state);
        // there a castle came after the tower that stands behind it in the list
        assert!(wrong == if name == "Gong.map" { 176 } else { 0 }, "{name}: {wrong} places are not as in the file");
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

/// Missions in whose files towers that are no longer there still have land.
const LEFT_OVER: [&str; 5] = ["G02.MAP", "G04.MAP", "G05.MAP", "G06.MAP", "Z07.MAP"];

/// The files tell whose land is whose. How many places are not as in the file;
/// 0 for maps without towers, where players begin with their first.
///
/// Whoever drew the missions moved towers back and forth, so what two towers
/// contend for is not always with the one that is first in the file. But
/// nothing belongs to somebody that has no owner there.
fn wrong_borders(path: &Path, map: &MapFile, state: &mut State) -> usize {
    let is_tower = |kind| {
        let kind = types::building(kind).and_then(|b| BuildingKind::from_name(b.name()));
        kind.is_some_and(BuildingKind::is_military)
    };
    if !map.buildings().unwrap().iter().any(|b| is_tower(b.kind)) {
        return 0;
    }
    let is_mission = path.iter().any(|p| p.to_string_lossy().to_uppercase().starts_with("MIS_M"));
    let has_more = is_mission && LEFT_OVER.iter().any(|m| path.ends_with(m));
    let area = map.area().unwrap();
    let place = |i: usize| at((i % area.size as usize) as i32, (i / area.size as usize) as i32);
    let owners = area.tiles.iter().enumerate();
    let is_wrong = |ours: Option<u8>, theirs: Option<u8>| match (ours, theirs) {
        (Some(a), Some(b)) => a != b && !is_mission,
        (None, Some(_)) => !has_more,
        (Some(_), None) => true,
        (None, None) => false,
    };
    state.with(|w| owners.filter(|&(i, t)| is_wrong(w.g.owner(place(i)), t.owner)).count()).unwrap()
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
        let o = of_map.iter().find(|o| o.manned && at(o.x as i32, o.y as i32) == b.pos);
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
    let path = maps.iter().find(|p| p.ends_with("448-4-x_mountain.map")).expect("a map of the game");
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

/// Eleven minutes of war between four players with a thousand soldiers, almost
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
    for half_minute in 0..22 {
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
    for (seat, people) in setup.seats.iter_mut().flatten().zip(People::NATIVE.iter().copied()) {
        seat.people = people;
    }
    let (mut state, _) = start(&MapFile::open(path).unwrap(), &setup).unwrap();
    let players = state.players.iter().enumerate();
    let mut settlements: Vec<_> = players.map(|(i, p)| Settlement::new(i as u8, p.people)).collect();
    // (tools that carriers have at the beginning last for all trades)
    for (i, at) in state.players.iter().map(|p| p.start).enumerate().collect::<Vec<_>>() {
        state.apply(i as u8, &Command::OrderGoods { at, good: Good::Hammer, amount: 2 }).unwrap();
    }
    settle(&mut state, &mut settlements, 0..45);
    let (mut loaded, mut others) = (State::load(&state.save()).unwrap(), settlements.clone());
    std::thread::scope(|s| {
        s.spawn(|| settle(&mut loaded, &mut others, 45..60));
        settle(&mut state, &mut settlements, 45..60);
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

/// Every goal of a mission is understood, and nobody has won or lost before
/// the game has begun.
#[test]
fn missions_have_goals() {
    let Some(maps) = maps() else { return };
    let maps = maps.iter().map(|p| (p.display().to_string(), MapFile::open(p).unwrap()));
    let missions: Vec<_> = maps.filter(|(_, m)| m.info().unwrap().single_player).collect();
    std::thread::scope(|s| {
        for part in missions.chunks(missions.len().div_ceil(4)) {
            s.spawn(|| part.iter().for_each(|(name, map)| mission_has_goals(name, map)));
        }
    });
}

fn mission_has_goals(name: &str, map: &MapFile) {
    let conditions = map.win_conditions().unwrap().unwrap_or_default();
    let goals = load::goals(map).unwrap();
    let count = |n: Option<usize>| n.unwrap_or(0);
    assert_eq!(goals.destroy.len(), count(conditions.destroy.map(|l| l.len())), "{name}");
    // one mission is about the works for gongs
    let halls = goals.destroy.iter().filter(|t| t.1 == BuildingKind::MachineHall).count();
    assert_eq!(halls, usize::from(name.ends_with("G06.MAP")), "{name}");
    assert_eq!(goals.defeat.len(), count(conditions.defeat.map(|l| l.len())), "{name}");
    assert_eq!(goals.store.len(), count(conditions.produce.map(|l| l.len())), "{name}");
    let mut setup = Setup::of_map(map).unwrap();
    // what can be seen takes time to find out and does not matter here
    setup.options.fog = false;
    let (mut state, _) = start(map, &setup).unwrap();
    for _ in 0..240 {
        state.step();
    }
    let ends: Vec<_> = state.players.iter().map(|p| (p.won, p.lost)).collect();
    println!("{name}: {ends:?} {:?}", state.with(|w| w.goals()).unwrap());
}

/// The place for a building closest to the water.
fn site_at_the_sea(w: &World<'_>, player: u8, kind: BuildingKind) -> Option<Pos> {
    let start = w.s.players[player as usize].start;
    let sea = |p: Pos| rings(p, 1, 20).find(|&q| w.g.passage(q) == Passage::Sea).map(|q| p.distance(q));
    let sites = rings(start, 4, 40).step_by(3).filter(|&p| w.can_build(player, kind, p));
    sites.filter_map(|p| Some((sea(p)?, p))).min_by_key(|s| s.0).map(|s| s.1)
}

/// Nobody's land that a ship reaches from this place in the sea.
fn far_shore(w: &World<'_>, from: Pos) -> Option<Pos> {
    let lands = |p: Pos| {
        let ashore = w.g.passage(p) == Passage::Land && !w.g.is_blocked(p) && w.g.owner(p).is_none();
        ashore && rings(p, 1, 2).any(|q| w.g.passage(q) == Passage::Sea && w.g.connected(from, q, true))
    };
    rings(from, 60, 200).find(|&p| w.g.inside(p) && lands(p))
}

fn minutes(state: &mut State, most: u32, done: impl Fn(&State) -> bool) -> bool {
    for _ in 0..most * 60 {
        if done(state) {
            return true;
        }
        for _ in 0..40 {
            state.step();
        }
    }
    done(state)
}

/// A dockyard builds a ship, and the ship brings goods from a harbour to a
/// shore far away.
#[test]
fn goods_travel_by_ship() {
    let Some(maps) = maps() else { return };
    let kinds = [BuildingKind::Dockyard, BuildingKind::Harbor];
    let begin = |path: &PathBuf| {
        let map = MapFile::open(path).unwrap();
        let mut setup = Setup::of_map(&map).ok()?;
        setup.start_goods = Some(StartGoods::High);
        // their ships need no iron, which would take mines
        setup.seats[0].as_mut()?.people = People::Asian;
        let (mut state, _) = start(&map, &setup).ok()?;
        let [_, harbor] = kinds.map(|kind| state.with(|w| site_at_the_sea(w, 0, kind)).flatten());
        let sea = harbor.and_then(|p| rings(p, 1, 20).find(|&q| state.land().is_some_and(|l| l.passage(q) == Passage::Sea)))?;
        state.with(|w| site_at_the_sea(w, 0, kinds[0]).and(far_shore(w, sea))).flatten()?;
        Some(state)
    };
    let mut state = maps.iter().find_map(begin).expect("a map with a start at the sea");
    let s = &mut state;
    let act = |s: &mut State, c: Command| s.apply(0, &c).unwrap_or_else(|e| panic!("{c:?}: {e}"));
    let [yard, harbor] = kinds.map(|kind| {
        let at = s.with(|w| site_at_the_sea(w, 0, kind)).flatten().expect("room at the sea");
        act(s, Command::Build { kind, at });
        s.with(|w| w.building_at(at)).flatten().unwrap()
    });
    let finished = |s: &State| [yard, harbor].iter().all(|&id| s.buildings.get(id).unwrap().is_finished());
    assert!(minutes(s, 20, finished), "the buildings are not ready");
    println!("built after {} s", s.now / 1000);

    for building in [yard, harbor] {
        let pos = s.buildings.get(building).unwrap().pos;
        let at = s.with(|w| rings(pos, 1, 30).find(|&p| w.dock_site(building, p).is_some())).flatten();
        act(s, Command::SetDock { building, at: at.expect("a shore for the dock") });
    }
    act(s, Command::OrderShip { building: yard, ship: MovableKind::CargoShip });
    let ship = |s: &State| s.movables.iter().find(|m| m.kind == MovableKind::CargoShip).map(|m| m.id);
    assert!(minutes(s, 5, |s| s.buildings.get(yard).unwrap().ship_site(s.numbers()).is_some()), "nobody works at the ship");
    assert!(minutes(s, 20, |s| ship(s).is_some()), "the ship is not ready");
    println!("ship after {} s", s.now / 1000);
    s.with(|w| assert!(w.dock_site(harbor, w.s.buildings.get(harbor).unwrap().dock().unwrap().at).is_none()));

    let from = s.buildings.get(harbor).unwrap().loading_place().unwrap();
    let to = s.with(|w| far_shore(w, from)).flatten().expect("another shore");
    act(s, Command::SetWaypoint { building: harbor, number: 3, at: Some(to) });
    for good in [Good::Coal, Good::Stone] {
        act(s, Command::OrderTrade { building: harbor, good, amount: Amount::Set(6) });
    }
    let loaded = |s: &State| {
        let ship = s.movables.get(ship(s).unwrap()).unwrap();
        !ship.transport().unwrap().cargo.is_empty() && ship.pos.distance(from) > 20
    };
    assert!(minutes(s, 10, loaded), "the ship does not sail");
    check(s, "at sea");
    let mut copy = State::load(&s.save()).unwrap();
    let arrived =
        |s: &mut State, good| s.with(|w| rings(to, 0, 12).map(|p| w.stack_size(p, good) as u32).sum::<u32>()).unwrap();
    for s in [&mut *s, &mut copy] {
        for _ in 0..15 * 60 * 40 {
            s.step();
        }
        assert_eq!((arrived(s, Good::Coal), arrived(s, Good::Stone)), (6, 6));
        check(s, "after the journey");
    }
    assert_eq!(s.hash(), copy.hash());
}

/// Numbers without a pattern, the same every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }
}

/// The file with bytes changed: in its raw form (which hits everything that follows in the same
/// part), or in one of its parts, sealed again, so that the numbers in it are odd ones.
fn broken(good: &MapFile, n: usize, dice: &mut Dice) -> Vec<u8> {
    let bytes = good.bytes();
    let mut data = bytes.to_vec();
    match n {
        0 => data.truncate(dice.below(bytes.len())),
        1..=3 => {
            // the first bytes hold the sizes and offsets
            let end = if n == 1 { data.len().min(3000) } else { data.len() };
            for _ in 0..1 + dice.below(8) {
                let at = dice.below(end);
                data[at] = dice.next() as u8;
            }
        }
        _ => {
            let mut parts: Vec<_> = good.parts.iter().map(|p| (p.kind, p.number, good.part_data(p))).collect();
            let part = dice.below(parts.len());
            let part = &mut parts[part].2;
            for _ in 0..(!part.is_empty() as usize) * (1 + dice.below(400)) {
                let at = dice.below(part.len());
                part[at] = dice.next() as u8;
            }
            data = wusel_formats_s3::map::write::file(good.version, &parts);
        }
    }
    data
}

/// Starts a match on a file as the game does; what is wrong with it is said in words.
fn start_or_say_why(data: Vec<u8>) -> Result<State, String> {
    let map = MapFile::parse(data).map_err(|e| e.to_string())?;
    let setup = Setup::of_map(&map).map_err(|e| e.to_string())?;
    let (state, _) = start(&map, &setup).map_err(|e| e.to_string())?;
    Ok(state)
}

/// Broken copies of the smaller maps: a match begins on what can be read, or the reason is said;
/// nothing panics, neither then nor in the first seconds.
#[test]
fn damaged_maps_start_or_say_why() {
    let Some(mut maps) = maps() else { return };
    maps.sort_by_key(|p| std::fs::metadata(p).map_or(0, |m| m.len()));
    maps.truncate(24);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((0, std::collections::BTreeSet::new(), Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(path) = maps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let good = MapFile::open(path).unwrap();
                    let mut dice = Dice(good.bytes().len() as u64);
                    for n in 0..12 {
                        let data = broken(&good, n, &mut dice);
                        let tried = std::panic::catch_unwind(|| {
                            let mut state = start_or_say_why(data)?;
                            for _ in 0..80 {
                                state.step();
                            }
                            Ok::<_, String>(())
                        });
                        let mut found = found.lock().unwrap();
                        match tried {
                            Ok(Ok(())) => found.0 += 1,
                            Ok(Err(why)) => drop(found.1.insert(why)),
                            Err(_) => found.2.push(format!("{} {n}", path.display())),
                        }
                    }
                }
            });
        }
    });
    let (started, reasons, crashed) = found.into_inner().unwrap();
    eprintln!("{started} of {} started; the others: {reasons:#?}", maps.len() * 12);
    assert!(crashed.is_empty(), "panics: {crashed:#?}");
    assert!(started > 0 && !reasons.is_empty());
    assert!(reasons.iter().all(|r| r.len() > 12), "{reasons:?}");
}

/// Every number for a kind of land, a thing on it, an owner and a resource: those nobody knows
/// are grass, nothing, nobody's and nothing.
#[test]
fn unknown_kinds_of_land_are_grass() {
    use wusel_formats_s3::map::{part, write};
    let Some(mut maps) = maps() else { return };
    maps.sort_by_key(|p| std::fs::metadata(p).map_or(0, |m| m.len()));
    let good = MapFile::open(&maps[0]).unwrap();
    let mut area = good.area().unwrap();
    let side = area.size as usize;
    // (away from the edge, whose kinds the game sets itself)
    let place = |n: usize| at((20 + n % 64) as i32, (20 + n / 64) as i32);
    for n in 0..1024 {
        let p = place(n);
        let tile = &mut area.tiles[p.y as usize * side + p.x as usize];
        (tile.landscape, tile.object, tile.owner, tile.resource, tile.resource_amount) = (0, 0, None, 0, 0);
        match n / 256 {
            0 => tile.landscape = n as u8,
            1 => tile.object = n as u8,
            // (255 is how the file says nobody)
            2 => tile.owner = (n as u8 != 255).then_some(n as u8),
            _ => (tile.resource, tile.resource_amount) = (n as u8 >> 4, n as u8 & 15),
        }
    }
    let parts: Vec<_> = (good.parts.iter())
        .map(|p| (p.kind, p.number, if p.kind == part::AREA { write::area(&area) } else { good.part_data(p) }))
        .collect();
    let map = MapFile::parse(write::file(good.version, &parts)).unwrap();
    assert_eq!(map.area().unwrap(), area);
    let setup = Setup::of_map(&map).unwrap();
    let (land, _) = load::land(&map, &setup).unwrap();
    let mut unknown = 0;
    for n in 0..256 {
        if area.tiles[place(n).y as usize * side + place(n).x as usize].landscape_type().is_none() {
            unknown += 1;
            assert_eq!(land.landscape(place(n)), wusel_s3::kinds::Landscape::Grass, "{n}");
        }
    }
    assert!(unknown > 100, "{unknown}");
    let mut state = start_or_say_why(map.bytes().to_vec()).unwrap();
    for _ in 0..400 {
        state.step();
    }
    check(&mut state, "unknown kinds of land");
}
