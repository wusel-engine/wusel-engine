// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on maps of the original game. `WUSEL_DATA_S2` names the folder of
//! the game, or several as in `PATH`; without it these tests do nothing.

use crate::common;
use common::{MINUTE, THINKING, Table};
use std::path::{Path, PathBuf};
use wusel_match::ai::{Cheat, Computer};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};
use wusel_s2::data::{BuildingType, SOLDIERS};

fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut folders = Vec::new();
    for path in std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()) {
        if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(path);
        }
        if path.is_dir() {
            folders.push(path);
        }
    }
    folders.sort();
    folders.iter().find_map(|folder| find(folder, name))
}

/// A match on a map of the game, with a computer player on as many places as there are.
fn on_map(name: &str, computers: &[Computer], seed: u64) -> Option<Table> {
    let Some(roots) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return None;
    };
    let path = std::env::split_paths(&roots).find_map(|root| find(&root, name));
    let path = path.unwrap_or_else(|| panic!("there is no {name}"));
    let map = MapData::open(GameId::S2, &path).unwrap();
    let mut setup = Setup::for_map(&map, name, "Test", vec![GameId::S2]).unwrap();
    let mut left = computers.iter();
    for (i, place) in setup.places.iter_mut().enumerate().filter(|(_, p)| !p.closed) {
        place.computer = left.next().cloned();
        place.closed = place.computer.is_none();
        place.tribe = Some(Tribe { game: GameId::S2, number: (i % 4) as u8 });
    }
    Some(Table::new(setup.begin(&map, Some(&path), &Rulebook::default(), seed).unwrap()))
}

fn computer(level: u8, sight: bool) -> Computer {
    wusel_ai_s2::register();
    let mut computer = Computer::new("aijh", level);
    computer.set_cheat(Cheat::Sight, sight);
    computer
}

/// Half an hour: everybody has a working economy, and gives few orders that the rules refuse.
fn plays_half_an_hour(name: &str) {
    let Some(mut t) = on_map(name, &[computer(4, false), computer(3, true)], 1) else { return };
    let mut before = [0; 8];
    for part in 1..=3 {
        t.play(10 * MINUTE);
        for player in 1..=t.m.players() {
            if t.m.guest_computer(player).is_none() {
                continue;
            }
            let (buildings, land) = (t.buildings(player), t.land(player));
            let soldiers: u32 = {
                let own = &t.m.s2().unwrap().players[usize::from(player) - 1];
                SOLDIERS.iter().map(|&job| own.stock.people[job]).sum()
            };
            eprintln!("{name} {}: player {player} has {buildings} buildings, {land} land, {soldiers} soldiers", part * 10);
            assert!(buildings >= [10, 25, 30][part - 1], "{name}: player {player} has only {buildings} buildings");
            assert!(soldiers >= 20, "{name}: player {player} has only {soldiers} soldiers");
            // No standstill.
            let last = std::mem::replace(&mut before[usize::from(player) - 1], land);
            assert!(land > last, "{name}: player {player} had {last} land and has {land}");
        }
    }
    eprintln!("{} of {} orders refused: {:?}; {:?}", t.refusals(), t.ordered, t.refused, t.thinking);
    assert!(t.refusals() * 20 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

#[test]
fn plays_on_the_first_map() {
    plays_half_an_hour("MAP01.WLD");
}

#[test]
fn plays_on_a_map_with_mountains() {
    plays_half_an_hour("MAP04.WLD");
}

#[test]
fn plays_on_a_continent() {
    plays_half_an_hour("GREEN.WLD");
}

/// On a map with harbours it builds ships and goes to live on other coasts.
#[test]
fn settles_across_the_sea() {
    let Some(mut t) = on_map("MISS205.WLD", &vec![computer(4, false); 3], 1) else { return };
    let founded = |t: &Table| (1..=3).any(|p| t.times(p, "Ship") > 0 && t.count(p, BuildingType::HarborBuilding).0 > 1);
    let minutes = (10..=90).step_by(10).find(|_| {
        t.play(10 * MINUTE);
        founded(&t)
    });
    let of = |order| (1..=3).map(|p| t.times(p, order)).collect::<Vec<_>>();
    eprintln!("after {minutes:?} minutes: expeditions {:?}, orders to ships {:?}", of("Expedition"), of("Ship"));
    assert!(minutes.is_some());
    assert!(t.refusals() * 20 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

/// As many as the map has room for.
#[test]
fn a_full_map_thinks_fast() {
    let Some(mut t) = on_map("EUROPE.WLD", &vec![computer(4, false); 8], 1) else { return };
    let players = (1..=t.m.players()).filter(|&p| t.m.guest_computer(p).is_some()).count();
    let frames = 10 * MINUTE;
    t.play(frames);
    let average = t.thinking / frames;
    eprintln!("{players} players think {average:?} a tick");
    assert!(average.as_micros() < THINKING, "{average:?}");
}
