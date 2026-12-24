// SPDX-License-Identifier: GPL-3.0-or-later
//! The last touch to what the toolkit has painted. Signs and boards are cut
//! to the length they need: both ends stay as they are, only what is between
//! them gets shorter. And the settlers work: an arrangement only says where
//! one is, with the picture that has all steps of his movement; here the step
//! for this moment is chosen, and how far he has walked.

use crate::pieces::{self, Piece, piece};
use std::{collections::HashMap, sync::OnceLock};
use wusel_ui::{
    draw::{Cmd, Color, List, Pic, Shape, WHITE, mixed},
    geom::Rect,
    node::{Len, Node, id, space},
};

/// A movement: its picture, steps a second, how far he goes in a second (as
/// a part of his own width), and how many such widths his way is long.
const MOVES: [(&str, f32, f32, f32); 5] = [("carry", 12.0, -0.42, 26.0), ("fetch", 12.0, 0.42, 26.0), ("hammer", 10.0, 0.0, 0.0), ("gild", 5.0, 0.0, 0.0), ("saw", 10.0, 0.0, 0.0)];

/// Steps a second at most.
const OFTEN: f64 = 12.0;

/// Pictures that are cut to a length, all of the same height.
const BOARDS: [&str; 9] = ["sign-1", "sign-2", "sign-3", "sign-1-left", "sign-2-left", "sign-3-left", "painted-blue", "painted-green", "painted-red"];

/// Pictures of which only the four corners keep their size. The arrangement
/// gives them a radius of [`UNITS`], so that it is known how large a unit is.
const FRAMES: [&str; 1] = ["frame"];
pub const UNITS: f32 = 100.0;

enum Work {
    Frame(&'static Piece),
    Move(&'static Piece, &'static (&'static str, f32, f32, f32)),
    Cut(&'static Piece),
}

/// Everything of ours, and what light there is on it in the evening.
fn evenings() -> &'static HashMap<Pic, Color> {
    static ALL: OnceLock<HashMap<Pic, Color>> = OnceLock::new();
    ALL.get_or_init(|| {
        // it shines by itself
        let light = |n: &str| ["lantern", "glow", "name", "none"].contains(&n);
        pieces::all().iter().filter(|p| !light(p.name)).map(|p| (id(&pieces::picture(p.name)), evening(p.name))).collect()
    })
}

/// Boards that are read stand in the light of the lantern, beams and grass do
/// not.
pub fn evening(name: &str) -> Color {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').trim_end_matches("-left").trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
    match base {
        "sign" | "old" | "new" | "plank" | "card" | "sheet" | "wall" | "tip" | "tag" | "coin" | "block" | "field" | "groove" | "picture" => [238, 190, 164, 255],
        "painted" | "chosen" | "plank-chosen" | "card-chosen" | "shield-paint" | "shield-iron" | "trunk" | "gold" | "gilt" | "brass" | "knob-brass" | "switch-on" => [232, 200, 180, 255],
        "ground" => [112, 104, 116, 255],
        _ => [150, 122, 124, 255],
    }
}

/// The toolkit cuts a part out of the wood of a board. One that is longer than
/// its wood is stretched: there is no joint in it.
fn stretch(list: &mut List) {
    for c in &mut list.cmds {
        if let Cmd::Nine { pic, at, edge, scale, tile, .. } = c && tile.x && let Some(w) = long().get(pic) {
            tile.x = at.w - (edge.left + edge.right) * *scale <= (w - edge.left - edge.right) * *scale;
        }
    }
}

/// How wide the pictures are, in pixels.
fn long() -> &'static HashMap<Pic, f32> {
    static ALL: OnceLock<HashMap<Pic, f32>> = OnceLock::new();
    ALL.get_or_init(|| pieces::all().iter().map(|p| (id(&pieces::picture(p.name)), p.outer().0 * p.scale)).collect())
}

/// How late it is: every page has something invisible that the toolkit makes
/// darker in the evening. It is taken away here.
fn dusk(list: &mut List) -> f32 {
    let none = id("oak.none");
    let mut late = 0.0f32;
    list.cmds.retain(|c| {
        let Cmd::Nine { pic, tint, .. } = c else { return true };
        if *pic == none {
            late = late.max(1.0 - f32::from(tint[0]) / 255.0);
        }
        *pic != none
    });
    late
}

/// Something invisible that belongs on every page.
pub fn hour() -> Node {
    space().look("dusk").width(Len::Units(4.0)).height(Len::Units(4.0)).anchor(0.0, 0.0)
}

/// Over the running match in the evening.
const NIGHT: Color = [10, 10, 34, 108];

fn works() -> &'static HashMap<Pic, Work> {
    static ALL: OnceLock<HashMap<Pic, Work>> = OnceLock::new();
    ALL.get_or_init(|| {
        let name = |n: &str| id(&pieces::picture(n));
        let moves = MOVES.iter().filter_map(|m| Some((name(m.0), Work::Move(piece(m.0)?, m))));
        let frames = FRAMES.iter().filter_map(|b| Some((name(b), Work::Frame(piece(b)?))));
        moves.chain(frames).chain(BOARDS.iter().filter_map(|b| Some((name(b), Work::Cut(piece(b)?))))).collect()
    })
}

/// The toolkit hangs the lantern to the right of what has the focus. On a page
/// it has a better place: at the frame of the board, as high as that is, or
/// below the beam. There it covers no words.
fn hang(list: &mut List, late: f32) {
    let [frame, beam, lantern, glow] = ["oak.frame", "oak.beam", "oak.lantern", "oak.glow"].map(id);
    let pictures = |what: Pic| list.cmds.iter().filter_map(move |c| if let Cmd::Picture { pic, at, radius, .. } = c && *pic == what { Some((*at, *radius)) } else { None });
    let frames: Vec<(Rect, f32)> = pictures(frame).collect();
    let light = list.cmds.iter().find_map(|c| if let Cmd::Sprite { pic, at, .. } = c && *pic == lantern { Some(*at) } else { None });
    let Some(l) = light else { return };
    let c = l.center();
    let holds = |r: &Rect| (r.x..r.right()).contains(&c.0) && (r.y..r.bottom()).contains(&c.1);
    let to = if let Some((f, r)) = frames.iter().rev().find(|f| holds(&f.0)) {
        Some((f.right() - TIMBER * r / UNITS, c.1))
    } else {
        pictures(beam).find(|b| holds(&b.0) && !frames.is_empty()).map(|(b, _)| (c.0 - l.w * 0.4, b.bottom() + l.h * 0.36))
    };
    let (at_, k) = to.map_or((c, 1.0), |t| (t, SMALLER));
    for c in &mut list.cmds {
        if let Cmd::Sprite { pic, at, tint, .. } = c && (*pic == lantern || *pic == glow) {
            let mut k = k;
            if *pic == glow {
                // by day it is hardly seen
                k *= 0.8 + 0.5 * late;
                tint[3] = (f32::from(tint[3]) * (0.62 + 0.38 * late)) as u8;
            }
            let (w, h) = (at.w * k, at.h * k);
            *at = Rect::new(at_.0 - w / 2.0, at_.1 - h / 2.0, w, h);
        }
    }
}

/// From the outer edge of a frame to the middle of its timber.
const TIMBER: f32 = 36.0;
/// The lantern on a page, compared to the one on the start page.
const SMALLER: f32 = 0.84;

/// The answer: seconds until something changes.
pub fn go_on(list: &mut List, now: f64, calm: bool) -> f64 {
    stretch(list);
    let late = dusk(list);
    hang(list, late);
    if late > 0.0 {
        for c in &mut list.cmds {
            if let Cmd::Picture { pic, tint, .. } = c && let Some(e) = evenings().get(pic) {
                let e = mixed(WHITE, *e, late);
                (0..3).for_each(|n| tint[n] = (u16::from(tint[n]) * u16::from(e[n]) / 255) as u8);
            }
        }
        let night = [NIGHT[0], NIGHT[1], NIGHT[2], (f32::from(NIGHT[3]) * late) as u8];
        list.cmds.insert(0, Cmd::Shape(Shape { at: Rect::new(-64.0, -64.0, 16000.0, 16000.0), fill: night, fill2: night, ..Shape::default() }));
    }
    let (mut next, works) = (f64::INFINITY, works());
    let mut n = 0;
    while n < list.cmds.len() {
        let Cmd::Picture { pic, at, part, radius, tint } = &mut list.cmds[n] else {
            n += 1;
            continue;
        };
        n += 1;
        match works.get(pic) {
            None => {}
            Some(Work::Move(p, (_, often, speed, way))) => {
                let steps = p.steps.max(1);
                let t = if calm { 0.0 } else { now };
                let step = (t * f64::from(*often)) as usize % steps;
                *part = Rect::new(step as f32 / steps as f32, 0.0, 1.0 / steps as f32, 1.0);
                if *speed != 0.0 {
                    // there and gone, then he comes again
                    let gone = (t * f64::from(speed.abs())).rem_euclid(f64::from(*way)) as f32;
                    at.x += gone * at.w * speed.signum();
                }
                if !calm {
                    next = 1.0 / OFTEN;
                }
            }
            Some(Work::Frame(p)) => {
                let (pic, at, k, tint) = (*pic, *at, *radius / UNITS, *tint);
                let pieces = corners(p, at, k).into_iter().map(|(at, part)| Cmd::Picture { pic, at, part, radius: 0.0, tint });
                let before = list.cmds.len();
                list.cmds.splice(n - 1..n, pieces.collect::<Vec<_>>());
                n += list.cmds.len() - before;
            }
            Some(Work::Cut(p)) => {
                let (pic, at, radius, tint) = (*pic, *at, *radius, *tint);
                let pieces = cut(p, at).map(|(at, part)| Cmd::Picture { pic, at, part, radius, tint });
                list.cmds.splice(n - 1..n, pieces);
                n += 2;
            }
        }
    }
    next
}

/// The four corners of a frame, and what is between them; not its middle.
fn corners(p: &Piece, at: Rect, k: f32) -> Vec<(Rect, Rect)> {
    let (w, h) = p.outer();
    let along = |from: f32, long: f32, all: f32, a: f32, b: f32| {
        let (a, b) = (a + p.room, b + p.room);
        let (l, r) = ((a * k).round().min(long / 2.0), (b * k).round().min(long / 2.0));
        [(from, l, 0.0, a / all), (from + l, long - l - r, a / all, 1.0 - (a + b) / all), (from + long - r, r, 1.0 - b / all, b / all)]
    };
    let (xs, ys) = (along(at.x, at.w, w, p.edges[0], p.edges[2]), along(at.y, at.h, h, p.edges[1], p.edges[3]));
    let mut out = Vec::new();
    for (j, y) in ys.iter().enumerate() {
        for (_, x) in xs.iter().enumerate().filter(|(i, _)| (*i, j) != (1, 1)) {
            out.push((Rect::new(x.0, y.0, x.1, y.1), Rect::new(x.2, y.2, x.3, y.3)));
        }
    }
    out
}

/// Left end, middle and right end of a board: where, and which part of the
/// picture.
fn cut(p: &Piece, at: Rect) -> [(Rect, Rect); 3] {
    let (w, h) = p.outer();
    let k = at.h / h;
    let ends = [p.room + p.edges[0], p.room + p.edges[2]];
    // whole pixels: no gap and no line between them
    let l = (ends[0] * k).round().min(at.w / 2.0);
    let r = (ends[1] * k).round().min(at.w / 2.0);
    // of a short board only a part of the wood is seen, it is not pressed together
    let (from, to) = (ends[0] / w, 1.0 - ends[1] / w);
    let seen = ((at.w - l - r) / (k * w)).min(to - from);
    let u = from + (to - from - seen) * 0.35;
    let v = u + seen;
    [
        (Rect { w: l, ..at }, Rect::new(0.0, 0.0, from, 1.0)),
        (Rect { x: at.x + l, w: at.w - l - r, ..at }, Rect::new(u, 0.0, v - u, 1.0)),
        (Rect { x: at.x + at.w - r, w: r, ..at }, Rect::new(to, 0.0, 1.0 - to, 1.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_cut_without_gaps() {
        for name in BOARDS {
            let p = piece(name).unwrap_or_else(|| panic!("{name}"));
            for w in [150.0, 333.0, 700.0] {
                let at = Rect::new(10.0, 20.0, w, 97.0);
                let all = cut(p, at);
                assert_eq!((all[0].0.x, all[2].0.right()), (at.x, at.right()), "{name}");
                for n in 0..2 {
                    assert!((all[n].0.right() - all[n + 1].0.x).abs() < 0.01 && all[n].1.right() < all[n + 1].1.x + 1e-5, "{name} {w}");
                }
                // the wood of a short one keeps its size
                let k = (all[1].0.w / (all[1].1.w * p.outer().0)) / (97.0 / p.outer().1);
                assert!(k > 0.99, "{name} {w}: {k}");
            }
        }
    }

    #[test]
    fn the_lantern_hangs_at_the_frame() {
        let mut l = List::default();
        l.picture(id("oak.frame"), Rect::new(100.0, 100.0, 800.0, 600.0), UNITS, [255; 4]);
        l.cmds.push(Cmd::Sprite { pic: id("oak.lantern"), at: Rect::new(400.0, 300.0, 100.0, 120.0), part: Rect::new(0.0, 0.0, 1.0, 1.0), tint: WHITE, light: false, behind: None });
        hang(&mut l, 0.0);
        let Cmd::Sprite { at, .. } = &l.cmds[1] else { panic!() };
        assert_eq!(at.center(), (900.0 - TIMBER, 360.0));
    }

    #[test]
    fn a_frame_keeps_its_corners() {
        let p = piece("frame").unwrap();
        let all = corners(p, Rect::new(0.0, 0.0, 900.0, 700.0), 1.5);
        assert_eq!(all.len(), 8);
        let corner = ((p.edges[0] + p.room) * 1.5).round();
        assert_eq!((all[0].0.w, all[0].0.h), (corner, corner));
        assert_eq!((all[7].0.right(), all[7].0.bottom()), (900.0, 700.0));
        assert!((all[7].1.right() - 1.0).abs() < 1e-5 && (all[0].1.w - (p.edges[0] + p.room) / p.outer().0).abs() < 1e-5);
    }

    #[test]
    fn it_gets_dark() {
        let mut l = List::default();
        l.picture(id("oak.beam"), Rect::new(0.0, 0.0, 800.0, 100.0), 0.0, WHITE);
        let nine = |tint| Cmd::Nine { pic: id("oak.none"), at: Rect::default(), edge: Default::default(), scale: 1.0, tint, tile: Default::default() };
        l.cmds.push(nine(WHITE));
        go_on(&mut l, 0.0, true);
        assert!(matches!(l.cmds[..], [Cmd::Picture { tint: WHITE, .. }]));
        l.cmds.push(nine([0, 0, 0, 255]));
        go_on(&mut l, 0.0, true);
        assert!(matches!(l.cmds[..], [Cmd::Shape(_), Cmd::Picture { tint: [150, 122, 124, 255], .. }]), "{:?}", l.cmds);
    }

    #[test]
    fn settlers_rest_if_nothing_may_move() {
        let list = || {
            let mut l = List::default();
            l.picture(id("oak.carry"), Rect::new(500.0, 0.0, 100.0, 100.0), 0.0, [255; 4]);
            l
        };
        let (mut a, mut b, mut c) = (list(), list(), list());
        assert_eq!((go_on(&mut a, 3.0, true), go_on(&mut b, 9.0, true)), (f64::INFINITY, f64::INFINITY));
        assert!(go_on(&mut c, 3.0, false) < 0.1);
        let at = |l: &List| l.cmds.iter().find_map(|c| if let Cmd::Picture { at, .. } = c { Some(*at) } else { None });
        assert!(at(&a) == at(&b) && at(&a) != at(&c));
    }
}
