// SPDX-License-Identifier: GPL-3.0-or-later

//! The first game: dark rock with its name above, signs of wood to choose from and four parties
//! in carved frames; behind all other pages a window with a green pattern and beams around it.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Foot, Ground, Pieces, Start},
    letters::{self, Letter},
};
use std::collections::BTreeMap;
use std::path::Path;
use wusel_formats_s1::{Archive, Palette, Picture, content, resolve};
use wusel_input::draw::Image;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Role, Theme},
};

pub const THEME: &str = include_str!("i.theme");
/// Those that are stretched, not cut.
pub const STRETCHED: [&str; 1] = ["i.rock"];

/// Of a board: left, top, right, below.
const EDGES: (u32, u32, u32, u32) = (2, 2, 2, 2);
/// Of the beams around a window.
const BEAMS: (u32, u32, u32, u32) = (8, 9, 8, 7);
/// Its start menu is so high, in its own pixels.
const HIGH: f32 = 240.0;
/// Of the rock that is repeated.
const ROCK: (u32, u32) = (320, 200);
/// Of the picture with its name.
const NAME: (f32, f32) = (320.0, 40.0);
/// How far below its name the way to another game begins.
const LINE: f32 = 16.0;
/// The side of a party in its frame.
const PARTY: f32 = 80.0;
/// Who is in them.
const FACES: [usize; 4] = [1145, 1138, 1140, 1146];

/// The letters it has, in the order of its pictures.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÜ0123456789.-:?%";
const FIRST_LETTER: usize = 750;

/// The signs of its start menu that say what ours open.
const SIGNS: [(&str, usize); 9] = [
    ("continue", 1136),
    ("tutorial", 1131),
    ("campaigns", 1130),
    ("free", 1132),
    ("online", 1133),
    ("saves", 1186),
    ("options", 1137),
    ("credits", 1159),
    ("quit", 1156),
];
/// For everything else: a world and where to look.
const OTHER_SIGN: usize = 1135;

fn open(folder: &Path, language: &str) -> Result<Archive, String> {
    let own = match language {
        "de" => "loca/SPAD.PA",
        "fr" => "loca/SPAF.PA",
        _ => "loca/SPAE.PA",
    };
    let mut why = String::new();
    for file in [own, "loca/SPAE.PA", "loca/SPAD.PA", "loca/SPAF.PA"] {
        match Archive::open(&resolve(folder, file)) {
            Ok(a) => return Ok(a),
            Err(e) => why = format!("{file}: {e}"),
        }
    }
    Err(why)
}

/// The file with its pictures is there, in some language.
pub fn is_there(folder: &Path) -> bool {
    ["loca/SPAE.PA", "loca/SPAD.PA", "loca/SPAF.PA"].iter().any(|f| resolve(folder, f).is_file())
}

fn image(p: &Picture, colours: &Palette) -> Image {
    let i = p.rgba(colours);
    Image { w: i.width, h: i.height, rgba: i.rgba }
}

/// Its letters: small ones look like large ones, as everything it says does.
pub fn fonts(folder: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let all = open(folder, "en")?;
    let mut own = BTreeMap::new();
    for (n, c) in LETTERS.chars().enumerate() {
        let p = all.picture(FIRST_LETTER + n).map_err(|e| format!("letter {c}: {e}"))?;
        own.insert(c, letter(&p));
    }
    // two rows above the capitals for what stands over them, and as many below
    Ok(vec![("i-letters".into(), letters::font(&with_the_rest(own), (10, 3)))])
}

fn letter(p: &Picture) -> Letter {
    let (w, h) = (u32::from(p.width), u32::from(p.height));
    let ink: Vec<bool> = p.pixels.iter().map(Option::is_some).collect();
    // as wide as its strokes, and one pixel of air
    let used = |x: &u32| (0..h).any(|y| ink[(y * w + x) as usize]);
    let left = (0..w).find(used).unwrap_or(0);
    let right = (0..w).rev().find(used).map_or(w, |x| x + 1);
    Letter { w, h, ink, at: (-(left as i32), 2), step: right - left + 1 }
}

/// The letters the game lacks: small ones, those with something above or below them, and signs.
fn with_the_rest(mut own: BTreeMap<char, Letter>) -> BTreeMap<char, Letter> {
    /// A letter, what it is made of, and the rows above it or (`true`) below.
    const MORE: [(&str, &str, &[&str], bool); 9] = [
        ("ÁÉÍÓÚÝ", "AEIOUY", &["..#", ".#."], false),
        ("ÀÈÌÒÙ", "AEIOU", &["#..", ".#."], false),
        ("ÂÊÎÔÛ", "AEIOU", &[".#.", "#.#"], false),
        ("ÃÑÕ", "ANO", &[".#.#", "#.#."], false),
        ("ËÏŸ", "EIY", &["#.#", "..."], false),
        ("Å", "A", &[".#.", "#.#"], false),
        ("Ç", "C", &[".#", "#."], true),
        ("Š", "S", &["#.#", ".#."], false),
        ("Ž", "Z", &["#.#", ".#."], false),
    ];
    const NEW: [(char, i32, &[&str]); 16] = [
        (',', 7, &["##", "##", ".#", "#."]),
        ('\'', 2, &["##", ".#", "#."]),
        ('’', 2, &["##", ".#", "#."]),
        ('!', 2, &["##", "##", "##", "##", "##", "..", "##"]),
        ('/', 2, &["....#", "...##", "...#.", "..##.", ".##..", ".#...", "##..."]),
        ('(', 2, &[".##", "##.", "##.", "##.", "##.", "##.", ".##"]),
        (')', 2, &["##.", ".##", ".##", ".##", ".##", ".##", "##."]),
        ('+', 4, &[".##.", ".##.", "####", ".##.", ".##."]),
        ('×', 4, &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"]),
        ('·', 5, &["##", "##"]),
        ('–', 5, &["######", "######"]),
        ('…', 7, &["##.##.##", "##.##.##"]),
        ('"', 2, &["##.##", "##.##", "#..#."]),
        ('¿', 3, &["..##..", "......", "..##..", ".##...", "##..##", ".####."]),
        ('¡', 3, &["##", "..", "##", "##", "##", "##", "##"]),
        ('&', 2, &[".###..", "##.##.", ".###..", "##.###", "##..#.", "##.##.", ".##.##"]),
    ];
    for (new, of, rows, below) in MORE {
        for (n, o) in new.chars().zip(of.chars()) {
            if let Some(l) = own.get(&o) {
                own.insert(n, with_accent(l, rows, below));
            }
        }
    }
    for (c, top, rows) in NEW {
        let w = rows[0].len() as u32;
        let ink = rows.iter().flat_map(|r| r.bytes().map(|b| b == b'#')).collect();
        own.entry(c).or_insert(Letter { w, h: rows.len() as u32, ink, at: (0, top), step: w + 1 });
    }
    let small: Vec<_> = own.iter().filter_map(|(c, l)| c.to_lowercase().next().filter(|s| s != c).map(|s| (s, l.clone()))).collect();
    own.extend(small);
    if let Some(s) = own.get(&'S') {
        // (twice, as it is written in capitals)
        let mut two = Letter { w: 2 * s.w, ink: Vec::new(), step: 2 * s.step, ..s.clone() };
        for y in 0..s.h {
            let row = |x: i32| x >= 0 && x < s.w as i32 && s.ink[(y * s.w) as usize + x as usize];
            two.ink.extend((0..2 * s.w as i32).map(|x| row(x) || row(x - s.step as i32)));
        }
        own.insert('ß', two);
    }
    own.insert(' ', Letter { step: 5, ..Letter::default() });
    own.insert('\u{a0}', Letter { step: 5, ..Letter::default() });
    own
}

fn with_accent(l: &Letter, rows: &[&str], below: bool) -> Letter {
    let more = rows.len() as u32;
    // in the middle of its strokes
    let from = (-l.at.0) + (l.step as i32 - 1 - rows[0].len() as i32) / 2;
    let accent = rows.iter().flat_map(|r| {
        let mut line = vec![false; l.w as usize];
        for (x, b) in r.bytes().enumerate() {
            if let Some(p) = usize::try_from(from + x as i32).ok().and_then(|x| line.get_mut(x)) {
                *p = b == b'#';
            }
        }
        line
    });
    let mut ink: Vec<bool> = accent.collect();
    if below {
        ink.splice(0..0, l.ink.iter().copied());
    } else {
        ink.extend(&l.ink);
    }
    Letter { h: l.h + more, ink, at: (l.at.0, if below { l.at.1 } else { l.at.1 - more as i32 }), ..l.clone() }
}

/// Its pointer, twice as large, and the middle, which points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    let all = open(folder, "en")?;
    let colours = all.palette(content::palette::GAME).map_err(|e| e.to_string())?;
    let cross = art::twice(&image(&all.picture(content::CURSOR).map_err(|e| e.to_string())?, &colours));
    let middle = (cross.w as i32 / 2, cross.h as i32 / 2);
    Ok((cross, middle))
}

/// All pieces, from the files of the game.
pub fn pictures(folder: &Path, language: &str) -> Result<Vec<(String, Image)>, String> {
    let all = open(folder, language)?;
    let colours = all.palette(content::palette::GAME).map_err(|e| e.to_string())?;
    let get = |n: usize| all.picture(n).map(|p| image(&p, &colours)).map_err(|e| format!("picture {n}: {e}"));
    let mut p = Pieces::default();

    // the rock goes on in itself on all sides
    let mut rock = art::empty(40, 40);
    for n in 0..5 {
        art::put(&mut rock, &get(1160 + n)?, (0, 8 * n as i32));
    }
    p.add("i.rock", art::tiled(&rock, ROCK.0, ROCK.1));
    // (the button in its corner closed a window; below it is the same rock)
    let mut name = get(1153)?;
    art::lay(&mut name, &rock, Cut(0, 0, 9, 9), (0, 0), Fade::NONE);
    p.add("i.name", name);
    for (n, face) in FACES.into_iter().enumerate() {
        p.add(&format!("i.party-{n}"), party_frame(&get, face)?);
    }
    for (name, n) in SIGNS.into_iter().chain([("other", OTHER_SIGN)]) {
        let up = square(&get(n)?);
        p.add(&format!("i.is-{name}-lit"), art::lit(&up, 1.25));
        p.add(&format!("i.is-{name}"), up);
    }

    let boards = {
        let mut all = art::empty(96, 40);
        for n in 0..6 {
            art::put(&mut all, &get(1800 + n)?, (16 * n as i32, 0));
        }
        all
    };
    // one plank for what is as low as a line, all of them for what is higher
    let plank = art::endless(&boards, Cut(0, 1, 80, 17), (16, 0));
    let planks = art::endless(&boards, Cut(0, 1, 80, 36), (16, 0));
    for (name, wood, by) in [("i.button", &plank, 0.86), ("i.row", &plank, 0.62), ("i.card", &planks, 0.7)] {
        let wood = art::lit(wood, by);
        p.add_frame(&format!("{name}-lit"), board_of(&art::lit(&wood, 1.3), false), EDGES);
        p.add_frame(&format!("{name}-down"), board_of(&art::lit(&wood, 0.8), true), EDGES);
        p.add_frame(name, board_of(&wood, false), EDGES);
    }
    let green = get(999)?;
    p.add_frame("i.field", board_of(&art::tiled(&art::lit(&green, 0.6), 32, 16), true), EDGES);
    p.add_frame("i.level", board_of(&art::tiled(&art::lit(&green, 1.9), 32, 16), false), EDGES);
    p.add_frame("i.window", window(&get, &green)?, BEAMS);
    p.add("i.skull", art::crop(&get(660)?, Cut(46, 0, 52, 9)));

    // a hook in its box, and the box
    let mut empty = board_of(&art::crop(&art::tiled(&green, 16, 16), Cut(0, 0, 12, 12)), true);
    empty = art::tiled(&empty, 16, 16);
    p.add("i.boxes", art::beside(&[&empty, &get(1158)?]));
    p.add("i.knob", get(1157).map(|i| art::crop(&i, Cut(4, 0, 16, 16)))?);
    for (sign, n) in [("up", 1107), ("down", 1110), ("check", 1158), ("plus", 1091)] {
        let i = get(n)?;
        if sign == "up" {
            p.add("i.sign.left", art::turned(&i));
        }
        if sign == "down" {
            p.add("i.sign.right", art::turned(&i));
        }
        p.add(&format!("i.sign.{sign}"), i);
    }
    Ok(p.done())
}

/// Signs are 32 pixels high; some are only half of that.
fn square(i: &Image) -> Image {
    let side = i.w.max(i.h);
    let mut out = art::empty(side, side);
    art::put(&mut out, i, ((side - i.w) as i32 / 2, (side - i.h) as i32 / 2));
    out
}

/// A board with light from the upper left, or pressed.
fn board_of(wood: &Image, down: bool) -> Image {
    let (w, h) = (wood.w + 4, wood.h + 4);
    let one = |c: [u8; 4]| art::tiled(&Image { w: 1, h: 1, rgba: c.to_vec() }, w, h);
    let mid = |by: f32| {
        // the edge has the colour of the wood
        let n = wood.rgba.chunks_exact(4).count().max(1) as f32;
        let of = |k: usize| wood.rgba.chunks_exact(4).map(|p| f32::from(p[k])).sum::<f32>() / n;
        [(of(0) * by).min(255.0) as u8, (of(1) * by).min(255.0) as u8, (of(2) * by).min(255.0) as u8, 255]
    };
    let (light, dark) = (one(mid(1.6)), one(mid(0.42)));
    let (upper, lower) = if down { (&dark, &light) } else { (&light, &dark) };
    let mut out = one([0, 0, 0, 255]);
    let mut upon = |from: &Image, c: Cut| art::lay(&mut out, from, c, (c.0, c.1), Fade::NONE);
    upon(lower, Cut(1, 1, w - 2, h - 2));
    upon(upper, Cut(1, 1, w - 2, 1));
    upon(upper, Cut(1, 1, 1, h - 2));
    art::put(&mut out, wood, (2, 2));
    out
}

type Get<'a> = &'a dyn Fn(usize) -> Result<Image, String>;

/// A party of its start menu: who it is, and what it can.
fn party_frame(get: Get, face: usize) -> Result<Image, String> {
    let side = PARTY as u32;
    let mut out = art::empty(side, side);
    for (n, x, y) in [(1121, 0, 0), (1122, 0, 72), (1123, 0, 8), (face, 8, 8), (1124, 40, 8), (1152, 48, 8), (1125, 72, 8)] {
        art::put(&mut out, &get(n)?, (x, y));
    }
    Ok(out)
}

/// One of its windows: green, with beams around it.
fn window(get: Get, green: &Image) -> Result<Image, String> {
    const LONG: u32 = 64;
    const EDGE: (u32, u32, u32, u32) = BEAMS;
    let (w, h) = (EDGE.0 + LONG + EDGE.2, EDGE.1 + LONG + EDGE.3);
    let mut out = art::empty(w, h);
    // (darker than it was: there is more to read)
    art::put(&mut out, &art::tiled(&art::lit(green, 0.72), LONG, LONG), (EDGE.0 as i32, EDGE.1 as i32));
    let (far, low) = ((w - EDGE.2) as i32, (h - EDGE.3) as i32);
    for (n, x) in [(662, 0), (663, far)] {
        art::put(&mut out, &art::endless(&get(n)?, Cut(0, 0, 8, LONG), (0, 24)), (x, EDGE.1 as i32));
    }
    for (n, y, high, from) in [(660, 0, EDGE.1, 10), (661, low, EDGE.3, 12)] {
        let beam = get(n)?;
        let mid = art::endless(&beam, Cut(from, 0, 28, high), (8, 0));
        art::put(&mut out, &art::crop(&art::tiled(&mid, 84, high), Cut(0, 0, w, high)), (0, y));
        art::lay(&mut out, &beam, Cut(0, 0, EDGE.0, high), (0, y), Fade::NONE);
        art::lay(&mut out, &beam, Cut(beam.w as i32 - EDGE.2 as i32, 0, EDGE.2, high), (far, y), Fade::NONE);
    }
    Ok(out)
}

/// Its name on its rock.
pub fn logo(folder: &Path, language: &str) -> Result<Image, String> {
    let all = open(folder, language)?;
    let colours = all.palette(content::palette::GAME).map_err(|e| e.to_string())?;
    let name = all.picture(1153).map(|p| image(&p, &colours)).map_err(|e| format!("picture 1153: {e}"))?;
    Ok(art::twice(&art::faded(art::crop(&name, Cut(38, 0, 244, 40)), Fade { left: 10, right: 10, top: 3, bottom: 3 })))
}

/// Rock as far as the screen goes, so that the piece in the middle fits.
fn rock(b: &mut Ground, middle: f32, top: f32) {
    let (w, h) = (ROCK.0 as f32, ROCK.1 as f32);
    let from = middle - (middle / w).ceil() * w;
    let mut y = top - (top / h).ceil().max(0.0) * h;
    while y < b.h {
        b.repeated("i.rock", (from, b.w), w, y, h + 0.5);
        y += h;
    }
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    if &*page.kind == "start" {
        return Some(start(page, room, theme));
    }
    // its pixels are as large as those of its windows were on a screen
    let mut b = Ground::of((230.0, 360.0), room, (0.0, 0.0));
    rock(&mut b, 0.0, 0.0);
    let bar = (20.0 * b.z).clamp(50.0, 60.0).max(room.finger);
    let edge = if b.low { 10.0 } else { (room.w * 0.03).max(20.0) };

    let (y, high) = if b.low { (0.0, 48.0) } else { (12.0, 60.0) };
    b.stage.put(column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center), edge, y, room.w - 2.0 * edge, high);
    let top = y + high + if b.low { 2.0 } else { 8.0 };
    let below = room.h - bar - if b.low { 6.0 } else { 18.0 };
    let low = below - if b.low { 6.0 } else { 14.0 };
    let foot = Foot { page, left: edge, right: room.w - edge, y: below, high: bar, least: 230.0, letters: 1.15, back: None };

    // the window with everything in it
    let (w, h) = (room.w - 2.0 * edge, low - top);
    let rim = if b.low { (22.0, 22.0) } else { (36.0, 36.0) };
    let inner = Room { w: w - 2.0 * rim.0, h: h - 2.0 * rim.1, ..*room };
    let what = foot.with(&mut b.stage, &inner, theme);
    b.stage.put(stack(vec![space().look("window").fill(), what.pad(rim.0, rim.1).fill()]), edge, top, w, h);
    // the skull in the middle of the beam above
    let k = 3.0;
    b.stage.piece("i.skull", edge + (w - 52.0 * k) / 2.0, top, 52.0 * k, 9.0 * k);
    Some(b.stage.done())
}

/// Its name above, the signs below it, and the four parties if there is room.
fn start(page: &Page, room: &Room, theme: &Theme) -> Node {
    let mut b = Ground::of((230.0, HIGH), room, (0.0, 0.0));
    let mut s = Start::of(page);
    // (the way out is a sign like the others)
    s.all.append(&mut s.last);
    let (z, w) = (b.z, b.w);
    // the name keeps its pixels on wide screens
    let k = (w / (NAME.0 + 12.0)).min(1.0);
    let (nw, nh) = (NAME.0 * k, NAME.1 * k);
    let from = (w - nw) / 2.0;
    let top = if b.low { 2.0 } else { 8.0 };
    // (the rock of its picture and ours are the same at its left edge)
    rock(&mut b, from, top);
    b.piece("i.name", from, top, nw, nh);
    if let Some(i) = s.switch {
        // (its letters are the middle of that picture)
        // (below its small line, which can be read then)
        let name = (b.x + (from + 38.0 * k) * z, b.y + top * z, 244.0 * k * z, nh * z + LINE);
        b.stage.switch(i, Some(name), room, theme);
    }

    let edge = (8.0 * z).min(room.w * 0.04);
    let under = b.y + (top + nh) * z + if b.low { 6.0 } else { 20.0 } + s.switch.map_or(0.0, |_| board::SWITCH_BELOW + LINE);
    let foot = if s.news.is_some() || s.party.is_some() { 34.0 } else { 0.0 } + if b.low { 8.0 } else { 16.0 };
    let whole = room.w - 2.0 * edge;
    // the small entries are words below the signs
    let line = if s.small.is_empty() { 0.0 } else { s.small_high(46.0f32.max(room.finger), theme) };
    let below = room.h - foot - under - line;

    // signs in rows, each with its word below
    let cell = (theme.texts[Role::Label as usize].size * 9.4).max(210.0);
    let columns = ((whole.min(NAME.0 * z * 1.1).max(4.0 * cell) / cell).floor() as usize).clamp(2, 5).min(((whole / cell).floor() as usize).max(1));
    // (one more in the same row is better than a second row: the parties stay in sight)
    let columns = if s.all.len() <= 6 && s.all.len() as f32 * cell <= whole { s.all.len().max(1) } else { columns };
    let rows = s.all.len().div_ceil(columns).max(1);
    // (none alone in the last row)
    let columns = s.all.len().div_ceil(rows).max(1);
    let words = 42.0;
    // the parties take what is left below at least so much for the signs
    let party = (PARTY * z).min((whole - 36.0) / 4.0);
    let signs = rows as f32 * (words + 88.0 + 14.0);
    let show = below - signs - 24.0 >= party && s.party.is_none();
    let space_there = if show { below - party - 24.0 } else { below };
    let sign = (space_there / rows as f32 - words - 22.0).clamp(room.finger.max(60.0), 32.0 * z.min(4.5));
    let mut lines = Vec::new();
    for some in s.all.chunks(columns) {
        let kids = some.iter().map(|i| {
            let own = SIGNS.iter().find(|n| i.id == id(n.0)).map(|n| n.0);
            let name = own.unwrap_or(match i.id {
                BACK => "quit",
                x if x == id("maps") || x == id("single") => "free",
                x if x == id("continue") => "saves",
                _ => "other",
            });
            let what = picture(id(&format!("i.is-{name}")), sign, sign).stages(&format!("i.is-{name}-lit"), "", "").own(Align::Center);
            let word = label(&i.name).lines(1).centered().height(Len::Units(words - 6.0));
            board::acts(i, press(i.id, column(vec![what, word]).gap(2.0))).look("entry").width(Len::Units(cell))
        });
        lines.push(row(kids.collect()).gap(0.0).own(Align::Center));
    }
    if line > 0.0 {
        let wide = (cell * columns as f32).min(if s.is_tidy() { 1100.0 } else { 560.0 });
        lines.push(s.below(wide, line, theme).width(Len::Units(wide)).own(Align::Center));
    }
    let space_there = space_there + line;
    let needed = rows as f32 * (sign + words + 14.0) + line;
    let list = column(lines).gap(6.0).align(Align::Center, Align::Start);
    let scrolls = needed > space_there + 1.0;
    let list = if scrolls { scroll(page.id.at(1), list) } else { list };
    let wide = (cell * columns as f32 + 20.0 + if scrolls { theme.bar + 9.0 } else { 0.0 }).min(whole);
    let high = needed.min(space_there);
    b.stage.put(list, (room.w - wide) / 2.0, under + (space_there - high) * 0.4, wide, high);
    if show {
        let gap = ((whole - 4.0 * party) / 3.0).min(party * 0.12);
        let all = 4.0 * party + 3.0 * gap;
        for n in 0..FACES.len() {
            let x = (room.w - all) / 2.0 + n as f32 * (party + gap);
            b.stage.piece(&format!("i.party-{n}"), x, room.h - foot - party, party, party);
        }
    }

    if let Some(p) = s.party {
        let width = (room.w * 0.5).clamp(280.0, 620.0);
        let n = party::arrange(p, width, 84.0, &Default::default());
        b.stage.put(column(vec![n]).align(Align::Start, Align::End), edge, room.h - 178.0, width, 170.0);
    }
    if let Some(i) = s.news {
        let n = board::acts(i, press(i.id, label(&i.name).lines(1)).look("version"));
        let width = (board::wide(&i.name, Role::Label, theme) * 1.15 + 60.0).min(room.w * 0.45);
        let high = 46.0f32.max(room.finger);
        b.stage.put(n, room.w - width - edge, room.h - high - 2.0, width, high);
    }
    b.stage.done()
}
