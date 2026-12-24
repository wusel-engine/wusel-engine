//! The pictures of the skin: thick blocks, the toys on the start page,
//! stones, signs and the name of the game. Everything is drawn when the skin
//! is loaded, as large as this screen needs it.
//!
//! Sizes are the toolkit's units; `d` is how many pixels one of them has.

use crate::{
    folk::{self, Eyes, Figure, INK, Item, Legs, Pose},
    raster::{Canvas, Ink, Path, Pen, Turn, boxed, ellipse, path},
};
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_input::draw::Image;

/// The dark line around everything.
pub const RIM: f32 = 5.0;
/// Air above a piece, inside its place: it moves up there with the focus, and
/// a list cuts nothing off.
pub const AIR: f32 = 5.0;
pub const LIP: u32 = 0x3b2c6b;
pub const GREEN: u32 = 0x8cf03c;
pub const GREEN2: u32 = 0x4f9a14;
pub const YELLOW: u32 = 0xffc419;
pub const YELLOW2: u32 = 0xd18f00;
pub const CREAM: u32 = 0xfff4dc;
const WHITE: u32 = 0xffffff;
const WHITE2: u32 = 0xbdb4d6;
const TRAY: u32 = 0x4a3b80;
const WOOD: u32 = 0xc98a4b;
const LINE: Ink = Ink::Is(INK);

pub type Pictures = Vec<(String, Image)>;

/// A block: a body on a lip, with a dark rim around both.
#[derive(Clone, Copy)]
pub struct Block {
    pub name: &'static str,
    /// Of its corners.
    pub r: f32,
    /// How thick it is.
    pub deep: f32,
    /// Body and lip: normal, with the focus, chosen.
    pub colors: [(u32, u32); 3],
}

const WHITES: (u32, u32) = (WHITE, WHITE2);
const YELLOWS: (u32, u32) = (YELLOW, YELLOW2);

pub const BLOCKS: [Block; 8] = [
    Block { name: "button", r: 26.0, deep: 10.0, colors: [(INK, LIP), WHITES, YELLOWS] },
    Block { name: "main", r: 26.0, deep: 13.0, colors: [(GREEN, GREEN2), (WHITE, GREEN2), YELLOWS] },
    Block { name: "card", r: 26.0, deep: 12.0, colors: [(INK, LIP), WHITES, YELLOWS] },
    Block { name: "row", r: 20.0, deep: 6.0, colors: [(INK, LIP), WHITES, YELLOWS] },
    Block { name: "key", r: 14.0, deep: 5.0, colors: [(0x5c4a9c, LIP), WHITES, YELLOWS] },
    Block { name: "panel", r: 32.0, deep: 10.0, colors: [(TRAY, LIP), WHITES, YELLOWS] },
    Block { name: "sheet", r: 36.0, deep: 14.0, colors: [(TRAY, 0x8d7bc4), WHITES, YELLOWS] },
    Block { name: "bubble", r: 24.0, deep: 6.0, colors: [(CREAM, 0xd3bf95), WHITES, YELLOWS] },
];

/// The body of the piece at the foot of a toy, and how thick it is.
pub const FOOT: f32 = 136.0;
pub const FOOT_DEEP: f32 = 16.0;
/// All of it, with its rims.
pub const FOOT_ALL: f32 = FOOT + FOOT_DEEP + 2.0 * RIM;
/// How much of a toy's frame is not stretched.
pub const TOY_EDGE: f32 = FOOT_ALL + 14.0;
/// Its corners, outside: at the foot and at the top.
const TOY_R: f32 = 38.0;
const DOME: f32 = 104.0;

/// How much of a block's edges is not stretched, in pixels.
pub fn edge(b: &Block, d: f32) -> usize {
    ((RIM + b.r + b.deep.max(AIR)) * d).ceil() as usize
}

pub fn toy_edge(d: f32) -> usize {
    (TOY_EDGE * d).ceil() as usize
}

/// A block on `c` with its rim inside this place.
fn slab(c: &mut Canvas, t: Turn, (x, y, w, h): (f32, f32, f32, f32), r: f32, deep: f32, (body, lip): (u32, u32)) {
    let (ix, iy, iw, ih) = (x + RIM, y + RIM, w - 2.0 * RIM, h - 2.0 * RIM);
    c.fill(&boxed(x, y, w, h, r + RIM, r + RIM, t), LINE);
    c.fill(&boxed(ix, iy, iw, ih, r, r, t), Ink::Is(lip));
    if body != INK {
        // a line between the body and its lip
        c.fill(&boxed(ix, iy, iw, ih - deep + RIM - 1.0, r, r, t), LINE);
    }
    c.fill(&boxed(ix, iy, iw, ih - deep, r, r, t), Ink::Is(body));
}

fn block(b: &Block, colors: (u32, u32), pressed: bool, d: f32) -> Image {
    let side = 2 * edge(b, d) + 2;
    let (mut c, t, w) = (Canvas::new(side, side), Turn::scale(d, d), side as f32 / d);
    let deep = if pressed { b.deep * 0.4 } else { b.deep };
    slab(&mut c, t, (0.0, AIR, w, w - AIR - (b.deep - deep)), b.r, deep, colors);
    c.image(0)
}

/// The frame of a toy: only its foot, or with a white room above it.
fn toy(focus: bool, pressed: bool, d: f32) -> Image {
    let side = 2 * toy_edge(d) + 2;
    let (mut c, t, w) = (Canvas::new(side, side), Turn::scale(d, d), side as f32 / d);
    let deep = if pressed { FOOT_DEEP * 0.4 } else { FOOT_DEEP };
    if focus {
        c.fill(&boxed(0.0, 0.0, w, w, DOME, TOY_R, t), LINE);
        c.fill(&boxed(RIM, RIM, w - 2.0 * RIM, w - 60.0, DOME - RIM, 0.0, t), Ink::Is(WHITE));
    }
    let high = FOOT_ALL - (FOOT_DEEP - deep);
    slab(&mut c, t, (0.0, w - FOOT_ALL, w, high), TOY_R - RIM, deep, if focus { WHITES } else { (INK, LIP) });
    c.image(0)
}

/// The three pieces of a coloured lip at the foot of a card, in white: its
/// left end and its right end. What is between them is `toy.white`.
pub const CARD: Block = BLOCKS[2];

fn lip(right: bool, d: f32) -> Image {
    let b = CARD;
    let (w, h) = (b.r, b.r + b.deep);
    let mut c = Canvas::new((w * d).ceil() as usize, (h * d).ceil() as usize);
    let t = Turn::scale(d, d);
    let x = if right { -200.0 + w } else { 0.0 };
    c.fill(&boxed(x, h - 100.0, 200.0, 100.0, b.r, b.r, t), Ink::Is(WHITE));
    let body = c.inside(&boxed(x, h - b.deep - 100.0, 200.0, 100.0, b.r, b.r, t), false);
    c.erase(&body);
    c.image(0)
}

/// As large as the common texture takes: when it is stretched, its edges mix
/// with what is next to it for half a pixel of the picture.
fn white() -> Image {
    let n = 156;
    Image { w: n, h: n, rgba: vec![255; (n * n * 4) as usize] }
}

/// The corners of a hexagon that stands on its tip, `r` from its middle.
fn hexagon(x: f32, y: f32, r: f32, t: Turn) -> Path {
    let mut p = Pen::new(t);
    for n in 0..6 {
        let a = std::f32::consts::FRAC_PI_3 * n as f32 + std::f32::consts::FRAC_PI_6;
        let at = (x + r * a.cos(), y + r * 0.96 * a.sin());
        if n == 0 { p.start(at) } else { p.line(at) }
    }
    p.close();
    p.done()
}

/// A flat token, white, with a dark rim that stays dark in every colour.
fn token(d: f32) -> Image {
    let mut c = Canvas::new((64.0 * d) as usize, (64.0 * d) as usize);
    let t = Turn::scale(d, d);
    let p = hexagon(32.0, 32.0, 27.0, t);
    c.stroke(&p, 8.0 * d, LINE);
    c.fill(&p, Ink::Is(WHITE));
    c.image(0)
}

pub const STONE: (f32, f32) = (132.0, 140.0);

/// A stone to step on. `ring`: the white one behind the stone somebody is at.
fn stone(body: u32, lip: u32, ring: bool, d: f32) -> Image {
    let (w, h) = STONE;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let t = Turn::scale(d, d);
    let (r, y) = if ring { (w / 2.0 / 0.866 - 5.0, h / 2.0 - 4.0) } else { (54.0, h / 2.0 - 6.0) };
    let deep = if ring { 8.0 } else { 13.0 };
    for (dy, ink) in [(deep, lip), (0.0, body)] {
        let p = hexagon(w / 2.0, y + dy, r, t);
        c.stroke(&p, 2.0 * RIM * d, LINE);
        c.fill(&p, Ink::Is(ink));
    }
    c.image(0)
}

/// Something small to step on between two stones.
fn pebble(d: f32) -> Image {
    let mut c = Canvas::new((40.0 * d) as usize, (30.0 * d) as usize);
    let t = Turn::scale(d, d);
    let p = ellipse(20.0, 14.0, 14.0, 9.0, t);
    c.stroke(&p, 9.0 * d, LINE);
    c.fill(&p, Ink::Is(CREAM));
    c.image(0)
}

fn small_flag(d: f32) -> (Image, Image) {
    let mut c = Canvas::new((80.0 * d) as usize, (100.0 * d) as usize);
    let t = Turn::scale(d, d).moved(10.0, 74.0);
    pole(&mut c, "M0 14V-62", t, 18.0, 7.0);
    let cloth = path("M3 -64C22 -76 34 -56 60 -66V-28C34 -18 22 -38 3 -26Z", t);
    c.stroke(&cloth, 12.0 * d, LINE);
    c.fill(&cloth, Ink::Own(1.0));
    c.images()
}

fn pole(c: &mut Canvas, line: &str, t: Turn, wide: f32, inner: f32) {
    let p = path(line, t);
    c.stroke(&p, wide * t.size(), LINE);
    c.stroke(&p, inner * t.size(), Ink::Is(WOOD));
}

/// A place at the table nobody has taken yet.
fn free_seat(d: f32) -> Image {
    let (w, h) = (130.0, 190.0);
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let t = Turn::scale(d, d).moved(-28.0, -26.0);
    let body = path("M58 128C70 116 118 116 128 128C142 150 148 180 148 216H40C40 180 46 150 58 128Z", t);
    let head = ellipse(93.0, 80.0, 44.0, 44.0, t);
    let gray = Ink::Is(0x8d82ae);
    for p in [&body, &head] {
        c.fill(p, Ink::Is(WHITE));
        for l in dashes(p, 17.0 * d, 14.0 * d) {
            c.stroke(&l, 7.0 * d, gray);
        }
    }
    c.fill(&ellipse(93.0, 80.0, 37.0, 37.0, t), Ink::Is(WHITE));
    c.stroke(&path("M93 58V102M71 80H115", t), 13.0 * d, gray);
    c.image(0)
}

/// A wagon to pull along, in units; its body is painted in any colour.
pub const WAGON: (f32, f32) = (56.0, 40.0);

fn wagon(d: f32) -> Canvas {
    let mut c = Canvas::new((WAGON.0 * d) as usize, (WAGON.1 * d) as usize);
    let t = Turn::scale(d, d);
    let rope = path("M44 24C50 22 52 28 55 25", t);
    c.stroke(&rope, 3.4 * d, LINE);
    let body = boxed(3.0, 11.0, 42.0, 18.0, 5.0, 5.0, t);
    c.stroke(&body, 5.0 * d, LINE);
    c.fill(&body, Ink::Own(1.0));
    for x in [12.0, 24.0, 36.0] {
        // small heads look over its edge
        let head = ellipse(x, 8.0, 5.0, 5.4, t);
        c.stroke(&head, 3.6 * d, LINE);
        c.fill(&head, Ink::Is(CREAM));
    }
    c.fill(&boxed(3.0, 11.0, 42.0, 5.0, 2.0, 2.0, t), Ink::Own(0.72));
    for x in [13.0, 35.0] {
        c.fill(&ellipse(x, 31.0, 8.0, 8.0, t), LINE);
        c.fill(&ellipse(x, 31.0, 4.6, 4.6, t), Ink::Is(YELLOW));
    }
    c
}

/// Pieces of a line, `long` with `gap` between them.
fn dashes(p: &Path, long: f32, gap: f32) -> Vec<Path> {
    let mut out = Vec::new();
    for l in &p.lines {
        let (mut on, mut left, mut now) = (true, long, vec![l[0]]);
        for i in 0..l.len() {
            let (mut a, b) = (l[i], l[(i + 1) % l.len()]);
            loop {
                let way = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                if way <= left || way < 1e-3 {
                    left -= way;
                    now.push(b);
                    break;
                }
                a = (a.0 + (b.0 - a.0) * left / way, a.1 + (b.1 - a.1) * left / way);
                now.push(a);
                if on {
                    out.push(Path { lines: vec![std::mem::take(&mut now)] });
                }
                (on, left, now) = (!on, if on { gap } else { long }, vec![a]);
            }
        }
    }
    out
}

/// Games by their badge: colour, shade, and what can be read on it.
pub const GAMES: [(&str, u32, u32, u32); 5] = [
    ("I", 0xffc419, 0xd18f00, INK),
    ("II", 0xdb2f28, 0x981a1a, WHITE),
    ("III", 0x1d66e0, 0x123f96, WHITE),
    ("IV", 0x7b2cd6, 0x4c1690, WHITE),
    ("W", 0x007d77, 0x004f4b, WHITE),
];

pub const BANNERS: (f32, f32) = (640.0, 462.0);
pub const TABLE: (f32, f32) = (600.0, 246.0);
pub const PODIUM: (f32, f32) = (540.0, 246.0);

fn banner(c: &mut Canvas, font: &ttf_parser::Face, t: Turn, high: f32, game: usize) {
    let (name, color, shade, ink) = GAMES[game];
    let s = t.size();
    pole(c, &format!("M-54 -{}V40", high + 40.0), t, 22.0, 9.0);
    let knob = ellipse(-54.0, -(high + 46.0), 13.0, 13.0, t);
    c.stroke(&knob, 7.0 * s, LINE);
    c.fill(&knob, Ink::Is(0xffc93c));
    let cloth = path(&format!("M-50 -{} H74 V-34 L12 -76 L-50 -34Z", high + 22.0), t);
    c.fill(&cloth, Ink::Is(color));
    c.fill(&path(&format!("M52 -{} H70 V-38 L52 -50Z", high + 18.0), t), Ink::Is(shade));
    c.stroke(&closed(&cloth), 8.0 * s, LINE);
    let size = if name == "III" { 66.0 } else { 74.0 };
    write(c, font, name, 8.0, -(high * 0.62 - 8.0), size, t, Ink::Is(ink), 3.0);
}

/// Along the whole edge, also from the last point to the first.
fn closed(p: &Path) -> Path {
    let lines = p.lines.iter().map(|l| l.iter().chain(l.first()).copied().collect()).collect();
    Path { lines }
}

/// The banners of all games.
fn banners(font: &[u8], d: f32) -> Image {
    let (w, h) = BANNERS;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let Ok(font) = ttf_parser::Face::parse(font, 0) else { return c.image(0) };
    let t = Turn::scale(d, d).moved(-22.0, -(704.0 - h));
    for (x, y, r, high, game) in [
        (182.0, 716.0, -13.0, 322.0, 0),
        (500.0, 716.0, 13.0, 322.0, 4),
        (262.0, 708.0, -6.5, 362.0, 1),
        (420.0, 708.0, 6.5, 362.0, 3),
        (341.0, 704.0, 0.0, 388.0, 2),
    ] {
        banner(&mut c, &font, t.moved(x, y).turned(r, (0.0, 0.0)), high, game);
    }
    c.image(0)
}

/// The round table with a land on it.
fn table(d: f32) -> Image {
    let (w, h) = TABLE;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let t = Turn::scale(d, d).moved(-660.0, -468.0);
    let line = |c: &mut Canvas, p: &Path, ink: u32, wide: f32| {
        c.fill(p, Ink::Is(ink));
        c.stroke(&closed(p), wide * d, LINE);
    };
    line(&mut c, &path("M676 582V624C676 690 804 740 960 740C1116 740 1244 690 1244 624V582Z", t), 0xa85414, 8.0);
    line(&mut c, &ellipse(960.0, 582.0, 284.0, 104.0, t), 0xe08a35, 8.0);
    line(&mut c, &ellipse(960.0, 576.0, 246.0, 82.0, t), 0x22a7e0, 8.0);
    let land = path("M770 584C770 556 812 560 830 540C856 512 930 522 960 534C1000 516 1080 512 1106 536C1130 552 1156 560 1150 586C1146 614 1090 610 1060 630C1010 644 990 624 950 632C900 644 860 628 830 620C800 612 768 612 770 584Z", t);
    c.fill(&land, Ink::Is(0x5db33a));
    c.stroke(&closed(&land), 12.0 * d, Ink::Is(0xf2d27a));
    line(&mut c, &path("M900 578L926 538L944 558L960 532L1000 582Z", t), 0x8c7bb8, 6.0);
    c.fill(&path("M949 548L960 532L973 548L965 554L958 548L953 553Z", t), Ink::Is(WHITE));
    for (x, y) in [(826.0, 566.0), (850.0, 588.0), (812.0, 592.0), (1090.0, 560.0), (1112.0, 584.0), (1070.0, 590.0)] {
        line(&mut c, &path(&format!("M{} {}L{x} {}L{} {}Z", x - 15.0, y + 12.0, y - 24.0, x + 15.0, y + 12.0), t), 0x1f8a41, 5.0);
    }
    for (x, y, roof) in [(884.0, 602.0, 0xe0322b), (1030.0, 604.0, 0x2468f0), (1034.0, 548.0, 0xffc419)] {
        let (l, r) = (x - 14.0, x + 14.0);
        line(&mut c, &path(&format!("M{l} {}V{}L{x} {}L{r} {}V{}Z", y + 12.0, y - 6.0, y - 20.0, y - 6.0, y + 12.0), t), WHITE, 5.0);
        line(&mut c, &path(&format!("M{} {}L{x} {}L{} {}Z", x - 20.0, y - 4.0, y - 22.0, x + 20.0, y - 4.0), t), roof, 5.0);
    }
    c.image(0)
}

/// Three steps for the winners.
fn podium(font: &[u8], d: f32) -> Image {
    let (w, h) = PODIUM;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let t = Turn::scale(d, d).moved(-1316.0, -(704.0 - h));
    for (at, body) in [("M1332 560H1500V740H1332Z", 0xc9d2e0), ("M1670 600H1840V740H1670Z", 0xe08a35), ("M1488 478H1682V740H1488Z", YELLOW)] {
        let p = path(at, t);
        c.fill(&p, Ink::Is(body));
        c.stroke(&closed(&p), 8.0 * d, LINE);
    }
    c.fill(&path("M1650 482H1678V730H1650ZM1474 564H1484V730H1474ZM1810 604H1836V730H1810Z", t), Ink::Thin(INK, 0.16));
    if let Ok(font) = ttf_parser::Face::parse(font, 0) {
        for (n, x, y, size) in [("1", 1572.0, 618.0, 108.0), ("2", 1404.0, 662.0, 84.0), ("3", 1754.0, 688.0, 72.0)] {
            write(&mut c, &font, n, x, y, size, t, LINE, 3.0);
        }
    }
    c.image(0)
}

// ---- letters ----

struct Outline(Pen);

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.start((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line((x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad((a, b), (x, y));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic((a, b), (c, d), (x, y));
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// One letter with its foot at 0, 0, one unit high, and how wide it is.
fn letter(font: &ttf_parser::Face, ch: char, size: f32, t: Turn) -> Option<(Path, f32)> {
    let glyph = font.glyph_index(ch)?;
    let k = size / font.units_per_em() as f32;
    let mut o = Outline(Pen::new(t.then(Turn::scale(k, -k))));
    font.outline_glyph(glyph, &mut o);
    Some((o.0.done(), font.glyph_hor_advance(glyph).unwrap_or(0) as f32 * k))
}

/// Letters in a row, `x` in their middle.
#[allow(clippy::too_many_arguments)]
fn write(c: &mut Canvas, font: &ttf_parser::Face, s: &str, x: f32, y: f32, size: f32, t: Turn, ink: Ink, fat: f32) {
    let wide = |ch| letter(font, ch, size, Turn::NONE).map_or(0.0, |l| l.1);
    let mut at = x - s.chars().map(wide).sum::<f32>() / 2.0;
    for ch in s.chars() {
        let Some((p, w)) = letter(font, ch, size, t.moved(at, y)) else { continue };
        c.fill(&p, ink);
        if fat > 0.0 {
            c.stroke(&closed(&p), fat * t.size(), ink);
        }
        at += w;
    }
}

/// How wide each letter is, in parts of the size: Latin, Greek, Cyrillic.
/// What the font does not have is not wider than 1.
pub fn advances(font: &[u8]) -> Vec<f32> {
    let Ok(f) = ttf_parser::Face::parse(font, 0) else { return Vec::new() };
    let one = |c: u32| {
        let g = char::from_u32(c).filter(|c| !c.is_control()).and_then(|c| f.glyph_index(c))?;
        Some(f.glyph_hor_advance(g)? as f32 / f.units_per_em() as f32)
    };
    (0..0x530).map(|c| if c == 0xad { 0.0 } else { one(c).unwrap_or(1.0) }).collect()
}

/// Between the letters of the logo, between its words, and at both ends.
const LOGO_GAPS: (f32, f32, f32, f32) = (3.0, 26.0, 24.0, 22.0);
const LOGO_SIZE: f32 = 100.0;

/// How many pixels wide `logo` is.
pub fn logo_wide(font: &[u8], name: &str, d: f32) -> Option<usize> {
    let font = ttf_parser::Face::parse(font, 0).ok()?;
    let (gap, space, from, to) = LOGO_GAPS;
    let mut x = from;
    for ch in name.chars() {
        x += if ch == ' ' { space } else { letter(&font, ch, LOGO_SIZE, Turn::NONE)?.1 + gap };
    }
    Some(((x + to) * d) as usize)
}

/// The name of the game in dancing letters: the first word yellow, the
/// others white. `None` if the font has not all of them.
pub fn logo(font: &[u8], name: &str, d: f32) -> Option<Image> {
    let wide = logo_wide(font, name, d)?;
    let font = ttf_parser::Face::parse(font, 0).ok()?;
    const SIZE: f32 = LOGO_SIZE;
    let (gap, space, from, _) = LOGO_GAPS;
    let hop = [0.0, -5.0, 4.0, -3.0, 5.0, 0.0, 3.0, -4.0, 4.0, -2.0, 5.0, -3.0];
    let lean = [-4.0, 3.0, -3.0, 4.0, -2.0, 0.0, 3.0, -4.0, 3.0, -3.0, 3.0, -4.0];
    let mut all = Vec::new();
    let (mut x, mut first) = (from, true);
    for (n, ch) in name.chars().enumerate() {
        if ch == ' ' {
            (x, first) = (x + space, false);
            continue;
        }
        let w = letter(&font, ch, SIZE, Turn::NONE)?.1;
        let t = Turn::scale(d, d).moved(x, 104.0 + hop[n % 12]).turned(lean[n % 12], (w / 2.0, -30.0));
        all.push((letter(&font, ch, SIZE, t)?.0, letter(&font, ch, SIZE, t.moved(0.0, 7.0))?.0, first));
        x += w + gap;
    }
    let mut c = Canvas::new(wide, (LOGO_H * d) as usize);
    for (p, low, _) in &all {
        c.stroke(&closed(low), 26.0 * d, LINE);
        c.stroke(&closed(p), 24.0 * d, LINE);
        c.fill(low, LINE);
    }
    for (p, _, first) in &all {
        let ink = Ink::Is(if *first { YELLOW } else { WHITE });
        c.fill(p, ink);
        c.stroke(&closed(p), 2.0 * d, ink);
    }
    Some(c.image(0))
}

pub const LOGO_H: f32 = 150.0;

// ---- signs ----

/// White signs, to be tinted like text: what the toolkit has none for. With
/// each path the thickness of its line; 0: it is filled.
const SIGNS: [(&str, &[(&str, f32)]); 18] = [
    ("hammer", &[("M8 12H42L52 20V28H42V60H30V28H8Z", 0.0)]),
    (
        "door",
        &[("M12 4H44V18H36V12H20V52H36V46H44V60H12Z", 0.0), ("M30 32H58M48 21L59 32L48 43", 7.0)],
    ),
    ("play", &[("M14 6L56 32L14 58Z", 0.0)]),
    ("shield", &[("M32 3L57 11V29C57 45 47 55 32 61C17 55 7 45 7 29V11Z", 0.0)]),
    (
        "people",
        &[
            ("M33 18A11 11 0 1 1 11 18A11 11 0 1 1 33 18ZM2 56C2 40 10 32 22 32C34 32 42 40 42 56Z", 0.0),
            ("M55 20A9 9 0 1 1 37 20A9 9 0 1 1 55 20ZM47 56H62C62 41 56 34 46 34C44 34 42 34 41 35C45 40 47 47 47 56Z", 0.0),
        ],
    ),
    ("feather", &[("M58 4C34 4 16 18 14 40L4 58L10 61L19 45C43 45 57 27 58 4Z", 0.0)]),
    ("anvil", &[("M4 16H18V12H60V24C50 24 44 29 42 36L50 46V54H18V46L26 36C14 36 6 28 4 16Z", 0.0)]),
    ("book", &[("M4 10C14 6 24 7 30 12V56C24 51 14 50 4 54ZM60 10C50 6 40 7 34 12V56C40 51 50 50 60 54Z", 0.0)]),
    ("film", &[("M4 12H60V52H4ZM10 18V24H16V18ZM10 29V35H16V29ZM10 40V46H16V40ZM48 18V24H54V18ZM48 29V35H54V29ZM48 40V46H54V40ZM26 22V42L42 32Z", 0.0)]),
    ("disk", &[("M8 6H48L58 16V58H8ZM20 6V22H42V6ZM18 34V52H48V34Z", 0.0)]),
    ("crown", &[("M4 16L18 28L32 8L46 28L60 16L54 54H10Z", 0.0)]),
    ("folder", &[("M4 12H24L30 20H60V54H4Z", 0.0)]),
    ("map", &[("M4 14L22 8L42 14L60 8V50L42 56L22 50L4 56ZM20 14V46L24 47V15ZM40 18V50L44 49V17Z", 0.0)]),
    ("heart", &[("M32 58C12 44 4 32 4 21C4 6 24 3 32 17C40 3 60 6 60 21C60 32 52 44 32 58Z", 0.0)]),
    ("keys", &[("M8 14H56C60 14 62 16 62 20V44C62 48 60 50 56 50H8C4 50 2 48 2 44V20C2 16 4 14 8 14ZM10 22V28H16V22ZM20 22V28H26V22ZM30 22V28H36V22ZM40 22V28H46V22ZM49 22V28H55V22ZM16 35V42H48V35Z", 0.0)]),
    ("cup", &[("M16 6H48V14H58C58 28 52 34 44 36C42 41 39 43 36 44V50H46V58H18V50H28V44C25 43 22 41 20 36C12 34 6 28 6 14H16ZM16 20H12C13 25 14 27 17 29ZM48 20C48 24 48 26 47 29C50 27 51 25 52 20Z", 0.0)]),
    ("dots", &[("M20 32A7 7 0 1 1 6 32A7 7 0 1 1 20 32ZM39 32A7 7 0 1 1 25 32A7 7 0 1 1 39 32ZM58 32A7 7 0 1 1 44 32A7 7 0 1 1 58 32Z", 0.0)]),
    ("net", &[("M22 4H42V20H22ZM4 44H24V60H4ZM40 44H60V60H40Z", 0.0), ("M32 20V32M14 44V32H50V44", 5.0)]),
];

fn signs(d: f32) -> Pictures {
    let n = (44.0 * d).ceil();
    let t = Turn::scale(n / 64.0, n / 64.0);
    let one = |(name, parts): &(&str, &[(&str, f32)])| {
        let mut c = Canvas::new(n as usize, n as usize);
        for (p, wide) in *parts {
            let p = path(p, t);
            let cover = if *wide > 0.0 { c.along(&p, wide * t.size()) } else { c.inside(&p, true) };
            c.paint(&cover, Ink::Is(WHITE));
        }
        (format!("toy.sign.{name}"), c.image(0))
    };
    SIGNS.iter().map(one).collect()
}

// ---- settlers ----

/// Head and shoulders, to look out of a card.
pub const BUST: (f32, f32) = (176.0, 146.0);
/// A whole settler, as it stands on a toy.
pub const WHOLE: (f32, f32) = (180.0, 226.0);
/// How large units of the drawing are in these two.
const BUST_K: f32 = 0.70;
const WHOLE_K: f32 = 0.70;
/// And in the large picture next to a story.
pub const LARGE: (f32, f32) = (390.0, 489.0);
const LARGE_K: f32 = 1.5;

/// A settler in its own movement. Frame 0 is how it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Hands on the hips; 1: the eyes are shut.
    Stand,
    /// 0: hand up, 1: to the other side, 2: eyes shut.
    Wave,
    /// Both hands up, 1: a little lower.
    Cheer,
    /// Holds what belongs to it, 1: the eyes are shut.
    Hold,
    /// On an edge, the legs hanging; 1: the eyes are shut.
    Sit,
}

pub const ACTS: [(Act, &str, usize); 5] = [
    (Act::Sit, "sit", 2),
    (Act::Stand, "stand", 2), (Act::Wave, "wave", 3), (Act::Cheer, "cheer", 2), (Act::Hold, "hold", 2)];

fn figure(f: folk::Folk, act: Act, frame: usize) -> Figure {
    let mut g = match act {
        Act::Stand => Figure::new(f, Pose::Hips),
        Act::Sit => Figure { legs: Legs::Sit, ..Figure::new(f, Pose::Grip) },
        Act::Wave => Figure::new(f, Pose::Wave),
        Act::Cheer => Figure::new(f, Pose::Cheer),
        Act::Hold => Figure::armed(f),
    };
    g.grin = matches!(act, Act::Cheer | Act::Wave);
    match (act, frame) {
        (Act::Stand | Act::Hold | Act::Sit, 1) | (Act::Wave, 2) => g.eyes = Eyes::Shut,
        (Act::Wave, 1) => g.swing = 1.0,
        (Act::Cheer, 1) => (g.swing, g.eyes) = (1.0, Eyes::Happy),
        _ => {}
    }
    g
}

pub fn bust_name(folk: &str, blink: bool) -> String {
    format!("toy.bust.{folk}{}", if blink { ".1" } else { "" })
}

pub fn whole_name(folk: &str, act: &str, frame: usize) -> String {
    if frame == 0 { format!("toy.folk.{folk}.{act}") } else { format!("toy.folk.{folk}.{act}.{frame}") }
}

fn both(name: String, c: &Canvas, out: &mut Pictures) {
    let (own, rest) = c.images();
    out.push((format!("{name}.own"), own));
    out.push((name, rest));
}

fn bust(n: usize, blink: bool, d: f32) -> Pictures {
    let (f, name) = folk::FOLKS[n];
    let (w, h) = BUST;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let mut g = figure(f, Act::Stand, blink as usize);
    g.grin = n % 2 == 1;
    let k = BUST_K * d;
    folk::draw(&mut c, Turn::scale(k, k).moved(w / BUST_K / 2.0 - 120.0, 24.0), &g);
    let mut out = Vec::new();
    both(bust_name(name, blink), &c, &mut out);
    out
}

fn whole(n: usize, act: Act, frame: usize, walks: bool, d: f32) -> Pictures {
    let (f, name) = folk::FOLKS[n];
    let act_name = ACTS.iter().find(|a| a.0 == act).map_or("", |a| a.1);
    let (w, h) = WHOLE;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let mut g = figure(f, act, frame);
    if walks {
        g.legs = Legs::Walk;
    }
    if f == folk::Folk::Nubian && act == Act::Hold {
        g.item = Item::Cup;
    }
    let k = WHOLE_K * d;
    folk::draw(&mut c, Turn::scale(k, k).moved(8.0, 28.0), &g);
    let mut out = Vec::new();
    both(whole_name(name, act_name, frame), &c, &mut out);
    out
}

/// The builder who explains things, close enough to see the face.
pub const GUIDE: (f32, f32) = (150.0, 104.0);

fn guide(blink: bool, d: f32) -> Pictures {
    let (w, h) = GUIDE;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let mut g = Figure::new(folk::Folk::Builder, Pose::Wave);
    g.grin = true;
    if blink {
        g.eyes = Eyes::Shut;
    }
    const K: f32 = 0.8;
    folk::draw(&mut c, Turn::scale(K * d, K * d).moved(w / K / 2.0 - 128.0, -38.0), &g);
    vec![(format!("toy.guide{}", if blink { ".1" } else { "" }), c.image(0xffc419))]
}

/// In its own colour, for one place in one page: a single picture.
fn large(n: usize, d: f32) -> Pictures {
    let (f, name) = folk::FOLKS[n];
    let (w, h) = LARGE;
    let mut c = Canvas::new((w * d) as usize, (h * d) as usize);
    let k = LARGE_K * d;
    folk::draw(&mut c, Turn::scale(k, k).moved(10.0, 30.0), &figure(f, Act::Hold, 0));
    vec![(format!("toy.large.{name}"), c.image(crate::looks::dress(f)))]
}

/// Settlers who stand somewhere on the start page: folk, act, walking.
pub const CAST: [(folk::Folk, Act, bool); 8] = [
    (folk::Folk::Egypt, Act::Hold, true),
    (folk::Folk::Viking, Act::Hold, true),
    (folk::Folk::Roman, Act::Stand, true),
    (folk::Folk::Maya, Act::Wave, false),
    (folk::Folk::Nubian, Act::Hold, false),
    (folk::Folk::Asia, Act::Stand, false),
    (folk::Folk::Builder, Act::Cheer, false),
    (folk::Folk::Frisian, Act::Cheer, false),
];

type Job = Box<dyn Fn() -> Pictures + Send + Sync>;

/// All pictures, drawn on a few threads.
pub fn all(black: &'static [u8], d: f32) -> Pictures {
    let mut jobs: Vec<Job> = Vec::new();
    // the large ones first, so that no thread is alone with one at the end
    jobs.push(Box::new(move || vec![("toy.banners".into(), banners(black, d))]));
    jobs.push(Box::new(move || vec![("toy.table".into(), table(d))]));
    jobs.push(Box::new(move || vec![("toy.podium".into(), podium(black, d))]));
    for n in 0..folk::FOLKS.len() {
        // next to a story they are large anyway
        jobs.push(Box::new(move || large(n, d.min(1.34))));
    }
    // everybody behind the table, on its edge, or on a stone
    let people = (0..12).flat_map(|n| {
        let f = crate::looks::person(n);
        [(f, Act::Stand, false), (f, Act::Sit, false), (f, Act::Wave, false)]
    });
    let walkers = [(folk::Folk::Explorer, Act::Stand, false)];
    let mut done = Vec::new();
    for (f, act, walks) in CAST.into_iter().chain(people).chain(walkers) {
        if done.contains(&(f, act)) {
            continue;
        }
        done.push((f, act));
        let n = folk::FOLKS.iter().position(|x| x.0 == f).unwrap_or(0);
        let frames = ACTS.iter().find(|a| a.0 == act).map_or(1, |a| a.2);
        for frame in 0..frames {
            jobs.push(Box::new(move || whole(n, act, frame, walks, d)));
        }
    }
    for n in 0..folk::FOLKS.len() {
        for blink in [false, true] {
            jobs.push(Box::new(move || bust(n, blink, d)));
        }
    }
    for blink in [false, true] {
        jobs.push(Box::new(move || guide(blink, d)));
    }
    for b in BLOCKS {
        jobs.push(Box::new(move || {
            let name = |s: &str| format!("toy.{}{s}", b.name);
            let mut out: Pictures = ["", ".focus", ".chosen"].iter().zip(b.colors).map(|(s, c)| (name(s), block(&b, c, false, d))).collect();
            // a card has a coloured lip laid over its own
            out.push((name(".down"), block(&b, b.colors[1], b.name != "card", d)));
            out
        }));
    }
    jobs.push(Box::new(move || {
        let mut out = signs(d);
        out.push(("toy.toy".into(), toy(false, false, d)));
        out.push(("toy.toy.focus".into(), toy(true, false, d)));
        out.push(("toy.toy.down".into(), toy(true, true, d)));
        out.push(("toy.white".into(), white()));
        out.push(("toy.lip.left".into(), lip(false, d)));
        out.push(("toy.lip.right".into(), lip(true, d)));
        out.push(("toy.token".into(), token(d)));
        out.push(("toy.pebble".into(), pebble(d)));
        out.push(("toy.seat".into(), free_seat(d)));
        both("toy.wagon".into(), &wagon(d * 1.5), &mut out);
        for (name, body, lip) in [("done", GREEN, GREEN2), ("open", CREAM, 0xd3bf95), ("shut", INK, LIP)] {
            out.push((format!("toy.stone.{name}"), stone(body, lip, false, d)));
        }
        out.push(("toy.stone.focus".into(), stone(WHITE, WHITE2, true, d)));
        out.push(("toy.stone.chosen".into(), stone(YELLOW, YELLOW2, true, d)));
        let (own, rest) = small_flag(d);
        out.push(("toy.flag.own".into(), own));
        out.push(("toy.flag".into(), rest));
        out
    }));
    run(&jobs)
}

fn run(jobs: &[Job]) -> Pictures {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = Vec::new();
        while let Some(j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            out.extend(j());
        }
        out
    };
    std::thread::scope(|s| {
        let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut out = work();
        for t in others {
            out.extend(t.join().unwrap_or_default());
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_dark_outside_and_has_its_colours_inside() {
        let b = BLOCKS[1];
        let i = block(&b, b.colors[0], false, 1.0);
        let at = |x: u32, y: u32| {
            let n = ((y * i.w + x) * 4) as usize;
            [i.rgba[n], i.rgba[n + 1], i.rgba[n + 2], i.rgba[n + 3]]
        };
        let m = i.w / 2;
        // air, for what looks over the edge
        assert_eq!(at(m, 1)[3], 0);
        assert_eq!(at(m, AIR as u32 + 1), [0x1b, 0x12, 0x36, 255]);
        assert_eq!(at(m, m), [0x8c, 0xf0, 0x3c, 255]);
        assert_eq!(at(m, i.h - 10), [0x4f, 0x9a, 0x14, 255]);
        assert_eq!(at(0, 0)[3], 0);
    }

    #[test]
    fn every_line_of_a_sign_is_understood() {
        for (name, i) in signs(1.0) {
            let seen = i.rgba.chunks(4).filter(|p| p[3] > 128).count();
            assert!(seen > 200 && seen < 1700, "{name}: {seen} of {}", i.w * i.h);
        }
    }
}
