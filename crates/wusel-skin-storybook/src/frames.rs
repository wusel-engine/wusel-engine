// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything that is stretched: slips of paper, index tabs, the leaves of
//! the book. The numbers here and in `storybook.theme` belong together
//! (`edge`, `shadow`); [`EDGES`] says what the theme has to know.

use crate::{
    color::*,
    cut::{Dice, Path, Point, Sheet},
};
use wusel_input::draw::Image;

/// How far the picture of a slip reaches around it, and how much of the slip
/// is not stretched.
pub const SLIP_OUT: f32 = 26.0;
const SLIP_IN: f32 = 14.0;
/// The same of a leaf: the cover of the book lies outside.
pub const LEAF_OUT: f32 = 84.0;
const LEAF_IN: f32 = 130.0;
/// Of a loose leaf.
pub const LOOSE_OUT: f32 = 60.0;

/// Plate, `edge` and `shadow` in units, for the theme.
pub const EDGES: [(&str, f32, f32); 19] = [
    ("panel", LEAF_OUT + LEAF_IN, LEAF_OUT),
    ("bar", LEAF_OUT + LEAF_IN, LEAF_OUT),
    ("sheet", LOOSE_OUT + 30.0, LOOSE_OUT),
    ("button", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("main", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("quiet", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("tab", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("key", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("bubble", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("card", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("row", SLIP_OUT + SLIP_IN, SLIP_OUT),
    ("field", 20.0, 0.0),
    ("strip", 20.0, 0.0),
    ("page", 20.0, 0.0),
    ("groove", 20.0, 0.0),
    ("level", 20.0, 0.0),
    ("rail", 20.0, 0.0),
    ("grip", 20.0, 0.0),
    ("knob", 20.0, 6.0),
];

/// The areas of the menu have their own colour of paper.
pub const AREAS: [(&str, Rgb); 6] = [("sea", SEA[1]), ("leaf", LEAF), ("red", [0x7d, 0x24, 0x20]), ("plum", PLUM[0]), ("slate", SLATE), ("teal", [0x1f, 0x5c, 0x62])];

fn slip_sheet(k: f32) -> Sheet {
    Sheet::new(120.0 + 2.0 * SLIP_OUT, 72.0 + 2.0 * SLIP_OUT, k).with_origin(SLIP_OUT, SLIP_OUT)
}

/// The corners of a slip, moved by `m` to the outside, cut by hand.
fn corners(m: f32, j: f32, dice: &mut Dice) -> Path {
    Path::rough(&[(-m, -m), (120.0 + m, -m), (120.0 + m, 72.0 + m), (-m, 72.0 + m)], j, dice)
}

fn slip(k: f32, seed: u32, color: Rgb, depth: usize, j: f32) -> Image {
    let mut s = slip_sheet(k);
    s.cut(&corners(-0.5, j, &mut Dice::new(seed)), color, depth);
    s.image()
}

/// Gold on white, lifted: here is somebody. `inside`: for what stands in a
/// window that would cut off what lies outside.
fn gold(k: f32, seed: u32, color: Rgb, depth: usize, inside: bool) -> Image {
    let mut s = slip_sheet(k);
    let mut dice = Dice::new(seed);
    let (white, gold) = if inside { (-0.8, -5.5) } else { (7.0, 0.0) };
    let j = if inside { 0.7 } else { 1.3 };
    s.cut(&corners(white, j, &mut dice), WHITE, depth);
    s.cut(&corners(gold, j * 0.8, &mut dice), color, 0);
    s.image()
}

/// An index tab: narrower at the top.
fn tab(k: f32, seed: u32, color: Rgb) -> Image {
    let mut s = Sheet::new(120.0, 72.0, k);
    let mut dice = Dice::new(seed);
    let p = Path::rough(&[(11.0, 5.0), (108.0, 5.0), (115.0, 76.0), (3.0, 76.0)], 1.2, &mut dice);
    s.cut(&p, color, 2);
    // it goes down behind the page
    s.shade(&Path::rect(0.0, 50.0, 120.0, 22.0), |_, y| ([10, 14, 18], ((y - 50.0) / 22.0).powi(2) * 0.22));
    s.image()
}

/// Paper that lies deeper than what is around it.
fn inlay(k: f32, color: Rgb) -> Image {
    let mut s = Sheet::new(120.0, 72.0, k);
    let mut dice = Dice::new(8);
    let p = Path::rough(&[(1.0, 1.0), (119.0, 1.0), (119.0, 71.0), (1.0, 71.0)], 0.8, &mut dice);
    s.cut(&p, color, 0);
    s.shade(&p, |x, y| ([40, 30, 16], (0.30 - y * 0.05).max(0.0) + (0.22 - x * 0.05).max(0.0)));
    s.image()
}

/// A white mount for pictures: they lie under it.
fn mount(k: f32) -> Image {
    let mut s = Sheet::new(120.0, 72.0, k);
    let mut dice = Dice::new(31);
    let mut around = |m: f32, j: f32| Path::rough(&[(m, m), (60.0, m - 0.6), (120.0 - m, m), (120.0 - m, 72.0 - m), (60.0, 72.6 - m), (m, 72.0 - m)], j, &mut dice);
    s.cut(&around(1.2, 1.0), CREAM, 1);
    let inner = around(7.0, 1.0);
    s.hole(&inner);
    // the mount is thick: its shadow lies on the picture
    s.wash(&inner, |x, y| ([8, 12, 18], (0.5 - (y - 7.0) * 0.09).max(0.0).max((0.42 - (x - 7.0) * 0.09).max(0.0))));
    s.image()
}

fn knob(k: f32) -> Image {
    let mut s = Sheet::new(50.0, 50.0, k);
    s.cut(&Path::disc(25.0, 25.0, 18.0), CREAM, 1);
    s.cut(&Path::disc(25.0, 25.0, 18.0).stroke(2.2, true), INK, 0);
    s.image()
}

/// The page of a spread or of its own.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Both,
}

/// Size a leaf is drawn at; the middle of it is stretched.
const SIZE: f32 = 440.0;

/// Points of a flat bow from `a` to `b`, `by` higher in the middle.
fn bow(a: Point, b: Point, by: f32) -> Vec<Point> {
    let at = |i: i32| {
        let t = i as f32 / 24.0;
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t - by * 4.0 * t * (1.0 - t))
    };
    (0..=24).map(at).collect()
}

/// Cover, the block of pages below, and how the page bends into the fold.
/// `paper`: its colour, else there is a hole to see another picture through.
fn leaf(k: f32, side: Side, paper: Option<Rgb>) -> Image {
    let mut s = Sheet::new(SIZE + 2.0 * LEAF_OUT, SIZE + 2.0 * LEAF_OUT, k).with_origin(LEAF_OUT, LEAF_OUT);
    let (left, right) = (side != Side::Right, side != Side::Left);
    // on the side of the fold everything goes on in the other picture
    let far = 400.0;
    let (x0, x1) = (if left { -26.0 } else { -far }, if right { SIZE + 26.0 } else { SIZE + far });
    let cover = Path::round(x0, -18.0, x1 - x0, SIZE + 42.0, 16.0);
    s.cut(&cover, RED[0], 4);
    // cloth: threads across
    let mut dice = Dice::new(12);
    let threads: Vec<f32> = (0..256).map(|_| dice.roll()).collect();
    s.shade(&cover, |x, y| {
        let t = threads[(y * 1.6) as i32 as usize & 255] * 0.6 + threads[(x * 0.35 + y * 7.0) as i32 as usize & 255] * 0.4;
        ([30, 6, 6], t * 0.2)
    });
    s.wash(&Path::round(x0 + 7.0, -11.0, x1 - x0 - 14.0, SIZE + 28.0, 11.0).stroke(2.0, true), |_, _| ([0, 0, 0], 0.18));
    for i in (1..=5).rev() {
        let t = i as f32 * 2.6;
        let (a, b) = (if left { -t } else { -far }, if right { SIZE + t } else { SIZE + far });
        let sheet = Path::poly(&[(a, 7.0 + i as f32), (b, 7.0 + i as f32), (b, SIZE + t * 0.8), (a, SIZE + t * 0.8)]);
        s.cut(&sheet, if i % 2 == 1 { [0xd9, 0xca, 0xa9] } else { [0xf3, 0xe8, 0xce] }, 0);
        s.sides(&sheet, 0.8, [0x8a, 0x74, 0x4e], 0.35);
    }
    let fold = 4.0;
    let (l, r) = if side == Side::Both { (SIZE, SIZE) } else if left { (SIZE, SIZE + fold) } else { (SIZE + fold, SIZE) };
    let mut line = bow((0.0, 6.0), (SIZE, 6.0), 6.0);
    line.extend(bow((SIZE, r), (0.0, l), 6.0));
    let page = Path(vec![line]);
    match paper {
        Some(c) => s.cut(&page, c, 0),
        None => s.hole(&page),
    }
    // its shadow at the edge, then light, then the dark of the fold; very
    // little light, because pictures are laid over each other as light is
    s.wash(&page, |x, _| {
        let outer = |d: f32| ([0x3c, 0x2a, 0x12], (0.18 * (1.0 - d / 40.0)).max(0.0));
        let inner = |d: f32| match d {
            d if d < 29.0 => ([0x1b, 0x12, 0x08], 0.2 + 0.45 * (1.0 - d / 29.0).powf(1.4)),
            d if d < 81.0 => ([0x1b, 0x12, 0x08], 0.2 * (81.0 - d) / 52.0),
            d if d < 320.0 => ([255, 255, 255], 0.013 * ((d - 81.0) / 50.0).min(1.0) * ((320.0 - d) / 190.0).min(1.0)),
            _ => ([0, 0, 0], 0.0),
        };
        match side {
            Side::Both => outer(x.min(SIZE - x)),
            Side::Left if x < 40.0 => outer(x),
            Side::Left => inner(SIZE - x),
            Side::Right if x > SIZE - 40.0 => outer(SIZE - x),
            Side::Right => inner(x),
        }
    });
    match side {
        Side::Left => s.hole(&Path::rect(SIZE, -200.0, 400.0, 900.0)),
        Side::Right => s.hole(&Path::rect(-400.0, -200.0, 400.0, 900.0)),
        Side::Both => {}
    }
    s.image()
}

/// A leaf that is not in the book.
fn loose(k: f32) -> Image {
    let mut s = Sheet::new(240.0 + 2.0 * LOOSE_OUT, 240.0 + 2.0 * LOOSE_OUT, k).with_origin(LOOSE_OUT, LOOSE_OUT);
    let mut dice = Dice::new(17);
    s.cut(&Path::rough(&[(-5.0, -4.0), (245.0, -5.0), (244.0, 245.0), (-4.0, 244.0)], 1.0, &mut dice), SLIP, 4);
    s.cut(&Path::rough(&[(0.0, 0.0), (240.0, 0.0), (240.0, 240.0), (0.0, 240.0)], 1.6, &mut dice), PAPER, 1);
    s.image()
}

/// Name and picture of everything that is stretched.
pub fn frames() -> Vec<(&'static str, fn(f32) -> Image)> {
    const ROW: Rgb = [0xff, 0xfd, 0xf5];
    const DOWN: Rgb = [0xe2, 0x9c, 0x1e];
    vec![
        ("book.slip", |k| slip(k, 11, PAPER, 2, 1.7)),
        ("book.slip.focus", |k| gold(k, 14, GOLD[0], 3, false)),
        ("book.slip.down", |k| gold(k, 14, DOWN, 1, false)),
        ("book.slip.chosen", |k| slip(k, 19, INK, 2, 1.5)),
        ("book.main", |k| slip(k, 23, INK, 3, 1.7)),
        ("book.tab", |k| slip(k, 27, SLIP, 0, 1.2)),
        ("book.tab.chosen", |k| slip(k, 29, INK, 1, 1.2)),
        ("book.card", |k| slip(k, 33, PAPER, 2, 1.2)),
        ("book.card.focus", |k| gold(k, 35, GOLD[0], 3, true)),
        ("book.card.chosen", |k| slip(k, 37, INK, 2, 1.2)),
        ("book.card.down", |k| gold(k, 35, DOWN, 1, true)),
        ("book.row", |k| slip(k, 41, ROW, 1, 0.9)),
        ("book.row.chosen", |k| slip(k, 43, INK, 1, 0.9)),
        ("book.pale", |k| slip(k, 45, PALE, 2, 1.5)),
        ("book.index", |k| tab(k, 47, SLIP)),
        ("book.index.chosen", |k| {
            let mut s = slip_sheet(k);
            let p = Path::rough(&[(4.0, -4.0), (116.0, -4.0), (120.0, 72.0), (0.0, 72.0)], 1.2, &mut Dice::new(49));
            s.cut(&p, INK, 2);
            s.image()
        }),
        ("book.index.sea", |k| tab(k, 51, AREAS[0].1)),
        ("book.index.leaf", |k| tab(k, 52, AREAS[1].1)),
        ("book.index.red", |k| tab(k, 53, AREAS[2].1)),
        ("book.index.plum", |k| tab(k, 54, AREAS[3].1)),
        ("book.index.slate", |k| tab(k, 55, AREAS[4].1)),
        ("book.index.teal", |k| tab(k, 56, AREAS[5].1)),
        ("book.inlay", |k| inlay(k, ROW)),
        ("book.mount", mount),
        ("book.knob", knob),
        ("book.leaf", |k| leaf(k, Side::Both, Some(PAPER))),
        ("book.leaf.dark", |k| leaf(k, Side::Both, None)),
        ("book.leaf.right", |k| leaf(k, Side::Right, None)),
        ("book.leaf.left", |k| leaf(k, Side::Left, None)),
        ("book.loose", loose),
    ]
}
