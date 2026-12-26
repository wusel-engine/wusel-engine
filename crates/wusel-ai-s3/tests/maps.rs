// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on maps of the original game. `WUSEL_DATA_S3` names its folder;
//! without it these tests do nothing. Without `--release` they take very long. An hour of each kind
//! of computer player is always played, on the smallest of the maps; `WUSEL_DEEP=1` plays all.

use crate::common;
use common::{MINUTE, THINKING, Table, computer, deep};
use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{Device, MapData, S3_PEOPLES, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Rulebook};
use wusel_s3::kinds::Good::{self, *};

const PEOPLES: [&str; 8] = ["Romans", "Egyptians", "Asians", "Amazons", "Vikings", "Mayans", "Trojans", "Romans of IV"];

/// Those of the game itself, and those of Settlers IV.
const NATIVE: [u8; 4] = [0, 1, 2, 3];
const GUESTS: [u8; 4] = [4, 5, 6, 7];

fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    paths.sort();
    let is_it = |path: &&PathBuf| path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let found = paths.iter().find(is_it).cloned();
    found.or_else(|| paths.iter().filter(|p| p.is_dir()).find_map(|folder| find(folder, name)))
}

/// A match with a computer player and the number of its people at each of the first places.
fn on_map(name: &str, computers: &[(Computer, u8)], seed: u64) -> Option<Table> {
    let Some(root) = std::env::var_os(DATA_VARIABLE) else {
        eprintln!("skipped: {DATA_VARIABLE} is not set");
        return None;
    };
    // (of a random map there is no file)
    let random = name.ends_with(".s3world").then(|| name.into());
    let path = random.or_else(|| find(Path::new(&root), name)).unwrap_or_else(|| panic!("there is no {name}"));
    let map = MapData::open(GameId::S3, &path).unwrap();
    let mut setup = Setup::for_map(&map, name, "Test", vec![GameId::S3]).unwrap();
    setup.goods = 2;
    setup.set_options(vec![("more_tribes".into(), 1)]);
    let mut left = computers.iter();
    for place in setup.places.iter_mut().filter(|p| !p.closed) {
        let next = left.next();
        place.closed = next.is_none();
        place.computer = next.map(|n| n.0.clone());
        place.tribe = next.map(|n| Tribe { game: GameId::S3, number: n.1 });
    }
    assert!(left.next().is_none(), "{name} is too small");
    Some(Table::new(setup.begin(&map, Some(&path), &Rulebook::default(), seed).unwrap()))
}

/// An hour of four peoples: everything a soldier needs is made, by everybody. None of them
/// sees more than a person would.
fn an_hour_of(name: &str, ids: [&str; 4], peoples: [u8; 4]) {
    let mut people = peoples.into_iter();
    let seats = ids.map(|id| (computer(id, 4, false), people.next().unwrap_or(0)));
    let Some(mut t) = on_map(name, &seats, 1) else { return };
    t.play(60 * MINUTE);
    let mut problems = Vec::new();
    for (player, number) in (1..).zip(peoples) {
        let people = PEOPLES[number as usize];
        let made = |goods: &[Good]| t.made(player, goods);
        let what = [
            ("trunks", made(&[Trunk]), 100),
            ("planks", made(&[Plank]), 80),
            ("stones", made(&[Stone]), 80),
            ("food", made(&[Fish, Bread, Meat]), 5),
            ("coal", made(&[Coal]), 20),
            ("iron", made(&[Iron]), 8),
            ("weapons", made(&S3_PEOPLES[number as usize].weapons()), 1),
            ("the own weapon", made(&S3_PEOPLES[number as usize].weapons()[1..2]), u32::from(number > 3)),
            ("soldiers", t.player(player).statistics.soldiers, 1),
        ];
        eprintln!("{name}: {people} have {} buildings, {what:?}", t.buildings(player));
        // whoever has lost most of its land has an excuse
        let was_attacked = (1..=4).any(|other| other != player && t.player(other).statistics.kills > 20);
        if !was_attacked {
            problems.extend(what.iter().filter(|w| w.1 < w.2).map(|w| format!("{people}: {} {}", w.1, w.0)));
        }
    }
    eprintln!("{} of {} orders refused: {:?}", t.refusals(), t.ordered, t.refused);
    eprintln!("{} microseconds to think in a tick", t.thinks());
    assert!(t.thinks() < THINKING, "{} microseconds", t.thinks());
    assert!(problems.is_empty(), "{name}: {problems:?}");
    assert!(t.refusals() * 50 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

#[test]
fn an_hour_on_utopia() {
    if deep() {
        an_hour_of("448-4-Utopia.map", ["jsettlers"; 4], NATIVE);
    }
}

#[test]
fn an_hour_on_a_small_map() {
    an_hour_of("384-4-Stargate.map", ["jsettlers"; 4], NATIVE);
}

#[test]
fn an_hour_on_a_long_shore() {
    if deep() {
        an_hour_of("512-4-Fischauge.map", ["jsettlers"; 4], NATIVE);
    }
}

#[test]
fn an_hour_of_the_guests_on_utopia() {
    if deep() {
        an_hour_of("448-4-Utopia.map", ["jsettlers"; 4], GUESTS);
    }
}

#[test]
fn an_hour_of_the_guests_on_a_small_map() {
    an_hour_of("384-4-Stargate.map", ["jsettlers"; 4], GUESTS);
}

/// Random maps in the manner of the original: everybody has what is needed within reach.
#[test]
fn an_hour_on_a_random_map() {
    an_hour_of("RD_30N5SF.s3world", ["jsettlers"; 4], NATIVE);
}

#[test]
fn an_hour_on_a_random_map_mirrored_twice() {
    an_hour_of("RD_3O5000.s3world", ["monosettlers"; 4], NATIVE);
}

#[test]
fn an_hour_on_a_larger_random_map() {
    an_hour_of("RD_3AD200.s3world", ["jsettlers", "monosettlers", "jsettlers", "monosettlers"], GUESTS);
}

#[test]
fn an_hour_of_mono_on_utopia() {
    if deep() {
        an_hour_of("448-4-Utopia.map", ["monosettlers"; 4], NATIVE);
    }
}

/// Every character with people it was not made for.
#[test]
fn an_hour_of_mono_on_a_small_map() {
    an_hour_of("384-4-Stargate.map", ["hothead", "unyielding", "legion", "skirmisher"], NATIVE);
}

#[test]
fn an_hour_of_mono_on_a_long_shore() {
    if deep() {
        an_hour_of("512-4-Fischauge.map", ["skirmisher", "general", "standard", "legion"], NATIVE);
    }
}

#[test]
fn an_hour_of_mono_with_the_guests() {
    if deep() {
        an_hour_of("448-4-Utopia.map", ["monosettlers"; 4], GUESTS);
    }
}

/// The first stone pits of the Romans are empty after half an hour here, and there are more stones
/// where their land ends after an hour: they cut those, and go on building.
#[test]
fn mono_goes_on_when_the_first_stones_are_gone() {
    let seats = [(computer("standard", 3, false), 0), (computer("jsettlers", 3, false), 1)];
    let Some(mut t) = on_map("448-2-Felsenland.map", &seats, 3) else { return };
    let mut stones = Vec::new();
    for _ in 0..6 {
        t.play(15 * MINUTE);
        stones.push(t.player(1).statistics.produced[Good::Stone.index()]);
    }
    eprintln!("stones after every quarter of an hour: {stones:?}");
    assert!(t.m.defeated(1) || stones[5] >= stones[1] + 40, "nobody cuts stones any more: {stones:?}");
}

/// Each of the peoples of Settlers IV builds up and wins against a weaker player who does not see
/// the whole map. (The second place is the better one here.)
fn wins(people: u8) {
    let seats = [(computer("jsettlers", 1, false), 0), (computer("jsettlers", 4, true), people)];
    let Some(mut t) = on_map("eYe-448-2-bigrock.map", &seats, 1) else { return };
    let mut minutes = 0;
    while minutes < 180 && !(1..=2).any(|player| t.m.defeated(player)) {
        t.play(5 * MINUTE);
        minutes += 5;
    }
    let of = |player| (t.player(player).statistics.soldiers, t.player(player).statistics.kills);
    let who = PEOPLES[people as usize];
    eprintln!("{who}: after {minutes} minutes: {:?} against {:?} (soldiers, kills)", of(2), of(1));
    assert!(t.m.defeated(1) && !t.m.defeated(2), "{who} did not win in {minutes} minutes");
}

#[test]
fn vikings_win() {
    if deep() {
        wins(4);
    }
}

#[test]
fn mayans_win() {
    wins(5);
}

#[test]
fn trojans_win() {
    if deep() {
        wins(6);
    }
}

#[test]
fn romans_of_iv_win() {
    if deep() {
        wins(7);
    }
}

/// A long match of two: somebody attacks, and either wins or meets soldiers. (Whoever gets no iron
/// early has none, and falls after a few blows.)
#[test]
fn two_fight_it_out() {
    if deep() {
        fight_it_out(["jsettlers"; 2], true);
    }
}

#[test]
fn two_of_mono_fight_it_out() {
    fight_it_out(["hothead", "legion"], false);
}

fn fight_it_out(ids: [&str; 2], sight: bool) {
    let mut people = 0..;
    let seats = ids.map(|id| (computer(id, 4, sight), people.next().unwrap_or(0)));
    let Some(mut t) = on_map("eYe-448-2-bigrock.map", &seats, 1) else { return };
    let mut minutes = 0;
    while minutes < 120 && !(1..=2).any(|player| t.m.defeated(player)) {
        t.play(5 * MINUTE);
        minutes += 5;
    }
    let kills = [1, 2].map(|player| t.player(player).statistics.kills);
    let trained = [1, 2].map(|player| t.player(player).statistics.soldiers);
    eprintln!("after {minutes} minutes: {kills:?} kills, {trained:?} soldiers trained");
    let is_over = (1..=2).any(|player| t.m.defeated(player));
    assert!(is_over || kills.iter().sum::<u32>() >= 40, "hardly any fighting: {kills:?}");
}

/// The computer players of a mission are as good as its difficulty says.
#[test]
fn missions_have_a_difficulty() {
    let Some(folder) = std::env::var_os(DATA_VARIABLE).map(PathBuf::from) else { return };
    wusel_ai_s3::register();
    let map = MapData::open(GameId::S3, &find(&folder.join("S3"), "R4.MAP").unwrap()).unwrap();
    for difficulty in [0, 1] {
        let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S3]).unwrap();
        s.set_mission(&map, "s3:roman", "4", difficulty).unwrap();
        let levels: Vec<_> = s.places.iter().map(|p| p.computer.as_ref().map(|c| c.level)).collect();
        assert_eq!(levels, [None, Some(2 + difficulty), Some(2 + difficulty)]);
    }
}

/// How the missions of Settlers III go while nobody plays the player, for whoever changes the
/// rules or the computer players: `S3_MINUTES=20 cargo test --release … -- --ignored --nocapture`; with
/// `S3_NORMAL=1` at the higher difficulty.
#[test]
#[ignore = "long; prints a table"]
fn missions_of_settlers_iii_go_on() {
    let Some(folder) = std::env::var_os(DATA_VARIABLE).map(PathBuf::from) else { return };
    let minutes: u32 = std::env::var("S3_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(10);
    let mut all: Vec<PathBuf> = Vec::new();
    for place in ["S3/MIS_M/R", "S3/MIS_M/E", "S3/MIS_M/A", "S3MCD/MAP/MIS_M/R", "S3MCD/MAP/MIS_M/E", "S3MCD/MAP/MIS_M/A", "S3QOTA/MIS_M/Z", "S3QOTA/MIS_M/G"] {
        let files = std::fs::read_dir(folder.join(place)).into_iter().flatten().flatten().map(|e| e.path());
        all.extend(files.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map"))));
    }
    all.sort();
    wusel_ai_s3::register();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let difficulty = std::env::var("S3_NORMAL").is_ok() as u8;
    let one = |path: &PathBuf| {
        let map = MapData::open(GameId::S3, path).unwrap();
        let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S3]).unwrap();
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        s.set_mission(&map, "s3:any", "1", difficulty).unwrap();
        let mut m = s.begin(&map, Some(path), &Rulebook::default(), 7).unwrap();
        let mut crew = Crew::default();
        let (began, mut orders, mut end) = (std::time::Instant::now(), Vec::new(), String::new());
        let now = |m: &Match| m.s3().unwrap().now / 1000;
        while now(&m) < minutes * 60 && end.is_empty() {
            m.step(&orders);
            orders = crew.think(&m);
            let p = &m.s3().unwrap().players[0];
            if p.won || p.lost {
                end = format!("{} at {} s", if p.won { "WON" } else { "LOST" }, now(&m));
            }
        }
        let state = m.s3().unwrap();
        let players = state.players.iter().enumerate().filter(|(_, p)| p.playing).map(|(i, p)| {
            let first = state.history(i as u8).first().copied().unwrap_or_default();
            let last = state.read().unwrap().sample(i as u8);
            let who = if s.places[i].computer.is_some() { "ai" } else { "-" };
            format!("{i}{who} team {} b {}>{} s {}>{}{}", p.team, first.buildings, last.buildings, first.soldiers, last.soldiers, if p.lost { " lost" } else { "" })
        });
        let players: Vec<String> = players.collect();
        let name = path.strip_prefix(&folder).unwrap().display();
        println!("{name}: {end} [{:.0} s] {}", began.elapsed().as_secs_f32(), players.join(" | "));
    };
    std::thread::scope(|t| {
        for _ in 0..6 {
            t.spawn(|| while let Some(path) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) { one(path) });
        }
    });
}
