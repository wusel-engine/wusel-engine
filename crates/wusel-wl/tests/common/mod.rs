// SPDX-License-Identifier: GPL-3.0-or-later

//! The data and maps of Widelands (`WUSEL_DATA_WL`), and hands that build a
//! small settlement.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use wusel_formats_wl::map::Map;
use wusel_formats_wl::model::{BuildingId, Data, Item};
use wusel_formats_wl::{Files, Options, load};
use wusel_wl::ground::{Dir, Pt, Steps, Wish, caps};
use wusel_wl::state::What;
use wusel_wl::{Id, Order, Seat, State};

pub fn root() -> Option<PathBuf> {
    let root = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: WUSEL_DATA_WL is not set");
    }
    root
}

/// Read once for all tests.
pub fn data() -> Option<Arc<Data>> {
    static DATA: OnceLock<Option<Arc<Data>>> = OnceLock::new();
    let read = || {
        let mut files = Files::new();
        files.mount("", &root()?).unwrap();
        Some(Arc::new(load(&files, &[], &Options::default()).unwrap()))
    };
    DATA.get_or_init(read).clone()
}

pub fn map(name: &str) -> Map {
    let mut files = Files::new();
    files.mount("map", &root().unwrap().join("maps").join(name)).unwrap();
    Map::read(&files, "map").unwrap()
}

/// All places taken, the tribes one after the other.
pub fn begin(name: &str, tribes: &[&str], seed: u64) -> Option<State> {
    let data = data()?;
    let map = map(name);
    let seats: Vec<Option<Seat>> = (0..map.info.players.len())
        .map(|i| {
            let tribe = data.tribes.iter().position(|t| t.name == tribes[i % tribes.len()]).expect("a tribe");
            let start = data.tribes[tribe].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap_or(0);
            Some(Seat { tribe: tribe as u16, start: start as u16, team: 0 })
        })
        .collect();
    Some(State::new(data, &map, &seats, seed).unwrap())
}

pub fn minutes(s: &mut State, n: u32) {
    for _ in 0..n * 60_000 / wusel_wl::STEP_MS {
        s.step();
    }
}

pub fn buildings(s: &State, player: u8) -> Vec<(Id, String)> {
    let all = s.things().filter(|(_, t)| t.owner == player);
    all.filter_map(|(id, t)| if let What::Building(b) = &t.what { Some((id, format!("{}{}", s.data.buildings[b.meant().index()].object.name, if b.site().is_some() { " (site)" } else { "" }))) } else { None }).collect()
}

pub fn headquarters(s: &State, player: u8) -> Id {
    s.things().find(|(id, t)| t.owner == player && s.as_building(*id).is_some_and(|b| b.warehouse().is_some())).expect("a headquarters").0
}

pub fn stock(s: &State, player: u8, ware: &str) -> u32 {
    let item = Item::Ware(s.data.ware(ware).unwrap_or_else(|| panic!("no ware {ware}")));
    s.things().filter(|(_, t)| t.owner == player).filter_map(|(id, _)| s.as_building(id)?.warehouse().map(|w| w.stock(item))).sum()
}

/// Builds the nearest one that can be joined to the headquarters. With flags
/// along the road.
pub fn build(s: &mut State, player: u8, name: &str) -> Option<Pt> {
    let kind = s.data.building(name).unwrap_or_else(|| panic!("no building {name}"));
    let home = s.as_building(headquarters(s, player)).unwrap().at;
    build_near(s, player, kind, home)
}

/// The same for the building at `home`.
pub fn build_near(s: &mut State, player: u8, kind: BuildingId, home: Pt) -> Option<Pt> {
    let door = s.ground.next(home, Dir::SE);
    for radius in 2..20 {
        for p in s.ground.size.around(home, radius).collect::<Vec<_>>() {
            if !s.can_build(player, kind, p) {
                continue;
            }
            let flag = s.ground.next(p, Dir::SE);
            let steps = Steps::Road { player, caps: caps::WALK };
            let Some(path) = s.ground.path(flag, door, steps, Wish::default()) else { continue };
            if path.dirs.len() < 2 {
                continue;
            }
            if !s.obey(player, &Order::Build { at: p, kind }) {
                continue;
            }
            if !s.obey(player, &Order::Road { from: flag, dirs: path.dirs.clone(), waterway: false }) {
                let site = s.ground[p].standing.unwrap().id;
                s.obey(player, &Order::Remove { id: site, all: true });
                continue;
            }
            let mut at = flag;
            for d in &path.dirs {
                at = s.ground.next(at, *d);
                s.obey(player, &Order::Flag(at));
            }
            return Some(p);
        }
    }
    None
}
