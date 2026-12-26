// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands: one of its own landscapes behind every page, its golden name above two columns of
//! blue buttons in the shade, and windows of dark blue wood with carved frames for all the rest.
//! Where things are on its first page follows its source (`src/ui/fsmenu/main.cc`, commit
//! 9746dcea, GPL-2.0-or-later, (C) the Widelands Development Team).

use crate::{
    art::{self, Cut},
    board::{self, Foot, Pieces, Stage, Start},
};
use std::path::{Path, PathBuf};
use wusel_formats_wl::sheet::Picture;
use wusel_input::draw::Image;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, Theme},
};
use zune_jpeg::{
    JpegDecoder,
    zune_core::{colorspace::ColorSpace, options::DecoderOptions},
};

pub const THEME: &str = include_str!("wl.theme");

/// Behind which pages, by name of the piece, and the file that is there first.
const LANDS: [(&str, &str); 4] =
    [("wl.shore", "CometIslandAmazons"), ("wl.towns", "Europe"), ("wl.rivers", "FiveTribes"), ("wl.mountain", "Volcano")];

/// The frame of a window: what is thick at its sides, and how high its corners are.
const FRAME: (u32, u32) = (20, 40);
/// The same in units, as its theme says.
const THICK: f32 = 38.0;
/// Between the corners, both ways.
const MIDDLE: u32 = 120;

fn look(folder: &Path) -> PathBuf {
    folder.join("templates/default")
}

/// All landscapes that are here.
fn lands(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(look(folder).join("loadscreens/mainmenu")).into_iter().flatten().flatten();
    let mut all: Vec<PathBuf> = all.map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg"))).collect();
    all.sort();
    all
}

pub fn is_there(folder: &Path) -> bool {
    let l = look(folder);
    ["loadscreens/logo.png", "fsmenu/button.png", "fsmenu/windows/background.png"].iter().all(|f| l.join(f).is_file()) && !lands(folder).is_empty()
}

fn png(file: &Path) -> Result<Image, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let p = Picture::decode(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Image { w: p.width, h: p.height, rgba: p.rgba })
}

fn jpg(file: &Path) -> Result<Image, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let options = DecoderOptions::default().set_max_width(4096).set_max_height(4096).jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = JpegDecoder::new_with_options(&bytes, options);
    let rgba = d.decode().map_err(|e| format!("{}: {e:?}", file.display()))?;
    let (w, h) = d.dimensions().map_or((0, 0), |(w, h)| (w as u32, h as u32));
    if w == 0 || rgba.len() != (w * h * 4) as usize {
        return Err(format!("{}: not a picture in colours", file.display()));
    }
    Ok(Image { w, h, rgba })
}

/// The landscape of this name, or another one.
fn land(all: &[PathBuf], n: usize) -> Result<Image, String> {
    let named = all.iter().find(|p| p.file_stem().is_some_and(|s| s == LANDS[n].1));
    jpg(named.or_else(|| all.get(n % all.len().max(1))).ok_or("there are no landscapes")?)
}

/// A plate as its buttons have: the grain of its wood with this colour on it, two pixels of light
/// at two edges and of shade at the others. `up`: not pressed.
fn plate(grain: &Image, colour: [u8; 3], up: bool, more: u8) -> Image {
    const SIZE: (u32, u32) = (192, 96);
    let mut out = art::crop(grain, Cut(40, 40, SIZE.0, SIZE.1));
    for (n, p) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (n as u32 % SIZE.0, n as u32 / SIZE.0);
        // (pressed it is the same the other way round)
        let (x, y) = if up { (x, y) } else { (SIZE.0 - 1 - x, SIZE.1 - 1 - y) };
        let (right, below) = (SIZE.0 - 1 - x, SIZE.1 - 1 - y);
        let shade = (below == 1 && x > 1) || (below == 0 && x > 0) || (right == 1 && y > 1) || (right == 0 && y > 0);
        let light = x < 2 || y < 2;
        for (c, add) in p.iter_mut().zip(colour) {
            *c = c.saturating_add(add).saturating_add(more);
            if shade {
                *c = 0;
            } else if light {
                *c = c.saturating_add(60);
            }
        }
        p[3] = 255;
    }
    out
}

/// A window with its carved frame, whose sides and ground repeat themselves.
fn window(of: &dyn Fn(&str) -> Result<Image, String>) -> Result<Image, String> {
    let ((side, corner), m) = (FRAME, MIDDLE);
    let ground = of("background")?;
    if ground.w < 64 || ground.h < 64 {
        return Err("the ground of the windows has another size".into());
    }
    let wood = art::endless(&art::tiled(&ground, 160, 160), Cut(0, 0, m, m), (12, 12));
    let mut out = art::empty(m + 2 * side, m + 2 * corner);
    let (right, low) = ((m + side) as i32, (m + corner) as i32);
    art::put(&mut out, &art::tiled(&wood, m, m + 2 * corner), (side as i32, 0));
    art::put(&mut out, &art::tiled(&of("top")?, m, side), (side as i32, 0));
    art::put(&mut out, &art::tiled(&of("bottom")?, m, side), (side as i32, low + (corner - side) as i32));
    art::put(&mut out, &art::tiled(&of("left")?, side, m), (0, corner as i32));
    art::put(&mut out, &art::tiled(&of("right")?, side, m), (right, corner as i32));
    art::put(&mut out, &of("corner_top_left")?, (0, 0));
    art::put(&mut out, &of("corner_top_right")?, (right, 0));
    art::put(&mut out, &of("corner_bottom_left")?, (0, low));
    art::put(&mut out, &of("corner_bottom_right")?, (right, low));
    Ok(out)
}

/// Its golden name, as large as anybody sees it (the file has more than three times as much).
fn name(folder: &Path) -> Result<Image, String> {
    let all = png(&look(folder).join("loadscreens/logo.png"))?;
    Ok(art::sized(&all, 1116, all.h * 1116 / all.w.max(1)))
}

/// All pieces, from its files.
pub fn pictures(folder: &Path) -> Result<Vec<(String, Image)>, String> {
    let l = look(folder);
    let all = lands(folder);
    let mut p = Pieces::default();
    let made: Vec<Result<Image, String>> = std::thread::scope(|s| {
        let all = &all;
        let threads: Vec<_> = (0..LANDS.len()).map(|n| s.spawn(move || land(all, n))).collect();
        threads.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("a landscape cannot be read".into()))).collect()
    });
    for ((piece, _), i) in LANDS.iter().zip(made) {
        p.add_large(piece, i?);
    }
    p.add_large("wl.name", name(folder)?);

    let grain = png(&l.join("fsmenu/button.png"))?;
    // of the entries, of what goes on, and of what is chosen from
    for (piece, colour) in [("wl.button", [0, 31, 40]), ("wl.main", [10, 50, 0]), ("wl.row", [45, 34, 18])] {
        p.add_large(&format!("{piece}-lit"), plate(&grain, colour, true, 24));
        p.add_large(&format!("{piece}-down"), plate(&grain, colour, false, 6));
        p.add_large(piece, plate(&grain, colour, true, 0));
    }
    p.add("wl.window", window(&|n| png(&l.join(format!("fsmenu/windows/{n}.png"))))?);

    let small = folder.join("images/ui_basic");
    let mut sign = |piece: &str, file: &str| {
        if let Ok(i) = png(&small.join(file)) {
            p.add(piece, i);
        }
    };
    for n in ["up", "down", "left", "right"] {
        sign(&format!("wl.sign.{n}"), &format!("scrollbar_{n}.png"));
    }
    sign("wl.sign.check", "list_selected.png");
    // empty, and with a hook in it
    if let (Ok(off), Ok(on)) = (png(&small.join("checkbox_empty.png")), png(&small.join("checkbox_checked.png"))) {
        p.add("wl.boxes", art::beside(&[&off, &on]));
    }
    Ok(p.done())
}

/// Its pointer, and the point that points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    Ok((png(&folder.join("images/ui_basic/cursor.png"))?, (3, 3)))
}

/// Its name.
pub fn logo(folder: &Path) -> Result<Image, String> {
    name(folder).map(|i| art::trimmed(&i))
}

/// What is behind a page.
fn place(kind: &str) -> &'static str {
    match kind {
        "start" | "games" | "welcome" => "wl.shore",
        "campaigns" | "campaign" | "briefing" | "loading" | "result" | "saves" | "replays" => "wl.towns",
        "online" | "ranked" | "free" | "starts" | "repeat" | "people" | "maps" | "library" | "plans" => "wl.rivers",
        _ => "wl.mountain",
    }
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    let s = room.screen;
    let mut b = Stage::new(room);
    b.piece(place(&page.kind), s.x, s.y, s.w, s.h);
    if &*page.kind == "start" {
        return Some(start(b, page, room, theme));
    }
    let low = room.h < 820.0;
    // the window has the title on its frame; a small screen has no room for the frame at its sides
    let (x, y, w, h) = if low {
        let out = THICK - 8.0;
        (s.x - out, s.y - 2.0, s.w + 2.0 * out, s.h + out + 2.0)
    } else {
        let w = (s.w * 0.94).min(theme.page_width * room.fine);
        // (all of its frame stands above the help)
        let high = board::above_the_help(page, room).screen.h;
        (s.x + (s.w - w) / 2.0, s.y + high * 0.03, w, high * 0.94)
    };
    b.ornament(space().look("window"), x, y, w, h);
    let words = board::wide(&page.title, Role::Title, theme).min(w - 4.0 * THICK);
    let name = column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center);
    b.put(name, x + (w - words) / 2.0 - 40.0, y.max(0.0), words + 80.0, THICK + 2.0);

    let edge = THICK + if low { 6.0 } else { 14.0 };
    let (left, right) = ((x + edge).max(0.0), (x + w - edge).min(room.w));
    let bar = 58f32.max(room.finger);
    let below = (y + h - edge - bar).min(room.h - bar - 6.0);
    let top = y.max(0.0) + THICK + 10.0;

    // out of here on the left, on with it on the right
    let foot = Foot { page, left, right, y: below, high: bar, least: 230.0, letters: 1.15, back: None };
    let empty = page.back.is_none() && board::main_act(page).is_none();
    let bottom = if empty { y + h - edge } else { below - 12.0 };
    let inner = Room { w: right - left, h: bottom.min(room.h) - top, ..*room };
    let what = foot.with(&mut b, &inner, theme);
    b.put(what, left, top, inner.w, inner.h);
    Some(b.done())
}

/// Its name above, and below it the entries in two columns, in the shade.
fn start(mut b: Stage, page: &Page, room: &Room, theme: &Theme) -> Node {
    let s = Start::of(page);
    let low = room.h < 820.0;
    let high = (room.screen.h / 20.0).clamp(50.0, 58.0).max(room.finger);
    let gap = (high / 3.0).min(if low { 8.0 } else { 14.0 });
    let broad = s.broad((room.screen.w / 5.0).clamp(310.0, 420.0), 1.0, theme).min((room.w - 3.0 * gap) / 2.0);
    let news = s.news.map(|i| (i, high.min(56.0)));
    let after = news.map_or(0.0, |n| n.1 + 2.0 * gap);
    // as many below each other as make two columns, or more if that is too much for the screen
    // (a few stand in one)
    let most = room.h - after - if low { 2.0 * gap } else { 0.36 * room.h };
    let small = if s.small.is_empty() { 0.0 } else { s.small_high(high, theme) + 2.0 * gap.ceil() };
    let all = s.all.len();
    let tall = |rows: usize| rows as f32 * (high.ceil() + gap.ceil() + 1.0) + small;
    let one = all <= 4 || s.is_tidy() && tall(all) <= most;
    let tall = tall(if one { all } else { all.div_ceil(2) }).min(most);
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button });
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 0.0), (room.w - 4.0 * gap, tall), theme, dress);
    let (x, y) = ((room.w - wide) / 2.0, room.h - after - needed - if low { gap } else { 4.0 * gap });
    b.ornament(space().look("shade"), x - gap, y - gap, wide + 2.0 * gap, needed + 2.0 * gap);
    b.put(list, x, y, wide, needed);
    // (3349 by 708 pixels)
    let free = y - gap;
    let mut name = None;
    if free > 90.0 {
        // (below it stands the plate that leads to another game)
        let less = s.switch.map_or(0.0, |_| board::SWITCH_BELOW);
        let k = ((free - less) * 0.62).min(room.w * 0.5 * 708.0 / 3349.0);
        let all = ((room.w - k * 3349.0 / 708.0) / 2.0, (free - less - k) * 0.45, k * 3349.0 / 708.0, k);
        b.piece("wl.name", all.0, all.1, all.2, all.3);
        name = Some(all);
    }
    let cornered = s.switch.is_some() && name.is_none();
    if let Some(i) = s.switch {
        b.switch(i, name, room, theme);
    }
    if let Some((i, h)) = news {
        let n = board::acts(i, press(i.id, label(&i.name).lines(1).centered().wide()).look("version"));
        let w = (board::wide(&i.name, Role::Label, theme) + 60.0).clamp(broad, room.w * 0.6);
        b.put(n, (room.w - w) / 2.0, room.h - h - gap * 0.5, w, h);
    }
    if let Some(p) = s.party {
        let w = (room.w * 0.36).clamp(280.0, 560.0);
        let n = party::arrange(p, w, 84.0, &Default::default());
        let top = if cornered { 28.0 + room.finger.max(50.0) } else { 20.0 };
        b.put(column(vec![n]).plate(Plate::Bar), room.w - w - 24.0, top, w, 190.0);
    }
    b.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_has_light_above_and_shade_below() {
        let grain = Image { w: 512, h: 512, rgba: [20, 20, 20, 255].repeat(512 * 512) };
        let at = |i: &Image, x: u32, y: u32| i.rgba[((y * i.w + x) * 4) as usize];
        let up = plate(&grain, [10, 0, 0], true, 0);
        assert_eq!([at(&up, 50, 0), at(&up, 0, 50), at(&up, 50, 50), at(&up, 50, up.h - 1), at(&up, up.w - 1, 50)], [90, 90, 30, 0, 0]);
        let down = plate(&grain, [10, 0, 0], false, 0);
        assert_eq!([at(&down, 50, 0), at(&down, 50, 50), at(&down, 50, down.h - 1)], [0, 30, 90]);
    }

    #[test]
    fn a_window_is_put_together_from_its_parts() {
        let part = |n: &str| {
            let (w, h, c) = match n {
                "background" => (128, 128, 1),
                "top" | "bottom" => (60, 20, 2),
                "left" | "right" => (20, 60, 3),
                _ => (20, 40, 4),
            };
            Ok(Image { w, h, rgba: [c, 0, 0, 255].repeat((w * h) as usize) })
        };
        let i = window(&part).unwrap();
        assert_eq!((i.w, i.h), (160, 200));
        let at = |x: u32, y: u32| i.rgba[((y * i.w + x) * 4) as usize];
        assert_eq!([at(0, 0), at(159, 199), at(80, 5), at(80, 195), at(5, 100), at(155, 100), at(80, 30), at(80, 100)], [4, 4, 2, 2, 3, 3, 1, 1]);
        assert!(i.rgba.chunks_exact(4).all(|p| p[3] == 255));
    }
}
