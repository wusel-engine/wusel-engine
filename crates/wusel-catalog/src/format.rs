// SPDX-License-Identifier: GPL-3.0-or-later

//! Map files: which kind a file is, what its first bytes tell, and its land.

use crate::ground::{Cell, Grid, Ground, MAX_CELLS, Start, Surface};
use crate::maps::{Land, s4_key, s4_title, s4_words};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use wusel_formats::{crypt::AraCrypt, map as s4};
use wusel_formats_s2::{map as s2, terrain};
use wusel_formats_s3::map as s3;
use wusel_map::{doc::Game, file};
use wusel_match::GameId;
use wusel_match::setup::{MapData, lessons};

/// One kind of map file. Another source of maps is another value of this.
#[derive(Debug, Clone, Copy)]
pub struct Format {
    /// Whose rules its maps are played with.
    pub game: GameId,
    /// Where the maps come from: `s2`, `s3`, `s4`, …
    pub source: &'static str,
    /// Endings in lower case. A folder can be a map as well.
    pub endings: &'static [&'static str],
    /// Can this be such a file? Gets up to 16 bytes from its beginning
    /// (nothing for a folder); of a file of the map editor much more.
    pub fits: fn(&[u8]) -> bool,
    /// The facts for a list, read as quickly as possible.
    pub head: fn(&Path) -> Result<Head, String>,
    /// The whole land. Trees and starts may be left out if `details` is false.
    pub ground: fn(&Path, bool) -> Result<Ground, String>,
}

/// What a list shows about a map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Head {
    /// Title in the file, if it has one.
    pub name: Option<String>,
    /// What a match on it is called, if the lists show another name: a title, or `$NAME$` for one of
    /// the game's texts.
    pub titles: Vec<String>,
    pub author: Option<String>,
    pub width: u32,
    pub height: u32,
    pub players: u8,
    /// If the beginning of the file already tells.
    pub land: Option<Land>,
    pub single_player: bool,
    pub coop: bool,
    /// See [`crate::MapEntry::asks`].
    pub asks: bool,
    /// The add-on it cannot be played without: `s3:amazons`, `s4:add-on`,
    /// `s4:new-world`.
    pub needs: Option<String>,
}

pub static FORMATS: [Format; 13] = [
    Format {
        game: GameId::S2,
        source: "s2",
        endings: &["wld", "swd"],
        fits: |b| b.starts_with(b"WORLD_V1.0"),
        head: s2_head,
        ground: s2_ground,
    },
    Format { game: GameId::S3, source: "s3", endings: &["map", "edm"], fits: is_s3, head: s3_head, ground: s3_ground },
    Format {
        game: GameId::S4,
        source: "s4",
        endings: &["map", "edm"],
        // saved games begin like a Windows program
        fits: |b| b.len() >= 8 && !is_s3(b) && !b.starts_with(b"MZ"),
        head: s4_head,
        ground: s4_ground,
    },
    Format {
        game: GameId::Wl,
        source: "wl",
        endings: &["wmf"],
        // a folder, or that folder packed
        fits: |b| b.is_empty() || b.starts_with(b"PK"),
        head: wl_head,
        ground: wl_ground,
    },
    // (they are only names, there is no such file)
    Format {
        game: GameId::S1,
        source: "s1",
        endings: &["s1world"],
        fits: <[u8]>::is_empty,
        head: crate::worlds::head,
        ground: crate::worlds::ground,
    },
    drawn(GameId::S1, "s1", |b| is_drawn(b, Game::S1), crate::worlds::ground),
    drawn(GameId::S2, "s2", |b| is_drawn(b, Game::S2), |p, _| ground_of(&MapData::open(GameId::S2, p)?)),
    drawn(GameId::S3, "s3", |b| is_drawn(b, Game::S3), |p, _| ground_of(&MapData::open(GameId::S3, p)?)),
    drawn(GameId::S4, "s4", |b| is_drawn(b, Game::S4), |p, _| ground_of(&MapData::open(GameId::S4, p)?)),
    drawn(GameId::Wl, "wl", |b| is_drawn(b, Game::Widelands), |p, _| ground_of(&MapData::open(GameId::Wl, p)?)),
    // (and the same for random maps that are made of a key)
    Format {
        game: GameId::S4,
        source: "s4",
        endings: &[wusel_mapkeys::s4::ENDING],
        fits: <[u8]>::is_empty,
        head: key_head,
        ground: s4_ground,
    },
    Format {
        game: GameId::S3,
        source: "s3",
        endings: &[wusel_mapkeys::s3::ENDING],
        fits: <[u8]>::is_empty,
        head: key_head,
        ground: s3_ground,
    },
    // (and the lands of the lessons)
    Format {
        game: GameId::S2,
        source: "s2",
        endings: &[lessons::ENDING],
        fits: <[u8]>::is_empty,
        head: lesson_head,
        ground: |p, _| ground_of(&MapData::open(GameId::S2, p)?),
    },
];

/// The files of the map editor, which has one kind for the maps of all games.
const fn drawn(game: GameId, source: &'static str, fits: fn(&[u8]) -> bool, ground: fn(&Path, bool) -> Result<Ground, String>) -> Format {
    Format { game, source, endings: &[file::EXTENSION], fits, head: crate::worlds::drawn_head, ground }
}

fn is_drawn(b: &[u8], ground: Game) -> bool {
    file::peek(b).is_ok_and(|h| h.ground == ground)
}

/// Whether it is such a file.
pub(crate) fn is_own(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(file::EXTENSION))
}

/// III and IV share their endings; the version number tells them apart.
fn is_s3(b: &[u8]) -> bool {
    b.get(4..8).is_some_and(|v| matches!(v, [10 | 11, 0, 0, 0]))
}

/// The format of a file; `None` if it is no map.
pub fn format_of<'a>(path: &Path, formats: &'a [Format]) -> Option<&'a Format> {
    let ending = path.extension()?.to_str()?.to_lowercase();
    if !formats.iter().any(|f| f.endings.contains(&ending.as_str())) {
        return None;
    }
    let mut first = Vec::new();
    if path.is_file() {
        let most = if ending == file::EXTENSION { 1 << 16 } else { 16 };
        File::open(path).ok()?.take(most).read_to_end(&mut first).ok()?;
    }
    formats.iter().find(|f| f.endings.contains(&ending.as_str()) && (f.fits)(&first))
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- Settlers II ----

fn lesson_head(path: &Path) -> Result<Head, String> {
    let map = lessons::open(path).ok_or("no lesson")?.map_err(text)?;
    Ok(Head {
        width: map.header.width.into(),
        height: map.header.height.into(),
        players: map.header.players,
        land: Some(Land::Green),
        single_player: true,
        ..Head::default()
    })
}

fn s2_head(path: &Path) -> Result<Head, String> {
    let mut first = Vec::new();
    File::open(path).map_err(text)?.take(4096).read_to_end(&mut first).map_err(text)?;
    let h = s2::Header::read(&mut wusel_formats_s2::reader::Reader::new(&first)).map_err(text)?;
    let land = match terrain::Landscape::from_map(h.landscape) {
        Some(terrain::Landscape::Greenland) => Some(Land::Green),
        Some(terrain::Landscape::Wasteland) => Some(Land::Wasteland),
        Some(terrain::Landscape::Winterworld) => Some(Land::Winter),
        None => None,
    };
    let filled = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    Ok(Head {
        name: filled(h.title),
        author: filled(h.author),
        width: h.width.into(),
        height: h.height.into(),
        players: h.players,
        land,
        single_player: h.players == 1,
        ..Head::default()
    })
}

fn s2_surface(landscape: terrain::Landscape, id: u8) -> Surface {
    use terrain::{Kind, Landscape::*};
    let Some(t) = landscape.terrain(id) else { return Surface::Grass };
    match (t.kind, landscape, id) {
        (Kind::Water, Wasteland, _) => Surface::Moor,
        (Kind::Water, Winterworld, 3) => Surface::Ice,
        (Kind::Water, ..) => Surface::Water,
        (Kind::Lava, ..) => Surface::Lava,
        (Kind::Snow, ..) => Surface::Snow,
        // the alpine meadow is counted as mountain
        (Kind::Mountain, Greenland, 18) => Surface::Dry,
        (Kind::Mountain, ..) => Surface::Mountain,
        (Kind::Land, Greenland, 0 | 14) => Surface::Dry,
        (Kind::Land, Greenland, 3) => Surface::Swamp,
        (Kind::Land, Greenland, 4 | 7) => Surface::Desert,
        (Kind::Land, Greenland, _) => Surface::Grass,
        (Kind::Land, Wasteland, 14) => Surface::Dry,
        (Kind::Land, Wasteland, _) => Surface::Waste,
        (Kind::Land, Winterworld, 2 | 4 | 7) => Surface::Ice,
        (Kind::Land, Winterworld, _) => Surface::Tundra,
    }
}

fn s2_ground(path: &Path, _details: bool) -> Result<Ground, String> {
    s2_ground_of(&s2::Map::open(path).map_err(text)?)
}

fn s2_ground_of(map: &s2::Map) -> Result<Ground, String> {
    let landscape = map.landscape().map_err(text)?;
    let (w, h) = (map.header.width, map.header.height);
    let surface: Vec<Surface> = (0..64).map(|id| s2_surface(landscape, id)).collect();
    let mut cells = vec![Cell::default(); w as usize * 2 * h as usize];
    for y in 0..h {
        for x in 0..w {
            let at = (y as usize * w as usize + x as usize) * 2;
            let (below, right) = map.terrains(x, y);
            let height = map.at(s2::Layer::Height, x, y);
            let next = map.at(s2::Layer::Height, (x + 1) % w, y);
            let tree = matches!(map.object(x, y), Some(s2::Object::Tree { .. }));
            cells[at] = Cell { surface: surface[below as usize], height, tree };
            cells[at + 1] = Cell { surface: surface[right as usize], height: height.midpoint(next), tree };
        }
    }
    // the triangles of row y lie between the points of rows y and y + 1
    let place = |(i, p): (usize, Option<(u16, u16)>)| {
        p.map(|(x, y)| Start { player: i as u8, x: x as f32 * 2.0 + 0.5, y: y as f32 })
    };
    let starts = map.start_positions().into_iter().enumerate().filter_map(place).collect();
    Ok(Ground { width: w as usize * 2, cells, grid: Grid::Triangles, starts, shelf: 4, relief: 0.18 })
}

// ---- Widelands ----

fn wl_head(path: &Path) -> Result<Head, String> {
    let info = crate::maps::wl_info(path).map_err(text)?;
    if info.own_units {
        return Err("it brings units of its own".into());
    }
    let filled = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    let land = match info.theme.as_str() {
        "summer" => Some(Land::Green),
        "winter" => Some(Land::Winter),
        "wasteland" => Some(Land::Wasteland),
        "desert" => Some(Land::Desert),
        _ => None,
    };
    Ok(Head {
        name: filled(info.name),
        titles: Vec::new(),
        author: filled(info.author),
        width: info.width.into(),
        height: info.height.into(),
        players: info.players.len().min(255) as u8,
        land,
        single_player: info.players.len() == 1,
        coop: false,
        // (nearly all of them tell a story, and how a match is won is chosen before it)
        asks: false,
        needs: info.addons.first().map(|a| format!("wl:{}", a.name)),
    })
}

/// By the names of the terrains, which say what they are.
fn wl_surface(name: &str) -> Surface {
    let has = |word: &str| name.contains(word);
    match name {
        "wasteland_water" => Surface::Moor,
        "ice" | "ice_floes" | "ice_floes2" => Surface::Ice,
        "lava" | "hardlava" => Surface::Lava,
        "ashes1" | "ashes2" | "drysoil" => Surface::Waste,
        "desert_steppe" | "summer_steppe" | "summer_steppe_barren" | "meadow" => Surface::Dry,
        "highmountainmeadow" | "mountainmeadow" => Surface::Grass,
        _ if has("water") => Surface::Water,
        _ if has("beach") => Surface::Beach,
        _ if has("swamp") => Surface::Swamp,
        _ if has("snow") => Surface::Snow,
        _ if has("mountain_meadow") => Surface::Grass,
        _ if has("mountain") => Surface::Mountain,
        _ if has("tundra") || has("taiga") => Surface::Tundra,
        _ if has("hardground") => Surface::Waste,
        _ if has("desert") => Surface::Desert,
        _ => Surface::Grass,
    }
}

fn wl_ground(path: &Path, _details: bool) -> Result<Ground, String> {
    let mut files = wusel_formats_wl::Files::new();
    files.mount("map", path).map_err(text)?;
    wl_ground_of(&wusel_formats_wl::map::Map::read(&files, "map").map_err(text)?)
}

fn wl_ground_of(map: &wusel_formats_wl::map::Map) -> Result<Ground, String> {
    let (w, h) = (usize::from(map.info.width), usize::from(map.info.height));
    let surface: Vec<Surface> = map.terrain_names.iter().map(|n| wl_surface(n)).collect();
    let of = |t: u16| surface.get(usize::from(t)).copied().unwrap_or_default();
    let mut cells = Vec::with_capacity(w * h * 2);
    for y in 0..h {
        for x in 0..w {
            let [right, below] = map.terrains[y * w + x];
            let height = map.heights[y * w + x];
            let next = map.heights[y * w + (x + 1) % w];
            cells.push(Cell { surface: of(below), height, tree: false });
            cells.push(Cell { surface: of(right), height: height.midpoint(next), tree: false });
        }
    }
    let trees: Vec<bool> = map.immovable_names.iter().map(|n| ["_old", "_mature", "_pole", "_sapling"].iter().any(|e| n.ends_with(e))).collect();
    for i in &map.immovables {
        if trees.get(usize::from(i.kind)).copied().unwrap_or(false) {
            let at = map.node(i.place) * 2;
            (cells[at].tree, cells[at + 1].tree) = (true, true);
        }
    }
    let place = |(i, p): (usize, &Option<(u16, u16)>)| p.map(|(x, y)| Start { player: i as u8, x: x as f32 * 2.0 + 0.5, y: y as f32 });
    let starts = map.starting_positions.iter().enumerate().filter_map(place).collect();
    Ok(Ground { width: w * 2, cells, grid: Grid::Triangles, starts, shelf: 4, relief: 0.08 })
}

// ---- Settlers III and IV ----

/// Ground numbers, which these two games share.
fn surface(id: u8) -> Surface {
    match id {
        0..=7 => Surface::Water,
        48 => Surface::Beach,
        17 | 32 | 33 => Surface::Mountain,
        35 | 128 | 129 => Surface::Snow,
        20 | 64 | 65 => Surface::Desert,
        21 | 80 | 81 => Surface::Swamp,
        23 | 144 | 145 => Surface::Mud,
        24 | 25 => Surface::Dry,
        96..=99 => Surface::River,
        _ => Surface::Grass,
    }
}

/// A file made of parts with headers: copies the parts `wanted` picks into a
/// small file, so that a map of megabytes is known after reading a few KB.
fn excerpt(
    path: &Path,
    header: usize,
    mut wanted: impl FnMut(&[u8], &mut Vec<u8>) -> Option<Take>,
) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(text)?;
    let size = file.metadata().map_err(text)?.len();
    let mut file = BufReader::with_capacity(4096, file);
    let mut out = vec![0; 8];
    file.read_exact(&mut out).map_err(text)?;
    let mut at = 8;
    let mut head = vec![0; header];
    // no map has even a hundred parts
    for _ in 0..1000 {
        if at + header as u64 > size {
            break;
        }
        file.read_exact(&mut head).map_err(text)?;
        let Some(Take { len, copy }) = wanted(&head, &mut out) else { break };
        at += header as u64 + len as u64;
        if at > size {
            return Err("a part runs past the end of the file".into());
        }
        let mut part = vec![0; copy.min(len)];
        file.read_exact(&mut part).map_err(text)?;
        let rest = (len - part.len()) as i64;
        out.extend(part);
        file.seek_relative(rest).map_err(text)?;
    }
    Ok(out)
}

/// Length of a part and how much of it to copy.
struct Take {
    len: usize,
    copy: usize,
}

/// General facts, players and teams are far smaller than this.
const SMALL_PART: usize = 64 * 1024;

fn s3_head(path: &Path) -> Result<Head, String> {
    use s3::part;
    let small = excerpt(path, 8, |h, out| {
        let (kind, number) = (u16::from_le_bytes([h[0], h[1]]), u16::from_le_bytes([h[2], h[3]]));
        let len = (u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize).checked_sub(8)?;
        if (kind, number) == (0, 0) {
            return None;
        }
        let copy = match kind {
            part::MAP_INFO | part::PLAYERS | part::WIN_CONDITIONS | part::QUEST_TEXT => len.min(SMALL_PART),
            // begins with the size
            part::AREA => len.min(4),
            _ => 0,
        };
        if copy > 0 {
            out.extend(&h[..4]);
            out.extend((copy as u32 + 8).to_le_bytes());
        }
        Some(Take { len, copy })
    })?;
    let map = s3::MapFile::parse(small).map_err(text)?;
    let (info, size) = (map.info().map_err(text)?, map.size().map_err(text)?);
    if size == 0 || size as usize > MAX_CELLS.isqrt() {
        return Err(format!("impossible size {size}"));
    }
    let wins = map.win_conditions().ok().flatten();
    let told = map.quest_text().is_some_and(|t| !t.trim().is_empty());
    Ok(Head {
        width: size,
        height: size,
        asks: told || wins.is_some_and(|w| w.asks()),
        players: info.player_count.min(255) as u8,
        single_player: info.single_player || info.player_count == 1,
        needs: (map.version == s3::MapVersion::Amazons).then(|| "s3:amazons".into()),
        ..Head::default()
    })
}

fn s3_ground(path: &Path, details: bool) -> Result<Ground, String> {
    wusel_match::setup::random::settlers_iii(path).map_err(text).and_then(|m| s3_ground_of(&m, details))
}

fn s3_ground_of(map: &s3::MapFile, details: bool) -> Result<Ground, String> {
    let (w, h) = map.sides().map_err(text)?;
    if w as usize * h as usize > MAX_CELLS {
        return Err("impossible size".into());
    }
    let area = map.area().map_err(text)?;
    let tree = |o: u8| matches!(o, 68..=80 | 84);
    let cell = |t: &s3::Tile| Cell { surface: surface(t.landscape), height: t.height, tree: tree(t.object) };
    let players = if details { map.players().unwrap_or_default() } else { Vec::new() };
    let starts = players.iter().map(|p| (p.start_x, p.start_y));
    skewed(area.size as usize, area.height as usize, area.tiles.iter().map(cell).collect(), starts)
}

fn skewed(w: usize, h: usize, cells: Vec<Cell>, starts: impl Iterator<Item = (u32, u32)>) -> Result<Ground, String> {
    if w == 0 || h == 0 || cells.len() != w * h {
        return Err("no land".into());
    }
    // unused places have 0, 0
    let inside = |p: &(usize, (u32, u32))| p.1 != (0, 0) && (p.1.0 as usize) < w && (p.1.1 as usize) < h;
    let starts = starts.enumerate().filter(inside);
    let starts = starts.map(|(i, (x, y))| Start { player: i as u8, x: x as f32 + 0.5, y: y as f32 + 0.5 }).collect();
    Ok(Ground { width: w, cells, grid: Grid::Skewed, starts, shelf: 12, relief: 0.12 })
}

/// All of it is in the key.
fn key_head(path: &Path) -> Result<Head, String> {
    let key = wusel_mapkeys::MapKey::from_path(path).ok_or_else(|| text(wusel_mapkeys::NoKey))?;
    Ok(Head {
        name: Some(key.title()),
        width: key.size().into(),
        height: key.size().into(),
        players: key.players(),
        single_player: key.players() == 1,
        ..Head::default()
    })
}

fn s4_head(path: &Path) -> Result<Head, String> {
    use s4::kind;
    let mut has_script = false;
    let mut small = excerpt(path, 24, |h, out| {
        let plain = AraCrypt::decrypt_map(h);
        let kind = u16::from_le_bytes([plain[0], plain[1]]) as u32;
        let subtype = u16::from_le_bytes([plain[2], plain[3]]);
        let len = u32::from_le_bytes([plain[4], plain[5], plain[6], plain[7]]) as usize;
        if kind == 0 {
            return None;
        }
        // (without one there is a single byte)
        has_script |= kind == kind::SCRIPT && len > 1;
        let words = matches!(kind, kind::QUEST_TEXT | kind::QUEST_TEXT_ABROAD);
        let wanted = words || matches!(kind, kind::GENERAL | kind::PLAYERS | kind::TEAMS) && subtype == 0;
        let copy = if wanted && len <= SMALL_PART { len } else { 0 };
        if copy > 0 {
            out.extend(h);
        }
        Some(Take { len, copy })
    })?;
    // an end mark (kind 0, encrypted) and room, as in a complete file
    small.extend(AraCrypt::decrypt_map(&[0; 24]));
    small.resize(small.len().max(100), 0);
    let map = s4::MapFile::parse(small).map_err(text)?;
    let g = map.general().map_err(text)?;
    if g.size == 0 || g.height == 0 || g.size as usize * g.height as usize > MAX_CELLS {
        return Err(format!("impossible size {} × {}", g.size, g.height));
    }
    let players = map.players().map_err(text)?.len();
    let teams = map.chunk(kind::TEAMS).and_then(|c| map.unpack(c).ok()).unwrap_or_default();
    // who plays a place: 0 anybody, 1 a person, 2 the computer
    let computer = |i: usize| teams.get(0x22 + 2 * i).copied().unwrap_or(2) == 2;
    let words = [kind::QUEST_TEXT, kind::QUEST_TEXT_ABROAD].map(|k| s4_words(&map, k));
    let titles = match s4_key(&words[0]) {
        Some(_) => vec![words[0].clone()],
        None => words.iter().filter_map(|w| s4_title(w)).collect(),
    };
    Ok(Head {
        width: g.size,
        height: g.height,
        players: players.min(255) as u8,
        single_player: players <= 1 || g.game_type == 1 && (1..players).all(computer),
        coop: g.game_type & 2 != 0,
        asks: has_script || words.iter().any(|w| !w.is_empty()),
        titles,
        needs: if g.flags & 0x200 != 0 {
            Some("s4:new-world".into())
        } else if map.version >= 40 || g.flags & 0x100 != 0 {
            Some("s4:add-on".into())
        } else {
            None
        },
        ..Head::default()
    })
}

/// The land of a map that is read already.
pub(crate) fn ground_of(map: &MapData) -> Result<Ground, String> {
    match map {
        MapData::S4(m) => s4_ground_of(m, true),
        MapData::S3(m) => s3_ground_of(m, true),
        MapData::S2(m) => s2_ground_of(m),
        MapData::Wl(m) => wl_ground_of(m),
        MapData::S1(world) => crate::worlds::ground_of(world),
    }
}

/// A part of `n` bytes; the size in its header is checked before unpacking.
fn part(map: &s4::MapFile, kind: u32, n: usize) -> Result<Vec<u8>, String> {
    let chunk = map.chunk(kind).ok_or("a part is missing")?;
    if chunk.unpacked_len.unwrap_or(chunk.packed_len) != n {
        return Err(format!("part {kind} has a wrong size"));
    }
    map.unpack(chunk).map_err(text)
}

fn s4_ground(path: &Path, details: bool) -> Result<Ground, String> {
    // also makes the land of a random map's name (`RD_…`)
    let map = wusel_match::setup::random::settlers_iv(path).map_err(text)?;
    s4_ground_of(&map, details)
}

/// The land of a map of Settlers IV, and what stands on each cell by the game's numbers (nothing if the map has
/// no such part).
pub(crate) fn s4_with_objects(path: &Path) -> Result<(Ground, Vec<u8>), String> {
    let MapData::S4(map) = MapData::open(GameId::S4, path)? else { return Err("no map of Settlers IV".into()) };
    let ground = s4_ground_of(&map, true)?;
    let objects = part(&map, s4::kind::OBJECTS, ground.cells.len() * 4).unwrap_or_default();
    Ok((ground, objects.chunks_exact(4).map(|o| o[0]).collect()))
}

fn s4_ground_of(map: &s4::MapFile, details: bool) -> Result<Ground, String> {
    let (w, h) = map.general().map(|g| (g.size as usize, g.height as usize)).map_err(text)?;
    if w == 0 || h == 0 || w * h > MAX_CELLS {
        return Err("impossible size".into());
    }
    let bytes = w * h * 4;
    // Unpacking takes most of the time, so do both parts at once. A map
    // without objects has no trees.
    let (land, objects) = std::thread::scope(|scope| {
        let objects = details.then(|| scope.spawn(|| part(map, s4::kind::OBJECTS, bytes).unwrap_or_default()));
        let land = part(map, s4::kind::LANDSCAPE, bytes);
        (land, objects.and_then(|o| o.join().ok()).unwrap_or_default())
    });
    let cell = |t: &[u8]| {
        let s = surface(t[1]);
        let spoiled = t[2] & 0x40 != 0 && !matches!(s, Surface::Water | Surface::River);
        Cell { surface: if spoiled { Surface::Dark } else { s }, height: t[0], tree: false }
    };
    let mut cells: Vec<Cell> = land?.chunks_exact(4).map(cell).collect();
    for (c, o) in cells.iter_mut().zip(objects.chunks_exact(4)) {
        c.tree = matches!(o[0], 1..=40);
    }
    let players = if details { map.players().map_err(text)? } else { Vec::new() };
    skewed(w, h, cells, players.iter().map(|p| p.start))
}
