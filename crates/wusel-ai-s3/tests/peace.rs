// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players and the peace agreed on before a match: nobody is hurt and no house changes
//! hands before the minute, and they go to war afterwards. Needs the game, see `maps.rs`.

use crate::common;
use common::{MINUTE, Table, computer};
use std::path::{Path, PathBuf};
use wusel_formats_s3::DATA_VARIABLE;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};

fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    paths.sort();
    let is_it = |path: &&PathBuf| path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let found = paths.iter().find(is_it).cloned();
    found.or_else(|| paths.iter().filter(|p| p.is_dir()).find_map(|folder| find(folder, name)))
}

fn begin(name: &str, who: [&str; 2], options: &[(&str, i32)]) -> Option<Table> {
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
        place.computer = who.get(i).map(|id| computer(id, 4, true));
        place.tribe = (i < 2).then_some(Tribe { game: GameId::S3, number: i as u8 });
    }
    setup.options.extend(options.iter().map(|&(o, v)| (o.to_string(), v)));
    Some(Table::new(setup.begin(&map, Some(&path), &Rulebook::default(), 1).unwrap()))
}

fn kills(t: &Table) -> u32 {
    [1, 2].map(|p| t.player(p).statistics.kills).iter().sum()
}

/// Half an hour of peace, saved and loaded in the middle, then an hour in which they may fight.
fn half_an_hour(who: [&str; 2], axis: i32) {
    let Some(mut t) = begin("384-2-Artokia.map", who, &[("peace_time", 4), ("peace_axis", axis)]) else { return };
    assert_eq!(t.state().options.agreed.peace, 30);
    for minute in 1..=30 {
        if minute == 30 {
            t.play(MINUTE - 1);
            assert!(t.state().read().unwrap().peace());
            t.play(1);
        } else {
            t.play(MINUTE);
        }
        assert_eq!(kills(&t), 0, "{who:?}, minute {minute}");
        if minute == 15 {
            t.m = wusel_match::Match::from_bytes(&t.m.to_bytes(), &Rulebook::default()).unwrap();
        }
    }
    assert!(!t.state().read().unwrap().peace());
    let soldiers = |t: &Table| [0, 1].map(|p| t.state().movables.iter().filter(|m| m.player == p && m.kind.is_soldier()).count());
    println!("{who:?}, axis {axis}: soldiers at the end of the peace {:?}, refused {:?}", soldiers(&t), t.refused);
    for quarter in 1..=4 {
        t.play(15 * MINUTE);
        println!("{who:?}, axis {axis}: {} min: kills {}, soldiers {:?}", 30 + quarter * 15, kills(&t), soldiers(&t));
        if kills(&t) > 0 {
            return;
        }
    }
    panic!("{who:?} never go to war");
}

#[test]
fn jsettlers_keep_the_peace() {
    half_an_hour(["jsettlers", "jsettlers"], 0);
}

#[test]
fn others_keep_the_peace() {
    half_an_hour(["monosettlers", "jsettlers"], 0);
}

#[test]
fn on_their_side_of_the_axis() {
    half_an_hour(["jsettlers", "jsettlers"], 1);
}
