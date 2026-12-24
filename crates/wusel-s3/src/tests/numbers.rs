// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers people can change.

use super::*;
use crate::data::building;
use crate::kinds::{HEALTH_UNIT, SoldierClass};
use crate::magic::Spell;
use crate::numbers::{Numbers, stats};
use std::collections::{BTreeMap, BTreeSet};
use wusel_stats::{Changes, Stat, Subject, Unit};

/// `numbers.txt` has every name there ever was. It only grows: presets that
/// people keep name them. `WUSEL_WRITE_NUMBERS=1` adds the new ones.
#[test]
fn names_are_for_ever() {
    let list = stats();
    let mut keys = BTreeSet::new();
    let mut now: BTreeMap<String, bool> = BTreeMap::new();
    for s in &list {
        assert!(keys.insert((s.name.clone(), s.tribe)), "{} is there twice", s.name);
        // (a people of Settlers IV may have its own beside that of all)
        let is_native = s.tribe.is_none_or(|t| (t as usize) < People::NATIVE.len());
        let has_tribe = *now.entry(s.name.clone()).or_insert(s.tribe.is_some());
        assert!(has_tribe == s.tribe.is_some() || !is_native, "{} is both for all and for one people", s.name);
        assert!(s.min <= s.original && s.original <= s.max && s.min < s.max, "{s:?}");
        assert!(s.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'), "{}", s.name);
        assert!(s.name == s.field || s.name.ends_with(&format!(".{}", s.field)), "{s:?}");
        assert_eq!(s.of.is_empty(), s.subject == Subject::General, "{s:?}");
        assert!(s.tribe.is_none_or(|t| (t as usize) < People::COUNT), "{s:?}");
        match s.subject {
            Subject::Building => assert!(BuildingKind::from_name(&s.of).is_some(), "{s:?}"),
            Subject::Unit => assert!(MovableKind::from_name(&s.of).is_some(), "{s:?}"),
            Subject::Good => assert!(Good::from_name(&s.of).is_some(), "{s:?}"),
            Subject::Spell => assert!(Spell::ALL.iter().any(|x| format!("{x:?}") == s.of), "{s:?}"),
            Subject::General => {}
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/numbers.txt");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut stored: BTreeSet<String> = text.lines().map(str::to_owned).collect();
    for name in &stored {
        let known = now.contains_key(name) || list.iter().any(|s| s.old.contains(&name.as_str()));
        assert!(known, "{name} is gone; if it has a new name, list the old one in `Stat::old`");
    }
    if std::env::var_os("WUSEL_WRITE_NUMBERS").is_some() {
        stored.extend(now.into_keys());
        std::fs::write(path, stored.into_iter().map(|name| name + "\n").collect::<String>()).unwrap();
        return;
    }
    for name in now.keys() {
        assert!(stored.contains(name), "{name} is not in numbers.txt (run with WUSEL_WRITE_NUMBERS=1)");
    }
}

/// `name` or, for one people, `number/name`.
fn changes(list: &[(&str, i32)]) -> Changes {
    let known = stats();
    let mut changes = Changes::default();
    for &(key, value) in list {
        let (tribe, name) = key.split_once('/').map_or((None, key), |(t, n)| (Some(t.parse().unwrap()), n));
        let s = known.iter().find(|s| s.name == name && s.tribe == tribe).unwrap_or_else(|| panic!("no number {key}"));
        assert!((s.min..=s.max).contains(&value), "{key} = {value} is outside {}..={}", s.min, s.max);
        changes.set(s, value);
    }
    changes
}

/// What has no tribe in the list is the same for every people of The Settlers III.
#[test]
fn the_peoples_differ_only_in_what_the_list_says() {
    for &kind in BuildingKind::ALL {
        let found: Vec<_> = People::NATIVE.iter().filter_map(|&p| building(p, kind)).collect();
        for b in found.iter().skip(1) {
            let a = found[0];
            assert_eq!((a.work_radius, a.view_distance, a.worker), (b.work_radius, b.view_distance, b.worker), "{kind:?}");
            let goods = |d: &crate::data::BuildingData| {
                let of = |list: &[crate::data::GoodStack]| list.iter().filter_map(|s| s.good).collect::<BTreeSet<_>>();
                (of(&d.wants), of(&d.gives))
            };
            // the priests drink different things, the meals have an order, and
            // every people builds another machine
            if !kind.is_mine() && !matches!(kind, BuildingKind::Temple | BuildingKind::BigTemple | BuildingKind::MachineHall) {
                assert_eq!(goods(a), goods(b), "{kind:?}");
            }
        }
    }
}

#[test]
fn no_change_changes_nothing() {
    let usual = Numbers::default();
    assert_eq!(Numbers::new(&Changes::default(), Changes::default()), usual);
    // written out, or unknown
    let mut all = Changes::default();
    all.0.insert("moon.cost.cheese".into(), 3);
    for s in stats() {
        let key = s.tribe.map_or(s.name.clone(), |t| format!("{t}/{}", s.name));
        all.0.insert(key, s.original);
    }
    let same = Numbers::new(&Changes::default(), all.clone());
    assert_eq!(same.changes(), &all, "a preset passes through unharmed");
    let bare = |n: &Numbers| format!("{n:?}").split_once("houses").unwrap().1.to_owned();
    assert_eq!(bare(&same), bare(&usual));
}

/// Every number alone makes a difference, and all of them together do not get
/// mixed up.
#[test]
fn every_number_arrives() {
    let bare = |changes: Changes| format!("{:?}", Numbers::new(&Changes::default(), changes)).split_once("houses").unwrap().1.to_owned();
    let usual = bare(Changes::default());
    let mut seen = BTreeMap::new();
    for s in &stats() {
        let value = if s.original == s.max { s.min } else { s.max };
        let mut changes = Changes::default();
        changes.set(s, value);
        let new = bare(changes);
        assert_ne!(new, usual, "{} has no effect", s.name);
        if let Some(other) = seen.insert(new, (s.name.clone(), s.tribe)) {
            panic!("{} and {other:?} change the same", s.name);
        }
    }
}

/// Ten minutes of economy and war with random orders and the checks of the
/// rules, with every number as `choose` says. Returns how many buildings were
/// finished.
fn whole_match(name: &str, seed: u64, choose: &mut dyn FnMut(&Stat) -> i32) -> usize {
    let mut changes = Changes::default();
    for s in &stats() {
        let value = choose(s);
        changes.set(s, value);
    }
    println!("{name}: {} changes", changes.0.len());
    let mut s = varied_land(seed, &changes);
    assert_eq!(s.numbers().changes(), &changes);
    let before = finished(&s);
    let report = turmoil(&mut s, seed, seconds());
    println!("{name}: {report:?}, {} movables, {} buildings", s.movables.len(), finished(&s));
    finished(&s).saturating_sub(before)
}

fn finished(s: &State) -> usize {
    s.buildings.iter().filter(|b| b.is_finished()).count()
}

fn seconds() -> u32 {
    std::env::var("WUSEL_S3_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(600)
}

/// Whatever people set, a match must not fail or hang: once in peace and once
/// in war.
#[test]
fn both_ends_are_playable() {
    fn quick(s: &Stat) -> bool {
        s.unit == Unit::Milliseconds || s.field.starts_with("cost") || s.field.starts_with("input")
    }
    type Choose = fn(&Stat) -> i32;
    let list: [(&str, Choose); 6] = [
        ("least", |s| s.min),
        ("most", |s| s.max),
        ("least on much land", |s| if s.field == "territory" { s.max } else { s.min }),
        ("slow", |s| if quick(s) { s.max } else { s.original }),
        ("quick and much", |s| if quick(s) { s.min } else { s.max }),
        ("quick", |s| if quick(s) { s.min } else { s.original }),
    ];
    std::thread::scope(|scope| {
        let matches: Vec<_> = (0..12)
            .map(|i| {
                let (name, mut choose) = list[i % 6];
                scope.spawn(move || whole_match(name, if i < 6 { 20 } else { 10_000 } + i as u64, &mut choose))
            })
            .collect();
        let finished: usize = matches.into_iter().map(|m| m.join().unwrap()).sum();
        // (which it is, and how many, is luck: one or two of the matches make most of it)
        assert!(finished > 10, "{finished}");
    });
}

#[test]
fn random_numbers_are_playable() {
    let seeds = std::env::var("WUSEL_S3_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    std::thread::scope(|scope| {
        for seed in 1..=seeds {
            scope.spawn(move || {
                let mut dice = crate::rng::Rng::new(seed);
                let ends = seed % 2 == 0;
                whole_match(&format!("random {seed}"), if seed % 4 < 2 { 10_010 } else { 30 } + seed, &mut |s| match dice.below(if ends { 2 } else { 3 }) {
                    0 if ends => s.min,
                    1 if ends => s.max,
                    0 => s.min + dice.below((s.max - s.min + 1) as u32) as i32,
                    // near the usual one, as people do it
                    1 => (s.original as i64 * (50 + dice.below(100) as i64) / 100).clamp(s.min as i64, s.max as i64) as i32,
                    _ => s.original,
                })
            });
        }
    });
}

#[test]
fn a_saved_match_keeps_its_changes() {
    let changes = changes(&[("tower.territory", 15), ("2/swordsmanl1.health", 250), ("0/tower.garrison.bowmen", 3)]);
    let mut s = varied_land(4, &changes);
    let loaded = State::load(&s.save()).unwrap();
    assert_eq!((loaded.numbers(), loaded.hash()), (s.numbers(), s.hash()));
    assert_eq!(s.numbers().health(People::Asian, MovableKind::Swordsman1), 250 * HEALTH_UNIT);
    run(&mut s, 5);
    assert_ne!(varied_land(4, &Changes::default()).hash(), varied_land(4, &changes).hash());
}

// --- what they do ---

#[test]
fn towers_hold_more_or_less_land_and_soldiers() {
    let tiles = |list: &[(&str, i32)]| {
        let mut s = meadow(|_| Tile::default());
        s.set_numbers(&changes(list));
        let id = s.with(|w| settle(w, 0, at(80, 80))).unwrap();
        let land = s.with(|w| w.partition(w.partition_at(at(80, 80))).unwrap().tiles).unwrap();
        let Part::Tower(t) = &s.buildings.get(id).unwrap().part else { panic!() };
        (land, t.places.len())
    };
    let (usual, places) = tiles(&[]);
    assert_eq!(usual, 3500);
    let (small, more) = tiles(&[("tower.territory", 15), ("0/tower.garrison.bowmen", 3), ("0/tower.garrison.infantry", 2)]);
    assert!(small * 3 < usual, "{small}");
    assert_eq!((places, more), (3, 5));
    // it has room for bowmen on the same place
    let places = Numbers::new(&Changes::default(), changes(&[("0/tower.garrison.bowmen", 3)]));
    let places = places.garrison(People::Roman, BuildingKind::Tower);
    assert_eq!(places.iter().filter(|g| g.class == SoldierClass::Bowman).count(), 3);
}

/// Seconds until a sawmill with a lot of wood has made `wanted` boards, and
/// the wood that is left.
fn sawmill(list: &[(&str, i32)], wanted: u32) -> (u32, u32) {
    let mut s = meadow(|_| Tile::default());
    s.set_numbers(&changes(list));
    s.with(|w| {
        settle(w, 0, at(50, 50));
        w.add_building(0, BuildingKind::Sawmill, at(45, 65), true).unwrap();
        goods(w, at(60, 60), Good::Saw, 1);
        (0..4).for_each(|i| goods(w, at(62 + i, 62), Good::Trunk, 8));
        people(w, 0, MovableKind::Bearer, 20, at(55, 70));
    });
    let made = |s: &State| s.players[0].statistics.produced[Good::Plank.index()];
    assert!(run_until(&mut s, 1200, |s| made(s) >= wanted), "{list:?}: {}", made(&s));
    check(&mut s);
    let r = s.read().unwrap();
    let wood = (0..SIZE * SIZE).map(|i| r.stack_size(at(i % SIZE, i / SIZE), Good::Trunk) as u32).sum::<u32>();
    let carried = s.movables.iter().filter(|m| m.carries == Some(Good::Trunk)).count() as u32;
    (s.now / 1000, wood + carried)
}

#[test]
fn a_sawmill_can_be_quicker_and_make_more() {
    let (usual, left) = sawmill(&[], 6);
    assert_eq!(left, 32 - 6);
    let (quick, _) = sawmill(&[("sawmill.time", 500), ("sawmill.pause", 100)], 6);
    assert!(quick < usual, "{quick} instead of {usual}");
    let (_, left) = sawmill(&[("sawmill.output", 3)], 6);
    assert_eq!(left, 32 - 2);
    let (_, left) = sawmill(&[("sawmill.input.wood", 4)], 3);
    assert_eq!(left, 32 - 12);
}

/// Goods a house takes from the store until it stands.
#[test]
fn a_house_costs_what_the_list_says() {
    let mut s = meadow(|_| Tile::default());
    let new = changes(&[("0/lumberjack.cost.boards", 9), ("0/lumberjack.cost.stone", 0), ("bricklayer.time", 2400)]);
    s.set_numbers(&new);
    s.with(|w| {
        settle(w, 0, at(50, 50));
        (0..2).for_each(|i| goods(w, at(60 + i, 60), Good::Plank, 8));
        goods(w, at(60, 64), Good::Blade, 2);
        goods(w, at(62, 64), Good::Hammer, 2);
        people(w, 0, MovableKind::Bearer, 20, at(55, 70));
        w.apply(0, &Command::Build { kind: BuildingKind::Lumberjack, at: at(45, 65) }).unwrap();
    });
    assert_eq!(s.numbers().cost(People::Roman, BuildingKind::Lumberjack, Good::Stone), 0);
    assert!(run_until(&mut s, 900, |s| s.buildings.iter().any(|b| b.kind == BuildingKind::Lumberjack && b.is_finished())));
    let left = s.with(|w| w.stack_size(at(60, 60), Good::Plank) + w.stack_size(at(61, 60), Good::Plank));
    assert_eq!(left, Some(7));
    check(&mut s);
}

/// Who is stronger wins, whoever that usually is.
#[test]
fn soldiers_are_as_strong_as_the_list_says() {
    let winner = |list: &[(&str, i32)]| {
        let mut s = meadow(|_| Tile::default());
        s.set_numbers(&changes(list));
        s.with(|w| {
            people(w, 0, MovableKind::Swordsman1, 5, at(60, 60));
            people(w, 1, MovableKind::Swordsman3, 5, at(60, 64));
        });
        assert!(run_until(&mut s, 300, |s| (0..2).any(|p| s.movables.iter().all(|m| m.player != p))));
        s.movables.iter().next().unwrap().player
    };
    assert_eq!(winner(&[]), 1);
    assert_eq!(winner(&[("0/swordsmanl1.health", 2000), ("swordsmanl1.damage", 50)]), 0);
}
