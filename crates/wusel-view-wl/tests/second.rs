// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether everything in Widelands' data has a picture of Settlers II or is known to have none.
//! Set `WUSEL_DATA_WL` to Widelands' `data`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use wusel_drawings::folk::{Trade, Work};
use wusel_drawings::wares::Ware;
use wusel_formats_s2::content::{Building, Size};
use wusel_formats_wl::model::{BuildingKind, BuildingSize, TerrainKind};
use wusel_formats_wl::program::WorkerAction;
use wusel_formats_wl::{Data, Files, Options, load};
use wusel_view_wl::second::equals::{self, Equal, Heap};

/// Read once for all tests.
fn data() -> Option<&'static Data> {
    static DATA: OnceLock<Option<Data>> = OnceLock::new();
    let read = || {
        let Some(root) = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from) else {
            eprintln!("skipped: WUSEL_DATA_WL is not set");
            return None;
        };
        let mut files = Files::new();
        files.mount("", &root).unwrap();
        Some(load(&files, &[], &Options::default()).unwrap())
    };
    DATA.get_or_init(read).as_ref()
}

fn split<'a>(data: &Data, name: &'a str) -> Option<(&'a str, &'a str)> {
    name.split_once('_').filter(|(tribe, _)| data.tribes.iter().any(|t| t.name == *tribe))
}

#[test]
fn every_house_has_one_that_fits_its_ground() {
    let Some(data) = data() else { return };
    let wares: Vec<&str> = data.wares.iter().map(|w| w.object.name.as_str()).collect();
    let mut wrong = Vec::new();
    for b in &data.buildings {
        let (Some((tribe, name)), Some(size)) = (split(data, &b.object.name), b.size) else { continue };
        let equal = equals::building(tribe, name);
        let Some(house) = equal.thing() else {
            wrong.push(format!("{}: {}", b.object.name, equal.why()));
            continue;
        };
        let fits = match size {
            BuildingSize::Small => house.like.size() == Size::Hut,
            // (the charburner of Settlers II needs room for his wood, not for his house)
            BuildingSize::Medium => house.like.size() != Size::Castle && house.like.size() != Size::Mine || house.like == Building::Charburner,
            BuildingSize::Mine => house.like.size() == Size::Mine,
            BuildingSize::Big | BuildingSize::Port => house.like.size() != Size::Mine,
        };
        if !fits {
            wrong.push(format!("{} is {size:?}, {:?} is {:?}", b.object.name, house.like, house.like.size()));
        }
        if let Heap::Ware(ware) | Heap::Dug(ware) = house.heap
            && !wares.contains(&ware)
        {
            wrong.push(format!("{}: there is no ware {ware}", b.object.name));
        }
        // Soldiers stand at houses for soldiers, and at no others.
        let military = matches!(b.kind, BuildingKind::MilitarySite(_));
        use Building as B;
        let looks = matches!(house.like, B::Barracks | B::Guardhouse | B::Watchtower | B::Fortress | B::LookoutTower);
        let trains = matches!(b.kind, BuildingKind::TrainingSite(..));
        if military && !looks || looks && !military && !trains && house.like != B::LookoutTower {
            wrong.push(format!("{}: {:?} is no house for soldiers, or the other way round", b.object.name, house.like));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Houses of a tribe that look alike are told apart by what lies before them, also where our own
/// drawings stand.
#[test]
fn no_two_houses_of_a_tribe_look_alike() {
    let Some(data) = data() else { return };
    // (military houses of about the same size, mines of the same ore, houses of another age)
    let known = |a: &str, b: &str| {
        let pairs = [
            ("barbarians_sentry", "barbarians_barrier"),
            ("empire_blockhouse", "empire_sentry"),
            ("empire_outpost", "empire_barrier"),
            ("empire_tower", "empire_tower_high"),
            ("atlanteans_guardhouse", "atlanteans_tower_small"),
        ];
        pairs.contains(&(a, b)) || pairs.contains(&(b, a))
    };
    let mut wrong = Vec::new();
    for t in &data.tribes {
        let mut seen: HashMap<String, &str> = HashMap::new();
        for b in &data.buildings {
            let Some((tribe, name)) = split(data, &b.object.name).filter(|(tribe, _)| *tribe == t.name) else { continue };
            let Some(house) = equals::building(tribe, name).thing() else { continue };
            let stands_in = format!("{:?} {:?} {}", house.like, house.heap, house.tent);
            let drawn = house.own.map(|own| match own.is_of_many() {
                true => format!("{own:?} {:?}", house.heap),
                false => format!("{own:?}"),
            });
            for looks in [Some(stands_in), drawn].into_iter().flatten() {
                if let Some(other) = seen.insert(looks.clone(), &b.object.name)
                    && !known(other, &b.object.name)
                {
                    wrong.push(format!("{other} and {}: {looks}", b.object.name));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn people_and_wares_are_known() {
    let Some(data) = data() else { return };
    let mut wrong = Vec::new();
    for w in &data.workers {
        let equal = equals::worker(split(data, &w.object.name).map_or(w.object.name.as_str(), |s| s.1));
        if equal.why() == "not known" {
            wrong.push(w.object.name.clone());
        }
    }
    let nth = |name: &str| data.wares.iter().position(|w| w.object.name == name);
    for t in &data.tribes {
        let mut seen = HashMap::new();
        for ware in t.wares.iter().flatten().map(|w| &data.wares[w.ware.index()].object.name) {
            assert!(nth(ware).is_some());
            // Settlers II's own picture or one of ours, never both
            if equals::ware(ware).thing().is_some() == Ware::of_widelands(ware).is_some() {
                wrong.push(format!("{}: {ware} has no picture, or two", t.name));
            }
            if let Some(good) = equals::ware(ware).thing()
                && let Some(other) = seen.insert(good, ware)
            {
                wrong.push(format!("{}: {ware} and {other} both look like {good:?}", t.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Whoever we have drawn at some work outside is drawn at all of it, and every drawing is used.
#[test]
fn everybody_works_as_he_is_drawn() {
    let Some(data) = data() else { return };
    let (mut wrong, mut used) = (Vec::new(), vec![false; Work::all().len()]);
    for w in &data.workers {
        let Some(trade) = split(data, &w.object.name).and_then(|(_, name)| Trade::of_widelands(name)) else { continue };
        for p in &w.programs {
            for a in &p.actions {
                let WorkerAction::Animate { animation, .. } = a else { continue };
                let name = &w.object.animations[usize::from(*animation)].name;
                match Work::all().iter().position(|work| trade.work(name, &p.name).is_some_and(|w| std::ptr::eq(w, work))) {
                    Some(n) => used[n] = true,
                    None if name == "idle" => {}
                    None => wrong.push(format!("{}: {name} in {}", w.object.name, p.name)),
                }
            }
        }
    }
    let unused = Work::all().iter().zip(used).filter(|(_, used)| !used);
    wrong.extend(unused.map(|(w, _)| format!("{:?}: nobody does {} {}", w.trade, w.animation, w.program)));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Nobody walks over what looks like water.
#[test]
fn the_ground_looks_like_what_it_is() {
    let Some(data) = data() else { return };
    let mut wrong = Vec::new();
    for t in &data.terrains {
        let number = equals::terrain(&t.name, t.kind);
        let fits: &[u8] = match t.kind {
            TerrainKind::Arable => &[0, 8, 9, 10, 14, 15, 18],
            TerrainKind::Walkable => &[4, 7],
            TerrainKind::Water => &[3, 5],
            TerrainKind::Mineable => &[1, 11, 12, 13],
            TerrainKind::Unreachable => &[2, 16, 20, 21],
            TerrainKind::Unwalkable => &[3],
        };
        if !fits.contains(&number) {
            wrong.push(format!("{} is {:?}, {number} is not", t.name, t.kind));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn trees_and_bushes_are_known() {
    let Some(data) = data() else { return };
    let unknown: Vec<&str> = data.immovables.iter().map(|i| i.object.name.as_str()).filter(|name| {
        matches!(equals::immovable(name), Equal::None("not known"))
    }).collect();
    assert!(unknown.is_empty(), "{}", unknown.join("\n"));
    let named = data.immovables.iter().filter(|i| equals::immovable(&i.object.name).thing().is_some()).count();
    println!("{named} of {} things on the land look like something of Settlers II", data.immovables.len());
}
