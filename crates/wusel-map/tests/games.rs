// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the maps of the installed games. Set `WUSEL_DATA` (Settlers IV),
//! `WUSEL_DATA_S1`, `WUSEL_DATA_S2`, `WUSEL_DATA_S3` and `WUSEL_DATA_WL` to the
//! game folders. Of the many of Settlers III and IV some of every folder;
//! `WUSEL_DEEP=1`: all.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_formats::map::{MapFile, kind};
use wusel_formats_s3::map as s3;
use wusel_map::brush::{Brush, Random};
use wusel_map::check::{self, Severity};
use wusel_map::doc::{Document, Game, Layer, Resource};
use wusel_map::edit::Editor;
use wusel_map::formats::{self, Format};
use wusel_map::rings::{self, Grow};
use wusel_map::terrain::Table;
use wusel_map::tools::{Amount, Tool};
use wusel_map::{file, heights};

/// All maps below a game's folder, or nothing if it is not there.
fn maps(variable: &str, folders: &[&str], endings: &[&str]) -> Vec<PathBuf> {
    let Some(roots) = std::env::var_os(variable) else {
        eprintln!("skipped: {variable} is not set");
        return Vec::new();
    };
    // several folders are possible, as in `PATH`
    let roots = std::env::split_paths(&roots);
    let mut todo: Vec<PathBuf> = roots.flat_map(|r| folders.iter().map(move |f| r.join(f))).collect();
    let mut found = Vec::new();
    while let Some(folder) = todo.pop() {
        for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = e.path();
            let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase());
            // (maps of Widelands may be folders themselves)
            if path.is_dir() && ending.as_deref() != Some("wmf") {
                todo.push(path);
            } else if ending.is_some_and(|e| endings.contains(&e.as_str())) {
                found.push(path);
            }
        }
    }
    found.sort();
    assert!(!found.is_empty(), "no maps below {variable}");
    found
}

fn deep() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

/// Thirty or a few more, of all folders.
fn some(maps: Vec<PathBuf>) -> Vec<PathBuf> {
    let step = if deep() { 1 } else { (maps.len() / 30).max(1) };
    maps.into_iter().step_by(step).collect()
}

/// Runs `check` for all maps, four at a time, and reports what it complains
/// about.
fn all(maps: &[PathBuf], check: impl Fn(&Path) -> Result<(), String> + Sync) {
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(path) = maps.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = check(path) {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        wrong.lock().unwrap().push(format!("{name}: {e}"));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} of {} maps:\n{}", wrong.len(), maps.len(), wrong.join("\n"));
    eprintln!("{} maps", maps.len());
}

fn s4() -> Vec<PathBuf> {
    maps("WUSEL_DATA", &["Map"], &["map", "edm"])
}

fn s3_maps() -> Vec<PathBuf> {
    maps("WUSEL_DATA_S3", &["Map", "S3", "S3MCD", "S3QOTA"], &["map", "edm"])
}

fn s2() -> Vec<PathBuf> {
    maps("WUSEL_DATA_S2", &["DATA/MAPS", "DATA/MAPS2", "DATA/MAPS3", "DATA/MAPS4"], &["swd", "wld"])
}

fn widelands() -> Vec<PathBuf> {
    maps("WUSEL_DATA_WL", &["maps", "campaigns", "data/maps", "data/campaigns"], &["wmf"])
}

fn open(path: &Path) -> Result<Document, String> {
    formats::open(path).map_err(|e| e.to_string())
}

/// Through the own format and back.
fn own_format(path: &Path) -> Result<(), String> {
    let doc = open(path)?;
    let bytes = file::write(&doc);
    let again = formats::read(bytes.clone()).map_err(|e| e.to_string())?;
    if again != doc {
        return Err("changed in the own format".into());
    }
    // writing takes most of the time, so large maps do it only once
    if doc.size().0 <= 512 && file::write(&again) != bytes {
        return Err("the own format writes other bytes the second time".into());
    }
    Ok(())
}

#[test]
fn s4_own_format() {
    all(&some(s4()), own_format);
}

#[test]
fn s3_own_format() {
    all(&some(s3_maps()), own_format);
}

#[test]
fn s2_own_format() {
    all(&s2(), own_format);
}

#[test]
fn widelands_own_format() {
    all(&widelands(), own_format);
}

/// Everything a map of Widelands has comes back from the file, also what the
/// editor knows nothing about.
#[test]
fn widelands_export() {
    all(&widelands(), |path| {
        let doc = open(path)?;
        let bytes = formats::write(&doc, Format::Widelands).map_err(|e| e.to_string())?;
        let again = formats::read(bytes.clone()).map_err(|e| e.to_string())?;
        // the names of objects come in another order
        let named = |d: &Document| -> Vec<String> {
            let things = d.things().iter().map(|t| format!("{} {:?}", d.names().get(t.name), (t.kind, t.x, t.y, t.owner)));
            let mut all: Vec<String> = things.collect();
            all.sort();
            all.extend(d.full_layer(Layer::Object).iter().map(|&n| d.names().get(n).to_owned()));
            all
        };
        if named(&doc) != named(&again) {
            return Err("other objects".into());
        }
        let layer = |&l: &Layer| l != Layer::Object && doc.full_layer(l) != again.full_layer(l);
        if let Some(l) = Layer::ALL.into_iter().find(|l| layer(l)) {
            return Err(format!("layer {l:?}"));
        }
        if doc.info() != again.info() {
            return Err(format!("{:?}\n{:?}", doc.info(), again.info()));
        }
        // these three have what the editor changes
        let files = |d: &Document| -> Vec<Vec<u8>> {
            let all = d.original().parts.iter().filter_map(|p| p.data.clone());
            all.filter(|f| !["elemental\0", "version\0", "player_names\0"].iter().any(|n| f.starts_with(n.as_bytes()))).collect()
        };
        if !files(&doc).iter().all(|f| files(&again).contains(f)) {
            return Err("a file is missing".into());
        }
        if formats::write(&again, Format::Widelands).map_err(|e| e.to_string())? != bytes {
            return Err("other bytes the second time".into());
        }
        // and the game reads the same from both
        let mut files = wusel_formats_wl::Files::new();
        let ok = files.mount("old", path).and_then(|()| files.mount_zip("new", bytes));
        ok.map_err(|e| e.to_string())?;
        let read = |f: &str| wusel_formats_wl::map::Map::read(&files, f).map_err(|e| e.to_string());
        same_land(&read("old")?, &read("new")?)
    });
}

/// The numbers of the names may differ.
fn same_land(a: &wusel_formats_wl::map::Map, b: &wusel_formats_wl::map::Map) -> Result<(), String> {
    use wusel_formats_wl::map::Map;
    let terrains = |m: &Map| -> Vec<[String; 2]> {
        m.terrains.iter().map(|t| t.map(|n| m.terrain_names[usize::from(n)].clone())).collect()
    };
    let resources = |m: &Map| -> Vec<Option<(String, u32)>> {
        let name = |n: u16| m.resource_names[usize::from(n)].clone();
        m.resources.iter().map(|d| d.as_ref().map(|d| (name(d.resource), d.amount))).collect()
    };
    let immovables = |m: &Map| {
        let name = |n: u16| m.immovable_names[usize::from(n)].clone();
        let mut all: Vec<_> = m.immovables.iter().map(|i| (i.place, name(i.kind), i.owner)).collect();
        all.sort();
        all
    };
    let critters = |m: &Map| {
        let mut all: Vec<_> = m.critters.iter().map(|c| (c.1, m.critter_names[usize::from(c.0)].clone())).collect();
        all.sort();
        all
    };
    let sorted = |places: &[(u16, u16)]| {
        let mut all = places.to_vec();
        all.sort();
        all
    };
    let checks = [
        ("heights", a.heights == b.heights),
        ("terrains", terrains(a) == terrains(b)),
        ("resources", resources(a) == resources(b)),
        ("immovables", immovables(a) == immovables(b)),
        ("critters", critters(a) == critters(b)),
        ("starts", a.starting_positions == b.starting_positions),
        ("ports", sorted(&a.port_spaces) == sorted(&b.port_spaces)),
        ("valuable places", sorted(&a.valuable_places) == sorted(&b.valuable_places)),
        ("slopes", a.max_height_difference == b.max_height_difference),
        ("waterways", a.waterway_max_length == b.waterway_max_length),
    ];
    // which version of the game can read it depends on how it is written
    let info = |m: &Map| {
        let mut i = m.info.clone();
        i.origin.needs_game = None;
        format!("{i:#?}")
    };
    let (one, two) = (info(a), info(b));
    if one != two {
        let other: Vec<_> = one.lines().zip(two.lines()).filter(|(a, b)| a != b).take(4).collect();
        return Err(format!("other info: {other:?}"));
    }
    match checks.iter().find(|c| !c.1) {
        Some(c) => Err(format!("other {}", c.0)),
        None => Ok(()),
    }
}

/// First difference of two layers or other parts of a map.
fn difference(a: &Document, b: &Document) -> Option<String> {
    let layer = Layer::ALL.into_iter().find(|&l| a.full_layer(l) != b.full_layer(l));
    if let Some(l) = layer {
        return Some(format!("layer {l:?}"));
    }
    (a.info() != b.info()).then(|| format!("{:?}\n{:?}", a.info(), b.info()))
}

/// Some files have old memory behind the end of a text.
fn blank_after_end(field: &mut [u8]) {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    field[end..].fill(0);
}

#[test]
fn s4_export() {
    all(&some(s4()), |path| {
        let doc = open(path)?;
        let lost = formats::losses(&doc, Format::S4);
        if !lost.is_empty() {
            return Err(format!("lost: {lost:?}"));
        }
        let quick = formats::for_playing(&doc).and_then(formats::read).map_err(|e| e.to_string())?;
        if quick.info() != doc.info() || quick.things() != doc.things() {
            return Err("other when played".into());
        }
        let bytes = formats::write(&doc, Format::S4).map_err(|e| e.to_string())?;
        let again = formats::read(bytes.clone()).map_err(|e| e.to_string())?;
        if let Some(d) = difference(&doc, &again) {
            return Err(d);
        }
        if again != doc {
            return Err("not the same document".into());
        }
        // and every part of the file has the bytes it had
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let old = MapFile::parse(data).map_err(|e| e.to_string())?;
        let new = MapFile::parse(bytes).map_err(|e| e.to_string())?;
        if old.chunks.len() != new.chunks.len() {
            return Err(format!("{} parts, were {}", new.chunks.len(), old.chunks.len()));
        }
        let mut other = Vec::new();
        for (a, b) in old.chunks.iter().zip(&new.chunks) {
            let (mut x, y) = (old.unpack(a).unwrap_or_default(), new.unpack(b).unwrap_or_default());
            if a.kind == kind::PLAYERS {
                x.chunks_exact_mut(45).for_each(|p| blank_after_end(&mut p[12..]));
            }
            if a.kind == kind::TEAMS {
                blank_after_end(&mut x[..33]);
            }
            if (a.kind, a.subtype, a.param) != (b.kind, b.subtype, b.param) {
                other.push(format!("{}/{}/{} is {}/{}/{}", a.kind, a.subtype, a.param, b.kind, b.subtype, b.param));
            }
            if x != y {
                let at = x.iter().zip(&y).position(|(a, b)| a != b).unwrap_or(x.len().min(y.len()));
                other.push(format!("{} ({} and {} bytes) at {at}", a.kind, x.len(), y.len()));
            }
        }
        if other.is_empty() { Ok(()) } else { Err(other.join("; ")) }
    });
}

#[test]
fn s3_export() {
    all(&some(s3_maps()), |path| {
        let doc = open(path)?;
        let lost = formats::losses(&doc, Format::S3);
        if !lost.is_empty() {
            return Err(format!("lost: {lost:?}"));
        }
        let quick = formats::for_playing(&doc).and_then(formats::read).map_err(|e| e.to_string())?;
        if quick.info() != doc.info() || quick.things() != doc.things() {
            return Err("other when played".into());
        }
        let bytes = formats::write(&doc, Format::S3).map_err(|e| e.to_string())?;
        let again = formats::read(bytes.clone()).map_err(|e| e.to_string())?;
        if let Some(d) = difference(&doc, &again) {
            return Err(d);
        }
        if again != doc {
            return Err("not the same document".into());
        }
        // and every part of the file has the bytes it had
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let old = s3::MapFile::parse(data).map_err(|e| e.to_string())?;
        let new = s3::MapFile::parse(bytes).map_err(|e| e.to_string())?;
        if !new.checksum_ok || old.version != new.version {
            return Err("wrong checksum or version".into());
        }
        let kinds = |m: &s3::MapFile| m.parts.iter().map(|p| (p.kind, p.number)).collect::<Vec<_>>();
        if kinds(&old) != kinds(&new) {
            return Err(format!("parts {:?}, were {:?}", kinds(&new), kinds(&old)));
        }
        let mut other = Vec::new();
        for (a, b) in old.parts.iter().zip(&new.parts) {
            let (mut x, y) = (old.part_data(a), new.part_data(b));
            match a.kind {
                s3::part::PLAYERS => x.chunks_exact_mut(45).for_each(|p| blank_after_end(&mut p[12..])),
                s3::part::TEAMS => blank_after_end(&mut x[..33]),
                _ => {}
            }
            if x != y {
                let at = x.iter().zip(&y).position(|(a, b)| a != b).unwrap_or(x.len().min(y.len()));
                other.push(format!("{} ({} and {} bytes) at {at}", a.kind, x.len(), y.len()));
            }
        }
        if other.is_empty() { Ok(()) } else { Err(other.join("; ")) }
    });
}

#[test]
fn s2_export() {
    all(&s2(), |path| {
        let doc = open(path)?;
        let lost = formats::losses(&doc, Format::S2);
        if !lost.is_empty() {
            return Err(format!("lost: {lost:?}"));
        }
        let bytes = formats::write(&doc, Format::S2).map_err(|e| e.to_string())?;
        let again = formats::read(bytes.clone()).map_err(|e| e.to_string())?;
        if let Some(d) = difference(&doc, &again) {
            return Err(d);
        }
        if again != doc {
            return Err("not the same document".into());
        }
        // The file has the same bytes, but for those without a meaning.
        let old = unused_blanked(std::fs::read(path).map_err(|e| e.to_string())?, doc.size());
        let new = unused_blanked(bytes, doc.size());
        let differ: Vec<usize> = (0..old.len().min(new.len())).filter(|&i| old[i] != new[i]).collect();
        if differ.is_empty() && old.len() == new.len() {
            return Ok(());
        }
        Err(format!("{} and {} bytes, other at {:?}", old.len(), new.len(), &differ[..differ.len().min(9)]))
    });
}

fn unused_blanked(mut map: Vec<u8>, (w, h): (u16, u16)) -> Vec<u8> {
    let u16_at = |map: &[u8], i: usize| u16::from_le_bytes([map[i], map[i + 1]]);
    // A title of 20 bytes: some files have its end behind it, others not.
    if map[31] == 0 {
        map[30] = 0;
    }
    blank_after_end(&mut map[10..34]);
    blank_after_end(&mut map[36..56]);
    // players that do not exist have no place
    for p in (0..7).map(|p| 56 + 2 * p) {
        if u16_at(&map, p) == 0xFFFF {
            map[p + 14..p + 16].fill(0xFF);
        }
    }
    // records of areas that are not in use
    map[92..92 + 250 * 9].chunks_exact_mut(9).filter(|r| r[0] == 0).for_each(|r| r.fill(0));
    // One file has two bytes too many before the size of the map, and lacks
    // the first two heights.
    let end_of_head = 92 + 250 * 9;
    if u16_at(&map, end_of_head) == 0 {
        map.drain(end_of_head..end_of_head + 2);
        let heights = end_of_head + 10 + 16;
        map.splice(heights..heights, [map[heights]; 2]);
    }
    // animals outside of the map
    let animals = end_of_head + 10 + 14 * (16 + w as usize * h as usize);
    let list = map.split_off(animals);
    for a in list.chunks(5) {
        if a.len() < 5 || (u16_at(a, 1) < w && u16_at(a, 3) < h) {
            map.extend(a);
        }
    }
    map
}

/// Shipped maps that do have errors: a computer in the first place, and
/// missions with more players than headquarters, or one on a slope.
const WITH_ERRORS: [&str; 4] = ["Central", "MISS200", "MISS201", "MISS206"];

fn no_errors(path: &Path) -> Result<(), String> {
    let doc = open(path)?;
    let problems = check::check(&doc);
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if check::is_playable(&problems) == WITH_ERRORS.contains(&name.as_str()) {
        let list: Vec<String> = problems.iter().filter(|p| p.severity == Severity::Error).map(|p| p.to_string()).collect();
        return Err(format!("errors: {}", list.join("; ")));
    }
    Ok(())
}

#[test]
fn s4_no_errors() {
    all(&some(s4()), no_errors);
}

#[test]
fn s3_no_errors() {
    all(&some(s3_maps()), no_errors);
}

#[test]
fn s2_no_errors() {
    all(&s2(), no_errors);
}

#[test]
fn widelands_no_errors() {
    all(&widelands(), no_errors);
}

/// Strokes on a shipped map leave no new faults, and undo brings back the
/// very same map.
fn edited(path: &Path) -> Result<(), String> {
    let doc = open(path)?;
    let ground = doc.ground();
    let mut random = Random::new(doc.cells() as u64);
    let mut e = Editor::new(doc.clone());
    let grid = *e.grid();
    let table = Table::of(ground);
    let misfits = |d: &Document| table.map_or(Vec::new(), |t| rings::misfits(&grid, t, &d.full_layer(Layer::Ground)));
    let (odd, steep) = (misfits(&doc), heights::too_steep(&doc));
    let object = format!("{}:{}", ground.prefix(), match ground {
        Game::S2 => "tree_1.0",
        Game::Widelands => "aspen_summer_sapling",
        _ => "tree_1",
    });
    for n in 0..60 {
        let terrain = match table {
            Some(t) => t.terrains[random.below(t.terrains.len() as u32) as usize].id,
            None => random.below(16) as u16,
        };
        let tool = match n % 6 {
            0..=2 => Tool::Ground { mix: vec![(terrain, 1)], grow: Grow::Auto },
            3 => Tool::Raise(random.below(30) as i32 - 10),
            4 => Tool::Objects { mix: vec![(object.clone(), 1)], spacing: 1, fitting: true, replace: false },
            _ => Tool::Resource(Some(Resource::Coal), Amount::Set(5)),
        };
        let from = random.below(grid.len() as u32) as usize;
        let near = grid.around(from, 12);
        let to = near[random.below(near.len() as u32) as usize];
        e.stroke(&tool, &Brush::round(random.below(8) as u16), from, to, n).map_err(|e| e.to_string())?;
    }
    if misfits(e.doc()).iter().any(|i| odd.binary_search(i).is_err()) {
        return Err("terrains that do not fit".into());
    }
    if heights::too_steep(e.doc()).iter().any(|i| steep.binary_search(i).is_err()) {
        return Err("steep".into());
    }
    while e.undo() {}
    // names that came into use stay in the table, so compare what is seen
    if let Some(d) = difference(&doc, e.doc()) {
        return Err(format!("not undone: {d}"));
    }
    let format = Format::for_game(ground).unwrap();
    if formats::write(e.doc(), format).ok() != formats::write(&doc, format).ok() {
        return Err("another file after undo".into());
    }
    Ok(())
}

#[test]
fn edited_s4() {
    all(&small(s4(), 40), edited);
}

#[test]
fn edited_s3() {
    all(&small(s3_maps(), 40), edited);
}

#[test]
fn edited_widelands() {
    all(&widelands(), edited);
}

#[test]
fn edited_s2() {
    all(&small(s2(), 49), edited);
}

/// Broken copies of a file may be refused, but nothing may panic, neither
/// when reading nor with what was read.
fn damaged(path: &Path) -> Result<(), String> {
    let good = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut random = Random::new(good.len() as u64);
    for n in 0..6 {
        let mut data = good.clone();
        match n {
            0 => data.truncate(random.below(good.len() as u32) as usize),
            _ => {
                // the first bytes hold the sizes and offsets
                let end = if n % 2 == 0 { data.len() } else { data.len().min(3000) };
                for _ in 0..1 + random.below(8) {
                    data[random.below(end as u32) as usize] = random.next() as u8;
                }
            }
        }
        if let Ok(doc) = formats::read(data) {
            let again = formats::read(file::write(&doc)).map_err(|e| format!("own format: {e}"))?;
            if again != doc {
                return Err("changed in the own format".into());
            }
            check::check(&doc);
            for f in [Format::S4, Format::S2, Format::S3] {
                formats::losses(&doc, f);
                let _ = formats::write(&doc, f);
            }
        }
    }
    Ok(())
}

/// The smaller maps are enough here, and a third of so many, but with `WUSEL_DEEP=1`.
fn small(mut maps: Vec<PathBuf>, count: usize) -> Vec<PathBuf> {
    maps.sort_by_key(|p| std::fs::metadata(p).map_or(0, |m| m.len()));
    maps.truncate(if deep() { count } else { count / 3 });
    maps
}

#[test]
fn damaged_s4() {
    all(&small(s4(), 60), damaged);
}

#[test]
fn damaged_s3() {
    all(&small(s3_maps(), 60), damaged);
}

#[test]
fn damaged_widelands() {
    all(&small(widelands().into_iter().filter(|p| p.is_file()).collect(), 6), damaged);
}

#[test]
fn damaged_s2() {
    all(&small(s2(), 40), damaged);
}
