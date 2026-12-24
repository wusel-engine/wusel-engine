// SPDX-License-Identifier: GPL-3.0-or-later
//! The last touch to what the toolkit has painted. Signs and boards are cut
//! to the length they need: both ends stay as they are, only what is between
//! them gets shorter. And the settlers work: an arrangement only says where
//! one is, with the picture that has all steps of his movement; here the step
//! for this moment is chosen, and how far he has walked.

use crate::pieces::{Piece, piece};
use std::{collections::HashMap, sync::OnceLock};
use wusel_ui::{
    draw::{Cmd, List, Pic},
    geom::Rect,
    node::id,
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

fn works() -> &'static HashMap<Pic, Work> {
    static ALL: OnceLock<HashMap<Pic, Work>> = OnceLock::new();
    ALL.get_or_init(|| {
        let name = |n: &str| id(&format!("oak.{n}"));
        let moves = MOVES.iter().filter_map(|m| Some((name(m.0), Work::Move(piece(m.0)?, m))));
        let frames = FRAMES.iter().filter_map(|b| Some((name(b), Work::Frame(piece(b)?))));
        moves.chain(frames).chain(BOARDS.iter().filter_map(|b| Some((name(b), Work::Cut(piece(b)?))))).collect()
    })
}

/// The toolkit hangs the lantern to the right of what has the focus. On a page
/// it has a better place: at the frame of the board, as high as that is, or
/// below the beam. There it covers no words.
fn hang(list: &mut List) {
    let [frame, beam, lantern, glow] = ["oak.frame", "oak.beam", "oak.lantern", "oak.glow"].map(id);
    let pictures = |what: Pic| list.cmds.iter().filter_map(move |c| if let Cmd::Picture { pic, at, radius, .. } = c && *pic == what { Some((*at, *radius)) } else { None });
    let frames: Vec<(Rect, f32)> = pictures(frame).collect();
    let Some(light) = pictures(lantern).next() else { return };
    let (l, c) = (light.0, light.0.center());
    let holds = |r: &Rect| (r.x..r.right()).contains(&c.0) && (r.y..r.bottom()).contains(&c.1);
    let to = if let Some((f, r)) = frames.iter().rev().find(|f| holds(&f.0)) {
        (f.right() - TIMBER * r / UNITS, c.1)
    } else if let Some((b, _)) = pictures(beam).find(|b| holds(&b.0) && !frames.is_empty()) {
        (c.0 - l.w * 0.4, b.bottom() + l.h * 0.36)
    } else {
        return;
    };
    for c in &mut list.cmds {
        if let Cmd::Picture { pic, at, .. } = c && (*pic == lantern || *pic == glow) {
            let (w, h) = (at.w * SMALLER, at.h * SMALLER);
            *at = Rect::new(to.0 - w / 2.0, to.1 - h / 2.0, w, h);
        }
    }
}

/// From the outer edge of a frame to the middle of its timber.
const TIMBER: f32 = 36.0;
/// The lantern on a page, compared to the one on the start page.
const SMALLER: f32 = 0.84;

/// The answer: seconds until something changes.
pub fn go_on(list: &mut List, now: f64, calm: bool) -> f64 {
    hang(list);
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
    let (u, v) = (ends[0] / w, 1.0 - ends[1] / w);
    [
        (Rect { w: l, ..at }, Rect::new(0.0, 0.0, u, 1.0)),
        (Rect { x: at.x + l, w: at.w - l - r, ..at }, Rect::new(u, 0.0, v - u, 1.0)),
        (Rect { x: at.x + at.w - r, w: r, ..at }, Rect::new(v, 0.0, 1.0 - v, 1.0)),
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
                    assert!((all[n].0.right() - all[n + 1].0.x).abs() < 0.01 && (all[n].1.right() - all[n + 1].1.x).abs() < 1e-5, "{name} {w}");
                }
            }
        }
    }

    #[test]
    fn the_lantern_hangs_at_the_frame() {
        let mut l = List::default();
        l.picture(id("oak.frame"), Rect::new(100.0, 100.0, 800.0, 600.0), UNITS, [255; 4]);
        l.picture(id("oak.lantern"), Rect::new(400.0, 300.0, 100.0, 120.0), 0.0, [255; 4]);
        hang(&mut l);
        let Cmd::Picture { at, .. } = &l.cmds[1] else { panic!() };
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
