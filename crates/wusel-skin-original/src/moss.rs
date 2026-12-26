// SPDX-License-Identifier: GPL-3.0-or-later

//! The board of Settlers IV with a calm ground: its frame, and what light and shadow lie along it,
//! stay as they are, and inside of them the moss is that of [`calm`](crate::calm). All places are
//! pixels of the game's page of 800 by 600.

use crate::{
    art::{self, Cut},
    calm::{self, Calm, DUSK},
};
use wusel_input::draw::Image;

type Line = [(f32, f32)];

/// Where the board begins beside its frame: at the left …
const LEFT: [(f32, f32); 18] = [
    (130.0, 26.0), (100.0, 38.0), (72.0, 64.0), (52.0, 100.0), (42.0, 150.0), (40.0, 163.0), (52.0, 163.5), (62.0, 172.0), (65.0, 200.0),
    (63.0, 255.0), (57.0, 310.0), (45.0, 350.0), (36.0, 376.0), (38.0, 480.0), (38.0, 515.0), (52.0, 524.0), (72.0, 535.0), (76.0, 550.0),
];
/// … and at the right.
const RIGHT: [(f32, f32); 14] = [
    (670.0, 24.0), (685.0, 30.0), (730.0, 60.0), (755.0, 100.0), (766.0, 165.0), (752.0, 165.5), (737.0, 172.0), (735.0, 250.0), (737.0, 300.0),
    (745.0, 350.0), (760.0, 380.0), (762.0, 450.0), (757.0, 510.0), (738.0, 550.0),
];
const TOP: f32 = 24.0;
const LOW: f32 = 550.0;

/// Where the cartouche ends below, and the plate with the stones above, from the left end of each to
/// its middle: the other half is the same.
const TITLE: [(f32, f32); 11] = [
    (0.0, 24.0), (10.0, 26.0), (14.0, 44.0), (22.0, 54.0), (40.0, 62.0), (45.0, 74.0), (55.0, 83.0), (66.0, 87.0), (74.0, 97.0), (110.0, 98.0), (203.0, 98.0),
];
const PLATE: [(f32, f32); 9] = [
    (0.0, 68.0), (10.0, 60.0), (18.0, 45.0), (30.0, 30.0), (40.0, 22.0), (50.0, 20.0), (60.0, 28.0), (80.0, 14.0), (123.0, 10.0),
];

/// How far a place is from a line.
fn far(line: &Line, (x, y): (f32, f32)) -> f32 {
    let of = |p: &[(f32, f32)]| {
        let ((ax, ay), (bx, by)) = (p[0], p[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        (x - ax - t * dx).hypot(y - ay - t * dy)
    };
    line.windows(2).map(of).fold(f32::MAX, f32::min)
}

/// How far across the line is where it has gone so far on; both ends go on straight.
fn across(line: impl Iterator<Item = (f32, f32)>, on: f32) -> f32 {
    let mut last: Option<(f32, f32)> = None;
    for (at, a) in line {
        match last {
            _ if on > at => last = Some((at, a)),
            Some((from, b)) => return b + (a - b) * (on - from) / (at - from).max(1e-6),
            None => return a,
        }
    }
    last.map_or(0.0, |l| l.1)
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// The ends of the board, and what is repeated between them.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Left,
    Middle,
    Right,
}

/// How far inside the board this place is, from the frame above or below and from that at the side.
fn inside(part: Part, x: f32, y: f32) -> (f32, f32) {
    let side = |line: &Line, sign: f32| {
        let deep = sign * (x - across(line.iter().map(|p| (p.1, p.0)), y));
        if deep <= 0.0 { deep } else { far(line, (x, y)) }
    };
    let beside = match part {
        Part::Left => side(&LEFT, 1.0),
        Part::Middle => f32::MAX,
        Part::Right => side(&RIGHT, -1.0),
    };
    ((y - TOP).min(LOW - y), beside)
}

/// Moss for the board, so wide and as high as a page. `k`: pixels for one of the game.
pub fn field(moss: &Image, wide: u32, k: u32) -> Image {
    calm::ground(moss, (wide * k, 600 * k), Calm { endless: false, seen: 0.62, bright: 0.74 }, 5)
}

/// A piece of the board, cut out from `left` on, with that moss.
pub fn calmed(mut p: Image, part: Part, left: f32, field: &Image, k: u32) -> Image {
    let (w, one) = (p.w as usize, k as f32);
    for (n, c) in p.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n % w) as f32, (n / w) as f32);
        let (above, beside) = inside(part, left + (x + 0.5) / one, (y + 0.5) / one);
        let seen = ease((above.min(beside) - 5.0) / 25.0);
        if seen <= 0.0 {
            continue;
        }
        // darker towards the frame
        let near = |far: f32| (1.0 - far / 160.0).max(0.0).powi(2);
        let light = 1.0 - DUSK * (1.0 - (1.0 - near(above)) * (1.0 - near(beside)));
        let at = (n / w % field.h as usize * field.w as usize + (x + left * one) as usize % field.w as usize) * 4;
        for (c, f) in c.iter_mut().zip(&field.rgba[at..at + 3]) {
            *c = (f32::from(*c) * (1.0 - seen) + f32::from(*f) * light * seen) as u8;
        }
    }
    p
}

/// Somebody who stands before the board, without the moss around them: that is there where their page
/// is the same as the empty one. Their shadow and the light around them stay.
pub fn figure(mut page: Image, empty: &Image, k: u32) -> Image {
    if (page.w, page.h) != (empty.w, empty.h) {
        return page;
    }
    let other = |(a, b): (&[u8], &[u8])| (0..3).map(|c| a[c].abs_diff(b[c])).max().map_or(0.0, f32::from);
    let all = page.rgba.chunks_exact(4).zip(empty.rgba.chunks_exact(4)).map(other).collect();
    // (what is dark on both is no hole in somebody)
    let all = calm::soft(all, page.w as usize, 3 * k as usize);
    for (c, other) in page.rgba.chunks_exact_mut(4).zip(all) {
        c[3] = (f32::from(c[3]) * ease((other - 9.0) / 16.0)) as u8;
    }
    page
}

fn without(mut i: Image, line: &Line, below: bool, k: u32) -> Image {
    let (w, all) = (i.w as usize, i.w as f32 / k as f32);
    for (n, c) in i.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (((n % w) as f32 + 0.5) / k as f32, ((n / w) as f32 + 0.5) / k as f32);
        let x = x.min(all - x);
        if (y > across(line.iter().copied(), x)) == below {
            c[3] = (f32::from(c[3]) * (1.0 - ease((far(line, (x, y)) - 2.0) / 9.0))) as u8;
        }
    }
    i
}

/// The cartouche without the moss below it: that of the board is another one.
pub fn title(i: Image, k: u32) -> Image {
    without(i, &TITLE, true, k)
}

/// The plate with the stones without the moss above it.
pub fn plate(i: Image, k: u32) -> Image {
    without(i, &PLATE, false, k)
}

/// The same twice side by side.
pub fn twice(i: &Image) -> Image {
    let mut out = art::empty(2 * i.w, i.h);
    for x in [0, i.w as i32] {
        art::lay(&mut out, i, Cut(0, 0, i.w, i.h), (x, 0), art::Fade::NONE);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(w: u32, h: u32, v: u8) -> Image {
        Image { w, h, rgba: [v, v, v, 255].repeat((w * h) as usize) }
    }

    fn at(i: &Image, x: u32, y: u32) -> [u8; 4] {
        std::array::from_fn(|c| i.rgba[((y * i.w + x) * 4) as usize + c])
    }

    #[test]
    fn the_frame_stays_and_the_inside_is_calm() {
        for k in [1, 2] {
            let field = grey(648 * k, 600 * k, 60);
            let left = calmed(grey(290 * k, 600 * k, 200), Part::Left, 0.0, &field, k);
            let right = calmed(grey(240 * k, 600 * k, 200), Part::Right, 560.0, &field, k);
            // on the frame, outside of it, and beside where it turns
            for (i, x, y) in [(&left, 30, 300), (&left, 42, 166), (&left, 200, 20), (&left, 200, 560), (&right, 200, 300), (&right, 100, 10)] {
                assert_eq!(at(i, x * k, y * k), [200, 200, 200, 255], "{x} {y}");
            }
            for (i, x, y) in [(&left, 220, 300), (&right, 10, 300)] {
                assert!((57..=60).contains(&at(i, x * k, y * k)[0]), "{x} {y}: {:?}", at(i, x * k, y * k));
            }
            assert!(at(&left, 220 * k, 520 * k)[0] < 50 && at(&left, 220 * k, 520 * k)[0] > 40, "darker at the edge");
        }
    }

    #[test]
    fn the_ends_and_the_middle_are_as_light_where_they_meet() {
        let field = grey(648, 600, 100);
        let of = |part, left| calmed(grey(240, 600, 200), part, left, &field, 1);
        let (left, middle, right) = (of(Part::Left, 20.0), of(Part::Middle, 250.0), of(Part::Right, 560.0));
        for y in (0..600).step_by(9) {
            let m = i32::from(at(&middle, 5, y)[0]);
            assert!((i32::from(at(&left, 235, y)[0]) - m).abs() <= 1 && (i32::from(at(&right, 5, y)[0]) - m).abs() <= 1, "{y}");
        }
    }

    #[test]
    fn an_ornament_loses_its_moss_only() {
        let t = title(grey(406, 106, 90), 1);
        assert_eq!([at(&t, 5, 90)[3], at(&t, 400, 90)[3]], [0, 0]);
        assert_eq!([at(&t, 60, 60)[3], at(&t, 203, 60)[3], at(&t, 30, 5)[3]], [255; 3]);
        let p = plate(grey(246, 110, 90), 1);
        assert_eq!([at(&p, 5, 30)[3], at(&p, 240, 30)[3]], [0, 0]);
        assert_eq!([at(&p, 45, 60)[3], at(&p, 123, 50)[3], at(&p, 2, 100)[3]], [255; 3]);
    }

    #[test]
    fn somebody_stands_there_without_the_moss() {
        let empty = grey(60, 60, 90);
        let mut page = empty.clone();
        for (n, c) in page.rgba.chunks_exact_mut(4).enumerate() {
            // (and the moss is not painted twice in quite the same way)
            let there = (20..40).contains(&(n % 60)) && (20..40).contains(&(n / 60));
            c[0] = if there { 200 } else { 90 + (n % 5) as u8 };
        }
        let f = figure(page.clone(), &empty, 1);
        assert_eq!([at(&f, 30, 30), at(&f, 5, 30), at(&f, 30, 55)].map(|p| p[3]), [255, 0, 0]);
        assert_eq!(figure(page.clone(), &grey(6, 6, 90), 1), page);
    }

    #[test]
    fn side_by_side() {
        let i = twice(&Image { w: 2, h: 1, rgba: vec![1, 1, 1, 255, 2, 2, 2, 255] });
        assert_eq!((i.w, at(&i, 2, 0)[0], at(&i, 3, 0)[0]), (4, 1, 2));
    }
}
