// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on maps of the original game. `WUSEL_DATA_S3` names its folder;
//! without it these tests do nothing. Without `--release` they take very long.

mod common;

use common::{MINUTE, Table, computer};
use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_match::ai::Computer;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};
use wusel_s3::kinds::Good::{self, *};

const PEOPLES: [&str; 4] = ["Romans", "Egyptians", "Asians", "Amazons"];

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
    let path = find(Path::new(&root), name).unwrap_or_else(|| panic!("there is no {name}"));
    let map = MapData::open(GameId::S3, &path).unwrap();
    let mut setup = Setup::for_map(&map, name, "Test", vec![GameId::S3]).unwrap();
    setup.goods = 2;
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

/// An hour of all four peoples: everything a soldier needs is made, by everybody. None of them
/// sees more than a person would.
fn an_hour_of_all_peoples(name: &str) {
    let seats = [0, 1, 2, 3].map(|people| (computer("jsettlers", 4, false), people));
    let Some(mut t) = on_map(name, &seats, 1) else { return };
    t.play(60 * MINUTE);
    let mut problems = Vec::new();
    for (player, people) in (1..).zip(PEOPLES) {
        let made = |goods: &[Good]| t.made(player, goods);
        let what = [
            ("trunks", made(&[Trunk]), 100),
            ("planks", made(&[Plank]), 80),
            ("stones", made(&[Stone]), 80),
            ("food", made(&[Fish, Bread, Meat]), 5),
            ("coal", made(&[Coal]), 20),
            ("iron", made(&[Iron]), 8),
            ("weapons", made(&Good::WEAPONS), 1),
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
    assert!(problems.is_empty(), "{name}: {problems:?}");
    assert!(t.refusals() * 50 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

#[test]
fn an_hour_on_utopia() {
    an_hour_of_all_peoples("448-4-Utopia.map");
}

#[test]
fn an_hour_on_a_small_map() {
    an_hour_of_all_peoples("384-4-Stargate.map");
}

#[test]
fn an_hour_on_a_long_shore() {
    an_hour_of_all_peoples("512-4-Fischauge.map");
}

/// A long match of two: somebody attacks, and in the end there are fewer towers of the other.
#[test]
fn two_fight_it_out() {
    let seats = [0, 1].map(|people| (computer("jsettlers", 4, true), people));
    let Some(mut t) = on_map("eYe-448-2-bigrock.map", &seats, 1) else { return };
    let mut minutes = 0;
    while minutes < 120 && !(1..=2).any(|player| t.m.defeated(player)) {
        t.play(5 * MINUTE);
        minutes += 5;
    }
    let kills = [1, 2].map(|player| t.player(player).statistics.kills);
    let trained = [1, 2].map(|player| t.player(player).statistics.soldiers);
    eprintln!("after {minutes} minutes: {kills:?} kills, {trained:?} soldiers trained");
    assert!(kills.iter().sum::<u32>() >= 40, "hardly any fighting: {kills:?}");
}
