// SPDX-License-Identifier: GPL-3.0-or-later

//! Lines that allies draw on the land for each other (`wusel_match::signals`), the same in all
//! games: what is to be seen of them here, and what a hand that draws sends to the others. They
//! have the colour of whoever drew them and go away by themselves; a short press of the key
//! without moving takes away one's own.

use crate::options;
use crate::signals::is_muted;
use crate::sprite::{Batch, SpriteRef};
use std::collections::BTreeMap;
use wusel_match::signals::{Drawn, POINTS};
use wusel_match::{Match, Order};
use wusel_players::marks::Mark;

/// Seconds a line is seen after its last point, and the last ones, in which it fades.
const STAY: f32 = 60.0;
const FADE: f32 = 3.0;
/// Seconds between two pieces of a line for the others.
const SEND: f64 = 0.3;
/// So much is kept of what one player has drawn: lines, and points of all of them.
const LINES: usize = 24;
const LONG: usize = 600;
/// From here on it is another line: the pointer has jumped, or the map goes on at its other edge.
const LEAP: u16 = 48;
/// More pixels of the land than this between two neighbouring places: they are at opposite edges.
const PLACE: f32 = 300.0;
/// So many pieces that were sent may be on their way.
const SENT: usize = 400;
/// Width of a line, and of its dark edge.
const WIDTH: f32 = 4.5;
const EDGE: f32 = 7.5;

/// One line on the land.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub player: u8,
    pub color: [u8; 3],
    /// As in the order.
    pub points: Vec<[u16; 2]>,
    age: f32,
}

/// A hand that draws.
#[derive(Default)]
struct Hand {
    /// Not sent yet; `goes_on`: something of this line was.
    wait: Vec<[u16; 2]>,
    goes_on: bool,
    last: Option<[u16; 2]>,
    sent: f64,
    /// The line is on the land, and any since the key went down.
    begun: bool,
    any: bool,
}

/// The lines of a match as a scene or a table follows them.
#[derive(Default)]
pub struct Lines {
    all: Vec<Line>,
    /// The tick that was looked at last.
    after: Option<u32>,
    clock: f64,
    hands: BTreeMap<u8, Hand>,
    /// What was sent from here: it is on the land already.
    sent: Vec<(u8, Vec<[u16; 2]>, bool)>,
}

fn apart(a: [u16; 2], b: [u16; 2]) -> u16 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]))
}

impl Lines {
    /// The key is held and the pointer is there: what the others are to be told now. `at`: as in the
    /// order; `step`: a point follows when it is so many places from the last one.
    pub fn draw(&mut self, player: u8, color: [u8; 3], at: [u16; 2], step: u16) -> Vec<Order> {
        if !options::on("map_drawing") {
            return Vec::new();
        }
        let hand = self.hands.entry(player).or_default();
        let mut out = Vec::new();
        match hand.last {
            Some(last) if apart(last, at) < step.max(1) => {}
            Some(last) if apart(last, at) <= LEAP => {
                if !std::mem::replace(&mut hand.begun, true) {
                    self.all.push(Line { player, color, points: vec![last], age: 0.0 });
                    // (the first piece goes at once: the others see that somebody draws)
                    hand.sent = f64::NEG_INFINITY;
                }
                if let Some(line) = self.all.iter_mut().rev().find(|l| l.player == player) {
                    line.points.push(at);
                    line.age = 0.0;
                }
                hand.wait.push(at);
                (hand.last, hand.any) = (Some(at), true);
            }
            jumped => {
                if hand.begun {
                    out.extend(hand.piece());
                }
                (hand.wait, hand.goes_on, hand.begun, hand.last) = (vec![at], false, false, Some(at));
                hand.any |= jumped.is_some();
            }
        }
        if hand.begun && (hand.wait.len() >= POINTS || self.clock - hand.sent >= SEND) {
            hand.sent = self.clock;
            out.extend(hand.piece());
        }
        self.trim(player);
        self.told(player, out)
    }

    /// The key is up again: the rest of the line, or, if the pointer has not moved and `may_clear`,
    /// away with this player's lines.
    pub fn lift(&mut self, player: u8, may_clear: bool) -> Vec<Order> {
        let Some(mut hand) = self.hands.remove(&player) else { return Vec::new() };
        let mut out = Vec::new();
        if hand.any {
            out.extend(hand.piece().filter(|_| hand.begun));
        } else if may_clear && hand.last.is_some() && self.all.iter().any(|l| l.player == player) {
            self.all.retain(|l| l.player != player);
            out.push((Vec::new(), false));
        }
        self.told(player, out)
    }

    fn told(&mut self, player: u8, pieces: Vec<(Vec<[u16; 2]>, bool)>) -> Vec<Order> {
        self.sent.extend(pieces.iter().map(|(points, goes_on)| (player, points.clone(), *goes_on)));
        self.sent.drain(..self.sent.len().saturating_sub(SENT));
        pieces.into_iter().map(|(points, goes_on)| Order::Draw { points, goes_on }).collect()
    }

    /// The oldest ones of a player go when there are too many.
    fn trim(&mut self, player: u8) {
        let own = |all: &[Line]| all.iter().filter(|l| l.player == player).fold((0, 0), |(n, p), l| (n + 1, p + l.points.len()));
        while let (lines, points) = own(&self.all)
            && (lines > LINES || lines > 1 && points > LONG)
        {
            let Some(first) = self.all.iter().position(|l| l.player == player) else { return };
            self.all.remove(first);
        }
        if let Some(line) = self.all.iter_mut().find(|l| l.player == player && l.points.len() > LONG) {
            line.points.drain(..line.points.len() - LONG);
        }
    }

    /// Once per frame: what the others have drawn since the last one. `names`: of the people.
    pub fn look(&mut self, m: &Match, dt: f32, names: impl Fn() -> BTreeMap<u8, String>) {
        self.clock += f64::from(dt);
        self.all.iter_mut().for_each(|l| l.age += dt);
        self.all.retain(|l| l.age < STAY);
        let tick = m.tick();
        let after = self.after.replace(tick);
        // (the match began, was loaded or went back, or nobody wants to see them)
        let Some(after) = after.filter(|a| *a <= tick && options::on("map_drawing")) else {
            (self.all, self.sent) = (Vec::new(), Vec::new());
            self.hands.clear();
            return;
        };
        let come: Vec<&Drawn> = m.lines(after).collect();
        if come.is_empty() {
            return;
        }
        let names = names();
        for d in come {
            let own = self.sent.iter().position(|(p, points, goes_on)| (*p, points, *goes_on) == (d.player, &d.points, d.goes_on));
            if let Some(i) = own {
                self.sent.remove(i);
            } else if !names.get(&d.player).is_some_and(|n| is_muted(n)) {
                self.take(d, crate::table::color(m, d.player));
            }
        }
    }

    fn take(&mut self, d: &Drawn, color: [u8; 3]) {
        if d.points.is_empty() {
            return self.all.retain(|l| l.player != d.player);
        }
        match self.all.iter_mut().rev().find(|l| l.player == d.player && d.goes_on) {
            Some(line) => {
                line.points.extend(&d.points);
                line.age = 0.0;
            }
            None => self.all.push(Line { player: d.player, color, points: d.points.clone(), age: 0.0 }),
        }
        self.trim(d.player);
    }

    /// Those that a player is to see; `None`: everybody's.
    pub fn of<'a>(&'a self, m: &'a Match, viewer: Option<u8>) -> impl Iterator<Item = &'a Line> {
        self.all.iter().filter(move |l| l.points.len() > 1 && viewer.is_none_or(|v| m.is_shown(l.player, v)))
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// For the small maps of a player: every place a line goes over, the nearest ones once.
    pub fn marks(&self, m: &Match, viewer: Option<u8>) -> Vec<Mark> {
        let place = |at| viewer.map_or(at, |v| m.place_for(v, at));
        self.of(m, viewer).flat_map(|l| l.places(1).into_iter().map(move |at| Mark::dot(place(at).into(), l.color))).collect()
    }
}

impl Hand {
    /// What was not sent yet.
    fn piece(&mut self) -> Option<(Vec<[u16; 2]>, bool)> {
        let points = std::mem::take(&mut self.wait);
        let goes_on = std::mem::replace(&mut self.goes_on, true);
        (!points.is_empty()).then_some((points, goes_on))
    }
}

impl Line {
    fn strength(&self) -> f32 {
        ((STAY - self.age) / FADE).clamp(0.0, 1.0)
    }

    /// The places it goes over, one of every `step`.
    pub fn places(&self, step: u16) -> Vec<[u16; 2]> {
        let mut all: Vec<[u16; 2]> = self.points.first().copied().into_iter().collect();
        for w in self.points.windows(2) {
            let n = apart(w[0], w[1]).div_ceil(step.max(1)).max(1);
            let part = |i: usize, k: u16| {
                let (a, b) = (f32::from(w[0][i]), f32::from(w[1][i]));
                (a + (b - a) * f32::from(k) / f32::from(n)).round() as u16
            };
            all.extend((1..=n).map(|k| [part(0, k), part(1, k)]));
        }
        all.dedup();
        all
    }

    /// As it lies in a window. `at`: where its places are there; `zoom`: of the land.
    pub fn ink(&self, zoom: f32, at: impl Fn([u16; 2]) -> Option<[f32; 2]>) -> Vec<Ink> {
        let mut parts: Vec<Vec<[f32; 2]>> = vec![Vec::new()];
        let mut last: Option<([u16; 2], [f32; 2])> = None;
        for &p in &self.points {
            let Some(here) = at(p) else {
                last = None;
                continue;
            };
            let near = |(q, there): ([u16; 2], [f32; 2])| {
                (here[0] - there[0]).hypot(here[1] - there[1]) <= f32::from(apart(p, q) + 1) * PLACE * zoom.max(0.01)
            };
            if !last.is_some_and(near) {
                parts.push(Vec::new());
            }
            parts.last_mut().into_iter().for_each(|v| v.push(here));
            last = Some((p, here));
        }
        let ink = |points: Vec<[f32; 2]>| Ink { color: self.color, strength: self.strength(), points: round(&round(&points)) };
        parts.into_iter().filter(|p| p.len() > 1).map(ink).collect()
    }
}

/// A line as it is drawn, in pixels of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Ink {
    color: [u8; 3],
    strength: f32,
    points: Vec<[f32; 2]>,
}

/// Without its corners.
fn round(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let [first, .., last] = points else { return points.to_vec() };
    let between = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let cut = points.windows(2).flat_map(|w| [between(w[0], w[1], 0.25), between(w[0], w[1], 0.75)]);
    std::iter::once(*first).chain(cut).chain([*last]).collect()
}

/// Places along a line, so far from each other. What is beyond one edge of `open` is left out,
/// however far it goes: others say where their lines lead.
fn along(points: &[[f32; 2]], gap: f32, [x, y, w, h]: [f32; 4]) -> Vec<[f32; 2]> {
    let mut all: Vec<[f32; 2]> = points.first().copied().into_iter().collect();
    let mut left = gap;
    let sides = [(x, x + w), (y, y + h)];
    let beyond = |s: &[[f32; 2]]| (0..2).any(|i| s.iter().all(|p| p[i] < sides[i].0) || s.iter().all(|p| p[i] > sides[i].1));
    for s in points.windows(2).filter(|s| !beyond(s)) {
        let way = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
        let long = way[0].hypot(way[1]);
        let (mut from, mut to) = (0.0, long);
        for (i, side) in sides.iter().enumerate().filter(|(i, _)| way[*i] != 0.0) {
            let at = |edge: f32| (edge - s[0][i]) / way[i] * long;
            let (a, b) = (at(side.0), at(side.1));
            (from, to) = (f32::max(from, a.min(b)), f32::min(to, a.max(b)));
        }
        let first = left + ((from - left) / gap).ceil().max(0.0) * gap;
        let many = (((to - first) / gap).floor() + 1.0).max(0.0);
        for k in 0..many as usize {
            let part = (first + k as f32 * gap) / long;
            all.push([s[0][0] + way[0] * part, s[0][1] + way[1] * part]);
        }
        left = if to < long { gap } else { first + many * gap - long };
    }
    all
}

/// Lines in a view: `dot` is a white disc, `open` the part of the window where the land is seen,
/// `k` how large everything is there.
pub fn draw(batch: &mut Batch, dot: &SpriteRef, all: &[Ink], open: [f32; 4], k: f32) {
    let [x, y, w, h] = open;
    let seen = |p: &[f32; 2]| p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h;
    for ink in all {
        let [r, g, b] = ink.color;
        for (size, [r, g, b], a) in [(EDGE, [0; 3], 200.0), (WIDTH, [r, g, b], 255.0)] {
            let size = size * k;
            for p in along(&ink.points, size * 0.35, open).iter().filter(|p| seen(p)) {
                batch.push_rect(dot, [p[0] - size / 2.0, p[1] - size / 2.0, size, size], [r, g, b, (a * ink.strength) as u8]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [200, 0, 0];

    fn points(all: &[Order]) -> Vec<(usize, bool)> {
        all.iter().map(|o| if let Order::Draw { points, goes_on } = o { (points.len(), *goes_on) } else { panic!("{o:?}") }).collect()
    }

    /// What is drawn is there at once and goes to the others in pieces; a press that does not move
    /// takes it away.
    #[test]
    fn a_line_and_away_with_it() {
        crate::options::EVERY.set(Some(1));
        let mut l = Lines::default();
        assert!(l.draw(1, RED, [10, 10], 2).is_empty(), "one point is no line");
        assert!(l.draw(1, RED, [11, 10], 2).is_empty(), "too near");
        assert_eq!(points(&l.draw(1, RED, [12, 10], 2)), [(2, false)], "it begins at once");
        assert!(l.draw(1, RED, [14, 10], 2).is_empty(), "the rest waits a little");
        l.clock += 1.0;
        assert_eq!(points(&l.draw(1, RED, [16, 10], 2)), [(2, true)]);
        l.draw(1, RED, [18, 11], 2);
        assert_eq!(points(&l.lift(1, true)), [(1, true)]);
        assert_eq!((l.all.len(), l.all[0].points.len(), l.sent.len()), (1, 5, 3));
        // far away it is another line, and that is no wish to have them gone
        l.draw(1, RED, [20, 20], 2);
        l.draw(1, RED, [300, 20], 2);
        assert!(l.lift(1, true).is_empty() && l.all.len() == 1);
        l.draw(1, RED, [20, 20], 2);
        assert!(l.lift(1, false).is_empty() && l.all.len() == 1, "two fingers move the land");
        l.draw(1, RED, [20, 20], 2);
        assert_eq!(points(&l.lift(1, true)), [(0, false)]);
        assert!(l.is_empty() && l.lift(1, true).is_empty());
        l.draw(1, RED, [20, 20], 2);
        assert!(l.lift(1, true).is_empty(), "there is nothing left to take away");
        crate::options::EVERY.set(Some(0));
        l.draw(1, RED, [20, 20], 2);
        l.draw(1, RED, [30, 20], 2);
        assert!(l.is_empty() && l.lift(1, true).is_empty(), "nobody wants it");
    }

    /// A piece is never longer than the match takes, and what one player draws has an end.
    #[test]
    fn never_too_much() {
        crate::options::EVERY.set(Some(1));
        let mut l = Lines::default();
        let mut sent = Vec::new();
        for n in 0..3000u16 {
            sent.extend(points(&l.draw(2, RED, [n * 2, 5], 2)));
        }
        sent.extend(points(&l.lift(2, true)));
        assert!(sent.iter().all(|s| s.0 <= POINTS) && sent.iter().map(|s| s.0).sum::<usize>() == 3000);
        assert_eq!(sent.iter().filter(|s| !s.1).count(), 1);
        assert_eq!(l.all[0].points.len(), LONG);
        for n in 0..60 {
            l.draw(2, RED, [n, n], 2);
            l.draw(2, RED, [n + 4, n], 2);
            l.lift(2, true);
        }
        assert_eq!(l.all.len(), LINES);
    }

    #[test]
    fn what_others_draw() {
        let mut l = Lines::default();
        let d = |points: &[[u16; 2]], goes_on| Drawn { player: 3, points: points.to_vec(), goes_on, tick: 1 };
        l.take(&d(&[[1, 1], [3, 1]], false), RED);
        l.take(&d(&[[5, 1]], true), RED);
        l.take(&d(&[[9, 9], [9, 7]], false), RED);
        assert_eq!(l.all.iter().map(|l| l.points.len()).collect::<Vec<_>>(), [3, 2]);
        assert_eq!(l.all[0].places(1), [[1, 1], [2, 1], [3, 1], [4, 1], [5, 1]]);
        l.take(&d(&[], false), RED);
        assert!(l.is_empty());
        // whoever came later sees the rest of a line that had begun
        l.take(&d(&[[5, 1], [6, 1]], true), RED);
        assert_eq!(l.all.len(), 1);
    }

    /// Where a map without edges goes on at its other side the line is cut, not drawn across.
    #[test]
    fn around_the_world() {
        let line = Line { player: 1, color: RED, points: vec![[1, 1], [2, 1], [3, 1], [4, 1]], age: 0.0 };
        let at = |p: [u16; 2]| Some([if p[0] > 2 { 9000.0 } else { 0.0 } + 50.0 * f32::from(p[0]), 0.0]);
        let ink = line.ink(1.0, at);
        assert_eq!(ink.len(), 2);
        assert_eq!((ink[0].points[0], ink[1].points.last().copied()), ([50.0, 0.0], Some([9200.0, 0.0])));
        assert!(line.ink(1.0, |p| (p[0] < 2).then_some([0.0; 2])).is_empty());
        let dots = along(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [10.0, 9e9], [0.0, 9e9]], 2.0, [0.0, 0.0, 20.0, 5.0]);
        assert_eq!((dots.len(), dots[5], dots.last().copied()), (8, [10.0, 0.0], Some([10.0, 4.0])));
        // only what is seen of a line that comes from far away and goes far away
        let dots = along(&[[-9e6, 2.5], [9e6, 2.5]], 2.0, [0.0, 0.0, 20.0, 5.0]);
        assert!((9..14).contains(&dots.len()) && dots[1..].iter().all(|p| (-2.0..22.0).contains(&p[0])), "{dots:?}");
    }
}
