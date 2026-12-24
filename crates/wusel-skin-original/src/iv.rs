// SPDX-License-Identifier: GPL-3.0-or-later

//! The menus of Settlers IV: a mossy board in a golden frame before rocks, its title in a
//! cartouche, and the red stones that lead on and back.
//!
//! The game has one picture of 800 by 600 for every page. All of them have the same board, whose
//! moss repeats itself every 324 pixels: cut in the middle, it is as wide as any screen.

use crate::{
    art::{self, Cut, Fade},
    board::{self, Pieces, Stage},
};
use std::path::Path;
use wusel_formats::gfx::GfxFile;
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
const FIGURES: [(&str, usize, Cut); 5] = [
    ("iv.heroes", 44, Cut(64, 24, 552, 528)),
    ("iv.boy", 47, Cut(36, 24, 226, 525)),
    ("iv.boy-shows", 46, Cut(36, 24, 384, 525)),
    ("iv.boy-open", 45, Cut(176, 90, 466, 459)),
    ("iv.monk", 41, Cut(36, 96, 428, 453)),
];

/// The files of the start pages are there.
pub fn is_there(folder: &Path) -> bool {
    GfxFile::open(&folder.join("Gfx"), 0).is_ok_and(|g| g.len() >= 320)
}

/// All pieces, from the files of the game.
pub fn pictures(folder: &Path, german: bool) -> Result<Vec<(String, Image)>, String> {
    let set = GfxFile::open(&folder.join("Gfx"), 0).map_err(|e| e.to_string())?;
    let get = |n: usize| -> Result<Image, String> {
        let i = set.image(n).map_err(|e| format!("picture {n}: {e}"))?;
        Ok(Image { w: i.width, h: i.height, rgba: i.rgba })
    };
    let whole = |n: usize| get(n).and_then(|i| if (i.w, i.h) == (800, 600) { Ok(i) } else { Err(format!("picture {n} has another size")) });
    let mut p = Pieces::default();
    let (board, menu) = (whole(42)?, whole(44)?);

    let plain = plain(&board, &menu, &get)?;
    p.add("iv.left", art::crop(&plain, Cut(0, 0, LEFT, 600)));
    let mut tile = art::crop(&plain, Cut(LEFT as i32, 0, TILE, 600));
    // its end goes on in its beginning
    art::lay(&mut tile, &plain, Cut((LEFT + TILE) as i32, 0, 40, 600), (0, 0), Fade { right: 40, ..Fade::NONE });
    p.add("iv.ground", tile);
    let right = art::crop(&plain, Cut((800 - RIGHT) as i32, 0, RIGHT, 600));
    p.add("iv.right", art::faded(right, Fade { left: 60, ..Fade::NONE }));
    p.add("iv.rocks", whole(49)?);

    // the cartouche and the plate bring the moss around them along
    let mut title = art::crop(&board, Cut(200, 0, 406, 106));
    art::lay(&mut title, &get(183)?, Cut(200, 0, 48, 53), (0, 0), Fade::NONE);
    art::put(&mut title, &get(184)?, (354, 4));
    p.add_in_three("iv.title", &art::faded(title, Fade { top: 0, ..Fade::all(8) }), TITLE);
    let mut plate = art::crop(&board, Cut(492, 490, 246, 110));
    decorate(&mut plate, (492, 490), &get)?;
    p.add_in_three("iv.plate", &art::faded(plate, Fade { bottom: 0, ..Fade::all(8) }), PLATE_ENDS);
    for (name, n) in [("iv.back", 65), ("iv.go", 67)] {
        let stone = get(n)?;
        p.add(&format!("{name}-lit"), art::lit(&stone, 1.4));
        p.add(&format!("{name}-off"), art::grey(&stone));
        p.add(name, stone);
    }

    for (name, n, cut) in FIGURES {
        p.add(name, art::faded(art::crop(&whole(n)?, cut), Fade::all(12)));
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

    p.add("iv.dark", dark(&whole(43)?));
    p.add("iv.sheet", sheet(&plain));
    p.add("iv.ring", ring(&get(211)?));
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

/// The heroes of the main menu, as large as the picture of a map.
pub fn preview(folder: &Path) -> Result<Image, String> {
    let set = GfxFile::open(&folder.join("Gfx"), 0).map_err(|e| e.to_string())?;
    let i = set.image(FIGURES[0].1).map_err(|e| e.to_string())?;
    Ok(art::crop(&Image { w: i.width, h: i.height, rgba: i.rgba }, Cut(84, 24, 480, 300)))
}

type Get<'a> = &'a dyn Fn(usize) -> Result<Image, String>;

/// Leaves, mushrooms and jewels fill what the background leaves out. `at`: where `to` was cut out.
fn decorate(to: &mut Image, at: (i32, i32), get: Get) -> Result<(), String> {
    for (n, x, y) in [(190, 10, 19), (185, 769, 18), (186, 711, 212), (187, 607, 0), (188, 0, 524), (189, 0, 470), (193, 711, 579)] {
        art::put(to, &get(n)?, (x - at.0, y - at.1));
    }
    Ok(())
}

/// The board with nothing on it: where the cartouche and the plate are, the main menu has none.
fn plain(board: &Image, menu: &Image, get: Get) -> Result<Image, String> {
    let mut p = board.clone();
    art::lay(&mut p, menu, Cut(200, 0, 406, 94), (200, 0), Fade { top: 0, ..Fade::all(8) });
    // … but the feathers and the horns of its heroes: the same moss stands beside them
    art::lay(&mut p, menu, Cut(524, 22, 48, 80), (200, 22), Fade::all(8));
    art::lay(&mut p, board, Cut(150, 116, 300, 40), (366, 70), Fade::all(10));
    art::lay(&mut p, board, Cut(150, 112, 300, 34), (200, 84), Fade::all(8));
    art::lay(&mut p, board, Cut(150, 112, 206, 34), (404, 84), Fade::all(8));
    art::lay(&mut p, menu, Cut(596, 490, 138, 110), (596, 490), Fade { bottom: 0, ..Fade::all(8) });
    art::lay(&mut p, menu, Cut(490, 548, 120, 52), (490, 548), Fade { left: 6, right: 6, ..Fade::NONE });
    art::lay(&mut p, board, Cut(490 - TILE as i32, 490, 116, 60), (490, 490), Fade { bottom: 0, ..Fade::all(8) });
    decorate(&mut p, (0, 0), get)?;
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

/// The sunken field for lists, its inside as wide as the moss repeats itself.
fn dark(from: &Image) -> Image {
    let mut d = art::empty(5 + TILE + 7, 386);
    art::lay(&mut d, from, Cut(308, 97, 5 + TILE, 386), (0, 0), Fade::NONE);
    art::lay(&mut d, from, Cut(649, 97, 7, 386), (5 + TILE as i32, 0), Fade::NONE);
    d
}

/// A board of its own with the golden edge of the large one.
fn sheet(plain: &Image) -> Image {
    const EDGE: i32 = 20;
    let size = TILE as i32 + 2 * EDGE;
    let mut s = art::empty(size as u32, size as u32);
    let pixel = |x: i32, y: i32| art::crop(plain, Cut(x, y, 1, 1));
    for y in 0..size {
        for x in 0..size {
            let (l, t, r, b) = (x, y, size - 1 - x, size - 1 - y);
            let near = l.min(t).min(r).min(b);
            // along the sides the frame is straight for a hundred pixels: there and back
            let along = |v: i32| {
                let n = v.rem_euclid(180);
                196 + if n < 90 { n } else { 179 - n }
            };
            let c = match () {
                _ if near >= EDGE => pixel(LEFT as i32 + x - EDGE, 130 + y - EDGE),
                _ if near == t => pixel(LEFT as i32 + x, 19 + t),
                _ if near == b => pixel(LEFT as i32 + x, 561 - b),
                _ if near == l => pixel(57 + l, along(y)),
                _ => pixel(742 - r, along(y)),
            };
            art::put(&mut s, &c, (x, y));
        }
    }
    s
}

/// The four golden corners around what is chosen, without what was between them.
fn ring(from: &Image) -> Image {
    const ARM: u32 = 14;
    let mut out = art::empty(from.w, from.h);
    let (w, h) = (from.w as i32, from.h as i32);
    let arm = ARM as i32;
    for (x, y) in [(0, 0), (w - arm, 0), (0, h - arm), (w - arm, h - arm)] {
        // only the two arms, no part of the picture inside
        let (ax, ay) = (if x == 0 { 0 } else { w - 5 }, if y == 0 { 0 } else { h - 5 });
        art::lay(&mut out, from, Cut(x, ay, ARM, 5), (x, ay), Fade::NONE);
        art::lay(&mut out, from, Cut(ax, y, 5, ARM), (ax, y), Fade::NONE);
    }
    out
}

/// How the board lies on a screen.
struct Board {
    stage: Stage,
    /// Units per pixel of the original.
    z: f32,
    /// Its width in those pixels, and where it begins, in units.
    w: f32,
    x: f32,
    y: f32,
    /// A screen on which every line counts.
    low: bool,
}

impl Board {
    fn new(room: &Room) -> Board {
        let low = room.h < 820.0;
        // there the rocks above and below may leave the screen
        let cut = if low { (9.0, 13.0) } else { (0.0, 0.0) };
        // (upright the board is stretched: it has to be wide enough for words)
        let z = (room.screen.h / (600.0 - cut.0 - cut.1)).min(room.screen.w / 560.0);
        let mut b = Board { stage: Stage::new(room), z, w: room.screen.w / z, x: room.screen.x, y: room.screen.y - cut.0 * z, low };
        let high = (room.screen.h / z + cut.0 + cut.1).max(600.0);
        let mut x = LEFT as f32;
        while x < b.w - RIGHT as f32 + 60.0 {
            b.ornament(space().look("iv.ground"), x, 0.0, TILE as f32 + 1.0, high);
            x += TILE as f32;
        }
        b.ornament(space().look("iv.left"), 0.0, 0.0, LEFT as f32 + 1.0, high);
        b.ornament(space().look("iv.right"), b.w - RIGHT as f32, 0.0, RIGHT as f32, high);
        b
    }

    /// Places here are pixels of the original from its upper left.
    fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(picture(id(name), 1.0, 1.0), x, y, w, h);
    }

    fn ornament(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.ornament(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.put(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    /// Something with two ends, so wide; `small`: of its size in the original.
    fn in_three(&mut self, name: &str, (first, last): (u32, u32), x: f32, y: f32, w: f32, h: f32, small: f32) {
        let (a, c) = (first as f32 * small, last as f32 * small);
        // (the middle lies a little under both ends)
        self.ornament(space().look(&format!("{name}-mid")), x + a - 0.4, y, w - a - c + 0.8, h);
        self.piece(&format!("{name}-first"), x, y, a, h);
        self.piece(&format!("{name}-last"), x + w - c, y, c, h);
    }

    fn figure(&mut self, name: &str) {
        if let Some((_, _, c)) = FIGURES.iter().find(|f| f.0 == name) {
            self.piece(name, c.0 as f32, c.1 as f32, c.2 as f32, c.3 as f32);
        }
    }
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    if !board::has_a_ground(page) {
        return None;
    }
    let mut b = Board::new(room);
    if &*page.kind == "start" {
        return Some(start(page, room, b));
    }
    let z = b.z;
    let small = if b.low { 0.72 } else { 1.0 };
    let (mut left, right) = ((SIDE * z + b.x).max(0.0), (b.x + (b.w - SIDE) * z).min(room.w));
    let top = (b.y + z * if b.low { 74.0 } else { TOP }).max(0.0);
    let low = (b.y + LOW * z).min(room.h);

    // somebody stands there if the page has room for them
    let table = page.parts.iter().any(|p| p.slot == "people");
    let enough = if board::is_quiet(page) { 900.0 } else { 1252.0 };
    if let Some((name, w)) = figure(&page.kind)
        && !table
        && !b.low
        && right - b.x - w * z >= enough
    {
        b.figure(name);
        left = b.x + w * z;
    }

    // the title in its cartouche, which is as wide as it takes
    let words = (board::wide(&page.title, Role::Title, theme) / z / small + 20.0).clamp(180.0, (b.w - 300.0) / small);
    let (w, h) = ((226.0 + words) * small, 106.0 * small);
    let (x, y) = ((b.w - w) / 2.0, if b.low { 8.0 } else { 0.0 });
    b.in_three("iv.title", TITLE, x, y, w, h, small);
    let name = column(vec![title(&page.title).lines(1).centered()]).align(Align::Stretch, Align::Center);
    b.put(name, x + 96.0 * small, y + 38.0 * small, w - 192.0 * small, 38.0 * small);

    // the stones: back, and on
    let act = board::main_act(page);
    let mut corner = None;
    if page.back.is_some() || act.is_some() {
        let words = act.map_or(0.0, |i| board::wide(&i.name, Role::Label, theme) / z + 24.0);
        let more = (words.clamp(76.0, (b.w * 0.34).max(120.0)) - 76.0).max(0.0);
        let left = b.w - PLATE.0 - more;
        b.in_three("iv.plate", PLATE_ENDS, left, PLATE.1, PLATE.2 + more, PLATE.3, 1.0);
        corner = Some(((PLATE.2 + more - 14.0) * z, (LOW - PLATE.1 - 4.0) * z));
        // (a finger needs more than the stone)
        let reach = (room.finger / z).max(47.0);
        if let Some(word) = &page.back {
            let stone = picture(id("iv.back"), 43.0 * z, 65.0 * z).stages("iv.back-lit", "", "").anchor(0.5, 0.5);
            let n = press(BACK, stack(vec![stone]).fill()).look("stone").key(Action::Back).help(word);
            b.put(n, left + 40.0 - reach / 2.0, 514.0, reach, 69.0);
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
        "options" | "presets" | "controls" | "saves" | "replays" | "honours" | "credits" | "news" | "online" | "files" | "campaigns" => ("iv.boy", 262.0),
        _ => return None,
    })
}

/// The heroes, the name of the game, and its buttons one below the other.
fn start(page: &Page, room: &Room, mut b: Board) -> Node {
    let z = b.z;
    let mut all: Vec<&Item> = Vec::new();
    let mut news = None;
    let mut party = None;
    for p in &page.parts {
        match &p.body {
            Body::Items(l) if p.slot == "news" => news = l.items.first(),
            Body::Items(l) => all.extend(l.items.iter()),
            Body::Party(p) => party = Some(p),
            _ => {}
        }
    }
    // as many next to each other as it takes, so that all can be seen
    let high = (30.0 * z).max(room.finger).max(50.0);
    let gap = (5.0 * z).max(6.0);
    let broad = (161.0 * z).max(270.0);
    let from = b.y + z * if b.low { 104.0 } else { 122.0 };
    let to = (b.y + z * 547.0).min(room.h);
    let fit = (((to - from + gap) / (high + gap)).floor() as usize).max(1);
    let columns = all.len().div_ceil(fit).max(1);
    let right = (b.x + (b.w - 86.0) * z).min(room.w);
    let most = right - (b.x + SIDE * z).max(0.0);
    let columns = columns.min((most / (broad + gap)).floor().max(1.0) as usize);
    let wide = (broad + gap) * columns as f32 - gap;
    // the heroes are there if nothing would lie over them
    let free = (right - wide - b.x) / z;
    if free > 560.0 {
        b.figure("iv.heroes");
    }
    let logo = if b.low { 0.9 } else { 1.0 };
    let middle = (right - wide / 2.0 - b.x) / z;
    b.piece("iv.logo", middle - 75.5 * logo, if b.low { 30.0 } else { 43.0 }, 151.0 * logo, 66.0 * logo);

    let button = |i: &&Item| {
        let mut kids = vec![label(&i.name).lines(1).centered().wide()];
        if let Some(p) = i.progress {
            kids.push(progress(p).width(Len::Units(80.0)));
        }
        board::acts(i, press(i.id, row(kids)).plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button })).height(Len::Units(high))
    };
    let rows = all.len().div_ceil(columns);
    let lines: Vec<Node> = all.chunks(rows.max(1)).map(|c| column(c.iter().map(button).collect()).gap(gap).wide()).collect();
    let needed = (high + gap) * rows as f32 - gap;
    let list = row(lines).gap(gap).align(Align::Start, Align::Start);
    let list = if needed > to - from { scroll(page.id.at(1), list) } else { list };
    b.stage.put(list, right - wide, from, wide, (to - from).min(needed));

    // below the heroes: who is here, and what is new, as small as the game writes its version
    let mut below = Vec::new();
    if let Some(p) = party {
        below.push(party::arrange(p, (free * z - SIDE * z - 40.0).clamp(300.0, 620.0), 84.0, &Default::default()));
    }
    if let Some(i) = news {
        below.push(board::acts(i, press(i.id, label(&i.name).lines(1)).look("version")).own(Align::Start));
    }
    if !below.is_empty() {
        let w = (free * z - SIDE * z - 40.0).clamp(300.0, 620.0);
        let h = if party.is_some() { 170.0 } else { 0.0 } + if news.is_some() { high } else { 0.0 };
        b.stage.put(column(below).gap(8.0).align(Align::Start, Align::End), (b.x + SIDE * z).max(0.0), to - h, w, h);
    }
    b.stage.done()
}
