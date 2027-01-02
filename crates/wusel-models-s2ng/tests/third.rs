// SPDX-License-Identifier: GPL-3.0-or-later

//! What The Settlers III asks for in 3D: for its own numbers, and for whatever its maps have.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use wusel_formats_s3::contents::{Building, Good, People, Settler};
use wusel_formats_s3::map::MapFile;
use wusel_formats_s3::map::types::{MapObject, map_object};
use wusel_models_s2ng::Tenth;
use wusel_view_3d::fourth::objects::{Shown, object};
use wusel_view_3d::fourth::{machines, names, words};
use wusel_view_3d::free::Files;
use wusel_view_3d::maps::numbered;
use wusel_view_3d::set::{On, Thing};
use wusel_view_3d::terms::{Beast, Folk, Ware, Who};
use wusel_view_3d::third;
use wusel_view_3d::view::Sources;

/// Without a model it would be a hole in somebody's match.
#[test]
fn everything_of_the_third_game_has_a_model() {
    let folders = ["WUSEL_DATA_S2NG", "WUSEL_DATA", "WUSEL_DATA_3D"].map(std::env::var_os);
    let [Some(tenth), Some(fourth), Some(free)] = folders else { return };
    let files = Files::folder(free);
    let tenth = Tenth::open(tenth).unwrap();
    let ours = tenth.painted(files.clone());
    let sets = Sources::new(vec![Box::new(tenth), Box::new(ours)], std::path::Path::new(&fourth), files).sets;
    let mut without = Vec::new();
    let lying = (0..=255).filter(|n| matches!(map_object(*n), Some(MapObject::Decoration(..)))).map(|n| third::Thing::Lying(n).told().0);
    for name in names(People::ALL.iter().map(|people| third::tribe(*people)), lying) {
        if sets.thing(Thing::Named(name)).unwrap().is_none() {
            without.push(name.to_string());
        }
    }
    let folks: Vec<Folk> = People::ALL.iter().map(|people| words::folk(third::tribe(*people))).collect();
    let there = machines(&folks).into_iter().map(Who::Machine).chain([Beast::Fish, Beast::Pig].map(Who::Beast));
    without.extend(there.filter(|who| sets.body(*who).is_none()).map(|who| format!("{who:?}")));
    for folk in [Folk::Roman, Folk::African, Folk::Chinese] {
        let trades = Settler::ALL.iter().filter_map(|kind| Some((kind, words::trade(third::person(*kind))?)));
        without.extend(trades.filter(|(_, trade)| sets.body(Who::Person(folk, *trade)).is_none()).map(|(kind, trade)| format!("{folk:?} {kind:?}: {trade:?}")));
        for &kind in Building::ALL {
            let house = words::house(third::building(kind)).unwrap();
            if sets.house(folk, house).unwrap().is_none() {
                without.push(format!("{folk:?} {kind:?}: {house:?}"));
            }
        }
        without.extend(sets.ship_site(folk).unwrap().is_none().then(|| format!("ship of {folk:?} being built")));
    }
    for on in [On::Ground, On::Back] {
        let there = sets.wares(on, false).unwrap();
        let goods: BTreeSet<Ware> = Good::ALL.iter().filter_map(|good| words::ware(third::good(*good))).collect();
        without.extend(goods.iter().filter(|w| !w.chain().any(|w| there.contains_key(&w))).map(|w| format!("{w:?} {on:?}")));
    }
    assert!(without.is_empty(), "no model: {without:#?}");
}

/// Its maps have nothing that isn't known (`WUSEL_DATA_S3`).
#[test]
fn everything_on_all_maps_of_the_third_game_is_known() {
    let Some(game) = std::env::var_os("WUSEL_DATA_S3") else { return };
    let mut folders: Vec<PathBuf> = std::env::split_paths(&game).collect();
    let (mut maps, mut unknown) = (0, BTreeMap::new());
    let mut seen = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let map = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map") || e.eq_ignore_ascii_case("edm"));
            let Some(area) = map.then(|| MapFile::open(&path).and_then(|m| m.area()).ok()).flatten() else { continue };
            maps += 1;
            for tile in &area.tiles {
                // (what isn't known there is grass, and nothing, in the flat picture as well)
                if let Some(landscape) = tile.landscape_type()
                    && numbered(third::ground(landscape)).is_none()
                {
                    unknown.insert(format!("{landscape:?}"), path.clone());
                }
                if let Some(MapObject::Decoration(name, which)) = map_object(tile.object)
                    && seen.insert(tile.object)
                {
                    let (number, stage) = third::Thing::Lying(tile.object).told();
                    if object(number, stage) == Shown::Unknown {
                        unknown.insert(format!("{name} {which}"), path.clone());
                    }
                }
            }
        }
    }
    eprintln!("{maps} maps, {} things that lie about", seen.len());
    assert!(maps == 0 || seen.len() > 20, "{} things on {maps} maps", seen.len());
    assert!(unknown.is_empty(), "{unknown:#?}");
}
