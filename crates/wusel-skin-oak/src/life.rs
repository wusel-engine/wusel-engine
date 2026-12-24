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

enum Work {
    Move(&'static Piece, &'static (&'static str, f32, f32, f32)),
    Cut(&'static Piece),
}

fn works() -> &'static HashMap<Pic, Work> {
    static ALL: OnceLock<HashMap<Pic, Work>> = OnceLock::new();
    ALL.get_or_init(|| {
        let name = |n: &str| id(&format!("oak.{n}"));
        let moves = MOVES.iter().filter_map(|m| Some((name(m.0), Work::Move(piece(m.0)?, m))));
        moves.chain(BOARDS.iter().filter_map(|b| Some((name(b), Work::Cut(piece(b)?))))).collect()
    })
}

/// The answer: seconds until something changes.
pub fn go_on(list: &mut List, now: f64, calm: bool) -> f64 {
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
