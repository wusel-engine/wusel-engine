//! Reads all files of a real installation, named by `WUSEL_DATA_S3`. Without
//! that variable (or folder) these tests do nothing.
//!
//! Every file that cannot be read makes a test fail, except the ones listed
//! in the constants below; those must fail in the expected way.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use wusel_formats_s3::{
    DATA_VARIABLE, Error,
    contents::{self, *},
    gfx::{DatFile, Language, file_number},
    graphics::Graphics,
    map::{MapFile, MapVersion, types},
    sound::SoundFile,
};

/// The History Edition's `Siedler3_18` is a Windows program library with the
/// wrong name; other editions do not have the file.
const NOT_GRAPHICS: &[u8] = &[18];

fn data() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os(DATA_VARIABLE)?);
    if folder.is_dir() {
        return Some(folder);
    }
    eprintln!("skipped: {DATA_VARIABLE} is not a folder");
    None
}

/// Entry of a folder in any spelling.
fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut entries = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()));
    entries.find(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
    })
}

/// All files with an ending below a folder.
fn files(folder: &Path, ending: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.filter_map(|e| Some(e.ok()?.path())) {
        if path.is_dir() {
            files(&path, ending, out);
        } else if path.to_string_lossy().to_lowercase().ends_with(ending) {
            out.push(path);
        }
    }
    out.sort();
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Decodes every picture of every third graphics file. Split into three tests
/// so that they run side by side.
fn graphics(part: usize) {
    let Some(folder) = data().and_then(|d| entry(&d, "GFX")) else {
        return;
    };
    let mut paths = Vec::new();
    files(&folder, ".dat", &mut paths);
    assert!(!paths.is_empty());
    let (mut failed, mut read, mut pictures, mut texts) = (Vec::new(), 0, 0, 0);
    // the large files are neighbours in the list
    for path in paths.iter().skip(part).step_by(3) {
        let file = match DatFile::open(path) {
            Ok(file) => file,
            Err(e) => {
                println!("cannot read {}: {e}", name(path));
                let known = file_number(path).is_some_and(|n| NOT_GRAPHICS.contains(&n))
                    && std::fs::read(path).unwrap().starts_with(b"MZ");
                if !known {
                    failed.push(format!("{}: {e}", name(path)));
                }
                continue;
            }
        };
        read += 1;
        let mut check = |what: String, result: Result<usize, Error>| match result {
            Ok(n) => pictures += n,
            Err(e) => failed.push(format!("{} {what}: {e}", name(path))),
        };
        for s in 0..file.settler_count() {
            check(
                format!("settler sequence {s}"),
                file.sequence(s).map(|p| p.len()),
            );
        }
        for language in Language::ALL {
            for i in 0..file.text_count() {
                let text = file.text(language, i).map(|_| 0);
                texts += text.is_ok() as usize;
                check(format!("{language:?} text {i}"), text);
            }
        }
        for i in 0..file.landscape_count() {
            check(format!("landscape {i}"), file.landscape(i).map(|_| 1));
        }
        for i in 0..file.gui_count() {
            check(format!("interface {i}"), file.gui(i).map(|_| 1));
        }
    }
    println!("{read} graphics files read, {pictures} pictures, {texts} texts");
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

#[test]
fn graphics_files_1() {
    graphics(0);
}

#[test]
fn graphics_files_2() {
    graphics(1);
}

#[test]
fn graphics_files_3() {
    graphics(2);
}

/// Graphics made by players stand in for the game's own, file by file.
#[test]
fn graphics_of_a_pack() {
    let Some(folder) = data().and_then(|d| entry(&d, "GFX")) else {
        return;
    };
    let own = Graphics::open(&folder).unwrap();
    // two files with different contents
    let readable = |n: &u8| own.file(*n).is_ok_and(|f| f.settler_count() > 0);
    let all: Vec<u8> = own.numbers().into_iter().filter(readable).collect();
    let count = |g: &Graphics, n: u8| {
        let f = g.file(n).unwrap();
        (f.settler_count(), f.gui_count(), f.landscape_count())
    };
    let a = all[0];
    let b = *all.iter().find(|n| count(&own, **n) != count(&own, a)).unwrap();
    let c = *all.iter().find(|n| ![a, b].contains(n)).unwrap();
    let pack = std::env::temp_dir().join(format!("wusel-pack-s3-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&pack);
    std::fs::create_dir_all(&pack).unwrap();
    // b's pictures under the name of a, one that is damaged, one the game has nothing for
    std::fs::copy(own.path(b).unwrap(), pack.join(name(own.path(a).unwrap()))).unwrap();
    std::fs::write(pack.join(name(own.path(c).unwrap())), b"nothing").unwrap();
    std::fs::copy(own.path(b).unwrap(), pack.join("Siedler3_99.f8007e01f.dat")).unwrap();
    let with = Graphics::open(&folder).unwrap().with_pack(&pack);
    assert_eq!(count(&with, a), count(&own, b));
    assert_eq!(count(&with, b), count(&own, b));
    assert_eq!(count(&with, c), count(&own, c));
    assert_eq!(with.numbers(), own.numbers());
    std::fs::remove_dir_all(&pack).unwrap();
}

#[test]
fn sound_files() {
    let Some(folder) = data().and_then(|d| entry(&d, "SND")) else {
        return;
    };
    let mut paths = Vec::new();
    files(&folder, ".dat", &mut paths);
    assert!(!paths.is_empty());
    let mut failed = Vec::new();
    for path in &paths {
        let file = match SoundFile::open(path) {
            Ok(file) => file,
            Err(e) => {
                failed.push(format!("{}: {e}", name(path)));
                continue;
            }
        };
        let mut count = 0;
        for sound in 0..file.len() {
            for variant in 0..file.variants(sound) {
                match file.sound(sound, variant) {
                    Ok(s) if s.samples.is_empty() || s.rate == 0 => {
                        failed.push(format!("{} sound {sound}: empty", name(path)));
                    }
                    Ok(_) => count += 1,
                    Err(e) => failed.push(format!("{} sound {sound}: {e}", name(path))),
                }
            }
        }
        println!("{}: {} sounds, {count} recordings", name(path), file.len());
        if name(path).eq_ignore_ascii_case(sounds::FILE_NAME) {
            for (number, what) in sounds::SOUNDS {
                if file.variants(*number as usize) == 0 {
                    failed.push(format!("no sound {number} ({what})"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Problems of one map; also notes numbers without a meaning.
fn check_map(
    path: &Path,
    unknown: &mut BTreeMap<String, usize>,
    without_goal: &mut Vec<String>,
) -> Result<Vec<String>, Error> {
    let map = MapFile::open(path)?;
    let mut problems = Vec::new();
    let mut require = |ok: bool, what: &str| {
        if !ok {
            problems.push(what.to_owned());
        }
    };
    let mut note = |known: bool, what: &str, number: u8| {
        if !known {
            *unknown.entry(format!("{what} {number}")).or_default() += 1;
        }
    };
    require(map.checksum_ok, "wrong checksum");
    let info = map.info()?;
    let players = map.players()?;
    let area = map.area()?;
    require(area.size == map.size()?, "sizes differ");
    require(!players.is_empty(), "no players");
    // the map editor's own files have no preview
    let editor = name(path).to_lowercase().ends_with(".edm");
    let preview = map.preview()?.is_some_and(|p| !p.is_empty());
    require(editor || preview, "no preview");
    let inside = |x: u32, y: u32| x < area.size && y < area.size;
    require(
        players.iter().all(|p| inside(p.start_x, p.start_y)),
        "start outside",
    );
    let amazon = players.iter().any(|p| p.people == Some(People::Amazon));
    require(
        !amazon || map.version == MapVersion::Amazons,
        "Amazons in an old map",
    );
    for t in &area.tiles {
        note(t.landscape_type().is_some(), "ground", t.landscape);
        note(
            t.object == 0 || types::map_object(t.object).is_some(),
            "object",
            t.object,
        );
        let resource = types::Resource::from_map_id(t.resource);
        note(
            t.resource_amount == 0 || resource.is_some(),
            "resource",
            t.resource,
        );
    }
    for b in map.buildings()? {
        require(inside(b.x as u32, b.y as u32), "building outside");
        note(types::building(b.kind).is_some(), "building", b.kind);
    }
    for s in map.settlers()? {
        require(inside(s.x as u32, s.y as u32), "settler outside");
        note(types::settler(s.kind).is_some(), "settler", s.kind);
    }
    for s in map.stacks()? {
        require(inside(s.x as u32, s.y as u32), "goods outside");
        note(types::good(s.kind).is_some(), "good", s.kind);
    }
    let conditions = map.win_conditions()?;
    if info.single_player {
        without_goal.extend(conditions.is_none().then(|| name(path)));
        for (kind, _) in conditions.and_then(|c| c.produce).unwrap_or_default() {
            require(types::good(kind).is_some(), "unknown good to produce");
        }
    }
    let _ = (map.quest_text(), map.quest_tip());
    Ok(problems)
}

#[test]
fn maps() {
    let Some(folder) = data() else { return };
    let mut paths = Vec::new();
    for part in ["Map", "S3", "S3MCD", "S3QOTA", "S3EDITOR"] {
        if let Some(folder) = entry(&folder, part) {
            files(&folder, ".map", &mut paths);
            files(&folder, ".edm", &mut paths);
        }
    }
    let unique: BTreeSet<_> = paths.into_iter().collect();
    assert!(!unique.is_empty());
    let mut unknown = BTreeMap::new();
    let mut without_goal = Vec::new();
    let mut failed = Vec::new();
    for path in &unique {
        match check_map(path, &mut unknown, &mut without_goal) {
            Ok(problems) => {
                failed.extend(problems.iter().map(|p| format!("{}: {p}", name(path))));
            }
            Err(e) => failed.push(format!("{}: {e}", name(path))),
        }
    }
    println!("{} maps", unique.len());
    println!("missions without win conditions: {without_goal:?}");
    println!("numbers without a meaning (and how often): {unknown:?}");
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// Everything the tables name must be in the files.
#[test]
fn tables_fit_the_files() {
    let Some(folder) = data().and_then(|d| entry(&d, "GFX")) else {
        return;
    };
    let graphics = Graphics::open(&folder).unwrap();
    let mut wanted: Vec<(String, PictureRef)> = Vec::new();
    for b in BUILDINGS {
        let label = format!("{:?} {:?}", b.people, b.building);
        let all = b.finished.iter().chain(b.skeleton);
        wanted.extend(all.map(|&p| (label.clone(), p)));
        wanted.extend((0..3).map(|s| (format!("{label} icon"), b.icon.sized(s))));
    }
    for &good in Good::ALL {
        wanted.extend((1..=8).filter_map(|n| Some((format!("{good:?} stack"), good.stack(n)?))));
        wanted
            .extend((0..3).filter_map(|s| Some((format!("{good:?} icon"), good.icon()?.sized(s)))));
    }
    for &people in People::ALL {
        for &settler in Settler::ALL {
            let label = format!("{people:?} {settler:?}");
            wanted.extend(ui::settler_icon(people, settler).map(|p| (label.clone(), p)));
            if let Some(button) = ui::ship_icon(people, settler) {
                wanted.push((label.clone(), button.normal));
                wanted.push((label.clone(), button.active));
            }
            for right in [false, true] {
                let p = ui::garrison(people, settler, right);
                wanted.extend(p.map(|p| (format!("{label} garrison"), p)));
            }
        }
        for (file, sequence) in [
            contents::mill_sequence(people),
            contents::manna_bowl_sequence(people),
            contents::molten_metal_sequence(people, true),
            contents::molten_metal_sequence(people, false),
        ] {
            wanted.push((
                format!("{people:?} extra"),
                PictureRef::settler(file, sequence, 0),
            ));
        }
    }
    wanted.extend(ui::SPELLS.iter().map(|s| (s.name.to_owned(), s.icon)));
    for &l in Landscape::ALL {
        wanted.push((format!("{l:?}"), PictureRef::landscape(l.texture())));
    }
    let mut failed = Vec::new();
    for (label, picture) in &wanted {
        match graphics.picture(*picture) {
            Ok(p) if p.picture.is_empty() => failed.push(format!("{label} {picture:?}: empty")),
            Ok(_) => {}
            Err(e) => failed.push(format!("{label} {picture:?}: {e}")),
        }
    }
    println!("{} pictures named by the tables", wanted.len());

    // JSettlers itself names animations that are not there, and then shows
    // the Romans' picture
    let animations = settlers::all_animations();
    let missing: Vec<_> = animations
        .iter()
        .filter(|a| graphics.picture(a.at(0.0)).is_err() || graphics.picture(a.at(1.0)).is_err())
        .collect();
    let mut sequences: Vec<_> = missing.iter().map(|a| (a.file, a.sequence)).collect();
    sequences.dedup();
    println!(
        "{} of {} animations missing, in (file, sequence) {sequences:?}",
        missing.len(),
        animations.len()
    );
    let landscape = graphics.file(landscape::FILE).unwrap();
    assert_eq!(landscape.landscape_count(), landscape::ATLAS_CELLS.len());
    let atlas = landscape::atlas(&landscape).unwrap();
    assert_eq!(atlas.width, landscape::ATLAS_SIZE);
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        failed.join("\n")
    );
}
