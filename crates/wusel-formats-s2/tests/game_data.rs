// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the real game. `WUSEL_DATA_S2` names the folder of an installation,
//! or several of them separated like in `PATH`; without it these tests do
//! nothing. `cargo test --test game_data -- --nocapture` shows the counts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use wusel_formats_s2::{
    Archive, Item, Map, Palette, Picture, Result,
    bob::{Bob, Direction, STEPS},
    content::{self, Building, Good, Job, MapPicture, Nation, Sprite},
    lbm::Lbm,
    map::{Layer, Object},
    resolve,
    script::Script,
    shade::ShadeTable,
    sound::Sound,
    terrain::{Landscape, Textures},
    text,
};

/// Files with a wanted extension in formats nobody has described. They count
/// as "not read" in the output; every other failure fails the test.
const NOT_READABLE: [(&str, &str); 8] = [
    ("DRIVERS/AILDRVR.LST", "list of DOS sound drivers, not an archive"),
    ("DATA/REMAP.DAT", "unknown colour table"),
    ("DATA/MASKS/MASKS000.DAT", "unknown format"),
    ("DATA/ANIMDAT/ROM_ANIM.DAT", "unknown animation table"),
    ("SAVE/LAST.DAT", "state of the game program"),
    ("SAVE/RES.DAT", "state of the game program"),
    ("SAVE/MISSION.DAT", "progress of a player"),
    ("DATA/TXT/MISS200.WLD", "one edition has a damaged map between the texts"),
];

fn roots() -> Vec<PathBuf> {
    let Some(var) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    let is_game = |p: &PathBuf| {
        let there = p.is_dir();
        if !there {
            eprintln!("skipped: no such folder: {}", p.display());
        }
        there
    };
    std::env::split_paths(&var).filter(is_game).collect()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if e.file_type().unwrap().is_dir() {
            // the installer's own things
            if !path.ends_with("__support") {
                walk(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

fn relative(root: &Path, path: &Path) -> String {
    let p = path.strip_prefix(root).unwrap().to_string_lossy();
    p.replace('\\', "/").to_ascii_uppercase()
}

/// Reads all files with these extensions and reports every failure.
fn read_all(extensions: &[&str], read: fn(&Path, &str) -> Result<()>) {
    for (n, root) in roots().iter().enumerate() {
        let mut files = Vec::new();
        walk(root, &mut files);
        files.sort();
        let mut counts = BTreeMap::<String, (usize, usize)>::new();
        let mut failed = Vec::new();
        for path in files {
            let name = relative(root, &path);
            let Some((_, ext)) = name.rsplit_once('.') else { continue };
            if !extensions.contains(&ext) {
                continue;
            }
            let count = counts.entry(ext.to_owned()).or_default();
            count.1 += 1;
            let known = NOT_READABLE.iter().find(|k| k.0 == name);
            match (read(&path, &name), known) {
                (Ok(()), None) => count.0 += 1,
                (Err(e), Some(k)) => eprintln!("folder {n}: not read: {name}: {} ({e})", k.1),
                (Ok(()), Some(_)) => failed.push(format!("{name}: was not expected to be readable")),
                (Err(e), None) => failed.push(format!("{name}: {e}")),
            }
        }
        for (ext, (good, all)) in counts {
            eprintln!("folder {n}: {ext}: {good} of {all} read");
        }
        assert!(failed.is_empty(), "folder {n}:\n{}", failed.join("\n"));
    }
}

#[test]
fn archives() {
    read_all(&["LST", "DAT", "IDX", "BOB", "FNT"], |path, name| {
        if name.ends_with(".DAT") && !path.with_extension("IDX").exists() {
            // without an index: light tables and texts
            if name.starts_with("DATA/TEXTURES/GOU") {
                return ShadeTable::open(path).map(drop);
            }
            if name.starts_with("LOCA/") {
                return text::open(path).map(drop);
            }
            if name.starts_with("DATA/SOUNDDAT/SNG/") {
                // the music of the first editions, as it is in the archives
                return Sound::open(path).map(drop);
            }
        }
        let archive = Archive::open(path)?;
        assert!(archive.entries.iter().any(|e| e.item.is_some()), "{name} is empty");
        Ok(())
    });
}

#[test]
fn pictures_and_palettes() {
    read_all(&["LBM", "BBM", "ACT"], |path, name| {
        if name.ends_with(".LBM") {
            let lbm = Lbm::open(path)?;
            let size = lbm.picture.width as usize * lbm.picture.height as usize;
            assert_eq!(lbm.picture.pixels.len(), size);
            Ok(())
        } else {
            Palette::open(path).map(drop)
        }
    });
}

#[test]
fn maps() {
    read_all(&["SWD", "WLD"], |path, name| {
        let m = Map::open(path)?;
        m.landscape()?;
        let nodes = m.header.width as usize * m.header.height as usize;
        assert_eq!(m.layer(Layer::Height).map(<[u8]>::len), Some(nodes), "{name}");
        Ok(())
    });
}

#[test]
fn scripts_and_texts() {
    read_all(&["RTX", "ENG", "GER"], |path, name| {
        if !name.ends_with(".RTX") {
            return text::open(path).map(drop);
        }
        let script = Script::open(path)?;
        assert!(!script.commands.is_empty(), "{name} is empty");
        Ok(())
    });
}

#[test]
fn sounds() {
    read_all(&["WAV", "MID", "XMI"], |path, _| {
        if let Sound::XMidi(x) = Sound::open(path)? {
            for t in 0..x.tracks.len() {
                x.to_midi(t)?;
            }
        }
        Ok(())
    });
    for root in roots() {
        let path = resolve(&root, content::SOUND_ARCHIVE);
        if !path.exists() {
            continue; // only in the Gold Edition
        }
        let archive = Archive::open(&path).unwrap();
        const GAPS: [usize; 10] = [60, 63, 71, 73, 75, 79, 80, 83, 97, 106];
        for i in 51..=114 {
            assert_eq!(archive.sound(i).is_none(), GAPS.contains(&i), "sound {i}");
        }
        for item in archive.entries.iter().filter_map(|e| e.item.as_ref()) {
            if let Item::Sound(Sound::XMidi(x)) = item {
                let bytes = x.to_midi(0).unwrap().to_bytes();
                assert!(matches!(Sound::parse(&bytes), Ok(Sound::Midi(_))));
            }
        }
    }
}

fn open(root: &Path, file: &str) -> Archive {
    Archive::open(&resolve(root, file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

struct Check<'a> {
    archive: &'a Archive,
    file: &'a str,
    missing: Vec<String>,
}

impl Check<'_> {
    fn picture(&mut self, what: &str, n: usize) -> Option<&Picture> {
        let p = self.archive.picture(n);
        if p.is_none() {
            self.missing.push(format!("{} {n}: {what}", self.file));
        }
        p
    }

    fn sprite(&mut self, what: &str, s: Sprite) {
        self.picture(what, s.picture);
        if let Some(n) = s.shadow {
            self.picture(&format!("{what} (shadow)"), n);
        }
    }
}

fn check(root: &Path, file: &str, f: impl Fn(&mut Check)) -> Vec<String> {
    let archive = open(root, file);
    let mut c = Check { archive: &archive, file, missing: Vec::new() };
    f(&mut c);
    c.missing
}

/// Everything in `content` is where it says.
#[test]
fn content_of_nations() {
    for root in roots() {
        let mut missing = Vec::new();
        for nation in Nation::ALL {
            for winter in [false, true] {
                missing.extend(check(&root, nation.file(winter), |c| {
                    use content::nation::*;
                    for b in Building::ALL {
                        c.sprite(&format!("{b:?}"), b.sprite());
                        // Mines, harbours and a few others have no door.
                        use Building::*;
                        let without = matches!(b, LookoutTower | Well | Shipyard | Harbor)
                            || b.size() == content::Size::Mine;
                        if !without {
                            c.picture(&format!("{b:?} (door)"), b.door());
                        }
                        if let Some(s) = b.skeleton() {
                            c.sprite(&format!("{b:?} (skeleton)"), s);
                        }
                    }
                    c.sprite("sign", SITE_SIGN);
                    c.sprite("stone", SITE_STONE);
                    c.sprite("border stone", BORDER_STONE);
                    let border = c.archive.picture(BORDER_STONE.picture);
                    assert!(border.is_some_and(|p| p.player.is_some()));
                    for step in 0..8 {
                        for kind in [Flag::Normal, Flag::Large, Flag::Water] {
                            c.sprite("flag", flag(kind, step));
                        }
                        c.sprite("sails", mill_sails(step));
                        if matches!(nation, Nation::Romans | Nation::Japanese) {
                            c.picture("harbour fire", harbor_fire(step));
                        }
                    }
                }));
            }
            missing.extend(check(&root, nation.icon_file(), |c| {
                for b in &Building::ALL[1..] {
                    c.picture(&format!("{b:?} (icon)"), *b as usize);
                }
            }));
        }
        // Shadows that the game does not have.
        missing.retain(|m| {
            ![
                "ROM_Z.LST 333", "VIK_Z.LST 333", "JAP_Z.LST 333", "AFR_Z.LST 333",
                "WJAP_Z.LST 303", "WJAP_Z.LST 411",
            ]
            .iter()
            .any(|gap| m.contains(gap))
        });
        assert!(missing.is_empty(), "missing:\n{}", missing.join("\n"));
    }
}

#[test]
fn content_of_landscapes() {
    for root in roots() {
        let mut missing = Vec::new();
        for l in Landscape::ALL {
            missing.extend(check(&root, l.map_file(), |c| {
                for phase in 0..=14 {
                    for kind in (0..9).filter(|&k| k != 5 || phase < 8) {
                        c.sprite(&format!("tree {kind}/{phase}"), content::tree(kind, phase));
                    }
                }
                for kind in 0..2 {
                    (0..6).for_each(|n| c.sprite("granite", content::granite(kind, n)));
                    (0..4).for_each(|n| c.sprite("grain", content::grain(kind, n)));
                }
                for g in Good::ALL {
                    c.picture(&format!("{g:?} at flag"), g.at_flag());
                    c.picture(&format!("{g:?} icon"), g.icon());
                    c.picture(&format!("{g:?} on donkey"), g.on_donkey());
                }
                for j in Job::ALL {
                    c.picture(&format!("{j:?}"), j.icon());
                }
                for dir in Direction::ALL {
                    for step in 0..8 {
                        c.picture("figure shadow", content::map::figure_shadow(dir, step));
                        c.sprite("donkey", content::map::donkey(dir, step));
                        for (name, a) in [
                            ("polar bear", content::POLAR_BEAR),
                            ("white rabbit", content::WHITE_RABBIT),
                            ("grey rabbit", content::GREY_RABBIT),
                            ("fox", content::FOX),
                            ("stag", content::STAG),
                            ("deer", content::DEER),
                            ("duck", content::DUCK),
                            ("sheep", content::SHEEP),
                        ] {
                            c.sprite(name, a.walking(dir, step));
                            if let Some(dead) = a.dead {
                                c.sprite(name, dead);
                            }
                        }
                    }
                }
                for step in 0..8 {
                    for kind in 1..=4 {
                        c.picture("smoke", content::map::smoke(kind, step));
                    }
                    c.sprite("fire", content::map::fire(false, step));
                    c.sprite("large fire", content::map::fire(true, step));
                }
                use content::Size::*;
                for s in [Hut, House, Castle, Mine, Harbor] {
                    c.picture(&format!("site {s:?}"), content::map::site(s));
                }
                for n in (20..=23).chain(40..=46).chain(50..=50).chain(60..=67) {
                    c.picture("cursor or road", n);
                }
                for n in [680, 682, 683, 685, 686, 688, 689, 691, 692, 695, 700, 2298, 2299] {
                    c.picture("sign or background", n);
                }
                for s in [content::map::GATEWAY, content::map::CATAPULT_STONE] {
                    c.sprite("gateway or stone", s);
                }
                for n in content::map::RUINS {
                    c.picture("ruin", n);
                }
                (0..5).for_each(|n| {
                    c.picture("rank", content::map::rank_icon(n));
                });
                (0..8).for_each(|n| {
                    c.picture("harbour light", content::map::harbor_light(n));
                });
            }));
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "missing:\n{}", missing.join("\n"));
    }
}

#[test]
fn content_of_interface_and_bobs() {
    for root in roots() {
        Palette::open(&resolve(&root, content::PALETTE)).unwrap();
        let mut missing = check(&root, content::IO_ARCHIVE, |c| {
            use content::io::*;
            for n in (0..18).chain([
                TAB_BUILD, REMOVE_ROAD, GEOLOGIST, DEMOLISH, ATTACK, SOLDIERS_WEAK, SOLDIERS_STRONG,
                YES, UP, DOWN, OBSERVE, NO, FOLLOW, SET_FLAG, SAVE, LOAD, MAP, NEW_MESSAGE,
                NO_MESSAGE, BUILD_ROAD, TAB_HUTS, TAB_HOUSES, TAB_CASTLES, TAB_FLAG, TAB_MINES, NOTE,
                BUILDING_HELP, NEXT_PAGE, BUILD_WATERWAY, SCOUT, FIRST, PREVIOUS, NEXT, LAST,
                GO_TO_PLACE, STOP_ROAD, SOUND_ON, SOUND_OFF, MUSIC_ON, MUSIC_OFF, TOOLS, MORE, LESS,
                SEA_ATTACK, SHOW_NAMES, SHOW_PRODUCTIVITY, DEFAULTS, MAIN_MENU, STOCK, SHIP, BOAT, HELP,
            ]) {
                c.picture("interface", n);
            }
            for (first, count) in [(STATISTICS, 7), (SHIP_DIRECTIONS, 6), (PORTRAITS, 13)] {
                for n in first..first + count {
                    c.picture("interface", n);
                }
            }
        });
        missing.extend(check(&root, content::SHIP_ARCHIVE, |c| {
            for dir in Direction::ALL {
                c.sprite("ship", content::ship::waiting(dir));
                c.sprite("ship", content::ship::sailing(dir));
                c.picture("load", content::ship::load(dir));
            }
            (0..6).for_each(|n| {
                c.picture("ship's flag", content::ship::flag(n));
            });
        }));
        missing.extend(check(&root, content::BOAT_ARCHIVE, |c| {
            (0..48).for_each(|n| {
                c.picture("boat", n);
            });
        }));
        missing.extend(check(&root, &content::mission_file(0), |c| {
            c.sprite("headquarters skeleton", content::HEADQUARTERS_SKELETON);
        }));
        let resource = open(&root, content::RESOURCE_ARCHIVE);
        use content::resource::*;
        for name in [FONT_SMALL, FONT_MEDIUM, FONT_LARGE] {
            if resource.font_named(name).is_none() {
                missing.push(format!("font {name}"));
            }
        }
        for name in [
            CURSOR, CURSOR_PRESSED, CURSOR_SCROLL, WINDOW_BACKGROUND, TITLE, TITLE_ACTIVE,
            TITLE_SELECTED, FRAME_LEFT, FRAME_RIGHT, FRAME_BOTTOM, CORNER_LEFT, CORNER_RIGHT,
        ] {
            if resource.picture_named(name).is_none() {
                missing.push(format!("resource {name}"));
            }
        }
        let jobs = open(&root, content::JOBS_BOB);
        let carrier = open(&root, content::CARRIER_BOB);
        for dir in Direction::ALL {
            for step in 0..STEPS {
                for nation in Nation::ALL {
                    for j in Job::ALL {
                        let (set, fat) = j.bob_set(nation);
                        if jobs.bob().unwrap().figure(set, fat, dir, step).is_none() {
                            missing.push(format!("{j:?} of {nation:?}"));
                        }
                    }
                }
                for g in Good::ALL {
                    if carrier.bob().unwrap().figure(g.carrier_set(), false, dir, step).is_none() {
                        missing.push(format!("carrier with {g:?}"));
                    }
                }
            }
        }
        missing.dedup();
        assert!(missing.is_empty(), "missing:\n{}", missing.join("\n"));
    }
}

/// Terrain numbers and objects of all maps are known and have pictures.
#[test]
fn content_of_maps() {
    for (n, root) in roots().iter().enumerate() {
        let archives: Vec<_> = Landscape::ALL.iter().map(|l| open(root, l.map_file())).collect();
        let missions: Vec<_> = (0..6).map(|i| open(root, &content::mission_file(i))).collect();
        for l in Landscape::ALL {
            let t = Textures::open(root, l).unwrap();
            for terrain in l.terrains() {
                let p = t.part(terrain.texture);
                let without = l == Landscape::Winterworld && (20..=22).contains(&terrain.id);
                let empty = p.pixels.iter().all(|&c| c == 0);
                assert_eq!(empty, without, "{l:?} {}", terrain.name);
                assert!(!t.palettes(terrain).is_empty(), "{l:?} {}", terrain.name);
            }
        }
        let mut files = Vec::new();
        walk(root, &mut files);
        let mut odd = BTreeMap::<String, usize>::new();
        let mut no_start = Vec::new();
        for path in files {
            let name = relative(root, &path);
            let map = name.ends_with(".WLD") || name.ends_with(".SWD");
            if !map || NOT_READABLE.iter().any(|k| k.0 == name) {
                continue;
            }
            let m = Map::open(&path).unwrap();
            let l = m.landscape().unwrap();
            let starts = m.start_positions();
            if starts.iter().flatten().count() != m.header.players as usize {
                no_start.push(format!("{name}: {} of {}", starts.iter().flatten().count(), m.header.players));
            }
            for y in 0..m.header.height {
                for x in 0..m.header.width {
                    let (a, b) = m.terrains(x, y);
                    for id in [a, b] {
                        if l.terrain(id).is_none()
                            || l != Landscape::Wasteland && (20..=22).contains(&id)
                        {
                            *odd.entry(format!("{l:?} terrain {id}")).or_default() += 1;
                        }
                    }
                    let found = match m.object(x, y) {
                        Some(Object::Decoration { picture: MapPicture::Map(i), .. }) => {
                            archives[l as usize].picture(i).is_some()
                        }
                        Some(Object::Decoration {
                            picture: MapPicture::Mission { file, index },
                            ..
                        }) => missions[file].picture(index).is_some(),
                        Some(Object::Unknown { .. }) => false,
                        _ => true,
                    };
                    if !found {
                        *odd.entry(format!("{l:?} {:?}", m.object(x, y).unwrap())).or_default() += 1;
                    }
                }
            }
        }
        eprintln!("folder {n}: maps where the players do not match the start positions: {no_start:?}");
        assert!(odd.is_empty(), "unknown in maps: {odd:#?}");
    }
}

/// Damaged files give errors or nonsense, but never a panic.
#[test]
fn damaged_files() {
    for (n, root) in roots().iter().enumerate() {
        let mut files = Vec::new();
        walk(root, &mut files);
        files.sort();
        let mut seed = 0x2545_F491u32;
        let mut random = |limit: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % limit
        };
        let mut tries = 0;
        for path in files {
            let name = relative(root, &path);
            let parse: fn(&[u8]) = match name.rsplit_once('.').map(|n| n.1) {
                Some("LST") => |d| drop(Archive::parse_lst(d)),
                Some("BOB") => |d| drop(Bob::parse(d)),
                Some("LBM") => |d| drop(Lbm::parse(d)),
                Some("BBM") => |d| drop(Palette::parse_bbm(d)),
                Some("WLD" | "SWD") => |d| {
                    let Ok(m) = Map::parse(d) else { return };
                    m.start_positions();
                    let _ = m.landscape();
                },
                Some("RTX") => |d| drop(Script::parse(d)),
                Some("ENG" | "GER") => |d| drop(text::parse(d)),
                Some("WAV" | "MID") => |d| drop(Sound::parse(d)),
                _ => continue,
            };
            let good = std::fs::read(&path).unwrap();
            if good.is_empty() || good.len() > 1 << 20 {
                continue;
            }
            for i in 0..12 {
                let mut bad = good.clone();
                // most of the structure is at the start of a file
                let range = if i % 2 == 0 { good.len().min(200) } else { good.len() };
                for _ in 0..=i / 4 {
                    bad[random(range)] = random(256) as u8;
                }
                if i % 3 == 0 {
                    bad.truncate(random(good.len()));
                }
                parse(&bad);
                tries += 1;
            }
        }
        eprintln!("folder {n}: {tries} damaged files tried");
    }
}
