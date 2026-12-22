//! The settlers' small movements, laid over a painted list: they breathe,
//! blink and wave, are glad when somebody comes to their piece, and whoever
//! is new drops into their place.
//!
//! Only their pictures in the list are exchanged, moved and stretched. The
//! list itself, and with it everything the toolkit knows about the page,
//! stays as it is.

use crate::{
    folk::FOLKS,
    pieces::{ACTS, Act, bust_name, whole_name},
};
use std::collections::HashMap;
use wusel_ui::{
    draw::{Cmd, Color, List, Pic},
    geom::Rect,
    node::id,
};

/// How long somebody falls into their place, seconds.
const FALL: f64 = 0.55;
/// How long they are glad.
const GLAD: f64 = 0.7;
const BLINK: f64 = 0.13;

/// One settler in one posture.
struct Form {
    folk: usize,
    /// None: head and shoulders.
    act: Option<Act>,
    large: bool,
    /// The coloured picture and the one over it, for each frame.
    frames: Vec<(Pic, Pic)>,
}

/// Somebody in the list painted last.
struct Seen {
    who: (usize, bool, Color, u8),
    came: f64,
    /// Since when somebody is at their piece.
    glad: Option<f64>,
}

pub struct Alive {
    forms: Vec<Form>,
    /// Which form a picture belongs to.
    known: HashMap<Pic, usize>,
    /// Frames of pieces that somebody is at.
    focus: [Pic; 2],
    seen: Vec<Seen>,
    old: Vec<Seen>,
}

/// How a settler differs from its picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    frame: usize,
    /// Up, in parts of its height.
    up: f32,
    /// Higher and thinner, or the other way round.
    stretch: f32,
    hidden: bool,
}

impl Alive {
    pub fn new() -> Alive {
        let mut forms = Vec::new();
        for (folk, (_, name)) in FOLKS.iter().enumerate() {
            let both = |n: String| (id(&*format!("{n}.own")), id(&*n));
            forms.push(Form { folk, act: None, large: false, frames: [false, true].map(|b| both(bust_name(name, b))).to_vec() });
            for (act, word, count) in ACTS {
                let frames = (0..count).map(|f| both(whole_name(name, word, f))).collect();
                forms.push(Form { folk, act: Some(act), large: false, frames });
            }
            let one = id(&*format!("toy.large.{name}"));
            forms.push(Form { folk, act: None, large: true, frames: vec![(one, one)] });
        }
        let guide = ["toy.guide", "toy.guide.1"].map(|n| (id(n), id(n))).to_vec();
        forms.push(Form { folk: FOLKS.len(), act: None, large: false, frames: guide });
        let known = forms.iter().enumerate().map(|(n, f)| (f.frames[0].0, n)).collect();
        Alive { forms, known, focus: ["toy.toy.focus", "toy.card.focus"].map(id), seen: Vec::new(), old: Vec::new() }
    }

    /// Seconds until the list has to be made again: 0, something moves.
    pub fn pass(&mut self, list: &mut List, now: f64, calm: bool) -> f64 {
        std::mem::swap(&mut self.seen, &mut self.old);
        self.seen.clear();
        if calm {
            return f64::INFINITY;
        }
        let mut next = f64::INFINITY;
        let mut held = Rect::default();
        for i in 0..list.cmds.len() {
            let (pic, at, tint) = match &list.cmds[i] {
                Cmd::Nine { pic, at, .. } if self.focus.contains(pic) => {
                    held = *at;
                    continue;
                }
                Cmd::Picture { pic, at, tint, .. } => (*pic, *at, *tint),
                _ => continue,
            };
            let Some(form) = self.known.get(&pic).map(|n| &self.forms[*n]) else { continue };
            // the same folk in the same colour may be there several times
            let mut who = (form.folk, form.act.is_some(), tint, 0);
            who.3 = self.seen.iter().filter(|s| (s.who.0, s.who.1, s.who.2) == (who.0, who.1, who.2)).count() as u8;
            let old = self.old.iter().find(|s| s.who == who);
            // the later ones of a new page a little after the first
            let came = old.map_or(now + 0.06 * (self.seen.len() % 12) as f64, |s| s.came);
            let (x, y) = at.center();
            let on = x > held.x && x < held.right() && y > held.y && y < held.bottom();
            let glad = on.then(|| old.and_then(|s| s.glad).unwrap_or(now));
            self.seen.push(Seen { who, came, glad });
            // everybody at their own time
            let own = ((who.0 * 7 + who.3 as usize * 5 + tint[1] as usize) % 16) as f64 / 16.0;
            let (m, wait) = movement(form, own, now, now - came, glad.map(|g| now - g));
            next = next.min(wait);
            let foot = if form.act.is_some() || form.large { 0.982 } else { 1.0 };
            let to = moved(at, m, foot);
            let layers = form.frames[m.frame.min(form.frames.len() - 1)];
            let last = form.frames[0].1;
            put(&mut list.cmds[i], layers.0, to, m.hidden);
            if !form.large && matches!(list.cmds.get(i + 1), Some(Cmd::Picture { pic, .. }) if *pic == last) {
                put(&mut list.cmds[i + 1], layers.1, to, m.hidden);
            }
        }
        next
    }
}

fn put(c: &mut Cmd, new: Pic, to: Rect, hidden: bool) {
    if let Cmd::Picture { pic, at, tint, .. } = c {
        (*pic, *at) = (new, to);
        if hidden {
            tint[3] = 0;
        }
    }
}

/// The feet stay where they are.
fn moved(at: Rect, m: Move, foot: f32) -> Rect {
    let (w, h) = (at.w * (1.0 - m.stretch * 0.6), at.h * (1.0 + m.stretch));
    let y = at.y + at.h * (foot - m.up) - h * foot;
    Rect::new(at.x + (at.w - w) / 2.0, y, w, h)
}

/// What somebody does now, and how long it stays like that.
fn movement(f: &Form, own: f64, now: f64, age: f64, glad: Option<f64>) -> (Move, f64) {
    let whole = f.act.is_some();
    let mut m = Move { frame: 0, up: 0.0, stretch: 0.0, hidden: false };
    let mut wait = f64::INFINITY;
    // eyes
    let every = 3.4 + 2.8 * own;
    let at = (now + own * 11.0) % every;
    let shut = at < BLINK;
    wait = wait.min(if shut { BLINK - at } else { every - at });
    if shut {
        m.frame = if f.act == Some(Act::Wave) { 2 } else { 1 };
    }
    if whole || f.large {
        wait = 0.0;
        m.stretch += 0.009 * (now * 2.4 + own * 6.0).sin() as f32;
    }
    // hands, for a while and then again
    let turn = (now + own * 7.0) % (5.0 + 2.0 * own);
    let busy = turn < 1.6 || glad.is_some_and(|g| g < 1.6);
    match f.act {
        Some(Act::Wave) if busy && !shut => m.frame = (now * 5.0) as usize % 2,
        Some(Act::Cheer) if busy => {
            m.frame = (now * 5.0) as usize % 2;
            m.up += 0.035 * (now * std::f64::consts::PI * 2.5).sin().abs() as f32;
        }
        // these have no second pair of hands: the frame is for the eyes
        Some(Act::Cheer) => m.frame = 0,
        _ => {}
    }
    if let Some(g) = glad.filter(|g| *g < GLAD) {
        // two hops that get smaller; a bust has nothing below, it stretches
        let t = (g / GLAD) as f32;
        let hop = (t * std::f32::consts::TAU).sin().abs() * (1.0 - t);
        if whole && f.act != Some(Act::Sit) {
            m.up += 0.09 * hop;
        } else {
            m.stretch += 0.07 * hop;
        }
        wait = 0.0;
    }
    if whole && age < FALL {
        m.hidden = age < 0.0;
        let t = (age / FALL).max(0.0) as f32;
        // falls for the first half, then gives way and comes up again
        let fall = (t / 0.5).min(1.0);
        m.up += 0.55 * (1.0 - fall * fall);
        if t > 0.5 {
            let s = (t - 0.5) / 0.5;
            m.stretch -= 0.16 * (s * std::f32::consts::PI * 1.5).sin() * (1.0 - s);
        }
        wait = 0.0;
    }
    (m, wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> List {
        let mut l = List::default();
        let at = Rect::new(100.0, 100.0, 180.0, 226.0);
        l.picture(id("toy.folk.roman.wave.own"), at, 0.0, [1, 2, 3, 255]);
        l.picture(id("toy.folk.roman.wave"), at, 0.0, [255; 4]);
        l.picture(id("map"), at, 0.0, [255; 4]);
        l
    }

    #[test]
    fn whoever_is_new_falls_into_place_and_stays_there() {
        let mut a = Alive::new();
        let mut first = list();
        a.pass(&mut first, 5.0, false);
        let y = |l: &List, n: usize| if let Cmd::Picture { at, .. } = l.cmds[n] { at.y } else { 0.0 };
        assert!(y(&first, 0) < 0.0, "above its place");
        assert_eq!((y(&first, 0), y(&first, 2)), (y(&first, 1), 100.0), "both layers, and nothing else");
        for n in 1..600 {
            let mut l = list();
            assert_eq!(a.pass(&mut l, 5.0 + n as f64 / 60.0, false), 0.0);
            assert!(n < 40 || (y(&l, 0) - 100.0).abs() < 6.0);
        }
    }

    #[test]
    fn reduced_motion_changes_nothing() {
        let mut a = Alive::new();
        for n in 0..300 {
            let mut l = list();
            assert_eq!(a.pass(&mut l, n as f64 / 30.0, true), f64::INFINITY);
            assert_eq!(l, list());
        }
    }

    #[test]
    fn a_bust_waits_for_its_next_blink() {
        let mut a = Alive::new();
        let at = Rect::new(0.0, 0.0, 170.0, 140.0);
        let make = || {
            let mut l = List::default();
            l.picture(id("toy.bust.roman.own"), at, 0.0, [1, 2, 3, 255]);
            l.picture(id("toy.bust.roman"), at, 0.0, [255; 4]);
            l
        };
        let (mut now, mut blinks) = (3.0, 0);
        for _ in 0..20 {
            let mut l = make();
            let wait = a.pass(&mut l, now, false);
            assert!(wait > 0.0 && wait < 7.0);
            blinks += (l != make()) as usize;
            now += wait + 1e-4;
        }
        assert_eq!(blinks, 10);
    }
}
