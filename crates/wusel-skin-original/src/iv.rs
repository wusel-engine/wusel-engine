// SPDX-License-Identifier: GPL-3.0-or-later

//! The menus of Settlers IV: a mossy board in a golden frame before rocks, its title in a
//! cartouche, and the red stones that lead on and back.
//!
//! The game has one picture of 800 by 600 for every page. All of them have the same board, whose
//! moss repeats itself every 324 pixels: cut in the middle, it is as wide as any screen. Where words
//! stand on it, on every page but the first, it is calmer than in the game (see [`moss`]).
//!
//! Players who have the HD patch in their game's folder have the same pictures twice as fine or
//! finer: with them the pages are sharp on large screens.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Ground, Pieces, Start},
    moss::{self, Part},
};
use std::path::{Path, PathBuf};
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
/// How far to the right the heroes of the start page reach.
const HEROES: f32 = 616.0;
/// Where the board has nothing but moss.
const MOSS: Cut = Cut(90, 118, 620, 360);
/// Where the plate with the stones is cut out, from the right and from the top.
const PLATE: (f32, f32, f32, f32) = (308.0, 490.0, 246.0, 110.0);

/// The ends of the cartouche and of the plate, between which they can be longer.
const TITLE: (u32, u32) = (110, 116);
const PLATE_ENDS: (u32, u32) = (84, 78);

/// Pieces that are stretched where the screen has another shape.
pub const STRETCHED: [&str; 8] =
    ["iv.ground", "iv.left", "iv.right", "iv.calm-ground", "iv.calm-left", "iv.calm-right", "iv.title-mid", "iv.plate-mid"];

/// The figures that stand on some pages: name, picture, which part of it.
const FIGURES: [(&str, usize, Cut); 3] = [
    ("iv.heroes", 44, Cut(64, 24, 552, 528)),
    ("iv.boy", 47, Cut(36, 24, 226, 525)),
    ("iv.boy-shows", 46, Cut(36, 24, 384, 525)),
];

/// What stands before the entries of the start page: name of the entry, of the piece, its number in
/// the set of the Mission CD if it is from there, and in the first one.
const SIGNS: [(&str, &str, Option<usize>, usize); 9] = [
    ("tutorial", "iv.menu.tutorial", Some(42), 71),
    ("single", "iv.menu.single", None, 24),
    ("online", "iv.menu.online", None, 315),
    ("continue", "iv.menu.continue", None, 67),
    ("saves", "iv.menu.saves", Some(23), 77),
    ("behind:support", "iv.menu.support", Some(43), 69),
    ("options", "iv.menu.options", None, 248),
    ("editor", "iv.menu.editor", None, 140),
    ("quit", "iv.menu.quit", None, 19),
];

/// The same for whoever arranges them.
const MARKS: [(&str, &str); 9] = {
    let mut all = [("", ""); 9];
    let mut n = 0;
    while n < 9 {
        all[n] = (SIGNS[n].0, SIGNS[n].1);
        n += 1;
    }
    all
};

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
        Source::of(folder, 0, fine)
    }

    /// Another set of pictures than that of the menus.
    fn of(folder: &Path, number: u32, fine: bool) -> Result<Source, String> {
        let set = GfxFile::open(&folder.join("Gfx"), number).map_err(|e| e.to_string())?;
        let of = |f: HdFolder| f.pak(number, Size::Full, false, None).or_else(|_| f.pak(number, Size::Lite, false, None)).ok();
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

    /// The name of the game. The HD patch has painted one into the page behind it instead and has an
    /// empty picture here: then it is the game's own.
    fn name(&self, german: bool) -> Result<Image, String> {
        let n = if german { 130 } else { 131 };
        let i = self.get(n)?;
        if !is_empty(&i) || self.fine.is_none() {
            return Ok(i);
        }
        let own = self.set.image(n).map_err(|e| format!("picture {n}: {e}"))?;
        Ok(art::twice(&Image { w: own.width, h: own.height, rgba: own.rgba }))
    }

    /// One that is a page of its own.
    fn whole(&self, n: usize) -> Result<Image, String> {
        self.sized(n, (800, 600))
    }

    fn sized(&self, n: usize, (w, h): (u32, u32)) -> Result<Image, String> {
        let k = self.k();
        self.get(n).and_then(|i| if (i.w, i.h) == (w * k, h * k) { Ok(i) } else { Err(format!("picture {n} has another size")) })
    }
}

/// Nothing of it can be seen.
fn is_empty(i: &Image) -> bool {
    i.rgba.chunks_exact(4).all(|p| p[3] <= 8)
}

/// The page of the main menu without a name painted into it ([`Source::name`]): there is moss again.
fn main_page(board: &Image, mut menu: Image, source: &Source) -> Result<Image, String> {
    if source.fine.is_some() && is_empty(&source.get(131)?) {
        let k = source.k();
        art::lay(&mut menu, board, Cut(300, 180, 212, 120).by(k), (522 * k as i32, 26 * k as i32), Fade { left: 8, right: 8, top: 4, bottom: 10 }.by(k));
    }
    Ok(menu)
}

/// All pieces, from the files of the game. `fine`: from those of the HD patch, if it is there.
pub fn pictures(folder: &Path, german: bool, fine: bool) -> Result<Vec<(String, Image)>, String> {
    let from = Source::open(folder, fine)?;
    let (get, whole, k) = (|n: usize| from.get(n), |n: usize| from.whole(n), from.k());
    let mut p = Pieces::new(k > 1);
    let board = whole(42)?;
    let menu = main_page(&board, whole(44)?, &from)?;

    let plain = plain(&board, &menu, &from)?;
    let part = |i: &Image, c: Cut| art::crop(i, c.by(k));
    let faded = |i: Image, f: Fade| art::faded(i, f.by(k));
    let left = part(&plain, Cut(0, 0, LEFT + JOINT, 600));
    let mut tile = part(&plain, Cut(LEFT as i32, 0, TILE, 600));
    // its end goes on in its beginning
    art::lay(&mut tile, &plain, Cut((LEFT + TILE) as i32, 0, JOINT, 600).by(k), (0, 0), Fade { right: JOINT, ..Fade::NONE }.by(k));
    let right = part(&plain, Cut((800 - RIGHT) as i32, 0, RIGHT, 600));
    let ends = |p: &mut Pieces, name: &str, left: Image, right: Image| {
        p.add(&format!("iv.{name}left"), faded(left, Fade { right: JOINT, ..Fade::NONE }));
        p.add(&format!("iv.{name}right"), faded(right, Fade { left: 60, ..Fade::NONE }));
    };
    // (twice as wide as the frame repeats itself: more than there is between the ends on most screens)
    let calm = moss::field(&part(&plain, MOSS), 2 * TILE, k);
    p.add("iv.calm-ground", moss::calmed(moss::twice(&tile), Part::Middle, LEFT as f32, &calm, k));
    ends(&mut p, "calm-", moss::calmed(left.clone(), Part::Left, 0.0, &calm, k), moss::calmed(right.clone(), Part::Right, (800 - RIGHT) as f32, &calm, k));
    p.add("iv.ground", tile);
    ends(&mut p, "", left, right);
    p.add("iv.rocks", whole(49)?);

    // the cartouche and the plate, with a little of the moss around them
    let mut title = part(&board, Cut(200, 0, 406, 106));
    art::lay(&mut title, &get(183)?, Cut(200, 0, 48, 53).by(k), (0, 0), Fade::NONE);
    art::put(&mut title, &get(184)?, (354 * k as i32, 4 * k as i32));
    p.add_in_three("iv.title", &faded(moss::title(title, k), Fade { top: 0, ..Fade::all(8) }), TITLE);
    let mut plate = part(&board, Cut(492, 490, 246, 110));
    decorate(&mut plate, (492, 490), &from)?;
    p.add_in_three("iv.plate", &faded(moss::plate(plate, k), Fade { bottom: 0, ..Fade::all(8) }), PLATE_ENDS);
    for (name, n) in [("iv.back", 65), ("iv.go", 67)] {
        let stone = get(n)?;
        p.add(&format!("{name}-lit"), art::lit(&stone, 1.4));
        p.add(&format!("{name}-off"), art::grey(&stone));
        p.add(name, stone);
    }
    // who is ready: a green stone or a red one, large on the plate and small in a row
    for (name, large, small) in [("ready", 72, 69), ("unready", 71, 85)] {
        let of = |n: usize| get(n).map(|i| art::marked(&art::trimmed(&i), name == "ready"));
        let field = of(large)?;
        p.add(&format!("iv.{name}-lit"), art::lit(&field, 1.3));
        p.add(&format!("iv.{name}"), field);
        p.add(&format!("iv.sign.{name}"), art::squared(&of(small)?));
    }

    for (name, n, cut) in FIGURES {
        // (the heroes stand on the page that has the game's moss, the others on that with the calm one)
        let one = match n == FIGURES[0].1 {
            true => part(&menu, cut),
            false => moss::figure(part(&without_title(whole(n)?, k), cut), &part(&board, cut), k),
        };
        p.add(name, faded(one, Fade::all(12)));
    }
    p.add("iv.logo", from.name(german)?);

    // each button: as it is, under the pointer, pressed. The game has them in one size, so low that
    // nothing of what is inside could be repeated: there is moss enough on the board.
    let moss = part(&plain, MOSS);
    let large = |p: &mut Pieces, name: &str, first: usize, edges: (u32, u32, u32, u32), times: (u32, u32), at: (u32, u32)| -> Result<(), String> {
        let edges = (edges.0 * k, edges.1 * k, edges.2 * k, edges.3 * k);
        let of = |n: usize| Ok::<_, String>(art::grown(&get(n)?, edges, times, &moss, (at.0 * k, at.1 * k), Fade { left: 3, top: 3, right: 1, bottom: 1 }.by(k)));
        buttons(p, name, of(first)?, of(first + 1)?);
        Ok(())
    };
    for (n, first) in [194, 196, 198, 200].into_iter().enumerate() {
        large(&mut p, &format!("iv.button.{}", n + 1), first, (9, 9, 9, 11), (3, 7), (50 * n as u32, 90 * n as u32))?;
    }
    for (n, first) in [151, 155, 159, 163].into_iter().enumerate() {
        large(&mut p, &format!("iv.bar.{}", n + 1), first, (9, 8, 9, 9), (3, 5), (30, 95 * n as u32))?;
    }
    large(&mut p, "iv.slab", 149, (8, 8, 9, 9), (3, 7), (70, 40))?;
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
    p.add("iv.sign.laurel", art::squared(&art::trimmed(&get(146)?)));
    // (whoever has not got the Mission CD has others for some of them)
    let more = Source::of(folder, 18, fine).ok().filter(|s| s.k() == k);
    for (_, name, there, here) in SIGNS {
        let own = there.zip(more.as_ref()).and_then(|(n, s)| s.get(n).ok());
        p.add(name, art::trimmed(&own.map_or_else(|| get(here), Ok)?));
    }
    Ok(p.done())
}

/// Its name.
pub fn logo(folder: &Path, german: bool, fine: bool) -> Result<Image, String> {
    let from = Source::open(folder, fine)?;
    let name = art::trimmed(&from.name(german)?);
    // (its letters are so small that steps would be seen even twice as large)
    Ok(if from.k() > 1 { name } else { art::soft(&art::twice(&art::twice(&name)), 2.2, 1.1, 2.4) })
}

/// Where the game has painted what its campaigns are about: the campaign, the set, the page in it
/// and the part of that page.
const PAINTED: [(&str, u32, usize, Cut); 24] = [
    ("tutorial", 0, 47, Cut(10, 20, 600, 300)),
    ("roman", 0, 254, Cut(60, 90, 500, 265)),
    ("viking", 0, 256, Cut(60, 60, 540, 290)),
    ("maya", 0, 255, Cut(40, 60, 550, 290)),
    ("dark", 0, DARK, Cut(30, 100, 600, 310)),
    ("trojan", 28, WAITS, Cut(40, 50, 560, 290)),
    ("ao_roman", 18, 59, Cut(60, 130, 420, 230)),
    ("ao_viking", 18, 61, Cut(70, 120, 620, 340)),
    ("ao_maya", 18, 58, Cut(60, 130, 600, 320)),
    ("ao_settle", 18, 57, Cut(80, 110, 640, 340)),
    ("md_dark", 18, 59, Cut(80, 130, 640, 340)),
    ("md_historical", 0, 255, Cut(320, 80, 280, 155)),
    ("md_conquer", 0, 256, Cut(360, 105, 240, 135)),
    ("md_eco", 18, 57, Cut(60, 190, 420, 230)),
    ("md_conflict", 18, 57, Cut(320, 110, 420, 230)),
    ("md_bonus", 0, 254, Cut(250, 190, 330, 180)),
    ("md2_roman", 0, 254, Cut(80, 185, 330, 180)),
    ("md2_viking", 0, 256, Cut(110, 65, 340, 190)),
    ("md2_trojan", 28, WAITS, Cut(60, 50, 420, 230)),
    ("md2_maya", 0, 255, Cut(30, 150, 330, 180)),
    ("xmd3_roman", 18, 59, Cut(60, 120, 500, 270)),
    ("xmd3_viking", 18, 61, Cut(60, 200, 420, 230)),
    ("xmd3_trojan", 28, WAITS, Cut(40, 60, 640, 340)),
    ("xmd3_maya", 18, 58, Cut(60, 130, 420, 230)),
];

/// The page with the one who serves the darkness …
const DARK: usize = 41;
/// … and that with a bar for whoever waits, of which only the figure is wanted.
const WAITS: usize = 96;

/// The paintings of the campaigns, for whoever wants several of them: the files stay open.
pub struct Paintings {
    folder: PathBuf,
    pub fine: bool,
    sets: Vec<(u32, Source)>,
    /// The board with nothing on it.
    plain: Option<Image>,
}

impl Paintings {
    pub fn new(folder: &Path, fine: bool) -> Paintings {
        Paintings { folder: folder.into(), fine, sets: Vec::new(), plain: None }
    }

    /// `campaign`: such as `s4:roman`. An error where a file of an add-on is missing.
    pub fn get(&mut self, campaign: &str) -> Result<Image, String> {
        let name = campaign.strip_prefix("s4:").unwrap_or(campaign);
        let (_, set, n, cut) = *PAINTED.iter().find(|p| p.0 == name).ok_or("nothing is painted of that")?;
        // a painting has a frame of its own, the figures stand before the moss of the board
        let painting = set == 0 && (254..=256).contains(&n);
        let (page, k) = {
            let s = self.set(set)?;
            (if painting { s.sized(n, (618, 442))? } else { s.whole(n)? }, s.k())
        };
        let page = if painting { page } else { self.on_moss(page, k, n)? };
        let mut i = art::crop(&page, cut.by(k));
        if n == DARK {
            for p in i.rgba.chunks_exact_mut(4) {
                for (c, night) in p.iter_mut().zip([44u16, 16, 78]) {
                    *c = ((u16::from(*c) * 58 + night * 42) / 100) as u8;
                }
            }
        }
        Ok(if k > 1 { i } else { art::twice(&i) })
    }

    fn set(&mut self, number: u32) -> Result<&Source, String> {
        let at = match self.sets.iter().position(|s| s.0 == number) {
            Some(at) => at,
            None => {
                self.sets.push((number, Source::of(&self.folder, number, self.fine)?));
                self.sets.len() - 1
            }
        };
        Ok(&self.sets[at].1)
    }

    /// The figures of a page without its cartouche and without what else is on it.
    fn on_moss(&mut self, mut page: Image, k: u32, n: usize) -> Result<Image, String> {
        if self.plain.is_none() {
            let s = self.set(0)?;
            let made = plain(&s.whole(42)?, &s.whole(44)?, s)?;
            self.plain = Some(made);
        }
        let Some(plain) = self.plain.as_ref().filter(|p| p.w == page.w) else { return Err("only some of the files are finer".into()) };
        if n == WAITS {
            art::lay(&mut page, plain, Cut(420, 225, 270, 150).by(k), (420 * k as i32, 225 * k as i32), Fade::all(8).by(k));
        }
        let page = without_title(page, k);
        let mut all = plain.clone();
        art::put(&mut all, &page, (0, 0));
        Ok(all)
    }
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
fn without_title(mut i: Image, k: u32) -> Image {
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
    i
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

/// The board on a screen. `calm`: words stand on it.
fn ground(room: &Room, calm: bool) -> Ground {
    // (the rocks above and below may leave a low one)
    let mut b = Ground::new(room, (9.0, 13.0));
    let (w, h) = (b.w, b.h);
    let (middle, left, right, wide) = match calm {
        true => ("iv.calm-ground", "iv.calm-left", "iv.calm-right", 2 * TILE),
        false => ("iv.ground", "iv.left", "iv.right", TILE),
    };
    b.repeated(middle, (LEFT as f32, w - RIGHT as f32 + 60.0), wide as f32, 0.0, h);
    b.stretched(left, 0.0, 0.0, (LEFT + JOINT) as f32, h);
    b.stretched(right, w - RIGHT as f32, 0.0, RIGHT as f32, h);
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
    let first = &*page.kind == "start";
    let mut b = ground(&board::above_the_help(page, room), !first);
    if first {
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

    // the stones: back, and on. As in the game nothing but their arrows is on them; what they do is
    // said to whoever points at them.
    let act = board::main_act(page);
    let mut corner = None;
    if page.back.is_some() || act.is_some() {
        let k = if fine { 0.7 } else { 1.0 };
        let (left, top) = (b.w - PLATE.0 + PLATE.2 * (1.0 - k), PLATE.1 + PLATE.3 * (1.0 - k));
        b.in_three("iv.plate", PLATE_ENDS, left, top, PLATE.2 * k, PLATE.3 * k, k);
        corner = Some(((PLATE.2 * k - 14.0) * z, (LOW - top - 4.0) * z));
        // (a finger needs more than the stone)
        let (w, h) = ((room.finger / z).max(47.0 * k), 69.0 * k);
        let mut stone = |of: Id, name: &str, at: f32, does: &dyn Fn(Node) -> Node| {
            let stone = picture(id(name), 43.0 * k * z, 65.0 * k * z).stages(&format!("{name}-lit"), "", &format!("{name}-off"));
            let n = press(of, stack(vec![stone.anchor(0.5, 0.5)]).fill()).look("stone").hint_over();
            b.put(does(n), left + at * k - w / 2.0, top + 58.5 * k - h / 2.0, w, h);
        };
        if let Some(word) = &page.back {
            stone(BACK, "iv.back", 40.0, &|n| n.key(Action::Back).help(word));
        }
        let says = |i: &Item| match i.help.is_empty() {
            true => i.name.to_string(),
            false => format!("{}: {}", i.name, i.help),
        };
        // whoever says whether they are ready has the field in the middle of the plate for it, and
        // the stone beside it is the host's
        let field = |i: &&Item| matches!(i.sign, Some(Sign::Ready | Sign::Unready));
        if let Some(i) = act.filter(|i| !field(i)) {
            stone(i.id, "iv.go", 210.0, &|n| board::acts(i, n).help(&says(i)));
        }
        if let Some(i) = act.filter(field) {
            let name = if i.sign == Some(Sign::Ready) { "iv.ready" } else { "iv.unready" };
            let (w, h) = (82.0 * k, 34.0 * k);
            let oval = picture(id(name), w * z, h * z).stages(&format!("{name}-lit"), "", "");
            let n = press(i.id, stack(vec![oval.anchor(0.5, 0.5)]).fill()).look("stone").hint_over();
            let high = (room.finger / z).max(h);
            b.put(board::acts(i, n).help(&says(i)), left + 125.5 * k - w / 2.0, top + 61.0 * k - high / 2.0, w, high);
            b.piece("iv.go-off", left + (210.0 - 21.5) * k, top + (58.5 - 32.5) * k, 43.0 * k, 65.0 * k);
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
        "options" | "topic" | "first-day" | "extras" | "preset" | "presets" | "controls" | "saves" | "replays" | "honours" | "credits" | "news" | "online" | "files" | "report" => ("iv.boy", 262.0),
        _ => return None,
    })
}

/// The heroes, the name of the game, and its buttons one below the other.
fn start(page: &Page, room: &Room, mut b: Ground, theme: &Theme) -> Node {
    let z = b.z;
    let mut s = Start::of(page);
    let tidy = s.is_tidy();
    if tidy {
        (s.signs, s.pictures) = (true, &MARKS);
        s.size.1 = (36.0 * z).clamp(34.0, 66.0);
    }
    // (one alone beside many others is what the game did not have)
    let more = if s.small.len() == 1 && !tidy && s.all.len() > 4 { s.small.pop() } else { None };
    // the name of the game, larger where few entries stand below it; it is the way to another one
    let (logo, above) = match (tidy, b.low) {
        (true, true) => (0.85, 11.0),
        (true, false) => (1.35, 29.0),
        (false, true) => (0.9, 30.0),
        (false, false) => (1.0, 43.0),
    };
    let switch = if s.switch.is_some() { board::SWITCH_BELOW } else { 0.0 };
    let from = match () {
        _ if tidy || switch > 0.0 => b.y + (above + 66.0 * logo) * z + switch + 8.0 * z,
        _ if b.low => b.y + 104.0 * z,
        _ => b.y + 122.0 * z,
    };
    let to = (b.y + z * LOW).min(room.h);
    let right = (b.x + (b.w - 86.0) * z).min(room.w);
    let most = right - (b.x + SIDE * z).max(0.0);
    let gap = (5.0 * z).max(6.0);
    let least = (30.0 * z).max(room.finger).max(50.0);
    // a version that came while somebody was here has a button of its own below the others
    let update = s.news.filter(|i| i.rank == Rank::Main && tidy);
    let group = 14.0 * z;
    let update_gap = if b.low { gap } else { group };
    let more_room = if update.is_some() { update_gap } else { 0.0 };
    let each = |lines: usize, around: f32| (to - from - around - more_room) / (lines + usize::from(update.is_some())) as f32 - gap - 1.0;
    // all of them are buttons as in the game, or the seldom ones stand side by side where that is too much
    let one = each(s.all.len() + s.small.len() + s.last.len(), 3.0 * group);
    if tidy && one >= least {
        s.as_one_list();
    }
    let high = match tidy {
        // all of them with room between them, and none larger than it has to be
        true if s.small.is_empty() => one.min(least.max(51.0 * z)),
        true => each(s.all.len() + s.last.len(), s.small_high(0.0, theme) + group + 2.0 * gap + 4.0).clamp(least, least.max(51.0 * z)),
        false => least,
    };
    if tidy {
        s.size.0 = (high * 0.7).clamp(30.0, 66.0);
        s.letters = if high >= 80.0 { Role::Head } else { Role::Label };
    }
    let to = if update.is_some() { to - high - update_gap } else { to };
    // the heroes are there if nothing would lie over them (a little does in the game, too)
    let own = if tidy { (b.w - 86.0 - HEROES).clamp(161.0, 316.0) } else { 161.0 };
    let broad = s.broad((own * z).max(270.0), 1.0, theme).min(most);
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button });
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, if tidy { group } else { 0.0 }), (most, to - from), theme, dress);
    let free = (right - wide - b.x) / z;
    if free > 520.0 {
        stand(&mut b, "iv.heroes");
    }
    let middle = (right - wide / 2.0 - b.x) / z;
    b.piece("iv.logo", middle - 75.5 * logo, above, 151.0 * logo, 66.0 * logo);
    if let Some(i) = s.switch {
        let name = (b.x + (middle - 75.5 * logo) * z, b.y + above * z, 151.0 * logo * z, 66.0 * logo * z);
        b.stage.switch(i, Some(name), room, theme);
    }
    b.stage.put(list, right - wide, from, wide, needed);
    if let Some(i) = update {
        let word = label(&i.name).lines(1).centered().wide();
        // (where there is little room the word is what counts)
        let look = &theme.texts[Role::Label as usize];
        let needs = board::wide(&i.name, Role::Label, theme) * look.min / look.size + 30.0 + theme.gap + 2.0 * theme.look(Plate::Main).pad_x;
        let n = row(if needs <= wide { vec![sign(Sign::Star, 30.0), word] } else { vec![word] });
        b.stage.put(board::acts(i, press(i.id, n).plate(Plate::Main)), right - wide, from + needed + update_gap, wide, high);
    }

    // below the heroes: who is here, and what is new, as small as the game writes its version
    let mut below = Vec::new();
    let room_there = (free * z - SIDE * z - 40.0).clamp(300.0, 620.0);
    let party = s.party.is_some();
    if let Some(p) = s.party {
        below.push(party::arrange(p, room_there, 84.0, &Default::default()));
    }
    let mut news = s.news.filter(|_| update.is_none());
    // which version this is stands on the rocks, apart from everything else
    if let Some(i) = news.filter(|_| tidy && !(b.low && party)) {
        let under = room.h - (b.y + 560.0 * z);
        let high = under.min(52.0).max(room.finger).max(44.0);
        let w = board::wide(&i.name, Role::Label, theme) + 76.0;
        // (a low screen has no rocks to speak of: below the heroes)
        let middle = if b.low { b.x + 340.0 * z } else { room.w / 2.0 };
        let n = press(i.id, label(&i.name).lines(1).centered().wide()).look("plaque");
        b.stage.put(board::acts(i, n), middle - w / 2.0, room.h - (under + high) / 2.0, w, high);
        news = None;
    }
    let small = [news, more];
    below.extend(small.iter().flatten().map(|i| board::acts(i, press(i.id, label(&i.name).lines(1)).look("version")).least(room.finger.max(96.0), 0.0).own(Align::Start)));
    if !below.is_empty() {
        let h = if party { 170.0 } else { 0.0 } + small.iter().flatten().count() as f32 * (high.max(64.0) + 8.0);
        b.stage.put(column(below).gap(8.0).align(Align::Start, Align::End), (b.x + SIDE * z).max(0.0), to - h, room_there, h);
    }
    b.stage.done()
}
