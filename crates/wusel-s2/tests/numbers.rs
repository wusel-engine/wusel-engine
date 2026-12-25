// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers people can change ([`wusel_s2::numbers`]).

use crate::common;
use common::{Story, play};
use std::collections::{BTreeMap, BTreeSet};
use wusel_s2::State;
use wusel_s2::numbers::{Numbers, stats};
use wusel_s2::rng::Rng;
use wusel_s2::settings::Pace;
use wusel_stats::{Changes, Stat, Subject, Unit};

/// Both have the same names; a change means the same number.
const PACE: Pace = Pace::Original;

/// `numbers.txt` has every name there ever was. It only grows: presets that people keep name
/// them. `WUSEL_WRITE_NUMBERS=1` adds the new ones.
#[test]
fn names_are_for_ever() {
    let list = stats(PACE);
    let mut now = BTreeSet::new();
    for s in &list {
        assert!(now.insert(s.name.clone()), "{} is there twice", s.name);
        assert!(s.min <= s.original && s.original <= s.max && s.min < s.max, "{s:?}");
        assert!(s.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'), "{}", s.name);
        assert!(s.name == s.field || s.name.ends_with(&format!(".{}", s.field)), "{s:?}");
        assert_eq!(s.of.is_empty(), s.subject == Subject::General, "{s:?}");
        assert_eq!(s.tribe, None, "the nations are equal: {s:?}");
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/numbers.txt");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut stored: BTreeSet<String> = text.lines().map(str::to_owned).collect();
    for name in &stored {
        let known = now.contains(name) || list.iter().any(|s| s.old.contains(&name.as_str()));
        assert!(known, "{name} is gone; if it has a new name, list the old one in `Stat::old`");
    }
    if std::env::var_os("WUSEL_WRITE_NUMBERS").is_some() {
        stored.extend(now);
        std::fs::write(path, stored.into_iter().map(|name| name + "\n").collect::<String>()).unwrap();
        return;
    }
    for name in &now {
        assert!(stored.contains(name), "{name} is not in numbers.txt (run with WUSEL_WRITE_NUMBERS=1)");
    }
}

fn numbers(list: &[(&str, i32)]) -> Changes {
    let known = stats(PACE);
    for (name, value) in list {
        let s = known.iter().find(|s| s.name == *name).unwrap_or_else(|| panic!("no number {name}"));
        assert!((s.min..=s.max).contains(value), "{name} = {value} is outside {}..={}", s.min, s.max);
    }
    Changes(list.iter().map(|&(name, value)| (name.into(), value)).collect())
}

#[test]
fn no_change_changes_nothing() {
    let usual = Numbers::default();
    assert_eq!(Numbers::new(PACE, Changes::default()), usual);
    // Written out, or unknown.
    let mut all = Changes::default();
    all.0.insert("moon.cost.cheese".into(), 3);
    all.0.extend(stats(PACE).into_iter().map(|s| (s.name, s.original)));
    let same = Numbers::new(PACE, all.clone());
    assert_eq!(same.changes(), &all, "a preset passes through unharmed");
    let story = |changes: &Changes| Story { hashes: Vec::new(), ..play(4000, None, changes) };
    assert_eq!(story(&all), story(&Changes::default()));
}

/// Every number alone makes a difference, and all of them together do not get mixed up.
#[test]
fn every_number_arrives() {
    let list = stats(PACE);
    let bare = |changes: Changes| format!("{:?}", Numbers::new(PACE, changes)).split_once("houses").unwrap().1.to_owned();
    let usual = bare(Changes::default());
    let mut seen = BTreeMap::new();
    for s in &list {
        let value = if s.original == s.max { s.min } else { s.max };
        let mut changes = Changes::default();
        changes.set(s, value);
        let new = bare(changes);
        assert_ne!(new, usual, "{} has no effect", s.name);
        if let Some(other) = seen.insert(new, s.name.clone()) {
            panic!("{} and {other} change the same", s.name);
        }
    }
}

/// A match with every number as `choose` says.
fn whole_match(name: &str, choose: &mut dyn FnMut(&Stat) -> i32) -> Story {
    let mut changes = Changes::default();
    for s in &stats(PACE) {
        let value = choose(s);
        changes.set(s, value);
    }
    println!("{name}: {} changes", changes.0.len());
    let story = play(frames(), Some(1777), &changes);
    println!("{name}: {story:?}");
    story
}

fn frames() -> u32 {
    std::env::var("WUSEL_S2_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(30_000)
}

/// Whole matches with the rules' own checks every 200 frames: whatever people set, a match
/// must not fail or hang.
#[test]
fn both_ends_are_playable() {
    // Without land or anything to begin with there is not much of a match.
    let begins = |s: &Stat| s.field == "territory" || s.field.starts_with("start.");
    let quick = |s: &Stat| s.unit == Unit::Milliseconds || s.field.starts_with("cost") || s.field.starts_with("input");
    let story = std::thread::scope(|scope| {
        scope.spawn(|| whole_match("least", &mut |s| s.min));
        scope.spawn(|| whole_match("most", &mut |s| s.max));
        scope.spawn(move || whole_match("least on much land", &mut |s| if begins(s) { s.max } else { s.min }));
        scope.spawn(move || whole_match("slow", &mut |s| if quick(s) && !begins(s) { s.max } else { s.original }));
        scope.spawn(move || whole_match("quick and much", &mut |s| if quick(s) { s.min } else { s.max }));
        scope.spawn(move || whole_match("quick", &mut |s| if quick(s) { s.min } else { s.original })).join().unwrap()
    });
    assert!(story.finished > 80 && story.fights >= 10, "{story:?}");
}

#[test]
fn random_numbers_are_playable() {
    let seeds = std::env::var("WUSEL_S2_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    std::thread::scope(|scope| {
        for seed in 1..=seeds {
            scope.spawn(move || {
                let mut dice = Rng::new(seed);
                let ends = seed % 2 == 0;
                whole_match(&format!("random {seed}"), &mut |s| match dice.rand(if ends { 2 } else { 3 }) {
                    0 if ends => s.min,
                    1 if ends => s.max,
                    0 => s.min + dice.rand((s.max - s.min + 1) as u32) as i32,
                    // Near the usual one, as people do it.
                    1 => (s.original * (50 + dice.rand(100) as i32) / 100).clamp(s.min, s.max),
                    _ => s.original,
                })
            });
        }
    });
}

#[test]
fn a_changed_match_is_saved() {
    let changes = numbers(&[("woodcutter.cost.boards", 9), ("miner.step", 200), ("growth.trees", 1000)]);
    let once = play(9000, None, &changes);
    assert_eq!(once, play(9000, Some(700), &changes), "saved and loaded on the way");
    assert_ne!(once.hashes, play(9000, None, &Changes::default()).hashes);
}

#[test]
fn a_saved_match_keeps_its_changes() {
    use wusel_s2::data::{BuildingType, Nation};
    use wusel_s2::geometry::{Pt, Size};
    use wusel_s2::ground::{Land, S2Ground, Surface};
    use wusel_s2::settings::{PlayerSetup, Settings};
    let land = Land::S2(S2Ground::flat(Size::new(32, 32), Surface::MEADOW));
    let mut state = State::new(land, &[PlayerSetup::human(Nation::Romans)], Settings::default()).unwrap();
    let changes = numbers(&[("fortress.garrison", 12), ("boards.start.normal", 77), ("private.health", 9)]);
    state.set_numbers(&changes);
    state.start(&[Some(Pt::new(16, 16))]).unwrap();
    let again = State::load(&state.save().unwrap()).unwrap();
    assert_eq!(again.numbers(), state.numbers());
    assert_eq!(again.numbers().changes(), &changes);
    assert_eq!(again.numbers().house(BuildingType::Fortress).troops, 12);
    assert_eq!(again.numbers().rank(0).health, 9);
    assert_eq!(again.goods_in_warehouses(0, wusel_s2::data::Good::Boards), 77);
}
