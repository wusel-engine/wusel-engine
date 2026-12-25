// SPDX-License-Identifier: GPL-3.0-or-later

//! The menus of Settlers IV: a mossy board in a golden frame before rocks, its title in a
//! cartouche, and the red stones that lead on and back.
//!
//! The game has one picture of 800 by 600 for every page. All of them have the same board, whose
//! moss repeats itself every 324 pixels: cut in the middle, it is as wide as any screen.
//!
//! Players who have the HD patch in their game's folder have the same pictures twice as fine or
//! finer: with them the pages are sharp on large screens.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Foot, Ground, Pieces, Start},
};
use std::path::Path;
use wusel_formats::gfx::GfxFile;
use wusel_formats_hd::{folder::{HdFolder, Size}, pak::Pak};
use wusel_input::{action::Action, draw::Image};
use wusel_menu::usual;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, Theme},
};

pub const THEME: &str = include_str!("iv.theme");

/// Pixels of the board that is repeated.
const TILE: u32 = 324;
/// Of the left end and the right end.
const LEFT: u32 = 250;
const RIGHT: u32 = 240;
/// Over so many pixels one passes over into the next.
const JOINT: u32 = 40;
/// The highest and lowest line anything may stand on, and how far from the sides.
const TOP: f32 = 90.0;
const LOW: f32 = 548.0;
const SIDE: f32 = 72.0;
/// Where the plate with the stones is cut out, from the right and from the top.
const PLATE: (f32, f32, f32, f32) = (308.0, 490.0, 246.0, 110.0);

/// The ends of the cartouche and of the plate, between which they can be longer.
const TITLE: (u32, u32) = (110, 116);
const PLATE_ENDS: (u32, u32) = (84, 78);

/// Pieces that are stretched where the screen has another shape.
pub const STRETCHED: [&str; 5] = ["iv.ground", "iv.left", "iv.right", "iv.title-mid", "iv.plate-mid"];

/// The figures that stand on some pages: name, picture, which part of it.
const FIGURES: [(&str, usize, Cut); 3] = [
    ("iv.heroes", 44, Cut(64, 24, 552, 528)),
    ("iv.boy", 47, Cut(36, 24, 226, 525)),
    ("iv.boy-shows", 46, Cut(36, 24, 384, 525)),
];

/// The files of the start pages are there.
pub fn is_there(folder: &Path) -> bool {
    GfxFile::open(&folder.join("Gfx"), 0).is_ok_and(|g| g.len() >= 320)
}

/// Where the pictures come from: the game itself, or the HD patch in its folder.
struct Source {
    set: GfxFile,
    fine: Option<Pak>,
}

impl Source {
    fn open(folder: &Path, fine: bool) -> Result<Source, String> {
        let set = GfxFile::open(&folder.join("Gfx"), 0).map_err(|e| e.to_string())?;
        let of = |f: HdFolder| f.pak(0, Size::Full, false, None).or_else(|_| f.pak(0, Size::Lite, false, None)).ok();
        Ok(Source { set, fine: fine.then(|| HdFolder::find(folder).and_then(of)).flatten() })
    }

    /// So many pixels for one of the game.
    fn k(&self) -> u32 {
        if self.fine.is_some() { 2 } else { 1 }
    }

    fn get(&self, n: usize) -> Result<Image, String> {
        let i = self.set.image(n).map_err(|e| format!("picture {n}: {e}"))?;
        let i = Image { w: i.width, h: i.height, rgba: i.rgba };
        let Some(pak) = &self.fine else { return Ok(i) };
        let (w, h) = (2 * i.w, 2 * i.h);
        let there = pak.picture(n as u32).inspect_err(|e| log::info!("picture {n} of the HD patch: {e}")).ok().flatten();
        let Some(mut p) = there.filter(|p| p.width >= w && p.height >= h) else { return Ok(art::twice(&i)) };
        while p.width >= 2 * w && p.height >= 2 * h {
            p = p.half();
        }
        let p = Image { w: p.width, h: p.height, rgba: p.rgba };
        Ok(if (p.w, p.h) == (w, h) { p } else { art::sized(&p, w, h) })
    }

    /// One that is a page of its own.
    fn whole(&self, n: usize) -> Result<Image, String> {
        let k = self.k();
        self.get(n).and_then(|i| if (i.w, i.h) == (800 * k, 600 * k) { Ok(i) } else { Err(format!("picture {n} has another size")) })
    }
}

/// All pieces, from the files of the game. `fine`: from those of the HD patch, if it is there.
pub fn pictures(folder: &Path, german: bool, fine: bool) -> Result<Vec<(String, Image)>, String> {
    let from = Source::open(folder, fine)?;
    let (get, whole, k) = (|n: usize| from.get(n), |n: usize| from.whole(n), from.k());
    let mut p = Pieces::new(k > 1);
    let (board, menu) = (whole(42)?, whole(44)?);

    let plain = plain(&board, &menu, &from)?;
    let part = |i: &Image, c: Cut| art::crop(i, c.by(k));
    let faded = |i: Image, f: Fade| art::faded(i, f.by(k));
    p.add("iv.left", faded(part(&plain, Cut(0, 0, LEFT + JOINT, 600)), Fade { right: JOINT, ..Fade::NONE }));
    let mut tile = part(&plain, Cut(LEFT as i32, 0, TILE, 600));
    // its end goes on in its beginning
    art::lay(&mut tile, &plain, Cut((LEFT + TILE) as i32, 0, JOINT, 600).by(k), (0, 0), Fade { right: JOINT, ..Fade::NONE }.by(k));
    p.add("iv.ground", tile);
    let right = part(&plain, Cut((800 - RIGHT) as i32, 0, RIGHT, 600));
    p.add("iv.right", faded(right, Fade { left: 60, ..Fade::NONE }));
    p.add("iv.rocks", whole(49)?);

    // the cartouche and the plate bring the moss around them along
    let mut title = part(&board, Cut(200, 0, 406, 106));
    art::lay(&mut title, &get(183)?, Cut(200, 0, 48, 53).by(k), (0, 0), Fade::NONE);
    art::put(&mut title, &get(184)?, (354 * k as i32, 4 * k as i32));
    p.add_in_three("iv.title", &faded(title, Fade { top: 0, ..Fade::all(8) }), TITLE);
    let mut plate = part(&board, Cut(492, 490, 246, 110));
    decorate(&mut plate, (492, 490), &from)?;
    p.add_in_three("iv.plate", &faded(plate, Fade { bottom: 0, ..Fade::all(8) }), PLATE_ENDS);
    for (name, n) in [("iv.back", 65), ("iv.go", 67)] {
        let stone = get(n)?;
        p.add(&format!("{name}-lit"), art::lit(&stone, 1.4));
        p.add(&format!("{name}-off"), art::grey(&stone));
        p.add(name, stone);
    }

    for (name, n, cut) in FIGURES {
        let mut all = whole(n)?;
        if n != FIGURES[0].1 {
            without_title(&mut all, k);
        }
        p.add(name, faded(part(&all, cut), Fade::all(12)));
    }
    p.add("iv.logo", get(if german { 130 } else { 131 })?);

    // each button: as it is, under the pointer, pressed
    for (n, first) in [194, 196, 198, 200].into_iter().enumerate() {
        buttons(&mut p, &format!("iv.button.{}", n + 1), get(first)?, get(first + 1)?);
    }
    for (n, first) in [151, 155, 159, 163].into_iter().enumerate() {
        buttons(&mut p, &format!("iv.bar.{}", n + 1), get(first)?, get(first + 1)?);
    }
    buttons(&mut p, "iv.slab", get(149)?, get(150)?);
    let (key, down) = (get(128)?, get(129)?);
    buttons(&mut p, "iv.key", key, down);

    p.add("iv.dark", dark(&whole(43)?, k));
    p.add("iv.sheet", sheet(&plain, k));
    p.add("iv.ring", ring(&get(211)?, k));
    p.add("iv.check", art::beside(&[&get(233)?, &get(234)?]));
    p.add("iv.knob", get(85)?);
    let signs = [
        ("check", 147),
        ("cross", 148),
        ("lock", 87),
        ("right", 107),
        ("left", 109),
        ("up", 111),
        ("down", 113),
        ("star", 253),
        ("computer", 93),
    ];
    for (name, n) in signs {
        p.add(&format!("iv.sign.{name}"), get(n)?);
    }
    Ok(p.done())
}

/// The heroes of the main menu below its name.
pub fn poster(folder: &Path, german: bool, fine: bool) -> Result<Image, String> {
    let from = Source::open(folder, fine)?;
    let mut out = art::shaded(art::sized(&art::crop(&from.whole(FIGURES[0].1)?, Cut(128, 14, 345, 460).by(from.k())), 540, 720), 200, 0.4);
    art::title(&mut out, &art::trimmed(&from.get(if german { 130 } else { 131 })?), 640, 0.86);
    Ok(out)
}

/// Leaves, mushrooms and jewels fill what the background leaves out. `at`: where `to` was cut out.
fn decorate(to: &mut Image, at: (i32, i32), from: &Source) -> Result<(), String> {
    let k = from.k() as i32;
    for (n, x, y) in [(190, 10, 19), (185, 769, 18), (186, 711, 212), (187, 607, 0), (188, 0, 524), (189, 0, 470), (193, 711, 579)] {
        art::put(to, &from.get(n)?, ((x - at.0) * k, (y - at.1) * k));
    }
    Ok(())
}

/// The board with nothing on it: where the cartouche and the plate are, the main menu has none.
fn plain(board: &Image, menu: &Image, source: &Source) -> Result<Image, String> {
    let (mut p, k) = (board.clone(), source.k());
    let mut lay = |from: &Image, c: Cut, at: (i32, i32), f: Fade| art::lay(&mut p, from, c.by(k), (at.0 * k as i32, at.1 * k as i32), f.by(k));
    lay(menu, Cut(200, 0, 406, 94), (200, 0), Fade { top: 0, ..Fade::all(8) });
    // … but the feathers and the horns of its heroes: the same moss stands beside them
    lay(menu, Cut(524, 22, 48, 80), (200, 22), Fade::all(8));
    lay(board, Cut(150, 116, 300, 40), (366, 70), Fade::all(10));
    lay(board, Cut(150, 112, 300, 34), (200, 84), Fade::all(8));
    lay(board, Cut(150, 112, 206, 34), (404, 84), Fade::all(8));
    lay(menu, Cut(596, 490, 138, 110), (596, 490), Fade { bottom: 0, ..Fade::all(8) });
    lay(menu, Cut(490, 548, 120, 52), (490, 548), Fade { left: 6, right: 6, ..Fade::NONE });
    lay(board, Cut(490 - TILE as i32, 490, 116, 60), (490, 490), Fade { bottom: 0, ..Fade::all(8) });
    // (below its figures the dark line is another one)
    lay(board, Cut(300, 545, 120, 13), (490, 545), Fade { top: 3, ..Fade::NONE });
    decorate(&mut p, (0, 0), source)?;
    Ok(p)
}

fn buttons(p: &mut Pieces, name: &str, up: Image, down: Image) {
    // the state stands before the number
    let of = |state: &str| match name.rsplit_once('.') {
        Some((a, n)) if n.parse::<u8>().is_ok() => format!("{a}{state}.{n}"),
        _ => format!("{name}{state}"),
    };
    p.add(&of("-lit"), art::lit(&up, 1.4));
    p.add(&of("-down"), down);
    p.add(name, up);
}

/// Beside the heads of the figures begins the cartouche with the title: nothing is left of it.
fn without_title(i: &mut Image, k: u32) {
    for y in 0..106 * k {
        let from = 205 * k + y.saturating_sub(55 * k) * 3 / 4;
        for x in from..i.w {
            // soft at its edge
            let seen = 1.0 - ((x - from + 1) as f32).min((106 * k - y) as f32) / (6 * k) as f32;
            let seen = seen.max(0.0);
            if let Some(a) = i.rgba.get_mut(((y * i.w + x) * 4 + 3) as usize) {
                *a = (f32::from(*a) * seen) as u8;
            }
        }
    }
}

/// The sunken field for lists, its inside as wide as the moss repeats itself.
fn dark(from: &Image, k: u32) -> Image {
    let mut d = art::empty((5 + TILE + 7) * k, 386 * k);
    art::lay(&mut d, from, Cut(308, 97, 5 + TILE, 386).by(k), (0, 0), Fade::NONE);
    art::lay(&mut d, from, Cut(649, 97, 7, 386).by(k), (((5 + TILE) * k) as i32, 0), Fade::NONE);
    d
}

/// A board of its own with the golden edge of the large one.
fn sheet(plain: &Image, k: u32) -> Image {
    let k = k as i32;
    let edge = 20 * k;
    let size = TILE as i32 * k + 2 * edge;
    let mut s = art::empty(size as u32, size as u32);
    let pixel = |x: i32, y: i32| art::crop(plain, Cut(x, y, 1, 1));
    for y in 0..size {
        for x in 0..size {
            let (l, t, r, b) = (x, y, size - 1 - x, size - 1 - y);
            let near = l.min(t).min(r).min(b);
            // along the sides the frame is straight for a hundred pixels: there and back
            let along = |v: i32| {
                let n = v.rem_euclid(180 * k);
                196 * k + if n < 90 * k { n } else { 180 * k - 1 - n }
            };
            let c = match () {
                _ if near >= edge => pixel(LEFT as i32 * k + x - edge, 130 * k + y - edge),
                _ if near == t => pixel(LEFT as i32 * k + x, 19 * k + t),
                _ if near == b => pixel(LEFT as i32 * k + x, 562 * k - 1 - b),
                _ if near == l => pixel(57 * k + l, along(y)),
                _ => pixel(743 * k - 1 - r, along(y)),
            };
            art::put(&mut s, &c, (x, y));
        }
    }
    s
}

/// The four golden corners around what is chosen, without what was between them.
fn ring(from: &Image, k: u32) -> Image {
    let (long, thin) = (14 * k, 5 * k);
    let mut out = art::empty(from.w, from.h);
    let (w, h) = (from.w as i32, from.h as i32);
    let arm = long as i32;
    for (x, y) in [(0, 0), (w - arm, 0), (0, h - arm), (w - arm, h - arm)] {
        // only the two arms, no part of the picture inside
        let (ax, ay) = (if x == 0 { 0 } else { w - thin as i32 }, if y == 0 { 0 } else { h - thin as i32 });
        art::lay(&mut out, from, Cut(x, ay, long, thin), (x, ay), Fade::NONE);
        art::lay(&mut out, from, Cut(ax, y, thin, long), (ax, y), Fade::NONE);
    }
    out
}

/// The board on a screen.
fn ground(room: &Room) -> Ground {
    // (the rocks above and below may leave a low one)
    let mut b = Ground::new(room, (9.0, 13.0));
    let (w, h) = (b.w, b.h);
    b.repeated("iv.ground", (LEFT as f32, w - RIGHT as f32 + 60.0), TILE as f32, 0.0, h);
    b.stretched("iv.left", 0.0, 0.0, (LEFT + JOINT) as f32, h);
    b.stretched("iv.right", w - RIGHT as f32, 0.0, RIGHT as f32, h);
    b
}

fn stand(b: &mut Ground, name: &str) {
    if let Some((_, _, c)) = FIGURES.iter().find(|f| f.0 == name) {
        b.piece(name, c.0 as f32, c.1 as f32, c.2 as f32, c.3 as f32);
    }
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    let mut b = ground(&board::above_the_help(page, room));
    if &*page.kind == "start" {
        return Some(start(page, room, b, theme));
    }
    let z = b.z;
    // (a page with much on it for somebody near: its frame takes little of it)
    let fine = room.is_fine() && !b.low;
    let small = match () {
        _ if b.low => 0.72,
        _ if fine => 0.6,
        _ => 1.0,
    };
    let (mut left, right) = ((SIDE * z + b.x).max(0.0), (b.x + (b.w - SIDE) * z).min(room.w));
    let from = match () {
        _ if b.low => 74.0,
        _ if fine => 62.0,
        _ => TOP,
    };
    let top = (b.y + z * from).max(0.0);
    let low = (b.y + LOW * z).min(room.h);

    // somebody stands there if the page has room for them
    let table = page.parts.iter().any(|p| p.slot == "people");
    let enough = if board::is_quiet(page) { 900.0 } else { 1252.0 };
    if let Some((name, w)) = figure(&page.kind)
        && !table
        && !b.low
        && right - b.x - w * z >= enough
    {
        stand(&mut b, name);
        left = b.x + w * z;
    }

    // the title in its cartouche, which is as wide as it takes
    let words = (board::wide(&page.title, Role::Title, theme) / z / small + 20.0).clamp(180.0, (b.w - 300.0) / small);
    let (w, h) = ((226.0 + words) * small, 106.0 * small);
    let (x, y) = ((b.w - w) / 2.0, if b.low { 8.0 } else { 0.0 });
    b.in_three("iv.title", TITLE, x, y, w, h, small);
    let name = column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center);
    // (a line of letters needs some height on a small screen, too)
    let high = (38.0 * small).max(58.0 / z);
    b.put(name, x + 96.0 * small, y + 57.0 * small - high / 2.0, w - 192.0 * small, high);

    if fine {
        // buttons instead of the stones on their large plate
        let bar = 50.0;
        let foot = Foot { page, left, right, y: low - bar, high: bar, least: 230.0, letters: 1.0, back: None };
        let inner = Room { w: right - left, h: low - bar - 12.0 - top, ..*room };
        let what = foot.with(&mut b.stage, &inner, theme);
        b.stage.put(what, left, top, inner.w, inner.h);
        return Some(b.stage.done());
    }

    // the stones: back, and on
    let act = board::main_act(page);
    let mut corner = None;
    if page.back.is_some() || act.is_some() {
        // (a page without anything to go on to says "back" on the plate)
        let word = act.map(|i| &i.name).or(page.back.as_ref());
        let words = word.map_or(0.0, |w| board::wide(w, Role::Label, theme) / z + 24.0);
        let more = (words.clamp(76.0, (b.w * 0.34).max(120.0)) - 76.0).max(0.0);
        let left = b.w - PLATE.0 - more;
        b.in_three("iv.plate", PLATE_ENDS, left, PLATE.1, PLATE.2 + more, PLATE.3, 1.0);
        corner = Some(((PLATE.2 + more - 14.0) * z, (LOW - PLATE.1 - 4.0) * z));
        // (a finger needs more than the stone)
        let reach = (room.finger / z).max(47.0);
        if let Some(word) = &page.back {
            let stone = picture(id("iv.back"), 43.0 * z, 65.0 * z).stages("iv.back-lit", "", "");
            let (what, wide) = match act {
                Some(_) => (stack(vec![stone.anchor(0.5, 0.5)]).fill(), reach),
                None => (row(vec![space().width(Len::Units((reach - 43.0) / 2.0 * z)), stone, label(word).lines(1).centered().wide()]).gap(0.0), reach / 2.0 + 150.0 + more),
            };
            let n = press(BACK, what).look("stone").key(Action::Back).hint_over().help(word);
            b.put(n, left + 40.0 - reach / 2.0, 514.0, wide, 69.0);
        }
        if let Some(i) = act {
            let stone = picture(id("iv.go"), 43.0 * z, 65.0 * z).stages("iv.go-lit", "", "iv.go-off");
            let name = label(&i.name).lines(1).centered().wide();
            let n = press(i.id, row(vec![name, stone]).gap(10.0 * z)).look("stone");
            b.put(board::acts(i, n), left + 88.0, 514.0, 144.0 + more, 69.0);
        }
    }

    let inner = Room { w: right - left, h: low - top, ..*room };
    let what = usual::inside(page, &inner, theme, corner);
    b.stage.put(what, left, top, inner.w, inner.h);
    Some(b.stage.done())
}

/// Who stands on a page, and how much of its left they take.
fn figure(kind: &str) -> Option<(&'static str, f32)> {
    Some(match kind {
        "welcome" | "loading" => ("iv.boy-shows", 424.0),
        "options" | "advanced" | "topic" | "first-day" | "extras" | "preset" | "presets" | "controls" | "saves" | "replays" | "honours" | "credits" | "news" | "online" | "files" | "campaigns" | "report" => ("iv.boy", 262.0),
        _ => return None,
    })
}

/// The heroes, the name of the game, and its buttons one below the other.
fn start(page: &Page, room: &Room, mut b: Ground, theme: &Theme) -> Node {
    let z = b.z;
    let mut s = Start::of(page);
    // (one alone beside many others is what the game did not have)
    let more = if s.small.len() == 1 && s.all.len() > 4 { s.small.pop() } else { None };
    let high = (30.0 * z).max(room.finger).max(50.0);
    let gap = (5.0 * z).max(6.0);
    let from = b.y + z * if b.low { 104.0 } else { 122.0 };
    let to = (b.y + z * LOW).min(room.h);
    let right = (b.x + (b.w - 86.0) * z).min(room.w);
    let most = right - (b.x + SIDE * z).max(0.0);
    let broad = s.broad((161.0 * z).max(270.0), 1.0, theme).min(most);
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button });
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 0.0), (most, to - from), dress);
    // the heroes are there if nothing would lie over them (a little does in the game, too)
    let free = (right - wide - b.x) / z;
    if free > 520.0 {
        stand(&mut b, "iv.heroes");
    }
    let logo = if b.low { 0.9 } else { 1.0 };
    let middle = (right - wide / 2.0 - b.x) / z;
    b.piece("iv.logo", middle - 75.5 * logo, if b.low { 30.0 } else { 43.0 }, 151.0 * logo, 66.0 * logo);
    b.stage.put(list, right - wide, from, wide, needed);

    // below the heroes: who is here, and what is new, as small as the game writes its version
    let mut below = Vec::new();
    let room_there = (free * z - SIDE * z - 40.0).clamp(300.0, 620.0);
    if let Some(p) = s.party {
        below.push(party::arrange(p, room_there, 84.0, &Default::default()));
    }
    let small = [s.news, more];
    below.extend(small.iter().flatten().map(|i| board::acts(i, press(i.id, label(&i.name).lines(1)).look("version")).least(room.finger.max(96.0), 0.0).own(Align::Start)));
    if !below.is_empty() {
        let h = if s.party.is_some() { 170.0 } else { 0.0 } + small.iter().flatten().count() as f32 * (high.max(64.0) + 8.0);
        b.stage.put(column(below).gap(8.0).align(Align::Start, Align::End), (b.x + SIDE * z).max(0.0), to - h, room_there, h);
    }
    b.stage.done()
}
