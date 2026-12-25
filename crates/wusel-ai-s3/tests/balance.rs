// SPDX-License-Identifier: GPL-3.0-or-later

//! Two computer players with the usual balancing and with the other one (the options `mono_economy`
//! and `mono_military`): an hour later there has to be a living settlement either way. Needs the
//! game, see `maps.rs`. `S3_MINUTES=20 S3_SEED=2` plays other matches. (The usual balancing is what
//! `maps.rs` plays with: here only with `WUSEL_DEEP=1`, to compare.)

use crate::common;
use common::{MINUTE, Table, computer, deep};
use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};
use wusel_s3::kinds::Good::{self, *};

fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    paths.sort();
    let is_it = |path: &&PathBuf| path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let found = paths.iter().find(is_it).cloned();
    found.or_else(|| paths.iter().filter(|p| p.is_dir()).find_map(|folder| find(folder, name)))
}

fn number(name: &str, usual: u32) -> u32 {
    std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(usual)
}

fn begin(name: &str, options: &[&str]) -> Option<Table> {
    let Some(root) = std::env::var_os(DATA_VARIABLE) else {
        eprintln!("skipped: {DATA_VARIABLE} is not set");
        return None;
    };
    let path = find(Path::new(&root), name).unwrap_or_else(|| panic!("there is no {name}"));
    let map = MapData::open(GameId::S3, &path).unwrap();
    let mut setup = Setup::for_map(&map, name, "Test", vec![GameId::S3]).unwrap();
    setup.goods = 2;
    for (i, place) in setup.places.iter_mut().filter(|p| !p.closed).enumerate() {
        place.closed = i >= 2;
        place.computer = (i < 2).then(|| computer("jsettlers", 4, false));
        place.tribe = (i < 2).then_some(Tribe { game: GameId::S3, number: i as u8 });
    }
    setup.options.extend(options.iter().map(|o| (o.to_string(), 1)));
    Some(Table::new(setup.begin(&map, Some(&path), &Rulebook::default(), number("S3_SEED", 1).into()).unwrap()))
}

/// Land, buildings, soldiers and what was made, of both; and whether they went on growing.
fn play(map: &str, options: &[&str]) {
    let Some(mut t) = begin(map, options) else { return };
    let minutes = number("S3_MINUTES", 60);
    let mut land: Vec<[u32; 2]> = Vec::new();
    let mut iron = Vec::new();
    for minute in (10..=minutes).step_by(10) {
        t.play(10 * MINUTE);
        let state = t.state();
        let r = state.read().unwrap();
        land.push([0, 1].map(|p| r.partitions_of(p).map(|(_, part)| part.tiles as u32).sum()));
        for p in [1, 2] {
            let made = |goods: &[Good]| t.made(p, goods);
            let own: Vec<_> = state.movables.iter().filter(|m| m.player == p - 1).collect();
            let soldiers = own.iter().filter(|m| m.kind.is_soldier()).count();
            let done = state.buildings.iter().filter(|b| b.player == p - 1 && b.is_finished()).count();
            let of = &t.player(p).statistics;
            println!(
                "{map} {options:?} {minute} min, player {p}: land {}, buildings {done}, people {}, soldiers {soldiers} ({} trained, {} kills), planks {}, stones {}, fish {}, bread {}, meat {}, coal {}, iron {}, gold {}, weapons {}",
                land.last().unwrap()[usize::from(p) - 1],
                own.len(),
                of.soldiers,
                of.kills,
                made(&[Plank]),
                made(&[Stone]),
                made(&[Fish]),
                made(&[Bread]),
                made(&[Meat]),
                made(&[Coal]),
                made(&[Iron]),
                made(&[Gold]),
                made(&Good::WEAPONS)
            );
        }
        iron.push(t.made(1, &[Iron]) + t.made(2, &[Iron]));
        println!("{map} {options:?} {minute} min: checksum {:016x}", t.m.quick_hash());
    }
    let all: Vec<u32> = land.iter().map(|l| l.iter().sum()).collect();
    if minutes >= 60 {
        assert!(all[2] > all[0] && all[5] > all[2], "{map} {options:?}: the land does not grow: {all:?}");
        assert!(iron[5] > iron[3], "{map} {options:?}: no more iron: {iron:?}");
        for p in [1, 2] {
            let has = |what: &str, count: u32, least: u32| assert!(count >= least, "{map} {options:?}: {count} {what} of player {p}");
            has("weapons", t.made(p, &Good::WEAPONS), 1);
            has("planks", t.made(p, &[Plank]), 60);
        }
    }
}

const BOTH: [&str; 2] = ["mono_economy", "mono_military"];

#[test]
fn an_hour_with_the_usual_balancing_on_artokia() {
    if deep() {
        play("384-2-Artokia.map", &[]);
    }
}

#[test]
fn an_hour_with_the_other_balancing_on_artokia() {
    play("384-2-Artokia.map", &BOTH);
}

#[test]
fn an_hour_with_the_usual_balancing_on_utopia() {
    if deep() {
        play("448-4-Utopia.map", &[]);
    }
}

#[test]
fn an_hour_with_the_other_balancing_on_utopia() {
    if deep() {
        play("448-4-Utopia.map", &BOTH);
    }
}
