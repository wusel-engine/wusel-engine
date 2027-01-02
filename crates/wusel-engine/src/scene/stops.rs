// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the selected soldiers go: a line along their way and a small flag at each of their goals. The original shows
//! nothing of it.

use std::collections::HashMap;
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::military::Unit;
use wusel_game::orders::mv;
use wusel_game::path::{WalkerKind, coarse_path};

/// Whoever has his goals so near to those of another (steps) goes with him.
const TOGETHER: i32 = 16;
/// The land changes, and with it the ways: they are looked for again after so many ticks.
const FRESH: u32 = 150;
/// A way is found in pieces: at most so many.
const PIECES: usize = 12;
/// Whatever is no larger than this (steps) is walked around without a detour.
const SMALL: i32 = 3;
/// The line: on for so many pixels, then off.
const DASH: (f32, f32) = (9.0, 6.0);
/// From one dot of it to the next.
const STEP: f32 = 1.5;

/// Points of the map between its nodes.
type Point = [f32; 2];

/// The way of all who go together.
pub(super) struct Way {
    /// From where they are (or from one end to the other, if they go to and fro) to their last goal.
    pub line: Vec<Point>,
    pub flags: Vec<Pos>,
}

/// Those who go together.
struct Group {
    stops: Vec<Pos>,
    to_and_fro: bool,
    /// Where each of them is, and his own goals.
    them: Vec<(Pos, Vec<Pos>)>,
}

/// The ways found before.
#[derive(Default)]
pub(super) struct Known {
    ways: HashMap<(Pos, Pos), Vec<Pos>>,
    since: u32,
    sent: Sent,
}

/// Who got an order that has not happened yet: the flags stand where it was given.
type Sent = HashMap<Id, Await>;

struct Await {
    /// His goals before it, …
    before: Option<(Vec<Pos>, bool)>,
    /// … and himself after it.
    after: Unit,
    /// If nothing has happened by this tick, it was refused.
    until: u32,
}

impl Await {
    fn goes_on(&self, g: &Game, u: &Unit) -> bool {
        g.tick < self.until && goals(u) == self.before
    }
}

/// How the order to go `to` a place ([`wusel_game::game::Command::MoveUnits`]) changes the goals of one who is `at` another.
fn ordered(mut u: Unit, at: Pos, to: Pos, flags: u8) -> Unit {
    u.building = 0;
    if flags & mv::APPEND != 0 && u.dest.is_some() {
        u.queue.push_back(to);
    } else {
        u.queue.clear();
        u.dest = Some(to);
    }
    u.patrol = (flags & mv::PATROL != 0).then_some(at);
    u
}

/// The goals of one of them, and whether he goes to and fro. `None`: he has none.
fn goals(u: &Unit) -> Option<(Vec<Pos>, bool)> {
    let first = u.dest.filter(|_| u.building == 0)?;
    if let Some(other) = u.patrol {
        // (always in the same order, whichever way he goes just now)
        let (a, b) = if (first.y, first.x) < (other.y, other.x) { (first, other) } else { (other, first) };
        return Some((vec![a, b], true));
    }
    Some((std::iter::once(first).chain(u.queue.iter().copied()).collect(), false))
}

fn groups(g: &Game, units: &[Id], sent: &Sent) -> Vec<Group> {
    let mut all: Vec<Group> = Vec::new();
    for &id in units {
        let Some(u) = g.unit(id) else { continue };
        let u = sent.get(&id).filter(|s| s.goes_on(g, u)).map_or(u, |s| &s.after);
        let (Some(e), Some((stops, to_and_fro))) = (g.entities.get(id), goals(u)) else { continue };
        let near = |x: &Group| x.stops.len() == stops.len() && x.stops.iter().zip(&stops).all(|(a, b)| a.dist(*b) <= TOGETHER);
        match all.iter_mut().find(|x| x.to_and_fro == to_and_fro && near(x)) {
            Some(group) => group.them.push((e.pos, stops)),
            None => all.push(Group { stops: stops.clone(), to_and_fro, them: vec![(e.pos, stops)] }),
        }
    }
    all
}

/// That of all these places which is nearest to their middle.
fn middle(all: impl Iterator<Item = Pos> + Clone) -> Option<Pos> {
    let (x, y, n) = all.clone().fold((0, 0, 0), |(x, y, n), p| (x + p.x, y + p.y, n + 1));
    let middle = (n > 0).then(|| Pos::new(x / n, y / n))?;
    all.min_by_key(|p| p.dist(middle))
}

impl Known {
    /// These people are told to go there, and it takes less than `ticks` until that happens.
    pub fn note(&mut self, g: &Game, ids: &[Id], (to, flags): (Pos, u8), ticks: u32) {
        self.sent.retain(|_, s| g.tick < s.until);
        for &id in ids {
            let (Some(e), Some(u)) = (g.entities.get(id), g.unit(id)) else { continue };
            // (they do not hear it)
            if u.inside || u.guard || u.recruit.is_some() || u.spell.is_some() {
                continue;
            }
            let last = self.sent.get(&id).filter(|s| s.goes_on(g, u)).map_or(u, |s| &s.after);
            let after = ordered(last.clone(), e.pos, to, flags);
            self.sent.insert(id, Await { before: goals(u), after, until: g.tick + ticks });
        }
    }

    pub fn ways(&mut self, g: &Game, units: &[Id]) -> Vec<Way> {
        if units.is_empty() || !(self.since..self.since + FRESH).contains(&g.tick) {
            (self.since, self.ways) = (g.tick, HashMap::new());
        }
        let groups = groups(g, units, &self.sent);
        groups.iter().filter_map(|group| self.way(g, group)).collect()
    }

    fn way(&mut self, g: &Game, group: &Group) -> Option<Way> {
        let flags: Vec<Pos> = (0..group.stops.len()).filter_map(|i| middle(group.them.iter().map(|x| x.1[i]))).collect();
        let begin = middle(group.them.iter().map(|x| x.0)).filter(|_| !group.to_and_fro);
        let places: Vec<Pos> = begin.iter().chain(&flags).copied().collect();
        // (only where they are changes all the time)
        let first = begin.is_some();
        let mut line = vec![point(*places.first()?)];
        for (i, pair) in places.windows(2).enumerate() {
            let (from, to) = (pair[0], pair[1]);
            let part = if i == 0 && first { find(g, from, to) } else { self.ways.entry((from, to)).or_insert_with(|| find(g, from, to)).clone() };
            line.extend(round(from, &part));
        }
        Some(Way { line, flags })
    }
}

fn point(p: Pos) -> Point {
    [p.x as f32, p.y as f32]
}

/// The places on the way from there to here, the last one included; straight ahead where there is none.
fn find(g: &Game, from: Pos, to: Pos) -> Vec<Pos> {
    let (mut all, mut at) = (vec![from], from);
    for _ in 0..PIECES {
        let Some(part) = coarse_path(&g.world, g.tiling(), WalkerKind::Normal, at, to, false).filter(|p| !p.is_empty()) else { break };
        at = part[part.len() - 1];
        all.extend(part);
        if at == to {
            return straight(&all, |p| g.world.blocked(p));
        }
    }
    vec![to]
}

/// Without the places that they need not go by: they walk straight on where they can, a tree or a stone in the way or not.
fn straight(way: &[Pos], blocked: impl Fn(Pos) -> bool) -> Vec<Pos> {
    let clear = |a: Pos, b: Pos| {
        let n = a.dist(b).max(1);
        let on = |a: i32, b: i32, i: i32| a + ((b - a) as f32 * i as f32 / n as f32).round() as i32;
        let mut row = 0;
        (1..n).all(|i| {
            row = if blocked(Pos::new(on(a.x, b.x, i), on(a.y, b.y, i))) { row + 1 } else { 0 };
            row <= SMALL
        })
    };
    let (mut all, mut at) = (Vec::new(), 0);
    while at + 1 < way.len() {
        at = (at + 1..way.len()).rev().find(|&i| clear(way[at], way[i])).unwrap_or(at + 1);
        all.push(way[at]);
    }
    all
}

/// The same way without corners.
fn round(from: Pos, way: &[Pos]) -> Vec<Point> {
    let mid = |a: Point, b: Point, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let mut line: Vec<Point> = std::iter::once(from).chain(way.iter().copied()).map(point).collect();
    for _ in 0..3 {
        let inner = line.windows(2).flat_map(|p| [mid(p[0], p[1], 0.25), mid(p[0], p[1], 0.75)]);
        let (a, b) = (line[0], line[line.len() - 1]);
        line = std::iter::once(a).chain(inner).chain([b]).collect();
    }
    line.split_off(1)
}

/// Where the dots of a line lie that goes through these places of the picture. `k`: how large everything is drawn.
pub(super) fn dots(line: &[Point], k: f32) -> Vec<Point> {
    let mut all = Vec::new();
    let (mut gone, mut next) = (0.0, 0.0);
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]) / k;
        while next < gone + long {
            let t = (next - gone) / long;
            if next % (DASH.0 + DASH.1) < DASH.0 {
                all.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
            next += STEP;
        }
        gone += long;
    }
    all
}

/// Our pictures, drawn four times as large as they are shown.
pub(super) mod drawn {
    pub const FINE: u32 = 4;
    /// Of the flag, as it is shown; its foot is at the left below.
    pub const FLAG: (u32, u32) = (16, 24);
    /// So much larger is it on the land.
    pub const LARGE: f32 = 1.4;
    pub const FOOT: [f32; 2] = [3.0, 22.5];
    pub const DOT: u32 = 6;

    fn picture((w, h): (u32, u32), at: impl Fn(f32, f32) -> Option<[f32; 4]>) -> Vec<u8> {
        let k = FINE as f32;
        (0..w * h * FINE * FINE)
            .map(|i| ((i % (w * FINE)) as f32, (i / (w * FINE)) as f32))
            .flat_map(|(x, y)| at((x + 0.5) / k, (y + 0.5) / k).unwrap_or([0.0; 4]).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8))
            .collect()
    }

    /// The upper and the lower edge of the cloth at `x`: it waves a little and gets narrower.
    fn cloth(x: f32) -> (f32, f32) {
        let t = (x - 3.6) / 11.0;
        let wave = (t * 5.5).sin() * 0.9;
        (2.2 + wave + t * 2.2, 11.4 + wave - t * 3.2)
    }

    /// The pole and what is dark around the cloth.
    pub fn pole() -> Vec<u8> {
        picture(FLAG, |x, y| {
            let far = (x - FOOT[0]).abs();
            if (1.0..FOOT[1]).contains(&y) && far < 0.9 {
                let light = 0.75 - (x - FOOT[0] + 0.9) * 0.28;
                return Some([light, light * 0.78, light * 0.5, 1.0]);
            }
            let (top, bottom) = cloth(x);
            let rim = (0.2..FOOT[1] + 0.8).contains(&y) && far < 1.7 || (3.0..15.4).contains(&x) && (top - 0.9..bottom + 0.9).contains(&y);
            rim.then_some([0.07, 0.05, 0.04, 0.9])
        })
    }

    /// Only the cloth, white: it gets the colour of its owner.
    pub fn pennant() -> Vec<u8> {
        picture(FLAG, |x, y| {
            let (top, bottom) = cloth(x);
            let light = 0.8 + 0.2 * ((x - 3.6) * 0.62 + 1.0).cos() + (top - y) * 0.012;
            ((3.9..14.6).contains(&x) && (top..bottom).contains(&y)).then_some([light, light, light, 1.0])
        })
    }

    pub fn dot(radius: f32) -> Vec<u8> {
        let middle = DOT as f32 / 2.0;
        picture((DOT, DOT), |x, y| ((x - middle).hypot(y - middle) < radius).then_some([1.0; 4]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Pos = Pos { x: 10, y: 20 };
    const B: Pos = Pos { x: 50, y: 20 };

    #[test]
    fn whoever_goes_has_goals() {
        let mut u = Unit::new(1);
        assert_eq!(goals(&u), None);
        u.dest = Some(B);
        assert_eq!(goals(&u), Some((vec![B], false)));
        u.queue.push_back(A);
        assert_eq!(goals(&u), Some((vec![B, A], false)));
        u.queue.clear();
        u.patrol = Some(A);
        assert_eq!(goals(&u), Some((vec![A, B], true)));
        (u.dest, u.patrol) = (Some(A), Some(B));
        assert_eq!(goals(&u), Some((vec![A, B], true)), "the same on the way back");
        u.building = 3;
        assert_eq!(goals(&u), None, "on the way into a tower");
    }

    #[test]
    fn an_order_on_its_way_shows_where_it_leads() {
        let after = |u: &Unit, flags| goals(&ordered(u.clone(), A, B, flags));
        let mut u = Unit::new(1);
        assert_eq!(after(&u, 0), Some((vec![B], false)));
        assert_eq!(after(&u, mv::APPEND), Some((vec![B], false)), "he has nothing else to do");
        assert_eq!(after(&u, mv::PATROL), Some((vec![A, B], true)));
        u.dest = Some(Pos::new(70, 70));
        assert_eq!(after(&u, 0), Some((vec![B], false)));
        assert_eq!(after(&u, mv::APPEND), Some((vec![Pos::new(70, 70), B], false)));
        u.building = 3;
        assert_eq!(after(&u, mv::FORCED), Some((vec![B], false)), "he turns round");
    }

    #[test]
    fn a_line_begins_and_ends_where_it_should() {
        let line = round(A, &[Pos::new(30, 40), Pos::new(40, 30), B]);
        assert_eq!(line.last(), Some(&point(B)));
        assert!(line.windows(2).all(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) < 12.0), "{line:?}");
        assert_eq!(round(A, &[B]).last(), Some(&point(B)));
    }

    #[test]
    fn straight_on_where_they_can() {
        let (lake, mid) = (|p: Pos| (25..35).contains(&p.x) && (15..30).contains(&p.y), Pos::new(20, 33));
        let way = [A, Pos::new(12, 28), mid, Pos::new(40, 33), B];
        assert_eq!(straight(&way, |_| false), [B]);
        assert_eq!(straight(&way, |p| p.x == 30), [B], "a tree");
        let around = straight(&way, lake);
        assert!(around.len() > 1 && around.contains(&mid) && around.last() == Some(&B), "{around:?}");
    }

    #[test]
    fn dashes_have_gaps() {
        let dots = dots(&[[0.0, 0.0], [20.0, 0.0], [60.0, 0.0]], 1.0);
        let gaps: Vec<f32> = dots.windows(2).map(|p| p[1][0] - p[0][0]).filter(|d| *d > STEP + 0.1).collect();
        assert_eq!(gaps.len(), 3, "{dots:?}");
        assert!(gaps.iter().all(|d| (d - DASH.1).abs() <= STEP), "{gaps:?}");
        assert_eq!(super::dots(&[[5.0, 5.0]], 1.0), [[0.0; 2]; 0]);
        assert_eq!(super::dots(&[[5.0, 5.0], [5.0, 5.0]], 1.0), [[0.0; 2]; 0]);
    }

    #[test]
    fn the_middle_is_one_of_them() {
        assert_eq!(middle([A, B, Pos::new(32, 20)].into_iter()), Some(Pos::new(32, 20)));
        assert_eq!(middle(std::iter::empty()), None);
    }
}
