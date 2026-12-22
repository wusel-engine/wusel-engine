// SPDX-License-Identifier: GPL-3.0-or-later
//! The start page: scenery that rises from a book lying open.

use crate::{
    color::*,
    cut::{Dice, Path, Point, Sheet},
    drawings::Drawings,
};
use wusel_input::draw::Image;

/// In units; the scenery stands on its lower edge.
pub const SCENE: (f32, f32) = (1390.0, 600.0);
/// The open book: the far edge of the page is this much below the top, and
/// the near one this much above the lower edge.
pub const BOOK: (f32, f32) = (1510.0, 420.0);
/// The same for more on its pages.
pub const DEEP: f32 = 560.0;

/// The middle and the ground of the scenery.
const CX: f32 = SCENE.0 / 2.0;
const GROUND: f32 = 594.0;

fn hill(s: &mut Sheet, from: f32, to: f32, ys: &[f32], color: Rgb) {
    let n = ys.len() - 1;
    let p: Vec<Point> = ys.iter().enumerate().map(|(i, y)| (from + (to - from) * i as f32 / n as f32, *y)).collect();
    s.cut(&Path::ridge(&p, SCENE.1 + 20.0), color, 3);
}

/// Sky, mountains and three scenes in front: the ways of the world, a valley
/// of many peoples, and the contest.
pub fn scenery(d: &Drawings, k: f32) -> Image {
    let mut s = Sheet::new(SCENE.0, SCENE.1, k);
    // everything is told from the middle (x) and the ground (y)
    let (x0, x1) = (CX - 655.0, CX + 655.0);
    let y = |v: f32| GROUND - 655.0 + v;
    let mut dice = Dice::new(4);
    // the sky is one sheet with a scalloped top
    let bow = [(22.0, 661.0), (14.0, 340.0), (20.0, 292.0), (74.0, 288.0), (86.0, 224.0), (150.0, 232.0), (190.0, 136.0), (310.0, 154.0), (430.0, 84.0), (560.0, 126.0), (655.0, 76.0), (785.0, 124.0), (905.0, 84.0), (991.0, 160.0), (1105.0, 140.0), (1155.0, 234.0), (1221.0, 228.0), (1241.0, 292.0), (1295.0, 296.0), (1295.0, 344.0), (1288.0, 661.0)];
    let mut sky = format!("M{} {}L{} {}", x0 + bow[0].0, y(bow[0].1), x0 + bow[1].0, y(bow[1].1));
    for p in bow[2..20].chunks_exact(2) {
        sky += &format!("Q{} {} {} {}", x0 + p[0].0, y(p[0].1), x0 + p[1].0, y(p[1].1));
    }
    sky += &format!("L{} {}Z", x0 + bow[20].0, y(bow[20].1));
    s.cut(&Path::read(&sky).unwrap_or_default(), SEA[1], 4);
    s.cut(&Path::disc(CX, y(462.0), 172.0), SEA[2], 1);
    s.cut(&Path::disc(CX, y(462.0), 128.0), GOLD[0], 2);
    let cloud = |s: &mut Sheet, x: f32, at: f32, z: f32, c: Option<Rgb>| d.draw_in(s, "cloud", x, y(at), z, |own| c.unwrap_or(own));
    cloud(&mut s, x0 + 62.0, 400.0, 1.05, Some(SNOW[1]));
    cloud(&mut s, x1 - 72.0, 368.0, 1.1, Some(SNOW[1]));
    cloud(&mut s, CX + 236.0, 372.0, 0.62, Some(SEA[3]));
    d.draw(&mut s, "peak", x0 + 192.0, y(655.0), 1.0);
    d.draw(&mut s, "peak.rock", x0 + 372.0, y(655.0), 1.0);
    d.draw(&mut s, "peak.rock", x1 - 300.0, y(655.0), 1.05);
    d.draw(&mut s, "peak.dark", x1 - 166.0, y(655.0), 1.0);
    let at = |v: &[f32]| v.iter().map(|v| y(*v)).collect::<Vec<_>>();
    hill(&mut s, x0 + 20.0, x1 - 20.0, &at(&[500.0, 478.0, 508.0, 494.0, 520.0, 498.0, 486.0, 508.0, 476.0, 504.0]), WOOD);
    for i in 0..24 {
        let x = x0 + 50.0 + i as f32 * 52.5 + dice.between(-12.0, 12.0);
        let (foot, size) = (dice.between(504.0, 526.0), dice.between(0.9, 1.3));
        if (x - CX).abs() > 160.0 {
            d.draw(&mut s, "fir", x, y(foot), size);
        }
    }
    hill(&mut s, x0 + 12.0, x1 - 12.0, &at(&[556.0, 540.0, 564.0, 550.0, 536.0, 548.0, 562.0, 544.0, 552.0, 540.0]), GRASS[3]);
    // a road through the worlds
    d.draw(&mut s, "pagoda", x0 + 84.0, y(590.0), 1.28);
    d.draw(&mut s, "pyramid", x0 + 352.0, y(584.0), 1.2);
    d.draw(&mut s, "temple", x0 + 214.0, y(548.0), 1.05);
    hill(&mut s, x0 + 4.0, x0 + 470.0, &at(&[612.0, 598.0, 616.0, 602.0, 622.0, 640.0]), GRASS[2]);
    let road = "M180 663C140 640 290 634 268 616C240 598 150 608 162 590C172 574 212 578 206 556L222 556C236 584 190 584 190 594C200 604 302 598 312 620C318 644 232 642 256 663Z";
    s.cut(&Path::read(road).unwrap_or_default().map(|p| (x0 + p.0, y(p.1))), SAND, 1);
    d.draw(&mut s, "flag.red", x0 + 212.0, y(622.0), 1.25);
    d.draw(&mut s, "flag.gold", x0 + 306.0, y(634.0), 1.25);
    d.draw(&mut s, "oak", x0 + 40.0, y(650.0), 1.33);
    d.draw(&mut s, "palm", x0 + 410.0, y(652.0), 1.45);
    // many peoples in one valley
    d.draw(&mut s, "steps", CX - 152.0, y(592.0), 1.28);
    d.draw(&mut s, "hall", CX + 158.0, y(590.0), 1.28);
    d.draw(&mut s, "castle", CX + 2.0, y(598.0), 1.86);
    hill(&mut s, CX - 215.0, CX + 215.0, &at(&[624.0, 612.0, 628.0, 614.0, 626.0, 618.0]), GRASS[1]);
    d.draw(&mut s, "torii", CX - 122.0, y(646.0), 0.84);
    d.draw(&mut s, "thatch", CX + 124.0, y(644.0), 0.84);
    d.draw(&mut s, "longship", CX, y(648.0), 0.66);
    // two towers, one podium
    d.draw(&mut s, "tower", x1 - 396.0, y(628.0), 1.14);
    d.draw(&mut s, "flag.red", x1 - 396.0, y(446.0), 1.5);
    d.draw_back(&mut s, "tower", x1 - 84.0, y(628.0), 1.14, |c| if c == RED[0] { SEA[2] } else { c });
    d.draw(&mut s, "flag.gold", x1 - 84.0, y(446.0), 1.5);
    hill(&mut s, x1 - 470.0, x1 - 4.0, &at(&[640.0, 622.0, 612.0, 610.0, 612.0, 622.0, 612.0]), GRASS[2]);
    let (px, py, z) = (x1 - 240.0, y(650.0), 1.12);
    for (x, h, c) in [(-92.0, 50.0, STONE[1]), (30.0, 36.0, STONE[1]), (-31.0, 78.0, STONE[0])] {
        s.cut(&Path::rough(&[(px + x * z, py - h * z), (px + (x + 62.0) * z, py - h * z), (px + (x + 62.0) * z, py), (px + x * z, py)], 0.7, &mut dice), c, 2);
    }
    // numbers of a few straight cuts
    let figure = |s: &mut Sheet, p: &str, x: f32, base: f32, size: f32, c: Rgb| {
        s.cut(&Path::read(p).unwrap_or_default().at(px + x * z, py - base * z, size), c, 0);
    };
    figure(&mut s, "M-10 0L-10 -5L-4 -5L-4 -26L-10 -23L-10 -29L-1 -35L5 -35L5 -5L11 -5L11 0Z", 0.0, 24.0, 1.1, RED[0]);
    figure(&mut s, "M-11 0L-11 -6L2 -19C5 -23 4 -29 -1 -29C-5 -29 -6 -26 -6 -23L-12 -24C-12 -31 -7 -35 0 -35C11 -35 14 -24 8 -17L-1 -7L12 -7L12 0Z", -61.0, 12.0, 0.8, INK);
    figure(&mut s, "M-12 -9L-6 -10C-5 -4 5 -4 5 -10C5 -15 1 -16 -4 -15L-4 -20C1 -20 4 -21 4 -25C4 -30 -4 -30 -5 -26L-11 -27C-9 -37 10 -37 10 -26C10 -22 8 -19 5 -18C9 -17 12 -14 12 -10C12 3 -10 3 -12 -9Z", 61.0, 7.0, 0.66, INK);
    d.draw(&mut s, "cup", px, py - 78.0 * z, 1.1 * z);
    s.grain(0.035);
    s.image()
}

/// The book the scenery stands on, seen from the reader's side.
pub fn lying(d: &Drawings, high: f32, k: f32) -> Image {
    let mut s = Sheet::new(BOOK.0, high, k);
    let cx = BOOK.0 / 2.0;
    // half widths at the far and at the near edge
    let (far, near) = (655.0, 721.0);
    let (top, low) = (16.0, high - 58.0);
    let quad = |a: f32, y: f32, b: f32, z: f32| Path::poly(&[(cx - a, y), (cx + a, y), (cx + b, z), (cx - b, z)]);
    s.cut(&Path::poly(&[(cx - far - 30.0, top - 14.0), (cx + far + 30.0, top - 14.0), (cx + near + 26.0, low + 28.0), (cx + near + 26.0, low + 48.0), (cx - near - 26.0, low + 48.0), (cx - near - 26.0, low + 28.0)]), RED[2], 3);
    s.cut(&quad(far + 30.0, top - 14.0, near + 26.0, low + 28.0), RED[0], 0);
    for i in (1..=6).rev() {
        let i = i as f32;
        let p = quad(far + 10.0 + i * 0.6, top, near + i * 1.6, low + i * 3.6);
        s.cut(&p, if i as i32 % 2 == 1 { [0xd9, 0xca, 0xa9] } else { [0xf6, 0xec, 0xd4] }, 0);
        s.sides(&p, 0.8, [0x8a, 0x74, 0x4e], 0.4);
    }
    let mut page = vec![(cx - far - 10.0, top), (cx + far + 10.0, top), (cx + near, low)];
    // both pages bend into the fold
    for (a, b, c) in [((cx + near, low), (cx + 300.0, low - 14.0), (cx, low + 8.0)), ((cx, low + 8.0), (cx - 300.0, low - 14.0), (cx - near, low))] {
        for i in 1..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            page.push((u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1));
        }
    }
    let page = Path(vec![page]);
    let mut art = Sheet::new(BOOK.0, high, k);
    art.cut(&Path::rect(0.0, 0.0, BOOK.0, high), SEA[1], 0);
    // the shore, from the water up to the meadow the scenery stands on
    let mut dice = Dice::new(6);
    for (y, c) in [(150.0, SEA[2]), (128.0, SEA[3]), (108.0, SAND), (92.0, GRASS[3])] {
        let mut p: Vec<Point> = (0..=12).map(|i| (i as f32 * 128.0 - 10.0, y + dice.between(-8.0, 8.0))).collect();
        p.reverse();
        art.cut(&Path::ridge(&p, -10.0), c, 1);
    }
    for (x, y, z) in [(120.0, 338.0, 1.2), (860.0, 342.0, 1.3), (1130.0, 350.0, 1.2), (1350.0, 336.0, 1.3), (500.0, 346.0, 1.0)] {
        d.draw(&mut art, "wave", x, y - BOOK.1 + high, z);
    }
    let shade: fn(f32) -> (Rgb, f32) = |d| if d < 150.0 { ([11, 15, 20], 0.46 * (1.0 - d / 150.0).powi(3)) } else { ([0, 0, 0], 0.0) };
    art.shade(&Path::rect(cx - 150.0, 0.0, 300.0, high), |x, _| shade((x - cx).abs()));
    // the scenery throws its shadow on the page
    art.shade(&Path::rect(0.0, 0.0, BOOK.0, 70.0), |_, y| ([8, 14, 10], 0.4 * (1.0 - y / 70.0).max(0.0)));
    art.grain(0.04);
    art.keep(&page);
    s.put(&art, 0, 0);
    s.image()
}

/// A small drawing alone, for lines and buttons.
pub fn icon(d: &Drawings, name: &str, k: f32) -> Image {
    let mut s = Sheet::new(48.0, 48.0, k * 1.5);
    d.draw(&mut s, name, 0.0, 0.0, 1.0);
    s.image()
}

/// The flag of a campaign that is won.
pub fn flag(d: &Drawings, k: f32) -> Image {
    let mut s = Sheet::new(56.0, 76.0, k);
    d.draw(&mut s, "flag.gold", 10.0, 70.0, 1.35);
    s.image()
}

/// The number of a game on a small shield.
pub fn shield(k: f32, color: Rgb) -> Image {
    let mut s = Sheet::new(48.0, 52.0, k * 1.5);
    let p = Path::read("M5 4L43 4L43 32C43 40 34 45 24 48C14 45 5 40 5 32Z").unwrap_or_default();
    s.cut(&p, color, 1);
    s.image()
}

/// A dark disc, for a lock.
pub fn disc(k: f32) -> Image {
    let mut s = Sheet::new(64.0, 64.0, k);
    s.cut(&Path::disc(31.0, 31.0, 27.0), INK, 2);
    s.image()
}
