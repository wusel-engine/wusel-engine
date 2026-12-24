// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II: the ship on the grey sea with the name of the game above it, its hold and the
//! beach behind the other pages; buttons of stone, yellow letters.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Ground, Pieces, Start},
    letters::{self, Letter},
};
use std::collections::BTreeMap;
use std::path::Path;
use wusel_formats_s2::{
    Archive, Palette, Picture, content,
    content::io::ButtonColor,
    font::Font,
    lbm::Lbm,
    picture::NO_PLAYER,
    resolve,
};
use wusel_input::{action::Action, draw::Image};
use wusel_menu::usual;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, Theme},
};

pub const THEME: &str = include_str!("ii.theme");
/// Those that are stretched, not cut.
pub const STRETCHED: [&str; 0] = [];

const W: u32 = 640;
const H: u32 = 480;
/// So much is painted at the sides of a picture for wider screens.
const MORE: u32 = 240;
/// The sky at the left of the ship.
const SKY: u32 = 480;
/// The name of the game on the first picture.
const NAME: Cut = Cut(0, 0, 200, 132);

/// The pictures behind the pages, and what they are called here.
const PLACES: [(&str, &str); 3] = [("hold", "SETUP013"), ("beach", "SETUP015"), ("wreck", "SETUP014")];

fn first_page(folder: &Path, language: &str) -> Result<Lbm, String> {
    let own = match language {
        "de" => "GER",
        "fr" => "FRE",
        _ => "ENG",
    };
    let mut why = String::new();
    for file in [format!("LOCA/{own}/SETUP010.LBM"), "GFX/PICS/SETUP010.LBM".into()] {
        match Lbm::open(&resolve(folder, &file)) {
            Ok(l) if (l.picture.width, l.picture.height) == (W as u16, H as u16) => return Ok(l),
            Ok(_) => why = format!("{file} has another size"),
            Err(e) => why = format!("{file}: {e}"),
        }
    }
    Err(why)
}

/// The files of the start pages are there.
pub fn is_there(folder: &Path) -> bool {
    let has = |f: &str| resolve(folder, f).is_file();
    has("GFX/PICS/SETUP010.LBM") && has(content::RESOURCE_ARCHIVE) && has(content::IO_ARCHIVE)
}

fn image(p: &Picture, colours: &Palette) -> Image {
    let i = p.rgba(colours);
    Image { w: i.width, h: i.height, rgba: i.rgba }
}

/// Its letters: names as in the theme.
pub fn fonts(folder: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let all = Archive::open(&resolve(folder, content::RESOURCE_ARCHIVE)).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (name, file, step) in [
        ("ii-large", content::resource::FONT_LARGE, 1),
        ("ii-medium", content::resource::FONT_MEDIUM, 0),
        ("ii-small", content::resource::FONT_SMALL, 0),
    ] {
        let f = all.font_named(file).ok_or_else(|| format!("no font {file}"))?;
        out.push((name.into(), letters::font(&letters_of(f, step), (u32::from(f.height) - 2, 2))));
    }
    Ok(out)
}

/// The strokes are what has the colour of a player; around them is a dark edge.
fn letters_of(f: &Font, step: u32) -> BTreeMap<char, Letter> {
    let known = (32u32..0x250).filter_map(char::from_u32);
    let mut out: BTreeMap<char, Letter> = known.filter_map(|c| Some((c, letter(f.glyph(c)?, step)))).collect();
    out.insert(' ', Letter { step: u32::from(f.width) / 2, ..Letter::default() });
    out
}

fn letter(p: &Picture, step: u32) -> Letter {
    let ink = match &p.player {
        Some(of) => of.iter().map(|s| *s != NO_PLAYER).collect(),
        None => p.pixels.iter().map(|c| Some(*c) != p.transparent).collect(),
    };
    Letter {
        w: p.width.into(),
        h: p.height.into(),
        ink,
        at: (-i32::from(p.origin_x), -i32::from(p.origin_y)),
        step: u32::from(p.width) + step,
    }
}

/// Of a button and of all that is made like one.
const EDGES: (u32, u32, u32, u32) = (2, 2, 2, 2);

/// The face of a button with light from the upper left, or pressed.
fn button(face: &Image, edge: &Image, down: bool) -> Image {
    let (w, h) = (face.w + 4, face.h + 4);
    let mut out = art::empty(w, h);
    let black = Image { w: 1, h: 1, rgba: vec![0, 0, 0, 255] };
    let light = art::tiled(edge, w, h);
    let dark = art::tiled(&black, w, h);
    let (upper, lower) = if down { (&dark, &light) } else { (&light, &dark) };
    art::put(&mut out, lower, (0, 0));
    let mut upon = |c: Cut| art::lay(&mut out, upper, c, (c.0, c.1), Fade::NONE);
    // (the ends are cut slantwise)
    upon(Cut(0, 0, w - 1, 1));
    upon(Cut(0, 1, w - 2, 1));
    upon(Cut(0, 0, 1, h - 1));
    upon(Cut(1, 0, 1, h - 2));
    art::put(&mut out, face, (2, 2));
    out
}

/// Its pointer, and the point that points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    let say = |e: wusel_formats_s2::Error| e.to_string();
    let colours = Palette::open(&resolve(folder, content::PALETTE)).map_err(say)?;
    let own = Archive::open(&resolve(folder, content::RESOURCE_ARCHIVE)).map_err(say)?;
    let hand = own.picture_named(content::resource::CURSOR).ok_or("no picture of it")?;
    Ok((image(hand, &colours), (hand.origin_x.into(), hand.origin_y.into())))
}

/// The English and the French picture have no name on them.
fn is_named(there: &Image) -> bool {
    there.rgba.chunks_exact(4).any(|c| c[0] > 180 && c[2] < 90)
}

pub fn has_name(folder: &Path, language: &str) -> bool {
    first_page(folder, language).is_ok_and(|l| is_named(&art::crop(&image(&l.picture, &l.palette), NAME)))
}

/// All pieces, from the files of the game.
pub fn pictures(folder: &Path, language: &str) -> Result<Vec<(String, Image)>, String> {
    let say = |e: wusel_formats_s2::Error| e.to_string();
    let colours = Palette::open(&resolve(folder, content::PALETTE)).map_err(say)?;
    let io = Archive::open(&resolve(folder, content::IO_ARCHIVE)).map_err(say)?;
    let own = Archive::open(&resolve(folder, content::RESOURCE_ARCHIVE)).map_err(say)?;
    let of_io = |n: usize| io.picture(n).map(|p| image(p, &colours)).ok_or_else(|| format!("no picture {n} for buttons"));
    let of_own = |n: &str| own.picture_named(n).map(|p| image(p, &colours)).ok_or_else(|| format!("no picture {n}"));
    let mut p = Pieces::default();

    let first = first_page(folder, language)?;
    let first = image(&first.picture, &first.palette);
    let name = art::crop(&first, NAME);
    let mut sea = first;
    if is_named(&name) {
        // the sky goes on where the name was, as a mirror shows it
        let sky = art::mirrored(&art::crop(&sea, Cut(NAME.2 as i32 - 6, 0, NAME.2, NAME.3)));
        art::lay(&mut sea, &sky, Cut(0, 0, NAME.2, NAME.3), (-6, 0), Fade { bottom: 14, ..Fade::NONE });
        p.add("ii.name", art::faded(name, Fade { right: 12, bottom: 12, ..Fade::NONE }));
    }
    // its outermost column is a dark line
    let second = art::crop(&sea, Cut(2, 0, 1, H));
    (0..2).for_each(|x| art::put(&mut sea, &second, (x, 0)));
    p.add("ii.sky", art::onward(&sea, SKY, 330));
    p.add("ii.ship", sea);
    for (name, file) in PLACES {
        let l = match Lbm::open(&resolve(folder, &format!("GFX/PICS/{file}.LBM"))) {
            Ok(l) => image(&l.picture, &l.palette),
            Err(e) => {
                log::info!("no picture {file} for the menu: {e}");
                continue;
            }
        };
        // (we have more to read on them: the bright ones lie in the shade)
        let l = if name == "hold" { l } else { art::lit(&l, 0.72) };
        p.add(&format!("ii.{name}-left"), art::onward(&l, MORE, l.w));
        p.add(&format!("ii.{name}-right"), art::mirrored(&art::onward(&art::mirrored(&l), MORE, l.w)));
        p.add(&format!("ii.{name}"), l);
    }

    // of every kind of button: its face, brighter under the pointer, and pressed
    for (name, kind) in [("grey", ButtonColor::Grey), ("red", ButtonColor::Red), ("green", ButtonColor::LightGreen), ("wood", ButtonColor::LightRed)] {
        let edge = of_io(content::io::button_edge(kind))?;
        let (face, bright) = (of_io(content::io::button(kind, false))?, of_io(content::io::button(kind, true))?);
        p.add_frame(&format!("ii.{name}"), button(&face, &edge, false), EDGES);
        p.add_frame(&format!("ii.{name}-lit"), button(&bright, &edge, false), EDGES);
        p.add_frame(&format!("ii.{name}-down"), button(&face, &edge, true), EDGES);
        if kind == ButtonColor::Grey {
            // lists lie in the shadow
            p.add_frame("ii.dark", art::thin(button(&art::lit(&face, 0.5), &art::lit(&edge, 0.7), true), 0.86), EDGES);
            p.add_frame("ii.field", button(&art::lit(&face, 0.42), &edge, true), EDGES);
            let mut box_ = art::empty(26, 26);
            art::put(&mut box_, &button(&art::lit(&art::crop(&face, Cut(0, 0, 20, 20)), 0.6), &edge, true), (1, 1));
            let mut on = box_.clone();
            art::lay(&mut on, &art::twice(&of_io(content::io::YES)?), Cut(0, 0, 24, 20), (2, 3), Fade::NONE);
            p.add("ii.boxes", art::beside(&[&box_, &on]));
        }
    }
    p.add("ii.window", window(&of_own)?);
    for (sign, n) in [("up", content::io::UP), ("down", content::io::DOWN), ("check", content::io::YES), ("cross", content::io::NO), ("plus", content::io::MORE)] {
        let i = in_square(&of_io(n)?);
        if sign == "up" {
            p.add("ii.sign.left", art::turned(&i));
        }
        if sign == "down" {
            p.add("ii.sign.right", art::turned(&i));
        }
        p.add(&format!("ii.sign.{sign}"), i);
    }
    for (name, n) in [("ii.rider", 233), ("ii.officer", 234), ("ii.reader", 235)] {
        if let Ok(i) = of_io(n) {
            p.add(name, i);
        }
    }
    Ok(p.done())
}

/// In the middle, as signs are.
fn in_square(i: &Image) -> Image {
    let side = i.w.max(i.h) + 2;
    let mut out = art::empty(side, side);
    art::put(&mut out, i, ((side - i.w) as i32 / 2, (side - i.h) as i32 / 2));
    out
}

/// One of its windows, with the bar above and the frame around it.
fn window(of: &dyn Fn(&str) -> Result<Image, String>) -> Result<Image, String> {
    use content::resource as r;
    const LONG: u32 = 64;
    let (first, last) = (of(r::CORNER_LEFT)?, of(r::CORNER_RIGHT)?);
    let (left, right, below) = (of(r::FRAME_LEFT)?, of(r::FRAME_RIGHT)?, of(r::FRAME_BOTTOM)?);
    let bar = art::tiled(&of(r::TITLE)?, LONG, first.h);
    let (w, h) = (first.w + LONG + last.w, first.h + LONG + below.h);
    let mut out = art::tiled(&of(r::WINDOW_BACKGROUND)?, w, h);
    let (far, low) = ((w - last.w) as i32, (h - below.h) as i32);
    art::put(&mut out, &art::tiled(&below, w, below.h), (0, low));
    art::put(&mut out, &art::tiled(&left, left.w, LONG + below.h), (0, first.h as i32));
    art::put(&mut out, &art::tiled(&right, right.w, LONG + below.h), ((w - right.w) as i32, first.h as i32));
    art::put(&mut out, &bar, (first.w as i32, 0));
    art::put(&mut out, &first, (0, 0));
    art::put(&mut out, &last, (far, 0));
    Ok(out)
}

/// Its ship, and its name above it.
pub fn poster(folder: &Path, language: &str) -> Result<Image, String> {
    let l = first_page(folder, language)?;
    let ship = art::sized(&art::crop(&image(&l.picture, &l.palette), Cut(292, 20, 345, 460)), 540, 720);
    let mut out = art::shaded(ship, 300, 0.55);
    // (the English and the French first page have none)
    let file = if language == "de" { "GFX/PICS/SETUP900.LBM" } else { "GFX/PICS/SETUP901.LBM" };
    if let Ok(l) = Lbm::open(&resolve(folder, file)) {
        let all = image(&l.picture, &l.palette);
        // (what stands below the name is not part of it)
        let name = art::trimmed(&art::crop(&all, Cut(0, 0, all.w, all.h * if language == "de" { 52 } else { 66 } / 100)));
        art::title(&mut out, &name, 120, 0.9);
    }
    Ok(out)
}

/// What is behind a page.
fn place(kind: &str) -> &'static str {
    match kind {
        "campaigns" | "campaign" | "loading" | "result" => "wreck",
        "options" | "preset" | "presets" | "numbers" | "controls" | "credits" | "files" | "games" | "welcome" | "news" | "honours" | "library" => "hold",
        _ => "beach",
    }
}

/// A picture as high as the screen with what goes on at both sides of it.
fn behind(b: &mut Ground, name: &str) {
    let (w, h) = (b.w, b.h);
    // (it has no more than this at its sides)
    let k = (h / H as f32).max(w / (W + 2 * MORE) as f32);
    let (pw, ph, more) = (W as f32 * k, H as f32 * k, MORE as f32 * k);
    let (x, y) = ((w - pw) / 2.0, (h - ph) / 2.0);
    if x > 0.5 {
        b.piece(&format!("ii.{name}-left"), x - more + 0.6, y, more, ph);
        b.piece(&format!("ii.{name}-right"), x + pw - 0.6, y, more, ph);
    }
    b.piece(&format!("ii.{name}"), x, y, pw, ph);
}

/// `named`: the name of the game is on its first picture ([`has_name`]).
pub fn arrange(page: &Page, room: &Room, theme: &Theme, named: bool) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    if &*page.kind == "start" {
        return Some(start(page, room, named));
    }
    let mut b = Ground::of((450.0, H as f32), room, (4.0, 4.0));
    behind(&mut b, place(&page.kind));
    let z = b.z;
    let bar = (22.0 * z).clamp(50.0, 60.0).max(room.finger);

    // its pages have their names above in yellow, without anything around them
    let high = if b.low { 44.0 } else { 58.0 };
    let edge = (20.0 * z).min(room.w * 0.04);
    b.stage.put(column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center), edge, if b.low { 4.0 } else { 14.0 }, room.w - 2.0 * edge, high);
    let top = if b.low { 52.0 } else { 80.0 };
    let below = room.h - bar - if b.low { 8.0 } else { 20.0 };
    let low = below - if b.low { 8.0 } else { 16.0 };

    let button = |i: Id, name: &str| press(i, row(vec![label(name).lines(1).centered().wide()]));
    let wide = |name: &str| board::button_width(name, 1.2, theme).clamp(200.0 * z.min(1.6), (room.w - 2.0 * edge) * 0.45);
    if let Some(word) = &page.back {
        b.stage.put(board::way_back(page, button(BACK, word).look("back").key(Action::Back)), edge, below, wide(word), bar);
    }
    if let Some(i) = board::main_act(page) {
        let w = wide(&i.name);
        b.stage.put(board::way_on(page, board::acts(i, button(i.id, &i.name).plate(Plate::Main))), room.w - edge - w, below, w, bar);
    }

    let inner = Room { w: room.w - 2.0 * edge, h: low - top, ..*room };
    // somebody stands beside pages with little on them
    let mut left = 0.0;
    if let Some((name, w, h)) = figure(&page.kind)
        && !b.low
        && inner.w - w * z >= if board::is_quiet(page) { 900.0 } else { 1252.0 }
    {
        b.stage.piece(name, edge, low - h * z, w * z, h * z);
        left = (w + 14.0) * z;
    }
    let what = usual::inside(page, &Room { w: inner.w - left, ..inner }, theme, None);
    b.stage.put(what, edge + left, top, inner.w - left, inner.h);
    Some(b.stage.done())
}

/// Who stands on a page, and how large.
fn figure(kind: &str) -> Option<(&'static str, f32, f32)> {
    Some(match kind {
        "welcome" | "files" | "games" => ("ii.officer", 106.0, 194.0),
        "news" | "credits" => ("ii.reader", 165.0, 194.0),
        "honours" => ("ii.rider", 143.0, 235.0),
        _ => return None,
    })
}

/// The ship at the right edge with the sea before it, the name above, the entries below it.
fn start(page: &Page, room: &Room, named: bool) -> Node {
    let mut b = Ground::of((450.0, H as f32), room, (0.0, 0.0));
    let (z, w, h) = (b.z, b.w, b.h);
    let s = Start::of(page);
    // as high as the screen, and never wider than sky and ship
    let k = (h / H as f32).max(w / (W + SKY) as f32);
    let (sw, sh, more) = (W as f32 * k, H as f32 * k, SKY as f32 * k);
    let (x, y) = (w - sw, h - sh);
    if x > 0.5 {
        b.piece("ii.sky", x - more + 0.6, y, more, sh);
    }
    b.piece("ii.ship", x, y, sw, sh);
    let first = if b.low { 0.8 } else { 1.0 };
    if named {
        b.piece("ii.name", 0.0, 0.0, NAME.2 as f32 * first, NAME.3 as f32 * first);
    }

    let high = (22.0 * z).max(room.finger).max(46.0);
    let gap = (7.0 * z).clamp(5.0, 16.0);
    let broad = (190.0 * z).clamp(300.0, 460.0);
    let edge = (18.0 * z).min(room.w * 0.05);
    let bottom = room.h - if b.low { 8.0 } else { 14.0 * z };
    let dress = |_: &Item, n: Node| n.plate(Plate::Main);
    // below the name of the game, or beside it where that is too low for all
    let under = (b.y + (NAME.3 as f32 - 6.0) * first * z).max(8.0);
    let beside = (if named { (b.x + NAME.2 as f32 * first * z).max(edge) } else { edge }, if b.low { 8.0 } else { 16.0 * z });
    let ask = |at: (f32, f32)| s.entries(page.id.at(1), (broad, high), (gap, 9.0 * z), ((room.w - at.0 - edge).max(broad), bottom - at.1), dress);
    let mut at = (edge, under);
    let mut all = ask(at);
    if all.1 > broad * 1.5 && room.w - beside.0 - edge >= broad {
        at = beside;
        all = ask(at);
    }
    let (list, wide, needed) = all;
    b.stage.put(list, at.0, at.1 + (bottom - at.1 - needed).max(0.0) * 0.3, wide, needed);

    if let Some(i) = s.news {
        let n = board::acts(i, press(i.id, label(&i.name).lines(1)).look("version"));
        let width = (board::wide(&i.name, Role::Label, &Theme::default()) + 60.0).min(room.w * 0.4);
        b.stage.put(n, room.w - width - edge, room.h - high - 6.0, width, high);
    }
    if let Some(p) = s.party {
        let width = (room.w * 0.36).clamp(280.0, 560.0);
        let n = party::arrange(p, width, 84.0, &Default::default());
        b.stage.put(column(vec![n]).plate(Plate::Bar), room.w - width - edge, 20.0, width, 190.0);
    }
    b.stage.done()
}
