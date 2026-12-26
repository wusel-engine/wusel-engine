// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III: the coloured first page with the three helmets, which is another one with every
//! edition, and stone with ivy and golden lines behind all others.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Foot, Ground, Pieces, Start},
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_formats_s3::{gfx::DatFile, graphics::Graphics, picture::Picture};
use wusel_input::draw::Image;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, Theme},
};

pub const THEME: &str = include_str!("iii.theme");
/// Those that are stretched or repeated, not cut.
pub const STRETCHED: [&str; 6] = ["iii.stone", "iii.left", "iii.right", "iii.line", "iii.title-mid", "iii.colour"];

/// The stone repeats itself after so many pixels.
const TILE: u32 = 440;
/// What the ivy at both sides takes.
const LEFT: u32 = 112;
const RIGHT: u32 = 124;
/// The middle of the first page: the name of the game and the helmets.
const MIDDLE: Cut = Cut(296, 0, 456, 600);
/// Only the name in its wreath.
const NAME: Cut = Cut(306, 4, 388, 290);
/// The plate with the title.
const TITLE: Cut = Cut(312, 26, 210, 28);
const TITLE_ENDS: (u32, u32) = (12, 12);
/// The side of what repeats itself in fields and sheets.
const FIELD: u32 = 240;

/// The editions with a first page of their own, the newest first: the file, its pictures in
/// German and in English, and the sequence with its buttons.
const EDITIONS: [(u8, usize, usize); 3] = [(61, 1, 2), (48, 2, 3), (2, 6, 5)];

fn gfx(folder: &Path) -> PathBuf {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    all.map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("gfx"))).unwrap_or_else(|| folder.join("GFX"))
}

/// The files of the start pages are there.
pub fn is_there(folder: &Path) -> bool {
    Graphics::open(&gfx(folder)).is_ok_and(|g| g.path(2).is_some())
}

fn image(p: Picture) -> Image {
    Image { w: p.width, h: p.height, rgba: p.rgba }
}

/// The first page of the newest edition that is here, and its button, up and down.
fn first_page(g: &Graphics, german: bool) -> Result<(Image, Image, Image), String> {
    let mut why = String::new();
    for (file, de, en) in EDITIONS {
        let made = || -> Result<_, wusel_formats_s3::Error> {
            let f = g.file(file)?;
            let button = |n| f.settler(0, n).map(|p| image(p.picture));
            Ok((image(f.gui(if german { de } else { en })?), button(0)?, button(1)?))
        };
        match made() {
            Ok(all) if (all.0.w, all.0.h) == (800, 600) => return Ok(all),
            Ok(_) => why = format!("the first page in file {file} has another size"),
            Err(e) => why = e.to_string(),
        }
    }
    Err(why)
}

/// All pieces, from the files of the game.
pub fn pictures(folder: &Path, german: bool) -> Result<Vec<(String, Image)>, String> {
    let g = Graphics::open(&gfx(folder)).map_err(|e| e.to_string())?;
    let two: Arc<DatFile> = g.file(2).map_err(|e| e.to_string())?;
    let whole = |n: usize| match two.gui(n).map(image) {
        Ok(i) if i.w >= 400 && i.h >= 200 => Ok(i),
        Ok(_) => Err(format!("picture {n} has another size")),
        Err(e) => Err(format!("picture {n}: {e}")),
    };
    let small = |s: usize, n: usize| two.settler(s, n).map(|p| image(p.picture)).map_err(|e| format!("picture {n} of {s}: {e}"));
    let mut p = Pieces::default();

    let (first, up, down) = first_page(&g, german)?;
    p.add("iii.colour", art::crop(&first, Cut(200, 0, 40, 600)));
    p.add("iii.first-left", art::crop(&first, Cut(0, 0, 30, 600)));
    p.add("iii.first-right", art::crop(&first, Cut(770, 0, 30, 600)));
    p.add("iii.helmets", art::crop(&first, MIDDLE));
    p.add("iii.name", art::faded(art::crop(&first, NAME), Fade::all(6)));
    p.add("iii.entry-lit", art::lit(&up, 1.18));
    p.add("iii.entry-down", down);
    p.add("iii.entry", up);

    // the bare stone lies between the lines of a table
    let table = art::crop(&whole(15)?, Cut(270, 102, 512, 478));
    let bare = art::even(&table, 34);
    let stone = art::endless(&bare, Cut(0, 0, TILE, 420), (72, 58));
    // (as high as a page: it is taken twice)
    let mut page = art::empty(TILE, 600);
    art::put(&mut page, &stone, (0, 0));
    art::put(&mut page, &stone, (0, 420));
    p.add("iii.stone", page);
    let relief = whole(29)?;
    p.add("iii.left", art::faded(art::crop(&relief, Cut(0, 0, LEFT, 600)), Fade { right: 36, ..Fade::NONE }));
    p.add("iii.right", art::faded(art::crop(&relief, Cut(800 - RIGHT as i32, 0, RIGHT, 600)), Fade { left: 36, ..Fade::NONE }));
    p.add("iii.relief", art::faded(art::crop(&relief, Cut(112, 72, 566, 424)), Fade::all(40)));
    let framed = whole(18)?;
    p.add("iii.line", art::faded(art::crop(&framed, Cut(330, 545, 200, 9)), Fade { top: 3, bottom: 2, ..Fade::NONE }));
    p.add_in_three("iii.title", &art::crop(&framed, TITLE), TITLE_ENDS);

    p.add("iii.dark", dark(&framed));
    p.add("iii.sheet", sheet(&whole(16)?, &bare));
    p.add("iii.ring", ring(&whole(16)?));
    for (name, s) in [("iii.button", 2), ("iii.bar", 3), ("iii.slab", 4), ("iii.key", 7)] {
        let up = small(s, 0)?;
        p.add(&format!("{name}-lit"), art::lit(&up, 1.35));
        p.add(&format!("{name}-down"), small(s, 1)?);
        p.add(name, up);
    }
    // a red lamp and a green one
    p.add("iii.lamps", art::beside(&[&small(18, 0)?, &small(17, 0)?]));
    let (up, down) = (small(6, 0)?, small(5, 0)?);
    p.add("iii.sign.up", arrow(&up));
    p.add("iii.sign.down", arrow(&down));
    p.add("iii.sign.left", art::turned(&arrow(&up)));
    p.add("iii.sign.right", art::turned(&arrow(&down)));

    // those who stand on some pages came with the missions
    let mut figure = |name: &str, file: u8, s: usize, n: usize| {
        if let Ok(l) = g.file(file).and_then(|f| f.settler(s, n)) {
            p.add(name, image(l.picture));
        }
    };
    figure("iii.roman", 60, 0, 0);
    figure("iii.egyptian", 60, 0, 1);
    figure("iii.soldiers", 48, 2, 0);
    Ok(p.done())
}

/// Its name in the wreath, as on the first page, on no ground.
pub fn logo(folder: &Path, german: bool) -> Result<Image, String> {
    let g = Graphics::open(&gfx(folder)).map_err(|e| e.to_string())?;
    let first = first_page(&g, german)?.0;
    // (the tip of a helmet begins below it)
    let name = freed(&art::crop(&first, Cut(NAME.0, NAME.1, NAME.2, 280)));
    Ok(art::soft(&art::twice(&art::trimmed(&name)), 0.8, 0.8, 1.0))
}

/// The name and its wreath without the ground they are painted on: that has the same colour from top
/// to bottom, only from left to right there are three fields with lines between them.
fn freed(i: &Image) -> Image {
    /// The field in the middle, behind most of the letters.
    const FIELD: std::ops::Range<usize> = 96..292;
    /// As much as this a colour may differ and is still the ground.
    const NEAR: i32 = 8;
    let (w, h) = (i.w as usize, i.h as usize);
    let at = |x: usize, y: usize| -> [i32; 3] { std::array::from_fn(|k| i32::from(i.rgba[(y * w + x) * 4 + k])) };
    let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).max().unwrap_or(0);
    let letter = |[r, g, b]: [i32; 3]| b > r || r * 10 > g * 17;
    // the ground of a column is what most of it looks like
    let most = |all: &[[i32; 3]]| all.iter().copied().max_by_key(|c| all.iter().filter(|o| far(*c, **o) <= 4).count());
    let column = |x: usize| most(&(0..h).step_by(2).map(|y| at(x, y)).filter(|c| !letter(*c)).collect::<Vec<_>>());
    let mut ground: Vec<[i32; 3]> = (0..w).map(|x| column(x).unwrap_or([0; 3])).collect();
    if let Some(field) = ground.get_mut(FIELD)
        && let Some(c) = most(&*field)
    {
        field.fill(c);
    }
    let is_ground = |x: usize, y: usize| far(at(x, y), ground[x]) < NEAR;

    // what of it can be reached from outside, and what the letters enclose (the leaves have places of
    // nearly the same colour, those stay)
    let mut free = vec![false; w * h];
    let mut open: Vec<(usize, usize)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
    open.extend((0..h).flat_map(|y| FIELD.map(move |x| (x, y))).filter(|(x, y)| *x < w && is_ground(*x, *y)));
    while let Some((x, y)) = open.pop() {
        if free[y * w + x] {
            continue;
        }
        free[y * w + x] = true;
        let next = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        open.extend(next.into_iter().filter(|(x, y)| *x < w && *y < h && !free[*y * w + *x] && is_ground(*x, *y)));
    }

    let near_free = |x: usize, y: usize| (y.saturating_sub(4)..(y + 5).min(h)).any(|b| (x.saturating_sub(4)..(x + 5).min(w)).any(|a| free[b * w + a]));
    let mut out = i.clone();
    for y in 0..h {
        for x in 0..w {
            let (c, g) = (at(x, y), ground[x]);
            let p = &mut out.rgba[(y * w + x) * 4..][..4];
            if free[y * w + x] {
                p.fill(0);
                continue;
            }
            let mut seen = 1.0f32;
            if !letter(c) && far(c, g) <= 70 && near_free(x, y) {
                // a shadow or an edge through which the ground is seen: only what it adds to that
                let part = |k: usize| if c[k] > g[k] { (c[k] - g[k]) as f32 / (255 - g[k]).max(1) as f32 } else { (g[k] - c[k]) as f32 / g[k].max(1) as f32 };
                seen = part(0).max(part(1)).max(part(2)).clamp(0.02, 1.0);
            }
            let blue = c[2] > c[0] + 8;
            for k in 0..3 {
                let v = g[k] as f32 + (c[k] - g[k]) as f32 / seen;
                // (its dark blue was made for a light ground)
                let v = if blue { v * 1.5 + [10.0, 22.0, 46.0][k] } else { v };
                p[k] = v.round().clamp(0.0, 255.0) as u8;
            }
            p[3] = (seen * 255.0).round() as u8;
        }
    }
    out
}

/// In the middle of a square, as signs are; with light on it and a shade, for the game has them on
/// buttons of their own and we have them on bare stone.
fn arrow(i: &Image) -> Image {
    let mut shade = i.clone();
    shade.rgba.chunks_exact_mut(4).for_each(|p| p[..3].fill(0));
    let mut out = art::empty(13, 13);
    let (x, y) = ((12 - i.w as i32) / 2, (12 - i.h as i32) / 2);
    art::put(&mut out, &shade, (x + 1, y + 1));
    art::put(&mut out, &art::lit(i, 1.9), (x, y));
    out
}

/// The sunken field for lists.
fn dark(framed: &Image) -> Image {
    // its edges: left, top, right, bottom
    const EDGE: (u32, u32, u32, u32) = (9, 10, 8, 8);
    let Cut(x, y, w, h) = Cut(196, 96, 410, 449);
    let inner = art::even(&art::crop(framed, Cut(x + 12, y + 14, w - 24, h - 28)), 30);
    let ground = art::endless(&inner, Cut(0, 0, FIELD, FIELD), (60, 60));
    let mut d = art::empty(EDGE.0 + FIELD + EDGE.2, EDGE.1 + FIELD + EDGE.3);
    let (iw, ih) = (d.w as i32, d.h as i32);
    let (right, below) = (x + w as i32, y + h as i32);
    for (from, to) in [
        (Cut(x, y, EDGE.0 + FIELD, EDGE.1), (0, 0)),
        (Cut(right - EDGE.2 as i32, y, EDGE.2, EDGE.1 + FIELD), (iw - EDGE.2 as i32, 0)),
        (Cut(x, y, EDGE.0, EDGE.1 + FIELD), (0, 0)),
        (Cut(x, below - EDGE.3 as i32, EDGE.0 + FIELD, EDGE.3), (0, ih - EDGE.3 as i32)),
        (Cut(right - EDGE.2 as i32, below - EDGE.3 as i32, EDGE.2, EDGE.3), (iw - EDGE.2 as i32, ih - EDGE.3 as i32)),
    ] {
        art::lay(&mut d, framed, from, to, Fade::NONE);
    }
    art::put(&mut d, &ground, (EDGE.0 as i32, EDGE.1 as i32));
    d
}

/// A slab with a golden line around it, for what lies over a page.
fn sheet(dialog: &Image, bare: &Image) -> Image {
    const EDGE: u32 = 18;
    // the black shadow at the right and below belongs to it no more
    let (w, h) = (dialog.w as i32 - 3, dialog.h as i32 - 3);
    let size = FIELD + 2 * EDGE;
    let mut s = art::empty(size, size);
    art::put(&mut s, &art::endless(bare, Cut(20, 20, FIELD, FIELD), (60, 60)), (EDGE as i32, EDGE as i32));
    let (e, far) = (EDGE as i32, (EDGE + FIELD) as i32);
    // the sides are not long enough: twice from the corners to the middle
    let half = FIELD / 2;
    let mid = half as i32 + e;
    for (from, to) in [
        (Cut(0, 0, EDGE + FIELD, EDGE), (0, 0)),
        (Cut(0, h - e, EDGE + FIELD, EDGE), (0, far)),
        (Cut(0, 0, EDGE, EDGE + half), (0, 0)),
        (Cut(0, h - mid, EDGE, half), (0, mid)),
        (Cut(w - e, 0, EDGE, EDGE + half), (far, 0)),
        (Cut(w - e, h - mid, EDGE, half + EDGE), (far, mid)),
        (Cut(0, h - e, EDGE, EDGE), (0, far)),
    ] {
        art::lay(&mut s, dialog, from, to, Fade::NONE);
    }
    s
}

/// Only the golden line of a dialog, with its corners.
fn ring(dialog: &Image) -> Image {
    let (w, h) = (dialog.w as i32, dialog.h as i32);
    const SIDE: u32 = 36;
    let mut out = art::empty(2 * SIDE, 2 * SIDE);
    // (from the first pixel of the gold)
    let far = (w - 7 - SIDE as i32, h - 7 - SIDE as i32);
    for (from, to) in [((6, 5), (0, 0)), ((far.0, 5), (SIDE as i32, 0)), ((6, far.1), (0, SIDE as i32)), (far, (SIDE as i32, SIDE as i32))] {
        art::lay(&mut out, dialog, Cut(from.0, from.1, SIDE, SIDE), to, Fade::NONE);
    }
    // stone is blue: what is not gold is nothing
    for p in out.rgba.chunks_exact_mut(4) {
        if p[0] < 90 || i32::from(p[0]) < 2 * i32::from(p[2]) {
            p.fill(0);
        }
    }
    out
}

/// Stone, ivy at its sides, golden lines above and, where the buttons begin, below.
fn ground(b: &mut Ground, low: f32) {
    let (w, h) = (b.w, b.h);
    b.repeated("iii.stone", (0.0, w), TILE as f32, 0.0, h);
    b.stretched("iii.left", 0.0, 0.0, LEFT as f32, h);
    b.stretched("iii.right", w - RIGHT as f32, 0.0, RIGHT as f32, h);
    for y in [7.0, low] {
        b.stretched("iii.line", 9.0, y, w - 19.0, 9.0);
    }
}

impl Ground {
    /// Where the screen of this room ends.
    fn end(&self, room: &Room) -> f32 {
        (room.screen.y + room.screen.h - self.y) / self.z
    }
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    if &*page.kind == "start" {
        return Some(start(page, room, theme));
    }
    // the buttons below: as high as in the game, or as a finger needs
    let bar = (36.0 * room.screen.h / 600.0).clamp(50.0, 68.0).max(room.finger);
    let mut b = Ground::new(room, (6.0, 6.0));
    let z = b.z;
    // (the stone goes on behind the help, the lower line does not)
    let line = b.end(&board::above_the_help(page, room)) - bar / z - 14.0;
    ground(&mut b, line);
    let quiet = board::is_quiet(page);
    if quiet {
        b.piece("iii.relief", (b.w - 566.0) / 2.0, (b.h - 424.0) / 2.0 + 10.0, 566.0, 424.0);
    }

    // the plate with the title is as wide as it takes
    let small = if b.low { 0.85 } else { 1.0 };
    let words = (board::wide(&page.title, Role::Title, theme) / z + 40.0).clamp(210.0, b.w - 120.0);
    let (x, y) = ((b.w - words) / 2.0, if b.low { 18.0 } else { 23.0 });
    // (and as high as large letters need)
    let letters = &theme.texts[Role::Title as usize];
    let high = (TITLE.3 as f32 * 1.12 * small).max((letters.size * letters.line + 2.0) / z);
    b.in_three("iii.title", TITLE_ENDS, x, y, words, high, small);
    let name = column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center);
    b.put(name, x + 8.0, y - 2.0, words - 16.0, high + 4.0);

    // (a wide screen has room for more of the ivy)
    let edge = 24.0 + ((b.w - 900.0) * 0.25).clamp(0.0, 34.0);
    let (left, right) = ((b.x + edge * z).max(0.0), (b.x + (b.w - edge) * z).min(room.w));
    let (top, low) = ((b.y + (y + high + 8.0) * z).max(0.0), (b.y + (line - 5.0) * z).min(room.h));

    // back on the left, on with it on the right, where the game has them
    let below = b.y + (line + 11.0) * z;
    let foot = Foot { page, left, right, y: below, high: bar, least: 230.0, letters: 1.0, back: None };

    let inner = Room { w: right - left, h: low - top, ..*room };
    // somebody stands beside pages with little on them
    let mut room_left = 0.0;
    if let Some((name, w, h)) = figure(&page.kind)
        && !b.low
        && inner.w - w * z >= if quiet { 900.0 } else { 1252.0 }
    {
        b.piece(name, 30.0 + b.w * 0.02, line - h + 3.0, w, h);
        room_left = (w + 30.0) * z;
    }
    let what = foot.with(&mut b.stage, &Room { w: inner.w - room_left, ..inner }, theme);
    b.stage.put(what, left + room_left, top, inner.w - room_left, inner.h);
    Some(b.stage.done())
}

/// Who stands on a page, and how large.
fn figure(kind: &str) -> Option<(&'static str, f32, f32)> {
    Some(match kind {
        "welcome" | "news" | "loading" => ("iii.roman", 111.0, 187.0),
        "online" | "files" | "sources" | "own-copies" | "setup" => ("iii.egyptian", 205.0, 166.0),
        "honours" => ("iii.soldiers", 208.0, 181.0),
        _ => return None,
    })
}

/// The colour of the edition with a border of keys at both sides, the entries on the left, the
/// helmets on the right.
fn start(page: &Page, room: &Room, theme: &Theme) -> Node {
    let mut b = Ground::new(room, (0.0, 0.0));
    let (z, w, h) = (b.z, b.w, b.h);
    let s = Start::of(page);
    b.stretched("iii.colour", 0.0, 0.0, w, h);
    let high = (32.0 * z).max(room.finger).max(50.0);
    let gap = (8.0 * z).clamp(6.0, 14.0);
    // on wide screens both move towards the middle
    let more = (w - 800.0).max(0.0);
    let edge = (40.0 * z).min(room.w * 0.06);
    let left = (b.x + (80.0 + 0.3 * more) * z).max(edge);
    let (from, to) = (if b.low { 8.0 } else { 20.0 * z }, room.h - if b.low { 8.0 } else { 26.0 * z });
    let broad = s.broad((172.0 * z).max(290.0), 1.1, theme).min(room.w - left - edge);
    let most = room.w - left - edge;
    let dress = |_: &Item, n: Node| n.look("entry");
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 20.0 * z), (most, to - from), theme, dress);
    // the helmets stay as long as they have room beside the entries
    let after = (left + wide - b.x) / z + 16.0;
    let at = (296.0 + 0.62 * more).max(after);
    let mut name = None;
    if at + MIDDLE.2 as f32 + 26.0 <= w {
        b.piece("iii.helmets", at, 0.0, MIDDLE.2 as f32, h);
        let k = h / MIDDLE.3 as f32;
        name = Some((at + (NAME.0 - MIDDLE.0) as f32, NAME.1 as f32 * k, NAME.2 as f32, NAME.3 as f32 * k));
    } else if w - after > 250.0 {
        let k = ((w - after - 40.0) / 388.0).min(h * 0.8 / 290.0);
        let all = (after + (w - after - 30.0 - 388.0 * k) / 2.0, (h - 290.0 * k) / 2.0, 388.0 * k, 290.0 * k);
        b.piece("iii.name", all.0, all.1, all.2, all.3);
        name = Some(all);
    }
    let cornered = s.switch.is_some() && name.is_none();
    if let Some(i) = s.switch {
        let name = name.map(|(x, y, w, h)| (b.x + x * z, b.y + y * z, w * z, h * z));
        b.stage.switch(i, name, room, theme);
    }
    b.piece("iii.first-left", 0.0, 0.0, 30.0, h);
    b.piece("iii.first-right", w - 30.0, 0.0, 30.0, h);
    // below them what is new, if there is room; else in the corner where the game writes its version
    let line = high.max(64.0);
    let news = if s.news.is_some() { line + gap } else { 0.0 };
    let below = needed + news <= to - from;
    let top = from.max((room.h - needed - if below { news } else { 0.0 }) / 2.0);
    b.stage.put(list, left, top, wide, needed);
    if let Some(i) = s.news {
        let n = board::acts(i, press(i.id, label(&i.name).lines(1)).look("version"));
        let width = (board::wide(&i.name, Role::Label, theme) + 60.0).clamp(broad, room.w * 0.45);
        if below {
            b.stage.put(column(vec![n]).align(Align::Center, Align::Center), left + (broad - width) / 2.0, top + needed + gap, width, line);
        } else {
            // (a button as high as a finger, whatever the edge of that plate is)
            let n = stack(vec![space().plate(Plate::Bubble).fill(), column(vec![n]).align(Align::Center, Align::Center).fill()]);
            b.stage.put(n, (b.x + (w - 40.0) * z).min(room.w) - width, room.h - line - 6.0, width, line);
        }
    }
    if let Some(p) = s.party {
        let width = (room.w * 0.36).clamp(280.0, 560.0);
        let n = party::arrange(p, width, 84.0, &Default::default());
        // (the way to another game may have that corner)
        let top = if cornered { 28.0 + room.finger.max(50.0) } else { 20.0 };
        b.stage.put(column(vec![n]).plate(Plate::Bar), room.w - width - edge, top, width, 190.0);
    }
    b.stage.done()
}
