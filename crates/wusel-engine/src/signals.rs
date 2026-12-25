// SPDX-License-Identifier: GPL-3.0-or-later

//! Signals between allies (`wusel_match::signals`), the same in all games: which ones are to be
//! seen here, and how they look. A place that is in view gets rings on the ground and a pin in
//! the sender's colour above it, one that is not a pin at the edge that points there. All
//! pictures are made here.

use crate::gpu::Gpu;
use crate::options;
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use wusel_gpu::Camera;
use wusel_input::action::Action;
use wusel_match::signals::{Shown, Signal};
use wusel_match::{Match, Order};
use wusel_players::color::ink;
use wusel_players::marks::Mark;
use wusel_sound::signal::Kind;
use winit::event::{Touch, TouchPhase};

/// Seconds a signal is seen.
const STAY: f32 = 6.0;
/// It fades away in the last ones.
const FADE: f32 = 0.6;
/// So many signals a player can give in so many seconds. (The match counts, too, for those of
/// others.)
const MOST: (usize, f64) = (3, 5.0);
/// Directions that a pin at the edge can point to.
const WAYS: usize = 16;
/// Seconds between two sounds of the same signal: people at one screen hear it once.
const ONCE: u64 = 80;

/// What a key stands for.
pub fn of_action(action: Action) -> Option<Signal> {
    Some(match action {
        Action::Ping => Signal::Look,
        Action::PingAttack => Signal::Attack,
        Action::PingDefend => Signal::Help,
        _ => return None,
    })
}

pub fn sound_of(signal: Signal) -> Kind {
    match signal {
        Signal::Look => Kind::Look,
        Signal::Attack => Kind::Attack,
        Signal::Help => Kind::Help,
    }
}

/// The line among the messages.
pub fn line(signal: Signal, who: &str) -> String {
    match signal {
        Signal::Look => tr!("signal-look", who = who),
        Signal::Attack => tr!("signal-attack", who = who),
        Signal::Help => tr!("signal-help", who = who),
    }
}

/// Several views at one screen: only the first one that can be heard makes the sound.
pub fn may_sound() -> bool {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let last = LAST.swap(now, Ordering::Relaxed);
    now.abs_diff(last) > ONCE
}

/// Whose signals nobody here wants to see any more, by name: that holds in later matches with
/// them, too, until the program ends.
static MUTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The allies in the match that the settings are open over.
static PEOPLE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn list<R>(list: &Mutex<Vec<String>>, f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    f(&mut list.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn is_muted(name: &str) -> bool {
    list(&MUTED, |all| all.iter().any(|n| n == name))
}

pub fn mute(name: &str, on: bool) {
    list(&MUTED, |all| {
        all.retain(|n| n != name);
        if on {
            all.push(name.to_string());
        }
    });
}

/// For the settings: they have a switch for each of these.
pub fn set_people(names: Vec<String>) {
    list(&PEOPLE, |all| *all = names);
}

pub fn people() -> Vec<String> {
    list(&PEOPLE, |all| all.clone())
}

/// The key of such a switch, and whose it is.
pub const SWITCH: &str = "signals_of_";

pub fn person(key: &str) -> Option<String> {
    people().into_iter().nth(key.strip_prefix(SWITCH)?.parse().ok()?)
}

/// The allies of the people at this screen, of `names` in a match.
pub fn mates(m: &Match, names: impl IntoIterator<Item = (u8, String)>, here: &[u8]) -> Vec<String> {
    let far = |p: u8| !here.contains(&p) && here.iter().any(|h| m.are_allies(*h, p));
    let mut all: Vec<_> = names.into_iter().filter(|(p, _)| far(*p)).collect();
    all.sort_unstable();
    all.into_iter().map(|p| p.1).collect()
}

/// One that is to be seen now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub shown: Shown,
    pub color: [u8; 3],
    pub age: f32,
    /// A script of the match shows it, no ally: to be seen without signals, too.
    of_script: bool,
}

/// Of the signs that a script sets, which are nobody's.
const OF_SCRIPT: [u8; 3] = [255, 236, 140];

/// One that has just come.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct New {
    pub shown: Shown,
    /// Somebody here gave it.
    pub own: bool,
}

/// The signals of a match as a scene or a table follows them.
#[derive(Default)]
pub struct Signals {
    seen: Vec<Seen>,
    /// The tick that was looked at last.
    after: Option<u32>,
    clock: f64,
    /// What was given here: by whom, when, what.
    given: Vec<(u8, f64, Signal, [u16; 2])>,
}

impl Signals {
    /// Whether a player may give another one now; if so it counts. `at`: as in the order.
    pub fn give(&mut self, player: u8, signal: Signal, at: [u16; 2]) -> Option<Order> {
        let now = self.clock;
        self.given.retain(|g| now - g.1 < 2.0 * MOST.1);
        let lately = self.given.iter().filter(|g| g.0 == player && now - g.1 < MOST.1).count();
        if !options::on("signals") || lately >= MOST.0 {
            return None;
        }
        self.given.push((player, now, signal, at));
        Some(Order::Signal { signal, at })
    }

    /// Once per frame: what has come since the last one. `names`: of the people.
    pub fn look(&mut self, m: &Match, dt: f32, names: impl Fn() -> BTreeMap<u8, String>) -> Vec<New> {
        self.clock += f64::from(dt);
        self.seen.iter_mut().for_each(|s| s.age += dt);
        self.seen.retain(|s| s.age < STAY);
        let tick = m.tick();
        let after = self.after.replace(tick);
        if !options::on("signals") {
            self.seen.retain(|s| s.of_script);
            return Vec::new();
        }
        // (the match began, was loaded or went back)
        let Some(after) = after.filter(|a| *a <= tick) else {
            self.seen.clear();
            return Vec::new();
        };
        let come: Vec<Shown> = m.signals(after).copied().collect();
        if come.is_empty() {
            return Vec::new();
        }
        let (names, mut new) = (names(), Vec::new());
        for shown in come.into_iter().filter(|s| !names.get(&s.player).is_some_and(|n| is_muted(n))) {
            let color = crate::table::color(m, shown.player);
            self.seen.push(Seen { shown, color, age: 0.0, of_script: false });
            let given = self.given.iter().position(|g| (g.0, g.2, g.3) == (shown.player, shown.signal, shown.at));
            new.push(New { shown, own: given.map(|i| self.given.remove(i)).is_some() });
        }
        new
    }

    /// One of somebody who watches a replay together with others: for everybody who does, whatever
    /// they see. (It has no player.)
    pub fn show(&mut self, signal: Signal, at: [u16; 2], color: [u8; 3]) {
        self.seen.push(Seen { shown: Shown { player: 0, signal, at, tick: 0 }, color, age: 0.0, of_script: false });
    }

    /// One that a script sets for a player; `None`: for whoever watches.
    pub fn point(&mut self, player: Option<u8>, at: [u16; 2]) {
        let shown = Shown { player: player.unwrap_or(0), signal: Signal::Look, at, tick: 0 };
        self.seen.push(Seen { shown, color: OF_SCRIPT, age: 0.0, of_script: true });
    }

    /// Those that a player is to see; `None`: everybody's. (Whoever watches sees them all.)
    pub fn of<'a>(&'a self, m: &'a Match, viewer: Option<u8>) -> impl Iterator<Item = &'a Seen> {
        self.seen.iter().filter(move |s| s.shown.player == 0 || viewer.is_none_or(|v| m.is_shown(s.shown.player, v)))
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// For the small maps of a player.
    pub fn marks(&self, m: &Match, viewer: Option<u8>) -> Vec<Mark> {
        let place = |s: &Seen| viewer.map_or(s.shown.at, |v| m.place_for(v, s.shown.at));
        self.of(m, viewer).map(|s| Mark { at: place(s).into(), color: s.color, age: s.age }).collect()
    }

    /// For tests and pictures: they are so many seconds old.
    pub fn grow(&mut self, seconds: f32) {
        self.seen.iter_mut().for_each(|s| s.age = seconds);
    }
}

/// Where a place of the land is in the window.
pub fn in_window(camera: &Camera, [x, y, w, h]: [f32; 4], at: [f32; 2]) -> [f32; 2] {
    [(at[0] - camera.center[0]) * camera.zoom + w / 2.0 + x, (at[1] - camera.center[1]) * camera.zoom + h / 2.0 + y]
}

/// A picture to be drawn: which one, where (x, y, width and height), in what colour.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stamp(usize, [f32; 4], [u8; 4]);

const RING: usize = 0;
/// The signs of the three signals.
const SIGNS: usize = 1;
/// Pins; the first one points to the right, the others go on clockwise.
const PINS: usize = 4;
const DISC: usize = PINS + WAYS;

/// Size of a pin's picture against that of its round part, and how far the tip is from the
/// middle of that.
const PIN: f32 = 2.6;
const TIP: f32 = 0.95;

/// How a signal looks in a view. `at`: its place in the window; `open`: the part of the window
/// where the view's land is seen; `k`: 1 for a small window; `lines`: so high are the
/// messages at the upper edge; `edge_used`: where others are at the edge.
fn stamps(s: &Seen, at: [f32; 2], open: [f32; 4], k: f32, lines: f32, edge_used: &mut Vec<[f32; 2]>) -> Vec<Stamp> {
    let size = 30.0 * k;
    let fade = ((STAY - s.age) / FADE).clamp(0.0, 1.0);
    let tint = |[r, g, b]: [u8; 3], a: f32| [r, g, b, (255.0 * a * fade) as u8];
    let square = |c: [f32; 2], size: f32| [c[0] - size / 2.0, c[1] - size / 2.0, size, size];
    let edge = size * 1.1;
    let [x0, y0] = [open[0] + edge, open[1] + edge + lines];
    let [x1, y1] = [(open[0] + open[2] - edge).max(x0), (open[1] + open[3] - edge).max(y0)];
    let seen = at[0] >= open[0] && at[0] < open[0] + open[2] && at[1] >= open[1] && at[1] < open[1] + open[3];
    let mut out = Vec::new();
    let sign = SIGNS + s.shown.signal as usize;
    let middle = if seen {
        // rings on the ground, one after the other
        for n in 0..2 {
            let turn = s.age / 1.6 - n as f32 * 0.5;
            if turn >= 0.0 {
                let part = turn.fract();
                let (w, h) = (size * (0.8 + 3.2 * part), size * (0.4 + 1.6 * part));
                out.push(Stamp(RING, [at[0] - w / 2.0, at[1] - h / 2.0, w, h], tint(s.color, 1.0 - part)));
            }
        }
        // the pin jumps when it comes
        let jump = (s.age * 5.0).sin().abs() * (1.0 - s.age / 2.0).max(0.0) * 0.5;
        let middle = [at[0], at[1] - size * (TIP + jump)];
        out.push(Stamp(PINS + WAYS / 4, square(middle, size * PIN), tint(s.color, 1.0)));
        middle
    } else {
        let to = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let (dx, dy) = (at[0] - to[0], at[1] - to[1]);
        // where the way there leaves the view
        let reach = |d: f32, half: f32| if d == 0.0 { f32::INFINITY } else { half / d.abs() };
        let t = reach(dx, (x1 - x0) / 2.0).min(reach(dy, (y1 - y0) / 2.0));
        let middle = [(to[0] + dx * t).clamp(x0, x1), (to[1] + dy * t).clamp(y0, y1)];
        let middle = beside(middle, [x0, y0, x1, y1], size * 1.4, edge_used);
        edge_used.push(middle);
        let way = (dy.atan2(dx) / std::f32::consts::TAU * WAYS as f32).round() as i32;
        let beat = 1.0 + 0.12 * (s.age * 7.0).sin();
        out.push(Stamp(PINS + way.rem_euclid(WAYS as i32) as usize, square(middle, size * PIN * beat), tint(s.color, 1.0)));
        middle
    };
    out.push(Stamp(sign, square(middle, size * 0.9), tint(ink(s.color), 1.0)));
    out
}

/// The nearest place along the edge of `[x0, y0, x1, y1]` that is not `used`: signals from the same
/// direction do not cover each other.
fn beside(at: [f32; 2], [x0, y0, x1, y1]: [f32; 4], gap: f32, used: &[[f32; 2]]) -> [f32; 2] {
    let upright = at[0] < x0 + 1.0 || at[0] > x1 - 1.0;
    let mut places = (0..=2 * used.len() as i32).map(|n| {
        let by = gap * ((n + 1) / 2) as f32 * if n % 2 == 1 { 1.0 } else { -1.0 };
        if upright { [at[0], (at[1] + by).clamp(y0, y1)] } else { [(at[0] + by).clamp(x0, x1), at[1]] }
    });
    let is_free = |p: &[f32; 2]| used.iter().all(|u| (u[0] - p[0]).hypot(u[1] - p[1]) > gap * 0.9);
    places.find(is_free).unwrap_or(at)
}

/// The other games than Settlers IV have their messages at the upper edge, in small views no smaller.
const LINES: f32 = 45.0;

/// How much larger everything is in a view of this height.
pub fn scale(height: f32) -> f32 {
    (height / 800.0).clamp(0.8, 3.0)
}

/// The pictures in an atlas.
pub struct Pictures(Vec<SpriteRef>);

impl Pictures {
    pub fn new(gpu: &Gpu, atlas: &mut Atlas) -> Self {
        const SIDE: u32 = 160;
        let mut all = vec![picture(SIDE, |x, y| ((x.hypot(y) - 0.86).abs() - 0.07, 0.05))];
        all.extend(Signal::ALL.map(|s| picture(SIDE / 2, move |x, y| (sign(s, x, y), 0.0))));
        for way in 0..WAYS {
            let (sin, cos) = (way as f32 / WAYS as f32 * std::f32::consts::TAU).sin_cos();
            all.push(picture(SIDE, move |x, y| {
                let (along, across) = ((x * cos + y * sin) * PIN, (y * cos - x * sin) * PIN);
                (pin(along, across) / PIN, 0.07)
            }));
        }
        all.push(picture(SIDE, |x, y| (x.hypot(y) - 0.88, 0.1)));
        let mut add = |(side, rgba): (u32, Vec<u8>)| atlas.add(&gpu.device, &gpu.queue, side, side, &rgba, [0.0; 2]);
        Self(all.drain(..).map(&mut add).collect())
    }

    /// Into the interface of a view: signals, and where their places are in the window.
    pub fn draw<'a>(&self, batch: &mut Batch, all: impl Iterator<Item = (&'a Seen, Option<[f32; 2]>)>, open: [f32; 4], k: f32, lines: f32) {
        let mut edge_used = Vec::new();
        for (s, at) in all {
            for Stamp(n, rect, tint) in at.map(|at| stamps(s, at, open, k, lines, &mut edge_used)).unwrap_or_default() {
                batch.push_rect(&self.0[n], rect, tint);
            }
        }
    }

    /// The button for fingers, see [`Button`].
    pub fn draw_button(&self, batch: &mut Batch, button: &Button, open: [f32; 4]) {
        for Stamp(n, rect, tint) in button.stamps(open) {
            batch.push_rect(&self.0[n], rect, tint);
        }
    }

    /// On the small map: the same ring as in the pictures of the others' small maps.
    pub fn draw_mark(&self, batch: &mut Batch, [r, g, b]: [u8; 3], age: f32, at: [f32; 2]) {
        let part = (age / 1.2).fract();
        let size = 8.0 + 14.0 * part;
        for (size, tint) in [(size, [r, g, b, (255.0 * (1.0 - part)) as u8]), (7.0, [r, g, b, 255])] {
            let n = if size > 7.0 { RING } else { DISC };
            batch.push_rect(&self.0[n], [at[0] - size / 2.0, at[1] - size / 2.0, size, size], tint);
        }
    }
}

/// For fingers, which have no keys: a button at the right edge of a view. It opens the three
/// signs, and the next tap on the land sends the one that was chosen.
#[derive(Default)]
pub struct Button {
    open: bool,
    armed: Option<Signal>,
    /// A finger that is on the button.
    pressed: Option<u64>,
    /// One that has come down on the land for the signal: where, and what it did so far.
    held: Option<(u64, [f32; 2], Vec<Touch>)>,
}

/// What a finger did, in [`Button::finger`].
#[derive(Debug, PartialEq)]
pub enum Finger {
    /// It is for the view.
    Pass(Vec<Touch>),
    Taken,
    /// A signal for this point of the window. The touches are for the view if it has something
    /// else there.
    Show(Signal, [f32; 2], Vec<Touch>),
}

impl Button {
    /// The round pictures: middle, width, and what they are for (`None`: the button itself).
    fn places(&self, [x, y, w, h]: [f32; 4]) -> Vec<([f32; 2], f32, Option<Signal>)> {
        let size = (h.min(1.6 * w) * 0.085).max(44.0);
        let middle = [x + w - size * 0.75, y + h * 0.36];
        let mut all = vec![(middle, size, None)];
        if self.open {
            all.extend(Signal::ALL.iter().zip(1..).map(|(s, i)| ([middle[0] - i as f32 * size * 1.2, middle[1]], size, Some(*s))));
        }
        all
    }

    /// What the next tap on the land is to say.
    pub fn armed(&self) -> Option<Signal> {
        self.armed
    }

    pub fn disarm(&mut self) {
        (self.armed, self.open) = (None, false);
    }

    /// A tap; true if it was for the button.
    pub fn tap(&mut self, open: [f32; 4], x: f32, y: f32) -> bool {
        let hit = self.places(open).into_iter().find(|(m, size, _)| (x - m[0]).hypot(y - m[1]) <= size * 0.6);
        match hit {
            Some((_, _, None)) if self.armed.is_some() || self.open => self.disarm(),
            Some((_, _, None)) => self.open = true,
            Some((_, _, signal)) => (self.armed, self.open) = (signal, false),
            // (it is not in the way of anything else)
            None => self.open = false,
        }
        hit.is_some()
    }

    /// For the tables, which look themselves what fingers mean. `slop`: so far a finger that
    /// taps may move.
    pub fn finger(&mut self, t: &Touch, open: [f32; 4], slop: f32) -> Finger {
        let at = [t.location.x as f32, t.location.y as f32];
        let over = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        if self.pressed == Some(t.id) {
            self.pressed = self.pressed.filter(|_| !over);
            return Finger::Taken;
        }
        if t.phase == TouchPhase::Started {
            // (two fingers move the land)
            if let Some((_, _, mut before)) = self.held.take() {
                before.push(*t);
                return Finger::Pass(before);
            }
            if self.tap(open, at[0], at[1]) {
                self.pressed = Some(t.id);
                return Finger::Taken;
            }
            if self.armed.is_some() {
                self.held = Some((t.id, at, vec![*t]));
                return Finger::Taken;
            }
            return Finger::Pass(vec![*t]);
        }
        let Some((_, from, mut before)) = self.held.take_if(|h| h.0 == t.id) else { return Finger::Pass(vec![*t]) };
        before.push(*t);
        match (t.phase, self.armed) {
            (TouchPhase::Ended, Some(signal)) => Finger::Show(signal, from, before),
            (TouchPhase::Moved, _) if (at[0] - from[0]).hypot(at[1] - from[1]) <= slop => {
                self.held = Some((t.id, from, before));
                Finger::Taken
            }
            _ => Finger::Pass(before),
        }
    }

    fn stamps(&self, open: [f32; 4]) -> Vec<Stamp> {
        const DARK: [u8; 3] = [38, 42, 52];
        const GOLD: [u8; 3] = [255, 206, 84];
        let square = |c: [f32; 2], size: f32| [c[0] - size / 2.0, c[1] - size / 2.0, size, size];
        let mut out = Vec::new();
        for (middle, size, what) in self.places(open) {
            let lit = what.is_none() && (self.open || self.armed.is_some());
            let sign = SIGNS + what.or(self.armed).unwrap_or(Signal::Look) as usize;
            let (disc, ink) = if lit { (GOLD, DARK) } else { (DARK, GOLD) };
            out.push(Stamp(DISC, square(middle, size * 1.1), [disc[0], disc[1], disc[2], 225]));
            out.push(Stamp(sign, square(middle, size * 0.6), [ink[0], ink[1], ink[2], 255]));
        }
        out
    }
}

/// Distance to the edge of a drop that points along the first axis; its round part has the
/// radius 1 around the middle.
fn pin(along: f32, across: f32) -> f32 {
    let (r1, r2) = (1.0f32, 0.06);
    let h = 2.0 * TIP - r2;
    let across = across.abs();
    let b = (r1 - r2) / h;
    let a = (1.0 - b * b).sqrt();
    let k = -b * across + a * along;
    if k < 0.0 {
        across.hypot(along) - r1
    } else if k > a * h {
        across.hypot(along - h) - r2
    } else {
        across * a + along * b - r1
    }
}

fn line_to(x: f32, y: f32, [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (px, py, dx, dy) = (x - ax, y - ay, bx - ax, by - ay);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t)
}

/// Distance to the sign of a signal, which goes from -1 to 1 both ways.
fn sign(signal: Signal, x: f32, y: f32) -> f32 {
    match signal {
        // an eye
        Signal::Look => {
            let lens = x.hypot(y.abs() + 0.52) - 0.98;
            let hole = x.hypot(y) - 0.33;
            let pupil = x.hypot(y) - 0.18;
            lens.max(-hole).min(pupil)
        }
        // two crossed swords
        Signal::Attack => {
            let sword = |x: f32| {
                let blade = line_to(x, y, [-0.6, -0.62], [0.52, 0.5]) - 0.1;
                let guard = line_to(x, y, [0.12, 0.62], [0.64, 0.1]) - 0.08;
                let grip = line_to(x, y, [0.4, 0.38], [0.72, 0.7]) - 0.1;
                blade.min(guard).min(grip)
            };
            sword(x).min(sword(-x))
        }
        // a shield with a cross
        Signal::Help => {
            let side = (x.abs() + 0.35).hypot((y + 0.28).max(0.0)) - 1.02;
            let shield = side.max(-0.78 - y).max(x.abs() - 0.67);
            let cross = (x.abs() - 0.1).max((y + 0.12).abs() - 0.42).min(((y + 0.2).abs() - 0.1).max(x.abs() - 0.38));
            shield.max(-cross)
        }
    }
}

/// White inside, with a black border: `f` says how far it is to the edge (negative: inside)
/// and how wide the border is, for places from -1 to 1. Side and RGBA pixels.
fn picture(side: u32, f: impl Fn(f32, f32) -> (f32, f32)) -> (u32, Vec<u8>) {
    let soft = 2.0 / side as f32;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for py in 0..side {
        for px in 0..side {
            let at = |p: u32| (p as f32 + 0.5) * soft - 1.0;
            let (d, border) = f(at(px), at(py));
            let within = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
            let (inner, all) = (within(d), within(d - border));
            let light = if border > 0.0 { (255.0 * inner) as u8 } else { 255 };
            out.extend([light, light, light, (255.0 * inner.max(all * 0.8)) as u8]);
        }
    }
    (side, out)
}

/// A view in the window.
pub struct Eye {
    pub viewer: Option<u8>,
    /// Where the land is seen.
    pub open: [f32; 4],
    /// Height of the view.
    pub height: f32,
    /// Where the signals are, in the window, in the order of [`Signals::of`].
    pub spots: Vec<Option<[f32; 2]>>,
    /// The button of the one who sits there, if it is to be seen.
    pub button: bool,
}

/// Draws them over a picture that is finished otherwise: the tables of the other games have
/// interfaces of their own.
pub struct Paint {
    atlas: Atlas,
    pictures: Pictures,
    pipe: SpritePipeline,
    batch: Batch,
}

impl Paint {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let mut atlas = Atlas::new(&gpu.device);
        let pictures = Pictures::new(gpu, &mut atlas);
        Self { pipe: SpritePipeline::new(&gpu.device, format, &atlas), atlas, pictures, batch: Batch::default() }
    }

    pub fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, (w, h): (u32, u32), signals: &Signals, buttons: &[Button], m: &Match, eyes: &[Eye]) {
        self.batch.clear();
        for (i, e) in eyes.iter().enumerate() {
            if let Some(b) = buttons.get(i).filter(|_| e.button) {
                self.pictures.draw_button(&mut self.batch, b, e.open);
            }
            let k = scale(e.height);
            self.pictures.draw(&mut self.batch, signals.of(m, e.viewer).zip(e.spots.iter().copied()), e.open, k, LINES * k.max(1.0));
        }
        if self.batch.is_empty() {
            return;
        }
        let camera = Camera { center: [w as f32 / 2.0, h as f32 / 2.0], zoom: 1.0 };
        self.pipe.prepare(&gpu.device, &gpu.queue, &self.batch, camera.matrix(w, h));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("signals"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.pipe.draw(&mut pass, &self.atlas, &self.batch);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(age: f32) -> Seen {
        Seen { shown: Shown { player: 1, signal: Signal::Attack, at: [3, 4], tick: 9 }, color: [200, 0, 0], age, of_script: false }
    }

    /// In view it is where the place is, else at the edge in its direction.
    #[test]
    fn at_the_place_or_at_the_edge() {
        let open = [100.0, 0.0, 800.0, 600.0];
        let here = stamps(&seen(3.0), [400.0, 300.0], open, 1.0, 0.0, &mut Vec::new());
        let pin = here.iter().find(|s| s.0 >= PINS).unwrap();
        assert_eq!(pin.0, PINS + WAYS / 4, "it points down");
        assert!((pin.1[0] + pin.1[2] / 2.0 - 400.0).abs() < 0.5);
        assert!(here.iter().any(|s| s.0 == RING));
        for (at, way) in [([5000.0, 300.0], 0), ([500.0, 9000.0], WAYS / 4), ([-900.0, 300.0], WAYS / 2), ([500.0, -9.0], WAYS * 3 / 4)] {
            let there = stamps(&seen(3.0), at, open, 1.0, 0.0, &mut Vec::new());
            assert_eq!(there[0].0, PINS + way, "{at:?}");
            assert!(there.iter().all(|s| s.0 != RING));
            let [x, y, w, h] = there[1].1;
            assert!(x >= open[0] && y >= open[1] && x + w <= open[0] + open[2] && y + h <= open[1] + open[3], "{at:?}");
        }
    }

    /// Along the edge, not into the land.
    #[test]
    fn beside_each_other_along_the_edge() {
        let open = [180.0, 0.0, 773.0, 541.0];
        for at in [[-700.0, 250.0], [-650.0, 260.0], [5000.0, 333.0]] {
            let mut used = Vec::new();
            for _ in 0..3 {
                stamps(&seen(3.0), at, open, 0.83, 0.0, &mut used);
            }
            assert!(used.iter().all(|u| (u[0] - used[0][0]).abs() < 1.0), "{at:?}: {used:?}");
        }
    }

    /// Also in a corner, where there is only one way to go.
    #[test]
    fn beside_each_other_at_the_edge() {
        let open = [0.0, 0.0, 800.0, 600.0];
        for at in [[5000.0, 300.0], [400.0, 9000.0], [5000.0, 4000.0], [-900.0, -800.0]] {
            let mut used = Vec::new();
            for _ in 0..5 {
                stamps(&seen(3.0), at, open, 1.0, 0.0, &mut used);
            }
            for (n, a) in used.iter().enumerate() {
                assert!(a[0] >= 0.0 && a[0] <= open[2] && a[1] >= 0.0 && a[1] <= open[3]);
                assert!(used[..n].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 30.0), "{at:?}: {used:?}");
            }
        }
    }

    #[test]
    fn it_fades_away() {
        let alpha = |age| stamps(&seen(age), [400.0, 300.0], [0.0, 0.0, 800.0, 600.0], 1.0, 0.0, &mut Vec::new()).last().unwrap().2[3];
        assert_eq!((alpha(1.0), alpha(STAY)), (255, 0));
    }

    fn touch(id: u64, phase: TouchPhase, [x, y]: [f32; 2]) -> Touch {
        let location = winit::dpi::PhysicalPosition::new(x.into(), y.into());
        Touch { device_id: winit::event::DeviceId::dummy(), phase, location, force: None, id }
    }

    /// The button, a sign, a place: that is a signal. A finger that moves goes on moving the
    /// land in between.
    #[test]
    fn with_a_finger() {
        use TouchPhase::*;
        let open = [0.0, 0.0, 800.0, 600.0];
        let mut b = Button::default();
        let place = |b: &Button, n: usize| b.places(open)[n].0;
        let land = [200.0, 400.0];
        assert!(matches!(b.finger(&touch(1, Started, land), open, 12.0), Finger::Pass(t) if t.len() == 1));
        assert!(matches!(b.finger(&touch(1, Ended, land), open, 12.0), Finger::Pass(_)));
        for n in [0, 2] {
            let at = place(&b, n);
            assert_eq!(b.finger(&touch(1, Started, at), open, 12.0), Finger::Taken);
            assert_eq!(b.finger(&touch(1, Ended, at), open, 12.0), Finger::Taken);
        }
        assert_eq!((b.armed(), b.places(open).len()), (Some(Signal::Attack), 1));
        // moving the land
        assert_eq!(b.finger(&touch(1, Started, land), open, 12.0), Finger::Taken);
        assert_eq!(b.finger(&touch(1, Moved, [205.0, 400.0]), open, 12.0), Finger::Taken);
        assert!(matches!(b.finger(&touch(1, Moved, [260.0, 400.0]), open, 12.0), Finger::Pass(t) if t.len() == 3));
        assert!(matches!(b.finger(&touch(1, Ended, [260.0, 400.0]), open, 12.0), Finger::Pass(t) if t.len() == 1));
        // the signal
        assert_eq!(b.finger(&touch(1, Started, land), open, 12.0), Finger::Taken);
        assert!(matches!(b.finger(&touch(1, Ended, land), open, 12.0), Finger::Show(Signal::Attack, at, t) if at == land && t.len() == 2));
        // the button again: nothing after all
        let at = place(&b, 0);
        assert!(b.tap(open, at[0], at[1]) && b.armed().is_none());
    }

    /// The signs fill their pictures and can be told apart.
    #[test]
    fn three_signs() {
        let all = Signal::ALL.map(|s| picture(48, move |x, y| (sign(s, x, y), 0.0)).1);
        for (i, a) in all.iter().enumerate() {
            let filled = a.chunks(4).filter(|p| p[3] > 128).count();
            assert!((300..1500).contains(&filled), "{i}: {filled}");
            assert!(a[3] == 0 && a[a.len() - 1] == 0, "{i}: the corners are empty");
            for b in &all[i + 1..] {
                assert!(a.iter().zip(b).filter(|(a, b)| a != b).count() > 400);
            }
        }
    }
}
