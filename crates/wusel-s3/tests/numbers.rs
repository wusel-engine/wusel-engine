// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole matches on a map of the game with other numbers than the usual ones
//! ([`wusel_s3::numbers`]). They need the game: `WUSEL_DATA_S3` names its
//! folder. Without it they are skipped.

use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_formats_s3::map::{MapFile, StartGoods};
use wusel_s3::battle;
use wusel_s3::ground::Standing;
use wusel_s3::kinds::{Good, MovableKind, Resource};
use wusel_s3::load::{Setup, start};
use wusel_s3::numbers::stats;
use wusel_s3::opening::Settlement;
use wusel_s3::rng::Rng;
use wusel_s3::state::State;
use wusel_stats::{Changes, Stat};

fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let paths: Vec<PathBuf> = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    let is_it = |p: &&PathBuf| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    paths.iter().find(is_it).cloned().or_else(|| paths.iter().filter(|p| p.is_dir()).find_map(|p| find(p, name)))
}

fn utopia() -> Option<MapFile> {
    let Some(folder) = std::env::var_os(DATA_VARIABLE) else {
        eprintln!("skipped: {DATA_VARIABLE} is not set");
        return None;
    };
    Some(MapFile::open(&find(Path::new(&folder), "448-4-Utopia.map").expect("a map of the game")).unwrap())
}

fn begin(map: &MapFile, numbers: Changes, goods: StartGoods, seed: u64) -> State {
    let setup = Setup { numbers, seed, start_goods: Some(goods), mission: false, ..Setup::of_map(map).unwrap() };
    start(map, &setup).unwrap().0
}

/// Four economies, the last third of the time with war.
/// `WUSEL_S3_MATCH` names the only one to play.
fn play(map: &MapFile, name: &str, minutes: u32, seed: u64, choose: &mut dyn FnMut(&Stat) -> i32) -> usize {
    let ticks = minutes * 60 * 40;
    if std::env::var("WUSEL_S3_MATCH").is_ok_and(|only| only != name) {
        return 0;
    }
    let mut changes = Changes::default();
    for s in &stats() {
        changes.set(s, choose(s));
    }
    let mut state = begin(map, changes, StartGoods::High, seed);
    let players = state.players.len() as u8;
    let mut settlements: Vec<Settlement> =
        (0..players).map(|i| Settlement::new(i, state.players[i as usize].people)).collect();
    for tick in 0..ticks {
        if tick % (Settlement::PERIOD / 25) == 0 {
            settlements.iter_mut().for_each(|s| s.turn(&mut state));
        }
        if tick == ticks * 2 / 3 {
            state.with(|w| (0..players).for_each(|p| assert!(battle::muster(w, p, 60) <= 60)));
        }
        if tick > ticks * 2 / 3 && tick % 1200 == 1 {
            battle::march(&mut state);
        }
        state.step();
        state.take_notices();
        if tick % 2400 == 0 {
            state.with(|w| {
                for m in w.s.movables.iter().filter(|m| m.visible) {
                    assert_eq!(w.g.standing(m.pos), Standing::Own(m.id), "{name}: {:?} at {:?}", m.kind, m.pos);
                }
                for (_, o) in w.s.economy.offers.iter() {
                    assert!(o.promised <= o.amount && w.has_good(o.at, o.good), "{name}: {o:?}");
                }
            });
        }
        if tick == ticks / 2 {
            let mut loaded = State::load(&state.save()).unwrap();
            loaded.step();
            let mut same = state.clone();
            same.step();
            assert_eq!(loaded.hash(), same.hash(), "{name}: differs after loading");
        }
    }
    let finished = state.buildings.iter().filter(|b| b.is_finished()).count();
    let made: u32 = state.players.iter().flat_map(|p| p.statistics.produced.iter()).sum();
    println!("{name}: {finished} buildings, {} settlers, {made} goods made", state.movables.len());
    finished
}

fn deep() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

/// One with wild numbers and one with moderate ones; `WUSEL_DEEP=1`: six; `WUSEL_S3_SEEDS=7..31` plays others.
fn seeds() -> std::ops::Range<u64> {
    let given = std::env::var("WUSEL_S3_SEEDS").ok();
    let ends = given.as_deref().and_then(|s| s.split_once("..")).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    ends.map_or(if deep() { 1..7 } else { 1..3 }, |(a, b)| a..b)
}

#[test]
fn a_map_can_be_played_with_other_numbers() {
    let Some(map) = utopia() else { return };
    let usual = |s: &Stat| s.original;
    let quick = |s: &Stat| s.field.starts_with("time") || s.field == "pause" || s.field.starts_with("cost");
    std::thread::scope(|scope| {
        let map = &map;
        let first = scope.spawn(move || play(map, "usual", 12, 1, &mut |s| usual(s)));
        let second = scope.spawn(move || play(map, "quick", 12, 1, &mut |s| if quick(s) { s.min } else { s.original }));
        if deep() {
            scope.spawn(move || play(map, "slow", 12, 1, &mut |s| if quick(s) { s.max } else { s.original }));
        }
        // ten thousand people take time
        scope.spawn(move || play(map, "most", 4, 1, &mut |s| if quick(s) { s.min } else { s.max }));
        for seed in seeds() {
            scope.spawn(move || {
                let mut dice = Rng::new(seed);
                let wild = seed % 2 == 0;
                play(map, &format!("random {seed}"), 12, seed, &mut |s| match dice.below(3) {
                    0 if wild => s.min + dice.below((s.max - s.min + 1) as u32) as i32,
                    1 | 2 if !wild => {
                        let near = s.original as i64 * (50 + dice.below(100) as i64) / 100;
                        near.clamp(s.min as i64, s.max as i64) as i32
                    }
                    _ => s.original,
                })
            });
        }
        let (usual, quick) = (first.join().unwrap(), second.join().unwrap());
        assert!(quick > usual, "{quick} buildings instead of {usual}");
    });
}

#[test]
fn a_match_begins_with_what_the_list_says() {
    let Some(map) = utopia() else { return };
    let count = |s: &mut State, good: Good, kind| {
        s.with(|w| {
            let near = |p| w.owner(p) == Some(0);
            let (width, height) = w.g.size();
            let places = (0..(width * height) as usize).map(|t| w.place(t)).filter(|&p| near(p));
            let goods: u32 = places.map(|p| w.stack_size(p, good) as u32).sum();
            (goods, w.s.movables.iter().filter(|m| m.player == 0 && m.kind == kind).count())
        })
        .unwrap()
    };
    let (good, kind) = (Good::Gold, MovableKind::Thief);
    let list = stats();
    let find = |name: &str| list.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no number {name}"));
    let (gold, thieves) = (find("gold.start.low"), find("thief.start.low"));
    let mut changes = Changes::default();
    assert_eq!(count(&mut begin(&map, changes.clone(), StartGoods::Low, 1), good, kind), (0, 0));
    changes.set(gold, 21);
    changes.set(thieves, 3);
    assert_eq!(count(&mut begin(&map, changes.clone(), StartGoods::Low, 1), good, kind), (21, 3));
    // only for the start it names
    assert_eq!(count(&mut begin(&map, changes, StartGoods::High, 1), good, kind).1, 0);
}

/// How much ore and fish there is depends on the map and on two numbers.
#[test]
fn a_map_can_have_less_ore() {
    let Some(map) = utopia() else { return };
    let amounts = |list: &[(&str, i32)]| {
        let mut changes = Changes::default();
        for s in &stats() {
            if let Some(&(_, value)) = list.iter().find(|(name, _)| *name == s.name) {
                changes.set(s, value);
            }
        }
        let mut state = begin(&map, changes, StartGoods::Low, 1);
        state
            .with(|w| {
                let (width, height) = w.g.size();
                let all = (0..(width * height) as usize).map(|t| w.g.resource(w.place(t)));
                all.fold((0, 0), |(ore, fish), r| match r.0 {
                    Resource::Fish => (ore, fish + r.1 as u32),
                    _ => (ore + r.1 as u32, fish),
                })
            })
            .unwrap()
    };
    let (ore, fish) = amounts(&[]);
    assert!(ore > 10_000 && fish > 1000, "{ore} {fish}");
    // (no field has more than a certain amount, so where much was, more than a part is left)
    let (less, few) = amounts(&[("resources.ore", 50), ("resources.fish", 25)]);
    assert!(less < ore && less > ore / 3, "{less} of {ore} ore");
    assert!(few < fish && few > fish / 6, "{few} of {fish} fish");
}
