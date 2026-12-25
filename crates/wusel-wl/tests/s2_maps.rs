// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of The Settlers II with the rules of Widelands. Needs the files of both games
//! (`WUSEL_DATA_S2`, one folder or several as in `PATH`, and `WUSEL_DATA_WL`).

use crate::common;
use common::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use wusel_formats_s2::map::{Map as S2Map, Object, Resource};
use wusel_formats_s2::terrain::{Landscape, Property};
use wusel_formats_wl::map::Map;
use wusel_formats_wl::model::Data;
use wusel_s2::data::Nation;
use wusel_s2::settings::{Control, PlayerSetup, Settings};
use wusel_wl::ground::{Dir, Pt, caps};
use wusel_wl::immovable::growth;
use wusel_wl::{Seat, State, from_s2, stone};

fn find_maps(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        // (one edition has a damaged map between the texts, where the game never looks)
        if path.is_dir() && !path.ends_with("DATA/TXT") {
            find_maps(&path, found);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("swd") || e.eq_ignore_ascii_case("wld")) {
            found.push(path);
        }
    }
}

/// All different maps of II.
fn maps() -> Vec<(String, S2Map)> {
    let Some(roots) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    let mut found = Vec::new();
    std::env::split_paths(&roots).for_each(|root| find_maps(&root, &mut found));
    found.sort();
    let mut known = std::collections::BTreeSet::new();
    found.retain(|path| known.insert(std::fs::read(path).expect("a map of the game")));
    let name = |p: &PathBuf| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    found.iter().map(|p| (name(p), S2Map::open(p).expect("a map of the game"))).collect()
}

/// Everybody sits down, the tribes one after the other.
fn begin_on(data: &std::sync::Arc<Data>, map: &Map) -> State {
    let seats: Vec<Option<Seat>> = (0..map.info.players.len())
        .map(|i| {
            map.starting_positions[i]?;
            let tribe = i % data.tribes.len();
            let start = data.tribes[tribe].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap_or(0);
            Some(Seat { tribe: tribe as u16, start: start as u16, team: 0 })
        })
        .collect();
    State::new(data.clone(), map, &seats, 1).expect("a match")
}

#[test]
fn all_maps() {
    let Some(data) = data() else { return };
    let mut chances: BTreeMap<(u8, u8), (u64, u64)> = BTreeMap::new();
    let mut wrong: Vec<String> = Vec::new();
    let mut begun = (0, 0);
    for (name, from) in maps() {
        let mut check = |fine: bool, what: String| if !fine { wrong.push(format!("{name}: {what}")) };
        let map = from_s2::convert(&from, &data, 0).unwrap_or_else(|e| panic!("{name}: {e}"));
        let s = begin_on(&data, &map);
        let g = &s.ground;
        let landscape = from.landscape().unwrap();

        // the same things stand there
        let nodes = || g.size.points();
        let count = |f: &dyn Fn(Object) -> bool| nodes().filter(|p| from.object(p.x, p.y).is_some_and(f)).count();
        let (trees, rocks) = (count(&|o| matches!(o, Object::Tree { .. })), count(&|o| matches!(o, Object::Granite { .. })));
        let is = |part: &str| map.immovables.iter().filter(|i| map.immovable_names[usize::from(i.kind)].contains(part)).count();
        check((is("_old"), is("_rocks")) == (trees, rocks), format!("{trees} trees, {rocks} rocks"));

        // people walk where they walk in II, and houses fit where they fit there
        let allows = |t: u8| landscape.terrain(t).map_or(Property::Buildable, |t| t.property);
        let nobody = PlayerSetup { control: Control::Nobody, ..PlayerSetup::human(Nation::Romans) };
        let second = wusel_s2::State::from_map_at(&from, &[], &[nobody], Settings::default(), &Default::default()).expect("a match of Settlers II");
        let empty = State::new(data.clone(), &map, &vec![None; map.info.players.len()], 1).expect("a land");
        let (mut walk, mut build, mut mines) = ([0u32; 4], [0u32; 4], [0u32; 4]);
        for p in nodes() {
            let around = g.triangles(p).map(|(q, side)| {
                let (below, right) = from.terrains(q.x, q.y);
                allows(if side == 0 { right } else { below })
            });
            let danger = around.contains(&Property::Unreachable);
            let there = !danger && around.iter().any(|a| matches!(a, Property::Buildable | Property::Mineable | Property::Walkable));
            let here = g[p].max_caps & caps::WALK != 0;
            walk[usize::from(there) * 2 + usize::from(here)] += 1;
            let (there, here) = (second.house_fits(p), empty.ground[p].caps & caps::SIZE != 0);
            build[usize::from(there) * 2 + usize::from(here)] += 1;
            // (II's flag may not lie much higher, and nothing stands in the way)
            let flag = g.next(p, Dir::SE);
            let free = [p, flag].iter().all(|p| from.object(p.x, p.y).is_none()) && g[flag].height <= g[p].height + 3;
            let (there, here) = (free && around.iter().all(|a| *a == Property::Mineable), empty.ground[p].caps & caps::MINE != 0);
            mines[usize::from(there) * 2 + usize::from(here)] += 1;
        }

        // everything lies in the ground, and as much of it as on the map
        let mut lies: BTreeMap<&str, u32> = BTreeMap::new();
        for p in nodes() {
            if let Some(r) = g[p].resource {
                *lies.entry(data.resources[r.index()].name.trim_start_matches("resource_")).or_default() += u32::from(g[p].amount);
            }
        }
        check(lies.get("water").is_some_and(|n| *n > 100), format!("water {lies:?}"));
        for (kind, ore) in [(Resource::Coal, "coal"), (Resource::Iron, "iron"), (Resource::Gold, "gold"), (Resource::Granite, "stones")] {
            let there = nodes().filter_map(|p| from.resource(p.x, p.y)).filter(|r| r.0 == kind).map(|r| u32::from(r.1) * 286 / 100).sum::<u32>();
            check(lies.get(ore).copied().unwrap_or(0) == there, format!("{there} {ore}, {lies:?}"));
        }

        // how well the trees of the map like their ground
        for i in &map.immovables {
            let kind = data.immovable(&map.immovable_names[usize::from(i.kind)]).expect("a thing of Widelands");
            let p = Pt::new(i.place.0, i.place.1);
            if let (Some(a), Some(Object::Tree { kind, .. })) = (&data.immovables[kind.index()].terrain_affinity, from.object(p.x, p.y)) {
                let sum = chances.entry((landscape as u8, kind)).or_default();
                *sum = (sum.0 + u64::from(growth(&s, a, p) >> 16), sum.1 + 1);
            }
        }

        // everybody can begin near the place that the map has for them
        let mut moved = Vec::new();
        for (n, (old, new)) in from.start_positions().iter().zip(&map.starting_positions).enumerate() {
            let (Some(old), Some(new)) = (old, new) else { continue };
            let (old, new) = (Pt::new(old.0, old.1), Pt::new(new.0, new.1));
            check(g.distance(old, new) <= 3, format!("player {} is far away", n + 1));
            check(s.things().any(|(id, t)| s.as_building(id).is_some_and(|b| b.at == new) && usize::from(t.owner) == n + 1), format!("player {} has no house at {new:?}", n + 1));
            // (as in II it stands even where nobody could build it; few maps have such places)
            begun.0 += 1;
            if g[new].max_caps & caps::SIZE != caps::BIG {
                begun.1 += 1;
                println!("{name}: player {} begins on a slope at {old:?}", n + 1);
            }
            if old != new {
                moved.push((n + 1, g.distance(old, new)));
            }
            let land: Vec<Pt> = nodes().filter(|p| usize::from(g[*p].owner) == n + 1).collect();
            let room = land.iter().filter(|p| g[**p].caps & caps::SIZE != 0).count();
            let theirs = land.iter().filter(|p| second.house_fits(**p)).count();
            // (maps on which everybody lands from the sea give hardly any room in II either)
            check(!land.is_empty() && (room > 15 || theirs < 20 || room * 2 >= theirs), format!("player {} has {} nodes, {room} for houses, in II {theirs}", n + 1, land.len()));
        }
        println!(
            "{name:10} {:?} {}x{} {trees} trees, {rocks} rocks, {} other, {} animals, {} ports of {}; walk only II {} only here {} both {}; houses only II {} only here {} both {}; mines only II {} only here {} both {}; moved {moved:?}; {lies:?}",
            landscape,
            g.size.w,
            g.size.h,
            map.immovables.len() - trees - rocks,
            map.critters.len(),
            map.port_spaces.len(),
            nodes().filter(|p| from.is_harbor(p.x, p.y)).count(),
            walk[2],
            walk[1],
            walk[3],
            build[2],
            build[1],
            build[3],
            mines[2],
            mines[1],
            mines[3],
        );
        let same = |n: [u32; 4]| n[1] + n[2] <= (n[1] + n[2] + n[3]) / 4;
        check(same(walk), format!("walk {walk:?}"));
        // (the two do not agree about slopes)
        let enough = |n: [u32; 4]| (n[1] + n[3]) * 2 >= n[2] + n[3];
        check(enough(build) && enough(mines), format!("houses {build:?}, mines {mines:?}"));
    }
    for ((landscape, kind), (sum, n)) in chances {
        println!("{:?}: tree {kind}: {n}, grow with {} %", Landscape::ALL[usize::from(landscape)], sum * 100 / n / 1024);
    }
    println!("{} places to begin, {} on slopes", begun.0, begun.1);
    if begun.1 * 20 > begun.0 {
        wrong.push(format!("{begun:?}: too many places without room"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where a map has too little stone in its mountains, some of the coal makes room.
#[test]
fn stone_in_the_mountains() {
    let Some(data) = data() else { return };
    let (mut without, mut few) = (0, Vec::new());
    for (name, from) in maps() {
        let players = from.start_positions().iter().flatten().count() as u32;
        let amount = |map: &Map, name: &str| {
            let n = map.resource_names.iter().position(|n| n == name);
            map.resources.iter().flatten().filter(|d| Some(usize::from(d.resource)) == n).map(|d| d.amount).sum::<u32>()
        };
        let before = from_s2::convert(&from, &data, 0).unwrap();
        let after = from_s2::convert(&from, &data, players).unwrap();
        let (had, has) = (stone::stones(&before), stone::stones(&after));
        without += u32::from(had == 0);
        for ore in ["resource_iron", "resource_gold", "resource_water", "resource_fish"] {
            assert_eq!(amount(&before, ore), amount(&after, ore), "{name}: {ore}");
        }
        if had >= players * stone::STONES {
            assert_eq!(before, after, "{name} has enough");
            continue;
        }
        let coal = ["resource_coal"; 2].map(|c| (amount(&before, c), amount(&after, c)))[0];
        println!("{name:10} {players} players: stone {had} -> {has}, {} for each; coal {} -> {}", has / players, coal.0, coal.1);
        assert!(has > had && coal.1 * 5 >= coal.0 * 3, "{name}: {had} -> {has}, coal {coal:?}");
        if has < players * 200 {
            few.push(name);
        }
    }
    println!("{without} maps without any; still few: {few:?}");
}

/// The two triangles of a node lie as in II.
#[test]
fn ground_lies_as_in_ii() {
    let Some(data) = data() else { return };
    let Some((_, from)) = maps().into_iter().next() else { return };
    let map = from_s2::convert(&from, &data, 0).unwrap();
    let landscape = from.landscape().unwrap();
    let s = begin_on(&data, &map);
    for p in s.ground.size.points() {
        let (below, right) = from.terrains(p.x, p.y);
        let [r, b] = s.ground[p].terrains.map(|t| data.terrains[usize::from(t)].name.as_str());
        assert_eq!((b, r), (from_s2::terrain(landscape, below), from_s2::terrain(landscape, right)));
        assert_eq!(s.ground.next(p, Dir::E).y, p.y);
    }
}
