// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps made up for the test, and a few of the original ones if they are
//! there: `WUSEL_DATA_WL` with some folders of `data/maps`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use wusel_formats_wl::growth::probability_to_grow;
use wusel_formats_wl::map::{Info, Map};
use wusel_formats_wl::save::zip;
use wusel_formats_wl::{Error, Files, Options, load};

/// A map of 4 × 2 nodes in the newest format.
fn small() -> BTreeMap<String, Vec<u8>> {
    let elemental = "[global]\npacket_version=\"2\"\nmap_w=\"4\"\nmap_h=\"2\"\nnr_players=\"2\"\n\
        name=_\"Small\"\nauthor=\"Nobody\"\ndescr=_ \"For tests\"\ntags=\"1v1, seafaring\"\n\
        theme=\"winter\"\naddons=\"rocks.wad:1.2,sand.wad:3\"\n\
        [teams00]\nteam1=\"0\"\nteam2=\"1,7,0\"\n[teams01]\nteam1=\"9\"\n";
    let mut out = BTreeMap::new();
    let mut add = |name: &str, bytes: Vec<u8>| out.insert(name.to_string(), bytes);
    add("elemental", elemental.into());
    let positions = "[global]\npacket_version=2\nplayer_1=\"3 1\"\nplayer_2=\"-1 -1\"\n";
    add("player_position", positions.into());
    let names = "[global]\npacket_version=2\n[player_1]\nname=\"Player 1\"\ntribe=\"empire\"\n\
        [player_2]\nname=\"Lutius\"\nai=\"normal\"\ncloseable=\"true\"\n";
    add("player_names", names.into());
    let ports = "[global]\npacket_version=1\nnumber_of_port_spaces=1\nwaterway_max_length=5\n\
        [port_spaces]\n0=\"2 0\"\n";
    add("port_spaces", ports.into());
    let objective = "[global]\npacket_version=2\n[win]\nname=_\"Win\"\ndescr=_\"Just win\"\n\
        visible=\"false\"\n";
    add("objective", objective.into());
    let allowed = "[global]\npacket_version=1\n[player_2]\nempire_port=\"false\"\n";
    add("allowed_building_types", allowed.into());
    add("scripting/init.lua", b"-- nothing".to_vec());
    add("binary/heights", vec![2, 0, 7, 0, 10, 60, 61, 200, 1, 2, 3]);
    let mut terrain = vec![2, 0];
    for node in 0..8 {
        terrain.extend([9, 0]);
        if node == 0 {
            terrain.extend(b"summer_meadow1\0");
        }
        terrain.extend([if node < 4 { 9 } else { 3 }, 0]);
        if node == 4 {
            terrain.extend(b"summer_water\0");
        }
    }
    add("binary/terrain", terrain);
    let mut resource = vec![2, 0, 1, 0, 0, 0, 5, 0, 0, 0];
    resource.extend(b"resource_fish\0");
    for node in 0..8u32 {
        for number in [if node == 1 { 5 } else { 0 }, node, 10] {
            resource.extend(number.to_le_bytes());
        }
    }
    add("binary/resource", resource);
    let mut objects = vec![2, 2, 11];
    objects.extend(b"aspen_summer_old\0");
    // Number, not reserved; nobody's; at (1, 1); no former building.
    objects.extend([1, 2, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
    objects.extend(b"idle\0");
    // Start of the animation, nothing built; the main program.
    objects.extend([0; 8]);
    objects.push(0);
    // Action, time, delay of growth, no data, nothing marked.
    objects.extend([0; 12]);
    objects.extend([0, 0]);
    objects.extend([6, 4]);
    objects.extend(b"moose\0");
    objects.extend([0, 0, 0, 0]);
    objects.extend([1, 2, 2, 0, 0, 0, 0]);
    objects.extend([1, 0, 3, 0, 0, 0]);
    objects.extend(b"idle\0");
    objects.extend([0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
    // One task with a path of two steps.
    objects.extend([1, 0, 0, 0]);
    objects.extend(b"roam\0");
    objects.extend([0; 16]);
    objects.extend([0, 0, 0, 0, 0, 0]);
    objects.extend([1, 1, 3, 0, 0, 0, 2, 0, 0, 0, 1, 2]);
    objects.extend([0, 0]);
    objects.push(0);
    add("binary/mapobjects", objects);
    out
}

fn read(files: BTreeMap<String, Vec<u8>>) -> Result<Map, Error> {
    let mut mounted = Files::new();
    mounted.mount_memory("map", files).unwrap();
    Map::read(&mounted, "map")
}

#[test]
fn small_map() {
    let map = read(small()).unwrap();
    let info = &map.info;
    assert_eq!((&*info.name, &*info.description), ("Small", "For tests"));
    assert_eq!((info.width, info.height, &*info.theme), (4, 2, "winter"));
    assert_eq!(info.tags, ["1v1", "seafaring"]);
    assert_eq!(info.teams, [[vec![0], vec![1]]]);
    assert_eq!(info.addons.len(), 2);
    assert_eq!(info.addons[0].name, "rocks.wad");
    assert_eq!(info.players[0].name, "");
    assert_eq!(info.players[0].tribe.as_deref(), Some("empire"));
    assert_eq!(info.players[1].name, "Lutius");
    assert!(info.players[1].closeable && info.scenario && !info.multiplayer_scenario);
    assert_eq!(map.starting_positions, [Some((3, 1)), None]);
    assert_eq!(
        (map.port_spaces.as_slice(), map.waterway_max_length),
        ([(2, 0)].as_slice(), 5)
    );
    assert_eq!(map.objectives[0].text, "Just win");
    assert!(!map.objectives[0].visible);
    assert_eq!(
        map.allowed_buildings[1],
        [("empire_port".to_string(), false)]
    );
    assert_eq!(map.max_height_difference, 7);
    assert_eq!(map.heights, [0, 10, 60, 60, 0, 1, 2, 3]);
    assert_eq!(map.terrain_names, ["summer_meadow1", "summer_water"]);
    assert_eq!((map.terrains[3], map.terrains[4]), ([0, 0], [0, 1]));
    assert_eq!(map.resources.iter().flatten().count(), 1);
    let fish = map.resources[1].unwrap();
    assert_eq!((fish.amount, fish.at_first), (1, 10));
    assert_eq!(map.immovable_names, ["aspen_summer_old"]);
    assert_eq!(map.immovables[0].place, (1, 1));
    assert_eq!(
        (map.critter_names[0].as_str(), map.critters[0]),
        ("moose", (0, (3, 0)))
    );
    assert_eq!(map.scripts, ["scripting/init.lua"]);
    // Water is only below the lower row.
    assert_eq!(map.terrains_around((1, 1)), [0, 1, 0, 0, 0, 0]);
    assert_eq!(map.terrains_around((0, 0)), [0, 0, 0, 1, 1, 0]);
}

/// Every damaged file is an error or a map, never a panic.
#[test]
fn damaged_maps() {
    let good = small();
    let mut errors = 0;
    for (name, bytes) in &good {
        for at in 0..bytes.len() {
            for change in 0..5u8 {
                let mut bytes = bytes.clone();
                match change {
                    0 => bytes.truncate(at),
                    1 => bytes[at] = 0xff,
                    2 => bytes[at] = 0,
                    3 => bytes[at] ^= 1,
                    _ => bytes.insert(at, 0x80),
                }
                let mut files = good.clone();
                files.insert(name.clone(), bytes);
                errors += u32::from(read(files).is_err());
            }
        }
    }
    assert!(errors > 1000, "{errors}");
}

fn root() -> Option<PathBuf> {
    let root = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: WUSEL_DATA_WL is not set");
    }
    root
}

/// All folders and zip files `.wmf` that are there.
fn maps(folder: &std::path::Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "wmf") {
            out.push(path);
        } else if path.is_dir() {
            maps(&path, out);
        }
    }
}

#[test]
fn original_maps() {
    let Some(root) = root() else {
        return;
    };
    let mut paths = Vec::new();
    for folder in ["maps", "campaigns", "../test/maps"] {
        maps(&root.join(folder), &mut paths);
    }
    if paths.is_empty() {
        eprintln!("skipped: no maps");
        return;
    }
    paths.sort();
    let mut files = Files::new();
    files.mount("", &root).unwrap();
    let data = load(&files, &[], &Options::default()).unwrap();
    for path in &paths {
        let mut files = Files::new();
        files.mount("map", path).unwrap();
        let map = Map::read(&files, "map").unwrap_or_else(|e| panic!("{path:?}: {e}"));
        assert_eq!(map.info, Info::read(&files, "map").unwrap());
        // A campaign's map can bring its own units along.
        let own = path.strip_prefix(&root).ok().and_then(|p| p.to_str()).filter(|_| map.info.own_units);
        let own = own.map(|folder| {
            let mut files = Files::new();
            files.mount("", &root).unwrap();
            load(&files, &[], &Options { scenario: Some(folder), ..Options::default() }).unwrap_or_else(|e| panic!("{path:?}: {e}"))
        });
        let data = own.as_ref().unwrap_or(&data);
        let ids = map.ids(data).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let info = &map.info;
        println!(
            "{}: {}x{}, {} players, theme {}, {} terrains, {} immovables, {} critters, {} port spaces, {} scripts",
            info.name,
            info.width,
            info.height,
            info.players.len(),
            info.theme,
            ids.terrains.len(),
            map.immovables.len(),
            map.critters.len(),
            map.port_spaces.len(),
            map.scripts.len(),
        );
        // How many trees stand where they can live? That needs the names, the
        // terrains and the formula to be right.
        let mut chances = Vec::new();
        for tree in &map.immovables {
            let kind = &data.immovables[ids.immovables[usize::from(tree.kind)].index()];
            if let Some(affinity) = &kind.terrain_affinity {
                let around = map.terrains_around(tree.place);
                let around = around.map(|t| &data.terrains[ids.terrains[usize::from(t)].index()]);
                let chance = f64::from(probability_to_grow(affinity, around));
                chances.push(chance / f64::from(wusel_formats_wl::growth::PRECISION));
            }
        }
        let average = chances.iter().sum::<f64>() / chances.len().max(1) as f64;
        println!("  {} trees, average chance {average:.3}", chances.len());
    }
}

/// What a map tells is the same after writing it.
fn written(map: &Map, old: BTreeMap<String, Vec<u8>>) -> Map {
    let packed = zip(&map.write(&old).unwrap());
    let mut files = Files::new();
    files.mount_zip("map", packed.clone()).unwrap();
    let new = Map::read(&files, "map").unwrap();
    // Again from what was written: nothing moves.
    assert!(zip(&new.write(&files.all("map").unwrap()).unwrap()) == packed);
    new
}

#[test]
fn maps_are_written() {
    let mut map = read(small()).unwrap();
    let new = written(&map, small());
    map.info.origin.needs_game = Some("1.2".into());
    assert_eq!(new, map);
    // Without the old files only what no field holds is missing.
    let new = written(&map, BTreeMap::new());
    map.objectives.clear();
    map.allowed_buildings.clear();
    map.scripts.clear();
    map.info.scenario = false;
    assert_eq!(new, map);
}

#[test]
fn original_maps_are_written() {
    let Some(data) = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from) else {
        return;
    };
    let mut folders = vec![data.join("maps"), data.join("campaigns")];
    let mut count = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "wmf") {
                folders.extend(path.is_dir().then_some(path));
                continue;
            }
            let mut files = Files::new();
            files.mount("map", &path).unwrap();
            let mut map = Map::read(&files, "map").unwrap();
            let mut new = written(&map, files.all("map").unwrap());
            new.info.origin.needs_game = map.info.origin.needs_game.take();
            map.info.origin.needs_game = new.info.origin.needs_game.clone();
            assert!(new == map, "{}", path.display());
            count += 1;
        }
    }
    assert!(count > 0);
}
