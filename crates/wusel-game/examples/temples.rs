// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the temple of the Dark Tribe has a place wherever somebody can begin: `temples [map, folder
//! or RD_key]…` (without any: all maps for several and those of players) begins a match at every
//! starting place of every map, the Dark Tribe there and Romans at all others. It prints a line for
//! each place, with "NO PLACE" where there is none (such a player gets another tribe), "far" where it
//! is further away than the usual 40 cells, and "no farm" where there is none to begin with. It ends
//! with 1 if a temple has no place somewhere. "unknown" stands where nobody would hear of it before the
//! match (`without_temple`).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_game::dark::bt;
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::military::DARK_TRIBE;
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const NEAR: i32 = 40;

fn maps(at: &Path, all: &mut Vec<PathBuf>) {
    if at.is_dir() {
        let mut there: Vec<PathBuf> = std::fs::read_dir(at).into_iter().flatten().flatten().map(|f| f.path()).collect();
        there.sort();
        there.iter().for_each(|f| maps(f, all));
    } else if at.extension().is_none_or(|e| e.eq_ignore_ascii_case("map")) {
        all.push(at.to_owned());
    }
}

/// One line for each place of a map: what is wrong there, and the line.
fn look(path: &Path, rules: &Arc<Rules>) -> wusel_formats::Result<Vec<(&'static str, String)>> {
    let map = wusel_game::randmap::open_map(path)?;
    let of_map = GameSetup::from_map(&map);
    let known = wusel_game::dark::full::without_temple(&map, rules)?;
    let mut lines = Vec::new();
    for n in 0..of_map.slots.len() {
        let mut setup = of_map.clone();
        setup.start_resources = 2;
        setup.dark_full = true;
        setup.tribes.resize(setup.slots.len(), 0);
        setup.tribes[n] = DARK_TRIBE;
        for (k, s) in setup.slots.iter_mut().enumerate() {
            *s = Slot { team: k as u8 + 1, kind: 1 };
        }
        let player = n as u8 + 1;
        let start = map.players()?[n].start;
        let g = Game::from_map_with(&map, rules.clone(), setup)?;
        if !g.dark_full(player) {
            // (the map says which tribe this one has)
            continue;
        }
        let of = |btype: u16| g.entities.iter().find(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if b.btype == btype)).map(|e| e.pos);
        let land = g.dark_player_ref(player).map_or(0, |p| p.land);
        let at = wusel_game::grid::Pos::new(start.0 as i32, start.1 as i32);
        let (what, says) = match (of(bt::DARK_TEMPLE), of(bt::MUSHROOM_FARM)) {
            (None, _) => ("NO PLACE", if known.contains(&player) { String::new() } else { "unknown, ".into() }),
            (Some(t), farm) => {
                let what = if t.dist(at) > NEAR { "far" } else if farm.is_none() { "no farm" } else { "" };
                let farm = farm.map_or("none".to_string(), |f| format!("{} cells from it", f.dist(t)));
                (what, format!("temple {} cells from the start, farm {farm}, {land} cells of dark land", t.dist(at)))
            }
        };
        lines.push((what, format!("{}, player {player} at {},{}: {says} {what}", path.display(), at.x, at.y)));
    }
    Ok(lines)
}

fn main() -> anyhow::Result<()> {
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = Arc::new(Rules::load(&data, false)?);
    let mut all = Vec::new();
    for a in std::env::args().skip(1) {
        maps(Path::new(&a), &mut all);
    }
    if all.is_empty() {
        ["Map/Multiplayer", "Map/Singleplayer", "Map/User"].iter().for_each(|f| maps(&data.join(f), &mut all));
    }
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    for path in &all {
        match look(path, &rules) {
            Ok(lines) => lines.into_iter().for_each(|(what, line)| {
                println!("{line}");
                *count.entry(what).or_default() += 1;
            }),
            Err(e) => println!("{}: {e}", path.display()),
        }
    }
    let n = |what: &str| count.get(what).copied().unwrap_or(0);
    println!("{} maps, {} places: {} without one, {} far away, {} without a farm", all.len(), count.values().sum::<usize>(), n("NO PLACE"), n("far"), n("no farm"));
    std::process::exit((n("NO PLACE") > 0).into())
}
