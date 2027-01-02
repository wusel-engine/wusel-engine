// SPDX-License-Identifier: GPL-3.0-or-later

//! Signals between allies (`wusel_match::signals`), the same in all games: which ones are to be
//! seen here, and how they look. A place that is in view gets rings on the ground and a pin in
//! the sender's colour above it, one that is not a pin at the edge that points there. All
//! pictures are made here.

use crate::gpu::Gpu;
use crate::options;
use crate::pencil::{self, Ink};
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use wusel_gpu::Camera;
use wusel_input::action::Action;
use wusel_input::feel::Radial;
use wusel_input::ring::HOLD;
use wusel_match::signals::{Shown, Signal};
use wusel_match::{Match, Order};
use wusel_players::color::ink;
use wusel_players::fingers::{Symbol, line as stroke, shape, slab};
use wusel_players::marks::Mark;
use wusel_sound::signal::Kind;

/// Seconds a signal is seen.
pub const STAY: f32 = 6.0;
/// It fades away in the last ones.
const FADE: f32 = 0.6;
/// So many signals a player can give in so many seconds, and no more of one are shown. (The match
/// counts, too, but in its own time, which can be a faster one.)
pub const MOST: (usize, f64) = (wusel_match::signals::MOST, 10.0);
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
        Signal::Look | Signal::Gather | Signal::Coming => Kind::Look,
        Signal::Attack | Signal::Back => Kind::Attack,
        Signal::Help | Signal::Careful => Kind::Help,
    }
}

/// The line among the messages.
pub fn line(signal: Signal, who: &str) -> String {
    match signal {
        Signal::Look => tr!("signal-look", who = who),
        Signal::Attack => tr!("signal-attack", who = who),
        Signal::Help => tr!("signal-help", who = who),
        Signal::Careful => tr!("signal-careful", who = who),
        Signal::Gather => tr!("signal-gather", who = who),
        Signal::Coming => tr!("signal-coming", who = who),
        Signal::Back => tr!("signal-back", who = who),
    }
}

/// What it is called in the wheel.
pub(crate) fn name(signal: Signal) -> String {
    match signal {
        Signal::Look => tr!("wheel-look"),
        Signal::Attack => tr!("wheel-attack"),
        Signal::Help => tr!("wheel-help"),
        Signal::Careful => tr!("wheel-careful"),
        Signal::Gather => tr!("wheel-gather"),
        Signal::Coming => tr!("wheel-coming"),
        Signal::Back => tr!("wheel-back"),
    }
}

/// Its sign on the button for fingers.
pub fn symbol(signal: Signal) -> Symbol {
    match signal {
        Signal::Look => Symbol::Look,
        Signal::Attack => Symbol::Attack,
        Signal::Help => Symbol::Help,
        // (these are only in the wheel)
        Signal::Careful | Signal::Gather | Signal::Coming | Signal::Back => Symbol::Signals,
    }
}

/// Its sign on the land and in the wheel: how far a place is from the edge of that, negative within.
/// From -1 to 1 both ways.
fn sign(signal: Signal, x: f32, y: f32) -> f32 {
    match signal {
        Signal::Look | Signal::Attack | Signal::Help => shape(symbol(signal), x, y),
        // a triangle with an exclamation mark
        Signal::Careful => {
            let sides = (1.55 * x.abs() - 0.88 * (y + 0.86)) / 1.55f32.hypot(0.88);
            let mark = stroke(x, y, [0.0, -0.26], [0.0, 0.18]) - 0.1;
            let dot = x.hypot(y - 0.46) - 0.11;
            sides.max(y - 0.69).max(-mark.min(dot))
        }
        // a flag
        Signal::Gather => {
            let pole = stroke(x, y, [-0.5, -0.8], [-0.5, 0.8]) - 0.09;
            let foot = stroke(x, y, [-0.74, 0.8], [-0.26, 0.8]) - 0.09;
            let cut = 0.7 * ((y + 0.34).abs() - (x - 0.4));
            let cloth = slab(x - 0.14, y + 0.34, 0.64, 0.42).max(-cut);
            pole.min(foot).min(cloth)
        }
        // an arrow down to a line
        Signal::Coming => {
            let shaft = slab(x, y + 0.44, 0.2, 0.4);
            let tip = ((x.abs() + y - 0.52) * std::f32::consts::FRAC_1_SQRT_2).max(-0.1 - y);
            let ground = stroke(x, y, [-0.62, 0.74], [0.62, 0.74]) - 0.11;
            shaft.min(tip).min(ground)
        }
        // an arrow that turns round
        Signal::Back => {
            const WIDE: f32 = 0.14;
            let upper = stroke(x, y, [-0.3, -0.34], [0.26, -0.34]) - WIDE;
            let bend = (((x - 0.26).hypot(y - 0.1) - 0.44).abs() - WIDE).max(0.26 - x);
            let lower = stroke(x, y, [0.26, 0.54], [-0.5, 0.54]) - WIDE;
            let tip = (((y + 0.34).abs() - (x + 0.84)) * std::f32::consts::FRAC_1_SQRT_2).max(x + 0.34);
            upper.min(bend).min(lower).min(tip)
        }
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
    /// Seconds it is seen.
    stay: f32,
    /// A script of the match shows it, no ally: to be seen without signals, too.
    of_script: bool,
}

/// Of the signs that a script sets, which are nobody's.
const OF_SCRIPT: [u8; 3] = [255, 236, 140];
/// So many of them at once: a script may set one in every tick.
const MOST_OF_SCRIPT: usize = 50;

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
    /// What was given here: by whom, when, what, and whether it has come back.
    given: Vec<(u8, f64, Signal, [u16; 2], bool)>,
    /// What has come: from whom, when.
    come: Vec<(u8, f64)>,
}

impl Signals {
    /// Whether a player may give another one now; if so it counts. `at`: as in the order.
    pub fn give(&mut self, player: u8, signal: Signal, at: [u16; 2]) -> Option<Vec<Order>> {
        let now = self.clock;
        self.given.retain(|g| now - g.1 < 2.0 * MOST.1);
        let lately = self.given.iter().filter(|g| g.0 == player && now - g.1 < MOST.1).count();
        if !options::on("signals") || lately >= MOST.0 {
            return None;
        }
        self.given.push((player, now, signal, at, false));
        Some(signal.orders(at))
    }

    /// Once per frame: what has come since the last one. `names`: of the people.
    pub fn look(&mut self, m: &Match, dt: f32, names: impl Fn() -> BTreeMap<u8, String>) -> Vec<New> {
        self.clock += f64::from(dt);
        self.seen.iter_mut().for_each(|s| s.age += dt);
        self.seen.retain(|s| s.age < s.stay);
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
        let (names, mut new, now) = (names(), Vec::new(), self.clock);
        self.come.retain(|c| now - c.1 < MOST.1);
        for shown in come.into_iter().filter(|s| !names.get(&s.player).is_some_and(|n| is_muted(n))) {
            // (whatever another machine lets through)
            if self.come.iter().filter(|c| c.0 == shown.player).count() >= MOST.0 {
                continue;
            }
            self.come.push((shown.player, now));
            let color = crate::table::color(m, shown.player);
            self.seen.push(Seen { shown, color, age: 0.0, stay: STAY, of_script: false });
            let given = self.given.iter_mut().find(|g| (g.0, g.2, g.3, g.4) == (shown.player, shown.signal, shown.at, false));
            new.push(New { shown, own: given.map(|g| g.4 = true).is_some() });
        }
        new
    }

    /// One of somebody who watches a replay together with others: for everybody who does, whatever
    /// they see. (It has no player.)
    pub fn show(&mut self, signal: Signal, at: [u16; 2], color: [u8; 3]) {
        self.seen.push(Seen { shown: Shown { player: 0, signal, at, tick: 0 }, color, age: 0.0, stay: STAY, of_script: false });
    }

    /// One that a script sets for a player for so many seconds, in place of the one that is there;
    /// `None`: for whoever watches.
    pub fn point(&mut self, player: Option<u8>, at: [u16; 2], stay: f32) {
        let shown = Shown { player: player.unwrap_or(0), signal: Signal::Look, at, tick: 0 };
        self.seen.retain(|s| !s.of_script || s.shown != shown);
        if self.seen.iter().filter(|s| s.of_script).count() >= MOST_OF_SCRIPT
            && let Some(oldest) = self.seen.iter().position(|s| s.of_script)
        {
            self.seen.remove(oldest);
        }
        self.seen.push(Seen { shown, color: OF_SCRIPT, age: 0.0, stay, of_script: true });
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
        self.of(m, viewer).map(|s| Mark { at: place(s).into(), color: s.color, age: s.age, dot: false }).collect()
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
/// The signs of the signals.
const SIGNS: usize = 1;
/// Pins; the first one points to the right, the others go on clockwise.
const PINS: usize = SIGNS + Signal::ALL.len();
const DISC: usize = PINS + WAYS;
/// The same without an edge, for lines.
const DOT: usize = DISC + 1;

/// Size of a pin's picture against that of its round part, and how far the tip is from the
/// middle of that.
const PIN: f32 = 2.6;
const TIP: f32 = 0.95;

/// How a signal looks in a view. `at`: its place in the window; `open`: the part of the window
/// where the view's land is seen; `k`: 1 for a small window; `lines`: so high are the
/// messages at the upper edge; `edge_used`: where others are at the edge.
fn stamps(s: &Seen, at: [f32; 2], open: [f32; 4], k: f32, lines: f32, edge_used: &mut Vec<[f32; 2]>) -> Vec<Stamp> {
    let size = 30.0 * k;
    let fade = ((s.stay - s.age) / FADE).clamp(0.0, 1.0);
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
        all.push(picture(SIDE / 4, |x, y| (x.hypot(y) - 0.9, 0.0)));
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

    /// The wheel with all signals, each on a disc of its own.
    pub fn draw_wheel(&self, batch: &mut Batch, wheel: &Wheel) {
        for (signal, [x, y], chosen) in wheel.signs() {
            let size = wheel.size * if chosen { 1.15 } else { 1.0 };
            let ([r, g, b], on_it) = if chosen { ([255, 214, 90], [0, 0, 0, 255]) } else { ([66, 52, 40], [255; 4]) };
            let square = |size: f32| [x - size / 2.0, y - size / 2.0, size, size];
            batch.push_rect(&self.0[DISC], square(size), [r, g, b, 235]);
            batch.push_rect(&self.0[SIGNS + signal as usize], square(size * 0.6), on_it);
        }
    }

    /// Lines that somebody has drawn, below the signals.
    pub fn draw_lines(&self, batch: &mut Batch, all: &[Ink], open: [f32; 4], k: f32) {
        pencil::draw(batch, &self.0[DOT], all, open, k);
    }

    /// On the small map: a place that a line goes over.
    pub fn draw_dot(&self, batch: &mut Batch, [r, g, b]: [u8; 3], at: [f32; 2]) {
        const SIDE: f32 = 3.0;
        batch.push_rect(&self.0[DOT], [at[0] - SIDE / 2.0, at[1] - SIDE / 2.0, SIDE, SIDE], [r, g, b, 255]);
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

/// Who holds what opens the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Key,
    /// Its stick points, not its pointer.
    Pad,
    Finger,
}

/// The wheel with more signals, as long as a key, a button or a finger is held.
pub struct Wheel {
    /// The place that is shown, in the view, and the middle of the wheel: that place, unless the
    /// wheel would not fit there.
    pub at: (f32, f32),
    middle: [f32; 2],
    /// Of one sign.
    size: f32,
    pub by: By,
    /// What is given without choosing.
    plain: Signal,
    since: Instant,
    radial: Radial,
}

impl Wheel {
    /// From the top on, clockwise. In the middle is the plain one.
    const ROUND: [Signal; 6] = [Signal::Attack, Signal::Careful, Signal::Coming, Signal::Gather, Signal::Back, Signal::Help];
    /// From the middle to the middle of a sign, in sizes of that.
    const FAR: f32 = 1.5;

    /// `open`: the part of the view that no panel covers; `size`: of one sign.
    pub fn new(at: (f32, f32), [x, y, w, h]: [f32; 4], size: f32, by: By, plain: Signal) -> Self {
        // (so much with the name above it)
        let room = size * (Self::FAR + 0.6);
        let size = if 2.0 * room > w.min(h) { size * w.min(h) / (2.0 * room) } else { size };
        let room = size * (Self::FAR + 0.6);
        let fit = |v: f32, from: f32, long: f32| v.clamp(from + room, (from + long - room).max(from + room));
        let middle = [fit(at.0, x, w), fit(at.1, y, h)];
        Self { at, middle, size, by, plain, since: Instant::now(), radial: Radial::new(Self::ROUND.len(), 1) }
    }

    /// A short press gives the plain signal, and no wheel is seen.
    pub fn is_shown(&self) -> bool {
        self.by == By::Finger || self.seconds() >= HOLD
    }

    fn seconds(&self) -> f64 {
        self.since.elapsed().as_secs_f64()
    }

    /// The pointer or the finger is there.
    pub fn point(&mut self, (x, y): (f32, f32)) {
        let far = self.size * Self::FAR;
        self.turn((x - self.at.0) / far, (y - self.at.1) / far);
    }

    /// A direction; 1: as far as the signs are.
    pub fn turn(&mut self, x: f32, y: f32) {
        let now = self.seconds();
        self.radial.point(x, y, now);
    }

    pub fn chosen(&self) -> Signal {
        let turned = self.radial.chosen().filter(|_| self.is_shown());
        turned.and_then(|(_, n)| Self::ROUND.get(n).copied()).unwrap_or(self.plain)
    }

    /// Each with its place, and whether it is chosen.
    fn signs(&self) -> impl Iterator<Item = (Signal, [f32; 2], bool)> + use<> {
        let (chosen, [x, y], far) = (self.chosen(), self.middle, self.size * Self::FAR);
        let round = (0u8..).zip(Self::ROUND).map(move |(n, signal)| {
            let (sin, cos) = (f32::from(n) / Self::ROUND.len() as f32 * std::f32::consts::TAU).sin_cos();
            (signal, [x + sin * far, y - cos * far])
        });
        // (an armed one of the six is not there twice)
        let plain = (!Self::ROUND.contains(&self.plain)).then_some((self.plain, [x, y]));
        round.chain(plain).map(move |(s, at)| (s, at, s == chosen))
    }

    /// What is chosen, and where that stands: in the middle, and its lower and upper edge.
    pub fn name(&self) -> (String, [f32; 3]) {
        let [x, y] = self.middle;
        let far = self.size * (Self::FAR + 0.6);
        (name(self.chosen()), [x, y - far, y + far])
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
    pub lines: Vec<Ink>,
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

    pub fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, (w, h): (u32, u32), signals: &Signals, m: &Match, eyes: &[Eye]) {
        self.batch.clear();
        for e in eyes {
            let k = scale(e.height);
            self.pictures.draw_lines(&mut self.batch, &e.lines, e.open, k);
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
        let shown = Shown { player: 1, signal: Signal::Attack, at: [3, 4], tick: 9 };
        Seen { shown, color: [200, 0, 0], age, stay: STAY, of_script: false }
    }

    /// Those of scripts stay as long as they say, one at a place, and not too many.
    #[test]
    fn signs_of_scripts() {
        let mut all = Signals::default();
        for _ in 0..3 {
            all.point(Some(1), [3, 4], 20.0);
        }
        assert_eq!(all.seen.len(), 1);
        let fade = |s: &Seen| stamps(s, [400.0, 300.0], [0.0, 0.0, 800.0, 600.0], 1.0, 0.0, &mut Vec::new()).iter().map(|s| s.2[3]).max();
        all.grow(STAY + 1.0);
        assert_eq!(fade(&all.seen[0]), Some(255));
        all.grow(20.0);
        assert_eq!(fade(&all.seen[0]), Some(0));
        (0..500).for_each(|n| all.point(Some(1), [n, 4], 20.0));
        assert_eq!((all.seen.len(), all.seen.last().unwrap().shown.at), (MOST_OF_SCRIPT, [499, 4]));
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

    /// Ten in ten seconds and no more, and they are known again when they come back.
    #[test]
    fn not_more_than_ten() {
        let mut all = Signals::default();
        for n in 0..10 {
            all.clock = f64::from(n) * 0.5;
            assert_eq!(all.give(1, Signal::Careful, [n, 4]).map(|o| o.len()), Some(2), "{n}");
        }
        assert!(all.give(1, Signal::Look, [3, 4]).is_none());
        assert!(all.give(2, Signal::Look, [3, 4]).is_some(), "somebody else at this screen");
        all.clock = 10.1;
        assert!(all.give(1, Signal::Look, [3, 4]).is_some());
        assert!(all.give(1, Signal::Look, [5, 4]).is_none());
    }

    /// Whoever only presses gives the plain one; whoever holds and points gets what lies there, also at
    /// an edge, where the wheel stands beside the place.
    #[test]
    fn the_wheel() {
        let open = [200.0, 0.0, 800.0, 600.0];
        for at in [(600.0, 300.0), (201.0, 2.0), (999.0, 599.0)] {
            let mut w = Wheel::new(at, open, 40.0, By::Finger, Signal::Look);
            assert_eq!((w.chosen(), w.signs().count()), (Signal::Look, 7));
            for (_, [x, y], _) in w.signs() {
                assert!(x >= open[0] + 20.0 && x <= open[0] + open[2] - 20.0 && y >= 20.0 && y <= open[3] - 20.0, "{at:?}: {x} {y}");
            }
            for (signal, [x, y], _) in w.signs().take(6).collect::<Vec<_>>() {
                w.point((at.0 + x - w.middle[0], at.1 + y - w.middle[1]));
                assert_eq!(w.chosen(), signal);
                assert_eq!(w.signs().filter(|s| s.2).map(|s| s.0).collect::<Vec<_>>(), [signal]);
            }
        }
        let mut short = Wheel::new((600.0, 300.0), open, 40.0, By::Key, Signal::Look);
        short.point((600.0, 100.0));
        assert_eq!((short.is_shown(), short.chosen()), (false, Signal::Look), "the mouse was moving while the key was pressed");
        let armed = Wheel::new((600.0, 300.0), open, 40.0, By::Finger, Signal::Help);
        assert_eq!((armed.chosen(), armed.signs().count()), (Signal::Help, 6));
    }

    /// The signs fill their pictures and can be told apart.
    #[test]
    fn all_signs() {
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
