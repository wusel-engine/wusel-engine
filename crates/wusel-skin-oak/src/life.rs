// SPDX-License-Identifier: GPL-3.0-or-later
//! The last touch to what the toolkit has painted. Signs and boards are cut
//! to the length they need: both ends stay as they are, only what is between
//! them gets shorter. And the settlers work: an arrangement only says where
//! one is, with the picture that has all steps of his movement; here the step
//! for this moment is chosen, and how far he has walked.

use crate::pieces::{self, Piece, piece};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
use wusel_ui::{
    draw::{Cmd, Color, List, Pic, Shape, State, WHITE, mixed},
    geom::Rect,
    node::id,
    scene,
};

/// A movement: its picture, steps a second, how far he goes in a second (as
/// a part of his own width), and how many such widths his way is long.
const MOVES: [(&str, f32, f32, f32); 5] = [("carry", 12.0, -0.42, 26.0), ("fetch", 12.0, 0.42, 26.0), ("hammer", 10.0, 0.0, 0.0), ("gild", 5.0, 0.0, 0.0), ("saw", 10.0, 0.0, 0.0)];

/// Steps a second at most.
const OFTEN: f64 = 12.0;

/// Pictures that are cut to a length, all of the same height.
const BOARDS: [&str; 7] = ["sign-1", "sign-2", "sign-3", "sign-1-left", "painted-blue", "painted-green", "painted-red"];

/// Pictures of which only the four corners keep their size. The arrangement
/// gives them a radius of [`UNITS`], so that it is known how large a unit is.
const FRAMES: [&str; 1] = ["frame"];
pub const UNITS: f32 = 100.0;
/// A picture of nothing right before a frame in a low window, see [`grown`].
/// (The frame itself has to be on the page: what only `go_on` names is never
/// brought to the card.)
pub const LOW: &str = "oak.low";

enum Work {
    Frame(&'static Piece),
    Move(&'static Piece, &'static (&'static str, f32, f32, f32)),
    Cut(&'static Piece),
    Long(&'static Piece),
}

/// Everything of ours, and what light there is on it in the evening.
fn evenings() -> &'static HashMap<Pic, Color> {
    static ALL: OnceLock<HashMap<Pic, Color>> = OnceLock::new();
    ALL.get_or_init(|| {
        // it shines by itself
        let light = |n: &str| ["lantern", "glow", "name"].contains(&n);
        pieces::all().iter().filter(|p| !light(p.name)).map(|p| (id(&pieces::picture(p.name)), evening(p.name))).collect()
    })
}

/// Boards that are read stand in the light of the lantern, beams and grass do
/// not.
pub fn evening(name: &str) -> Color {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').trim_end_matches("-left").trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
    match base {
        "sign" | "old" | "new" | "plank" | "card" | "sheet" | "wall" | "tip" | "field" | "groove" | "picture" => [238, 190, 164, 255],
        "painted" | "chosen" | "plank-chosen" | "card-chosen" | "shield-paint" | "shield-iron" | "token-paint" | "token-rim" | "coin" | "trunk" | "gold" | "brass" | "knob-brass" => [232, 200, 180, 255],
        "ground" => [112, 104, 116, 255],
        _ => [150, 122, 124, 255],
    }
}

/// Wood that cannot be pressed is not half transparent: it is darker, and only
/// what is on it fades. `off`: how the toolkit fades it.
fn solid(list: &mut List, off: f32) {
    let faint = State { alpha: off, ..State::default() };
    if !list.cmds.contains(&Cmd::Push(faint)) {
        return;
    }
    let (mut within, mut out) = (Vec::new(), Vec::with_capacity(list.cmds.len() + 16));
    for mut c in std::mem::take(&mut list.cmds) {
        match &c {
            Cmd::Push(s) => within.push(*s == faint),
            Cmd::Pop => _ = within.pop(),
            _ => {}
        }
        let wood = match &mut c {
            Cmd::Nine { pic, tint, .. } if long().contains_key(pic) => Some(tint),
            Cmd::Picture { pic, tint, .. } if boards().contains(pic) => Some(tint),
            _ => None,
        };
        if let (Some(tint), Some(true)) = (wood, within.last()) {
            (0..3).for_each(|n| tint[n] = (u16::from(tint[n]) * u16::from(DULL[n]) / 255) as u8);
            out.extend([Cmd::Pop, c, Cmd::Push(faint)]);
        } else {
            out.push(c);
        }
    }
    list.cmds = out;
}

/// Wood that nobody can press.
const DULL: Color = [186, 180, 176, 255];

fn boards() -> &'static HashSet<Pic> {
    static ALL: OnceLock<HashSet<Pic>> = OnceLock::new();
    ALL.get_or_init(|| BOARDS.iter().map(|b| id(&pieces::picture(b))).collect())
}

/// The toolkit cuts a part out of the wood of a board. One that is longer than
/// its wood is stretched; of a shorter one comes the wood next to one of its
/// ends, and next to the other end it goes over into what belongs there: there
/// is no joint in any of them.
fn join(list: &mut List) {
    if !list.cmds.iter().any(|c| matches!(c, Cmd::Nine { tile, .. } if tile.x)) {
        return;
    }
    let mut out = Vec::with_capacity(list.cmds.len() * 3);
    for mut c in std::mem::take(&mut list.cmds) {
        let mut over = Vec::new();
        if let Cmd::Nine { pic, at, edge, scale, tint, tile } = &mut c
            && tile.x
            && let Some((w, h, clear)) = long().get(pic)
        {
            let k = scale.min(at.w / (edge.left + edge.right).max(1.0)).min(at.h / (edge.top + edge.bottom).max(1.0));
            let (a, b) = ((at.x + edge.left * k).round(), (at.right() - edge.right * k).round());
            let wood = (w - edge.left - edge.right) * k;
            tile.x = b - a <= wood;
            if tile.x {
                let left = tile.from.0 < 0.5;
                tile.from.0 = if left { 0.0 } else { 1.0 };
                let (t, u) = ((at.y + edge.top * k).round(), (at.bottom() - edge.bottom * k).round());
                // (only the wood: its shadow would be there twice)
                let (top, low) = ((at.y + clear.0 * k).round(), (at.bottom() - clear.1 * k).round());
                let rows = [
                    ((top, t), ((top - at.y) / k / h, edge.top / h)),
                    ((t, u), (edge.top / h, 1.0 - edge.bottom / h)),
                    ((u, low), (1.0 - edge.bottom / h, 1.0 - (at.bottom() - low) / k / h)),
                ];
                for (x, from, part) in overlay((a, b), wood, k * w, (edge.left / w, 1.0 - edge.right / w), left) {
                    for (y, v) in rows {
                        let (at, part_) = (Rect::new(x.0, y.0, x.1 - x.0, y.1 - y.0), Rect::new(from.0, v.0, from.1 - from.0, v.1 - v.0));
                        if !at.is_empty() {
                            over.push(Cmd::Picture { pic: *pic, at, part: part_, radius: 0.0, tint: thin(*tint, part) });
                        }
                    }
                }
            }
        }
        out.push(c);
        out.extend(over);
    }
    list.cmds = out;
}

fn thin(c: Color, part: f32) -> Color {
    [c[0], c[1], c[2], (f32::from(c[3]) * part) as u8]
}

/// How long the way is from one wood into the other, in units of the picture,
/// and in how many steps.
const OVER: f32 = 90.0;
const STEPS: usize = 7;

/// The wood `long` pixels long is seen from `a` to `b` only: what is laid over
/// its last part, so that it fits what follows. Where, which part of the
/// picture (`all` pixels wide, its wood is `of`), and how strong.
fn overlay((a, b): (f32, f32), long: f32, all: f32, of: (f32, f32), at_the_end: bool) -> Vec<((f32, f32), (f32, f32), f32)> {
    let way = (OVER * 1.5).min((b - a) * 0.6);
    if long - (b - a) < 2.0 || way < 8.0 {
        return Vec::new();
    }
    let x = |n: usize| (way * n as f32 / STEPS as f32).round();
    (0..STEPS)
        .map(|n| {
            // `n` counts from where it begins to be seen
            let (from, to, part) = (x(n), x(n + 1), (n as f32 + 0.6) / STEPS as f32);
            if at_the_end {
                ((b - way.round() + from, b - way.round() + to), (of.1 - (way.round() - from) / all, of.1 - (way.round() - to) / all), part)
            } else {
                ((a + way.round() - to, a + way.round() - from), (of.0 + (way.round() - to) / all, of.0 + (way.round() - from) / all), part)
            }
        })
        .filter(|s| s.0.1 > s.0.0)
        .collect()
}

/// How large the pictures are, in pixels, and how much above and below is not
/// wood.
fn long() -> &'static HashMap<Pic, (f32, f32, (f32, f32))> {
    static ALL: OnceLock<HashMap<Pic, (f32, f32, (f32, f32))>> = OnceLock::new();
    let sizes = |p: &Piece| (p.outer().0 * p.scale, p.outer().1 * p.scale, ((p.room + p.high - 0.5) * p.scale, (p.room + 1.5) * p.scale));
    ALL.get_or_init(|| pieces::all().iter().map(|p| (id(&pieces::picture(p.name)), sizes(p))).collect())
}

/// Mist over the running match behind the boards, by day and in the evening. (A
/// dark veil would leave all its contrasts: the land would not step back.)
const DAY: Color = [112, 134, 98, 164];
const NIGHT: Color = [22, 24, 46, 168];
/// So much more behind boards full of words: there the land is calm.
const CALM: u8 = 20;

fn works() -> &'static HashMap<Pic, Work> {
    static ALL: OnceLock<HashMap<Pic, Work>> = OnceLock::new();
    ALL.get_or_init(|| {
        let name = |n: &str| id(&pieces::picture(n));
        let moves = MOVES.iter().filter_map(|m| Some((name(m.0), Work::Move(piece(m.0)?, m))));
        let frames = FRAMES.iter().filter_map(|b| Some((name(b), Work::Frame(piece(b)?))));
        let long = pieces::all().iter().filter(|p| p.endless.is_some()).map(|p| (name(p.name), Work::Long(p)));
        moves.chain(frames).chain(long).chain(BOARDS.iter().filter_map(|b| Some((name(b), Work::Cut(piece(b)?))))).collect()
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
    // what lies over the page has a frame of its own
    let over = list.cmds.iter().rev().find_map(|c| if let Cmd::Nine { pic, at, scale, .. } = c && *pic == id("oak.sheet") && holds(at) { Some((*at, *scale)) } else { None });
    let to = if let Some((s, scale)) = over {
        let p = piece("sheet").map_or(0.0, |p| p.room * 2.0 * p.scale);
        Some((s.right() - p * scale, c.1))
    } else if let Some((f, r)) = frames.iter().rev().find(|f| holds(&f.0)) {
        Some((f.right() - TIMBER * r / UNITS, c.1))
    } else {
        pictures(beam).find(|b| holds(&b.0) && !frames.is_empty()).map(|(b, _)| (c.0 - l.w * 0.4, b.bottom() + l.h * 0.36))
    };
    // where there is no room at the right end: at the left one
    let covers = |f: &Rect| (f.x..f.right() - l.w * 0.2).contains(&c.0) && f.x > l.w * 0.5;
    let first = list.focus.map(|f| f.1).filter(|f| frames.is_empty() && covers(f)).map(|f| (f.x - l.w * 0.12, c.1));
    let (at_, k) = to.map_or((first.unwrap_or(c), 1.0), |t| (t, SMALLER));
    for c in &mut list.cmds {
        if let Cmd::Sprite { pic, at, tint, .. } = c && (*pic == lantern || *pic == glow) {
            let mut k = k;
            if *pic == glow {
                // by day it is hardly seen
                k *= 0.8 + 0.5 * late;
                tint[3] = (f32::from(tint[3]) * (0.3 + 0.5 * late)) as u8;
            }
            let (w, h) = (at.w * k, at.h * k);
            *at = Rect::new(at_.0 - w / 2.0, at_.1 - h / 2.0, w, h);
        }
    }
}

/// From the outer edge of a frame (with the room for its shadow) to where the
/// lantern hangs: beside its timber, so that it covers nothing of the board.
const TIMBER: f32 = 9.0;
/// The lantern on a page, compared to the one on the start page.
const SMALLER: f32 = 0.84;

/// Where there is little height the shadow around a frame lies outside of its
/// place: its timber begins where its place does.
fn grown(list: &mut List) {
    let (low, frame) = (id(LOW), id("oak.frame"));
    let Some(p) = piece("frame") else { return };
    let mut next = false;
    for c in &mut list.cmds {
        if let Cmd::Picture { pic, at, radius, .. } = c {
            if next && *pic == frame {
                let more = (p.room * *radius / UNITS).round();
                (at.y, at.h) = (at.y - more, at.h + 2.0 * more);
            }
            next = *pic == low;
        }
    }
    list.cmds.retain(|c| !matches!(c, Cmd::Picture { pic, .. } if *pic == low));
}

/// In the frame of the start page, between its beam and its shelf, the land lies
/// in the shade: the toys on the shelf stand out from trees and houses.
fn shade(list: &List, late: f32) -> Option<Shape> {
    let all = |name: &'static str| list.cmds.iter().filter_map(move |c| if let Cmd::Picture { pic, at, .. } = c { (*pic == id(name)).then_some(*at) } else { None });
    let (beam, shelf) = (all("oak.beam").next()?, all("oak.shelf").next()?);
    let posts = || all("oak.post").map(|at| at.center().0).filter(|x| (shelf.x..shelf.right()).contains(x));
    let (left, right) = (posts().reduce(f32::min)?, posts().reduce(f32::max)?);
    // (its sides end behind the posts, above and below behind the wood)
    let (top, bottom) = (beam.y + beam.h / 2.0, shelf.y + shelf.h / 2.0);
    let at = Rect::new(left, top, right - left, bottom - top);
    let dark = |a: f32| [16, 18, 8, (a * (1.0 - 0.5 * late)) as u8];
    Some(Shape { at, fill: dark(SHADE.0), fill2: dark(SHADE.1), ..Shape::default() })
}

/// How dark it is there, above and below.
const SHADE: (f32, f32) = (30.0, 84.0);

/// Our own land, for as long as there is no match behind the pages: every page
/// has it as its lowest picture (what is not on a page is not on the graphics
/// card), and it stands still when pages move.
pub const LAND: &str = "oak.land";
/// The colour of its evening.
const DUSK: Color = [112, 112, 168, 255];
/// So much of the mist in front of a match it needs: it has its own.
const LESS: f32 = 0.08;

/// Takes it out of the pages: where it was. (Behind the help at the lower edge it goes on.)
fn land(list: &mut List) -> Option<Rect> {
    let mut found: Option<Rect> = None;
    list.cmds.retain(|c| match c {
        Cmd::Picture { pic, at, .. } if *pic == id(LAND) => {
            let r = found.get_or_insert(*at);
            let low = r.bottom().max(at.bottom());
            r.y = r.y.min(at.y);
            r.h = low - r.y;
            false
        }
        _ => true,
    });
    found
}

/// It covers `at`, whatever the shape of that is.
fn covering(at: Rect) -> Rect {
    let Some(p) = piece("land") else { return Rect::new(0.0, 0.0, 1.0, 1.0) };
    let k = (at.w / p.w).max(at.h / p.h).max(f32::MIN_POSITIVE);
    let (w, h) = (at.w / (p.w * k), at.h / (p.h * k));
    Rect::new((1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h)
}

/// The answer: seconds until something changes. `seen`: how much of a match is
/// to be seen behind the pages, 0 to 1. `off`: how what cannot be pressed fades.
pub fn go_on(list: &mut List, now: f64, calm: bool, seen: f32, off: f32) -> f64 {
    let late = scene::dusk(list.hour);
    let land = land(list).filter(|_| seen < 1.0);
    let clear = if land.is_some() { LESS + (1.0 - LESS) * seen } else { 1.0 };
    grown(list);
    hang(list, late);
    if late > 0.0 {
        for c in &mut list.cmds {
            if let Cmd::Picture { pic, tint, .. } = c && let Some(e) = evenings().get(pic) {
                let e = mixed(WHITE, *e, late);
                (0..3).for_each(|n| tint[n] = (u16::from(tint[n]) * u16::from(e[n]) / 255) as u8);
            }
        }
    }
    if let Some(mut s) = shade(list, late) {
        for c in [&mut s.fill, &mut s.fill2] {
            c[3] = (f32::from(c[3]) * clear) as u8;
        }
        list.cmds.insert(0, Cmd::Shape(s));
    }
    // nobody works on the land where there are beams or boards
    let beams = [id("oak.beam"), id("oak.post"), id("oak.frame")];
    if late > 0.0 || list.cmds.iter().any(|c| matches!(c, Cmd::Picture { pic, .. } if beams.contains(pic))) {
        let mut dark = mixed(DAY, NIGHT, late);
        if list.cmds.iter().any(|c| matches!(c, Cmd::Picture { pic, .. } if *pic == id("oak.frame"))) {
            dark[3] += CALM;
        }
        dark[3] = (f32::from(dark[3]) * clear) as u8;
        list.cmds.insert(0, Cmd::Shape(Shape { at: Rect::new(-64.0, -64.0, 16000.0, 16000.0), fill: dark, fill2: dark, ..Shape::default() }));
    }
    if let Some(at) = land {
        let mut tint = mixed(WHITE, DUSK, late);
        tint[3] = ((1.0 - seen) * 255.0) as u8;
        list.cmds.insert(0, Cmd::Picture { pic: id(LAND).into(), at, part: covering(at), radius: 0.0, tint });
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
                let pieces: Vec<Cmd> = cut(p, at).into_iter().map(|(at, part, strong)| Cmd::Picture { pic, at, part, radius, tint: thin(tint, strong) }).collect();
                let more = pieces.len() - 1;
                list.cmds.splice(n - 1..n, pieces);
                n += more;
            }
            Some(Work::Long(p)) => {
                let (pic, at, own, radius, tint) = (*pic, *at, *part, *radius, *tint);
                let pieces: Vec<Cmd> = repeated(p, at, own).into_iter().map(|(at, part)| Cmd::Picture { pic, at, part, radius, tint }).collect();
                let more = pieces.len();
                list.cmds.splice(n - 1..n, pieces);
                n = n + more - 1;
            }
        }
    }
    solid(list, off);
    join(list);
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

/// An endless piece, side by side or under each other, until it is long
/// enough. Of a shorter one its beginning is seen. (A part of the grass has
/// been cut to its length already.)
fn repeated(p: &Piece, at: Rect, part: Rect) -> Vec<(Rect, Rect)> {
    let (w, h) = p.outer();
    let along = p.endless == Some('x');
    let (long, all) = if along { (w * at.h / h, at.w) } else { (h * at.w / w, at.h) };
    if p.name == "ground" || long < 4.0 {
        return vec![(at, part)];
    }
    (0..(all / long).ceil() as usize)
        .map(|n| {
            // whole pixels: no gap between them
            let (from, to) = ((long * n as f32).round(), (long * (n + 1) as f32).round().min(all));
            let seen = ((to - from) / long).min(1.0);
            if along {
                (Rect { x: at.x + from, w: to - from, ..at }, Rect::new(0.0, 0.0, seen, 1.0))
            } else {
                (Rect { y: at.y + from, h: to - from, ..at }, Rect::new(0.0, 0.0, 1.0, seen))
            }
        })
        .collect()
}

/// Left end, middle and right end of a board, and what goes over from one into
/// the other: where, which part of the picture, and how strong.
fn cut(p: &Piece, at: Rect) -> Vec<(Rect, Rect, f32)> {
    let (w, h) = p.outer();
    let k = at.h / h;
    let ends = [p.room + p.edges[0], p.room + p.edges[2]];
    // whole pixels: no gap and no line between them
    let l = (ends[0] * k).round().min(at.w / 2.0);
    let r = (ends[1] * k).round().min(at.w / 2.0);
    // of a short board only a part of the wood is seen, it is not pressed together
    let (from, to) = (ends[0] / w, 1.0 - ends[1] / w);
    let seen = ((at.w - l - r) / (k * w)).min(to - from);
    let (a, b) = (at.x + l, at.x + at.w - r);
    let mut out = vec![
        (Rect { w: l, ..at }, Rect::new(0.0, 0.0, from, 1.0), 1.0),
        (Rect { x: a, w: b - a, ..at }, Rect::new(from, 0.0, seen, 1.0), 1.0),
        (Rect { x: b, w: r, ..at }, Rect::new(to, 0.0, 1.0 - to, 1.0), 1.0),
    ];
    let over = overlay((a, b), (to - from) * k * w, k * w, (from, to), true);
    // (only the wood: its shadow, which falls down, would be there twice)
    let (top, bottom) = (((p.room + p.high - 0.5) * k).round(), ((p.room + p.high + p.h - 1.5) * k).round());
    let wood = |x: (f32, f32)| Rect::new(x.0, at.y + top, x.1 - x.0, bottom - top);
    out.extend(over.into_iter().map(|(x, u, strong)| (wood(x), Rect::new(u.0, top / at.h, u.1 - u.0, (bottom - top) / at.h), strong)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ui::{draw::Tile, geom::Sides};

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
                // and it goes over into the right end without a joint
                if let Some(last) = all.get(3..).and_then(|o| o.last()) {
                    assert!((last.0.right() - all[2].0.x).abs() < 0.01 && (last.1.right() - all[2].1.x).abs() < 1e-5 && last.2 > 0.9, "{name} {w}");
                }
                // where it goes over the shadow is there only once
                for o in all.iter().skip(3) {
                    assert!(o.0.y > at.y + p.room * 0.9 * 97.0 / p.outer().1 && (o.1.y * 97.0 - (o.0.y - at.y)).abs() < 0.01, "{name} {w}");
                }
                // the wood of a short one keeps its size
                let k = (all[1].0.w / (all[1].1.w * p.outer().0)) / (97.0 / p.outer().1);
                assert!(k > 0.99, "{name} {w}: {k}");
            }
        }
    }

    #[test]
    fn a_beam_goes_on_and_on() {
        let beam = piece("beam").unwrap();
        let all = repeated(beam, Rect::new(5.0, 0.0, 6000.0, beam.outer().1), Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(all.len(), 4);
        assert!(all.windows(2).all(|p| p[0].0.right() == p[1].0.x));
        assert_eq!((all[0].0.x, all[3].0.right()), (5.0, 6005.0));
        assert_eq!(repeated(beam, Rect::new(0.0, 0.0, 400.0, beam.outer().1), Rect::default()).len(), 1);
    }

    #[test]
    fn the_lantern_hangs_at_the_frame() {
        let mut l = List::default();
        l.picture(id("oak.frame"), Rect::new(100.0, 100.0, 800.0, 600.0), UNITS, [255; 4]);
        l.cmds.push(Cmd::Sprite { pic: id("oak.lantern"), at: Rect::new(400.0, 300.0, 100.0, 120.0), part: Rect::new(0.0, 0.0, 1.0, 1.0), tint: WHITE, light: false, behind: None });
        hang(&mut l, 0.0);
        let Cmd::Sprite { at, .. } = &l.cmds[1] else { panic!() };
        assert_eq!(at.center(), (900.0 - TIMBER, 360.0));
        // and at that of a question over it
        l.cmds[1] = Cmd::Sprite { pic: id("oak.lantern"), at: Rect::new(400.0, 300.0, 100.0, 120.0), part: Rect::new(0.0, 0.0, 1.0, 1.0), tint: WHITE, light: false, behind: None };
        l.cmds.insert(1, Cmd::Nine { pic: id("oak.sheet"), at: Rect::new(300.0, 200.0, 300.0, 300.0), edge: Sides::default(), scale: 0.5, tint: WHITE, tile: Tile::default() });
        hang(&mut l, 0.0);
        let Cmd::Sprite { at, .. } = &l.cmds[2] else { panic!() };
        assert!((550.0..600.0).contains(&at.center().0));
    }

    #[test]
    fn a_frame_in_a_low_window_begins_with_its_timber() {
        let at = Rect::new(100.0, 40.0, 900.0, 700.0);
        let mut l = List { hour: 12.0, ..List::default() };
        l.picture(id(LOW), at, 0.0, WHITE);
        l.picture(id("oak.frame"), at, 2.0 * UNITS, WHITE);
        go_on(&mut l, 0.0, true, 1.0, 0.5);
        let room = 2.0 * piece("frame").unwrap().room;
        let top = l.cmds.iter().filter_map(|c| if let Cmd::Picture { at, .. } = c { Some(at.y) } else { None }).fold(f32::MAX, f32::min);
        assert_eq!(top, 40.0 - room);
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
        l.hour = 12.0;
        go_on(&mut l, 0.0, true, 1.0, 0.5);
        assert!(matches!(l.cmds[..], [Cmd::Shape(Shape { fill: DAY, .. }), Cmd::Picture { tint: WHITE, .. }]));
        let mut b = List { hour: 12.0, ..List::default() };
        b.picture(id("oak.beam"), Rect::new(0.0, 0.0, 800.0, 100.0), 0.0, WHITE);
        b.picture(id("oak.frame"), Rect::new(0.0, 100.0, 800.0, 600.0), 0.0, WHITE);
        go_on(&mut b, 0.0, true, 1.0, 0.5);
        assert!(matches!(b.cmds[0], Cmd::Shape(Shape { fill, .. }) if fill[3] == DAY[3] + CALM));
        l.cmds.remove(0);
        l.hour = 22.0;
        go_on(&mut l, 0.0, true, 1.0, 0.5);
        assert!(matches!(l.cmds[..], [Cmd::Shape(Shape { fill: NIGHT, .. }), Cmd::Picture { tint: [150, 122, 124, 255], .. }]), "{:?}", l.cmds);
    }

    #[test]
    fn our_own_land_is_there_until_a_match_is() {
        let page = || {
            let mut l = List { hour: 12.0, ..List::default() };
            // (two pages, one of which leaves)
            for w in [2400.0, 2400.0] {
                l.picture(id("oak.beam"), Rect::new(0.0, 0.0, w, 100.0), 0.0, WHITE);
                l.picture(id(LAND), Rect::new(0.0, 0.0, w, 1080.0), 0.0, WHITE);
            }
            l
        };
        let own = |l: &List| l.cmds.iter().filter(|c| matches!(c, Cmd::Picture { pic, .. } if *pic == id(LAND))).count();
        let dark = |l: &List| l.cmds.iter().find_map(|c| if let Cmd::Shape(s) = c { Some(s.fill[3]) } else { None }).unwrap();
        let (mut none, mut half, mut all) = (page(), page(), page());
        go_on(&mut none, 0.0, true, 0.0, 0.5);
        go_on(&mut half, 0.0, true, 0.5, 0.5);
        go_on(&mut all, 0.0, true, 1.0, 0.5);
        assert_eq!((own(&none), own(&half), own(&all)), (1, 1, 0));
        assert!(dark(&none) < dark(&half) && dark(&half) < dark(&all) && dark(&all) == DAY[3]);
        // the lowest of all, and not pressed together on a wide screen
        let Cmd::Picture { at, part, tint, .. } = none.cmds[0] else { panic!("{:?}", none.cmds[0]) };
        let p = piece("land").unwrap();
        assert!((part.w * p.w / at.w - part.h * p.h / at.h).abs() < 1e-4 && part.w == 1.0 && part.y > 0.0, "{part:?}");
        assert_eq!(tint, WHITE);
        assert!(matches!(half.cmds[0], Cmd::Picture { tint: [255, 255, 255, 127], .. }));
    }

    #[test]
    fn settlers_rest_if_nothing_may_move() {
        let list = || {
            let mut l = List { hour: 12.0, ..List::default() };
            l.picture(id("oak.carry"), Rect::new(500.0, 0.0, 100.0, 100.0), 0.0, [255; 4]);
            l
        };
        let (mut a, mut b, mut c) = (list(), list(), list());
        assert_eq!((go_on(&mut a, 3.0, true, 1.0, 0.5), go_on(&mut b, 9.0, true, 1.0, 0.5)), (f64::INFINITY, f64::INFINITY));
        assert!(go_on(&mut c, 3.0, false, 1.0, 0.5) < 0.1);
        let at = |l: &List| l.cmds.iter().find_map(|c| if let Cmd::Picture { at, .. } = c { Some(*at) } else { None });
        assert!(at(&a) == at(&b) && at(&a) != at(&c));
    }

    /// A board that cannot be pressed stays solid, whatever is on it fades.
    #[test]
    fn faint_boards_are_wood() {
        let mut l = List::default();
        l.push(State { alpha: 0.5, ..State::default() });
        l.cmds.push(Cmd::Nine { pic: id(&pieces::picture("new-1")), at: Rect::new(0.0, 0.0, 900.0, 64.0), edge: Sides::all(8.0), scale: 1.0, tint: WHITE, tile: Tile::default() });
        l.picture(id("oak.lantern"), Rect::new(0.0, 0.0, 10.0, 10.0), 0.0, WHITE);
        l.pop();
        solid(&mut l, 0.5);
        let alphas: Vec<f32> = l.cmds.iter().filter_map(|c| if let Cmd::Push(s) = c { Some(s.alpha) } else { None }).collect();
        assert!(matches!(l.cmds[1], Cmd::Pop) && matches!(l.cmds[2], Cmd::Nine { tint, .. } if tint[0] < 200 && tint[3] == 255), "{:?}", l.cmds);
        assert_eq!((alphas, l.cmds.len()), (vec![0.5, 0.5], 6));
    }
}
