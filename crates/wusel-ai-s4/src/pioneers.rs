// SPDX-License-Identifier: GPL-3.0-or-later

//! Pioneers take the land no tower gets: a piece of mountain with ore, or a road over the mountain, so
//! that a tower can be built behind it. RobS4's rule: only where the plan needs land, and only where a
//! tower cannot stand or is not worth it.

use serde::{Deserialize, Serialize};
use crate::SECOND;
use crate::order::b;
use crate::view::View;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::{good, settler};
use wusel_game::specialists::PIONEER;

/// They take the land so far around their goal: enough for a mine and the way to it.
const AROUND: usize = 7;

#[derive(Default, Serialize, Deserialize)]
pub struct Pioneers {
    asked: u32,
    /// Where they were sent last, and when.
    sent: Option<(Pos, u32)>,
    /// The place of the next gold mine they dig out, since when, and those given up.
    mine: Option<(Pos, u32)>,
    given_up: Vec<Pos>,
    dug: Vec<Pos>,
    searched: u32,
    /// The mine they are digging out until it hangs together with the town, since when, and what each of them does.
    link: Option<(Pos, u32)>,
    tasks: std::collections::BTreeMap<u32, (Pos, u32)>,
    /// The places dug out where the next gold mines can be built at once.
    ready: Vec<Pos>,
    /// The doors of the mines dug out whose way is still to be made two fields wide, and since when.
    roads: Vec<(Pos, u32)>,
    /// When the next mine beside that one was looked for last.
    looked: u32,
    /// How long the gold smelters have been waiting for ore, up to a minute and a half.
    hungry: u32,
    /// All gold ore of the settlement, every half minute for four minutes.
    ore: std::collections::VecDeque<(u32, u32)>,
}

/// What lies about of it, and what the smelters still have.
pub(crate) fn all_gold_ore(g: &Game, v: &View) -> u32 {
    let inside = v.houses.iter().filter(|h| h.btype == b::SMELTGOLD).filter_map(|h| g.entities.building(h.id)).flat_map(|x| x.piles.iter()).filter_map(|p| g.entities.pile(*p));
    v.has(good::GOLDORE) + inside.filter(|p| p.good == good::GOLDORE && p.role == wusel_game::entity::PileRole::Deliver).map(|p| u32::from(p.amount)).sum::<u32>()
}

/// The part of the gold smelters that stand without ore, in percent, and nothing lies about for them.
fn without_gold_ore(g: &Game, v: &View) -> u32 {
    let smelters: Vec<_> = v.houses.iter().filter(|h| h.btype == b::SMELTGOLD && h.built && h.manned).collect();
    if smelters.is_empty() || v.has(good::GOLDORE) >= 4 {
        return 0;
    }
    let empty = |h: &&&crate::view::House| {
        let piles = || g.entities.building(h.id).into_iter().flat_map(|x| x.piles.iter().filter_map(|p| g.entities.pile(*p)));
        piles().any(|p| p.good == good::GOLDORE && p.amount == 0 && p.role == wusel_game::entity::PileRole::Deliver)
    };
    (smelters.iter().filter(empty).count() * 100 / smelters.len()) as u32
}

impl Pioneers {
    /// The next field of the road from its own land to `goal` that is nobody's, and then those around the goal.
    pub fn next(g: &Game, v: &View, goal: Pos) -> Option<Pos> {
        let mine = |p: Pos| g.world.inside(p) && g.world.owner_at(p) == v.player;
        let open = |p: Pos| g.world.inside(p) && g.world.owner_at(p) == 0 && g.world.ground[g.world.idx(p)] >> 4 != 0;
        // (from the nearest field of the land the town lives on)
        let from = (0..g.world.owner.len()).step_by(3).filter(|i| g.world.owner[*i] == v.player).map(|i| g.world.pos(i)).filter(|p| g.eco_of(*p) == v.eco).min_by_key(|p| (p.dist(goal), p.y, p.x))?;
        let steps = from.dist(goal).max(1);
        let at = |a: i32, b: i32, k: i32| a + ((b - a) * k * 2 + steps).div_euclid(steps * 2);
        let road = (0..=steps).map(|k| Pos::new(at(from.x, goal.x, k), at(from.y, goal.y, k)));
        let around = || Spiral::get().up_to(AROUND).iter().map(|e| goal.offset(e.dx.into(), e.dy.into()));
        // (RobS4, 31 December: first the spot itself, until a mine fits there, then a thin line to its own land)
        let fits = around().filter(|p| mine(*p)).any(|p| [b::GOLDMINE, b::IRONMINE, b::COALMINE].iter().any(|t| g.check_build(v.player, *t, p).is_some()));
        let spot = || around().find(|p| open(*p));
        let line = || road.clone().rev().find(|p| open(*p));
        if fits { line().or_else(spot) } else { spot().or_else(line) }
    }

    /// The fields a gold mine at `at` needs, if it could stand there on its own land.
    pub(crate) fn plot(g: &Game, v: &View, at: Pos) -> Option<Vec<Pos>> {
        use wusel_game::world::flag;
        let info = g.building_info(v.tribe, b::GOLDMINE)?;
        let w = &g.world;
        let fits = |c: &Pos| {
            w.inside(*c) && {
                let i = w.idx(*c);
                let ground = w.ground[i];
                w.flags[i] & flag::PLACEMENT == 0 && (w.owner[i] == 0 || w.owner[i] == v.player) && (ground == 0x11 || ground >> 4 == 2) && !w.blocked(*c)
            }
        };
        let cells: Vec<Pos> = info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).chain([at]).collect();
        cells.iter().all(fits).then_some(cells)
    }

    /// The gold mine that is won with the least digging for what it yields: looked for again and again, as
    /// towers and pioneers change what is missing.
    fn next_mine(&mut self, g: &Game, v: &View) -> Option<Pos> {
        let theirs = |p: Pos| g.world.owner_at(p) == v.player && g.eco_of(p) == v.eco;
        if let Some((p, since)) = self.mine {
            let taken = Self::plot(g, v, p).is_none();
            let done = taken || g.check_build(v.player, b::GOLDMINE, p).is_some() && theirs(p);
            if !done && g.tick < since + 300 * SECOND {
                return Some(p);
            }
            if done { self.dug.push(p) } else { self.given_up.push(p) }
            self.mine = None;
            self.looked = 0;
        }
        if self.looked + 30 * SECOND > g.tick && self.looked > 0 {
            return None;
        }
        self.looked = g.tick;
        let own: Vec<Pos> = (0..g.world.owner.len()).step_by(3).filter(|i| g.world.owner[*i] == v.player).map(|i| g.world.pos(i)).filter(|p| g.eco_of(*p) == v.eco).collect();
        let far = 40;
        let mines: Vec<Pos> = v.houses.iter().filter(|h| h.btype == b::GOLDMINE).map(|h| h.pos).chain(self.dug.iter().copied()).collect();
        let (wide, high, step) = (g.world.w, g.world.h, 3);
        let mut best: Option<(i32, Pos)> = None;
        for y in (0..high).step_by(step) {
            for x in (0..wide).step_by(step) {
                let p = Pos::new(x, y);
                let i = g.world.idx(p);
                // (gold is what the mountain holds there)
                if g.world.ground[i] >> 4 != 2 || g.world.owner[i] != 0 && g.world.owner[i] != v.player || g.world.near_edge(p, 16) {
                    continue;
                }
                let Some(e) = g.expected_at(v.player, b::GOLDMINE, p, (0, 0)).filter(|e| e.percent() as i32 >= 8) else { continue };
                if mines.iter().any(|q| q.dist(p) < 8) || self.link.is_some_and(|l| l.0.dist(p) < 8) || self.given_up.iter().any(|q| q.dist(p) < 6) {
                    continue;
                }
                let way = own.iter().map(|q| q.dist(p)).min().unwrap_or(999);
                if way > far {
                    continue;
                }
                let Some(cells) = Self::plot(g, v, p) else { continue };
                let missing = cells.iter().filter(|c| g.world.owner_at(**c) != v.player).count() as i32;
                if missing == 0 && way <= 2 {
                    continue;
                }
                let score = e.percent() as i32 * 1000 / (missing + way * 2 + 20);
                if best.is_none_or(|x| score > x.0) {
                    best = Some((score, p));
                }
            }
        }
        self.mine = best.map(|x| (x.1, g.tick));
        best.map(|x| x.1)
    }

    /// Its own fields first, then a thin line to the town.
    fn next_of(g: &Game, v: &View, at: Pos) -> Option<Pos> {
        let open = |p: &Pos| g.world.owner_at(*p) == 0;
        Self::plot(g, v, at)?.into_iter().find(open).or_else(|| Self::next(g, v, at))
    }

    /// Whether it is gold they are sent for.
    fn is_gold(g: &Game, goal: Pos) -> bool {
        let of = |kind: u8| Spiral::get().up_to(8).iter().map(|e| goal.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c) && g.world.resource[g.world.idx(*c)] >> 4 == kind).count();
        of(3) > of(1).max(of(2))
    }

    /// The best place for a gold mine around there that is not yet to be reached.
    fn best_place(&self, g: &Game, v: &View, goal: Pos) -> Option<Pos> {
        let least = 8;
        let free = |p: &Pos| !v.houses.iter().any(|h| h.btype == b::GOLDMINE && h.pos.dist(*p) < 8) && !self.given_up.iter().any(|q| q.dist(*p) < 6);
        let mut all = Spiral::get().up_to(14).iter().filter(|e| (e.dx + e.dy) % 2 == 0).map(|e| goal.offset(e.dx.into(), e.dy.into())).filter(|p| g.world.inside(*p) && !g.world.near_edge(*p, 16) && free(p)).filter_map(|p| {
            let e = g.expected_at(v.player, b::GOLDMINE, p, (0, 0)).filter(|e| e.percent() as i32 >= least)?;
            let cells = Self::plot(g, v, p)?;
            let missing = cells.iter().filter(|c| g.world.owner_at(**c) != v.player).count() as i32;
            Some((e.percent() as i32 * 4 - missing - p.dist(goal), p))
        }).collect::<Vec<_>>();
        // (RobS4, 1 January: all mines of a field together are to reach as much gold as they can)
        all.sort_by_key(|x| (-x.0, x.1.y, x.1.x));
        all.truncate(40);
        let mut field = crate::ground::GoldField::new(g, v);
        all.into_iter().map(|(s, p)| (s - field.loss(p) * 4, p)).max_by_key(|x| (x.0, x.1.y, x.1.x)).map(|x| x.1)
    }

    /// The fields that are missing on the way from there to the town which costs the fewest.
    fn way(g: &Game, v: &View, from: Pos) -> Vec<Pos> {
        use wusel_game::grid::DIRS;
        let w = &g.world;
        let open = |p: Pos| w.inside(p) && !w.blocked(p) && w.ground[w.idx(p)] >> 4 != 0 && (w.owner_at(p) == 0 || w.owner_at(p) == v.player);
        let mut cost = std::collections::HashMap::<Pos, (u32, Pos)>::from([(from, (0, from))]);
        let mut next = std::collections::BinaryHeap::from([(std::cmp::Reverse(0u32), from.y, from.x)]);
        while let Some((std::cmp::Reverse(c), y, x)) = next.pop() {
            let p = Pos::new(x, y);
            if cost[&p].0 < c {
                continue;
            }
            if w.owner_at(p) == v.player && g.eco_of(p) == v.eco {
                let (mut all, mut at) = (Vec::new(), p);
                while at != from {
                    at = cost[&at].1;
                    all.push(at);
                }
                all.retain(|p| w.owner_at(*p) == 0);
                return all;
            }
            if cost.len() > 60_000 {
                break;
            }
            for (dx, dy) in DIRS {
                let q = p.offset(dx, dy);
                if q != from && open(q) {
                    // (its own land costs a little as well, or it wanders about)
                    let to = c + if w.owner_at(q) == 0 { 10 } else { 1 };
                    if cost.get(&q).is_none_or(|x| to < x.0) {
                        cost.insert(q, (to, p));
                        next.push((std::cmp::Reverse(to), q.y, q.x));
                    }
                }
            }
        }
        Vec::new()
    }

    /// RobS4: dig out the gold until a mine fits, then a thin line to the main land, and then the next one. Each of
    /// them gets his own field, for left alone they go on around the place.
    fn dig_out(&mut self, g: &Game, v: &View, goal: Pos, beside: Option<Pos>, orders: &mut Vec<Command>) -> bool {
        if let Some((p, since)) = self.link {
            let joined = g.check_build(v.player, b::GOLDMINE, p).is_some() && {
                let flag = g.building_info(v.tribe, b::GOLDMINE).map_or(p, |i| p.offset(i.flag.0, i.flag.1));
                g.eco_of(flag) == v.eco
            };
            let late = g.tick > since + 900 * SECOND;
            if joined || late || Self::plot(g, v, p).is_none() {
                if joined {
                    self.ready.push(p);
                    self.roads.push((g.building_info(v.tribe, b::GOLDMINE).map_or(p, |i| p.offset(i.flag.0, i.flag.1)), g.tick));
                }
                self.given_up.push(p);
                self.link = None;
            }
        }
        let mut road = Vec::new();
        while let Some(&(door, since)) = self.roads.first() {
            road = Self::wide(g, v, door).unwrap_or_default();
            if !road.is_empty() && g.tick < since + 300 * SECOND {
                break;
            }
            road.clear();
            self.roads.remove(0);
        }
        let enough = self.ready.len() >= 2;
        if self.link.is_none() && !enough && (self.searched + 20 * SECOND <= g.tick || self.searched == 0) {
            self.searched = g.tick;
            self.link = self.best_place(g, v, goal).map(|p| (p, g.tick));
            // (nothing is left around that goal: the best one anywhere near the border)
            if self.link.is_none() {
                self.link = beside.map(|p| (p, g.tick));
            }
        }
        if self.link.is_none() && road.is_empty() {
            return false;
        }
        let need = self.link.map(|l| Self::missing(g, v, l.0)).unwrap_or_default();
        // (RobS4, 1 January: as long as gold is lacking, two mines are dug out at once)
        let both = self.short();
        let other = beside.map(|q| Self::missing(g, v, q)).unwrap_or_default();
        if need.is_empty() && other.is_empty() && road.is_empty() {
            return false;
        }
        let men: Vec<_> = g.entities.of(v.player).filter(|e| e.alive && e.owner == v.player && g.on_map(e.id)).filter(|e| g.entities.settler(e.id).is_some_and(|s| s.stype == PIONEER)).map(|e| (e.id, e.pos)).collect();
        self.tasks.retain(|id, (at, since)| men.iter().any(|m| m.0 == *id) && (need.contains(at) || other.contains(at) || road.contains(at)) && g.tick < *since + 60 * SECOND);
        for (k, (id, pos)) in men.iter().enumerate() {
            if self.tasks.contains_key(id) {
                continue;
            }
            // (RobS4, 1 January: whoever finds nothing left to do at one mine begins with the next one at once)
            let free = |of: &[Pos]| of.iter().filter(|c| !self.tasks.values().any(|t| t.0 == **c)).min_by_key(|c| (c.dist(*pos), c.y, c.x)).copied();
            let to = if both && k % 2 == 1 { free(&other).or_else(|| free(&need)) } else { free(&need).or_else(|| free(&other)) };
            // (RobS4, 1 January: the carriers are on that road already, so half of them make it wide first)
            let to = if k % 2 == 0 { free(&road).or(to) } else { to.or_else(|| free(&road)) };
            let Some(to) = to else { continue };
            self.tasks.insert(*id, (to, g.tick));
            orders.push(Command::MoveSpecialists { player: v.player, ids: vec![*id], to });
        }
        self.recruit(g, v, men.len(), orders);
        true
    }

    /// RobS4, 1 January: the ways of the pioneers are at least two fields wide, in bends as well, so that settlers who
    /// meet can step aside. The fields missing on the cheapest such way from a door to the broad land of the town:
    /// two fields side by side go on over one of their two common neighbours, so it is nowhere narrower.
    fn wide(g: &Game, v: &View, door: Pos) -> Option<Vec<Pos>> {
        use std::cmp::Reverse;
        use wusel_game::grid::DIRS;
        let w = &g.world;
        let own = |p: Pos| w.owner_at(p) == v.player && g.eco_of(p) == v.eco;
        let open = |p: Pos| w.inside(p) && !w.blocked(p) && w.ground[w.idx(p)] >> 4 != 0 && (w.owner_at(p) == 0 || w.owner_at(p) == v.player);
        let broad = |p: Pos| own(p) && Spiral::get().up_to(8).iter().map(|e| p.offset(e.dx.into(), e.dy.into())).all(|c| !w.inside(c) || w.owner_at(c) == v.player);
        let step = |p: Pos| if w.owner_at(p) == 0 { 10u32 } else { 1 };
        type Pair = (Pos, usize);
        let pair = |a: Pos, b: Pos| -> Option<Pair> {
            let of = |a: Pos, b: Pos| (0..3).find(|d| a.offset(DIRS[*d].0, DIRS[*d].1) == b).map(|d| (a, d));
            of(a, b).or_else(|| of(b, a))
        };
        let mut cost = std::collections::HashMap::<Pair, (u32, Pair, Pos)>::new();
        let mut next = std::collections::BinaryHeap::new();
        for (dx, dy) in DIRS {
            let q = door.offset(dx, dy);
            if let Some(s) = pair(door, q).filter(|_| open(door) && open(q)) {
                cost.insert(s, (step(q), s, q));
                next.push((Reverse(step(q)), s.0.y, s.0.x, s.1));
            }
        }
        while let Some((Reverse(c), y, x, d)) = next.pop() {
            let (a, here) = (Pos::new(x, y), (Pos::new(x, y), d));
            if cost[&here].0 < c {
                continue;
            }
            let b = a.offset(DIRS[d].0, DIRS[d].1);
            if own(a) && own(b) && broad(a) {
                let (mut all, mut at) = (Vec::new(), here);
                loop {
                    let (_, from, field) = cost[&at];
                    all.push(field);
                    if from == at {
                        break;
                    }
                    at = from;
                }
                all.retain(|p| w.owner_at(*p) == 0);
                return Some(all);
            }
            if cost.len() > 40_000 {
                break;
            }
            for turn in [(d + 1) % 6, (d + 5) % 6] {
                let n = a.offset(DIRS[turn].0, DIRS[turn].1);
                if !open(n) {
                    continue;
                }
                let to = c + step(n);
                for s in [pair(a, n), pair(b, n)].into_iter().flatten() {
                    if cost.get(&s).is_none_or(|x| to < x.0) {
                        cost.insert(s, (to, here, n));
                        next.push((Reverse(to), s.0.y, s.0.x, s.1));
                    }
                }
            }
        }
        None
    }

    /// All fields nobody owns yet of a mine there and of its way to the town.
    fn missing(g: &Game, v: &View, p: Pos) -> Vec<Pos> {
        let door = g.building_info(v.tribe, b::GOLDMINE).map(|i| p.offset(i.flag.0, i.flag.1));
        let mut need = Self::plot(g, v, p).unwrap_or_default();
        need.extend(door);
        need.retain(|c| g.world.owner_at(*c) == 0);
        need.extend(Self::way(g, v, door.unwrap_or(p)));
        need
    }

    /// RobS4, 1 January: the ore of the whole settlement has been getting less for minutes.
    fn falls(&self) -> bool {
        let n = self.ore.len();
        n >= 8 && self.ore[n - 1].1 + 3 <= self.ore[n / 2].1 && self.ore[n / 2].1 + 3 <= self.ore[0].1
    }

    /// Gold is lacking: the smelters have been waiting for its ore.
    fn short(&self) -> bool {
        self.hungry >= 30 || self.falls()
    }

    fn recruit(&mut self, g: &Game, v: &View, there: usize, orders: &mut Vec<Command>) {
        let want = if self.short() { 8 } else { 4 };
        // (RobS4, 2 January: from minute 30 on even more of them, for the gold)
        let hard = 30;
        let want = if g.tick >= hard * 60 * SECOND && v.spare() > 40 { want.max(12) } else { want };
        if there < want && self.asked + 15 * SECOND < g.tick {
            self.asked = g.tick;
            let more = (want - there).min(v.has(good::SHOVEL) as usize) as i16;
            if more > 0 {
                orders.push(Command::WantSpecialists { player: v.player, stype: PIONEER, delta: more });
            } else if v.diggers > 8 && g.players[usize::from(v.player) - 1].want_diggers >= 0 {
                // (a digger gives his shovel back)
                orders.push(Command::WantSpecialists { player: v.player, stype: settler::DIGGER, delta: -((want - there).min(2) as i16) });
            }
        }
    }

    pub fn look(&mut self, g: &Game, v: &View, goal: Option<Pos>, orders: &mut Vec<Command>) {
        let minute = (g.tick / (60 * SECOND)) as i32;
        // (looked at every three seconds: half of a minute and a half without ore is short of gold)
        self.hungry = if v.built(b::SMELTGOLD) > 0 && without_gold_ore(g, v) >= 30 { (self.hungry + 3).min(90) } else { self.hungry.saturating_sub(1) };
        if v.built(b::SMELTGOLD) > 0 && self.ore.back().is_none_or(|x| x.0 + 30 * SECOND <= g.tick) {
            self.ore.push_back((g.tick, all_gold_ore(g, v)));
            if self.ore.len() > 8 {
                self.ore.pop_front();
            }
        }
        // (RobS4, 1 January: when one place is dug out it goes on with the next one)
        // (but no more than are going to be built soon: the digging takes people from the work, and gives no ore by itself)
        self.ready.retain(|p| g.check_build(v.player, b::GOLDMINE, *p).is_some());
        let enough = self.ready.len() >= 2;
        let on = !enough && minute >= 25;
        let beside = if self.short() || on { self.next_mine(g, v) } else { None };
        // (a mine once begun is brought to its end, wherever the next goal is by then)
        let gold = goal.filter(|p| self.link.is_some() || Self::is_gold(g, *p)).or(self.link.map(|l| l.0)).or(beside.filter(|_| on)).or(self.roads.first().map(|r| r.0));
        if let Some(p) = gold && self.dig_out(g, v, p, beside, orders) {
            return;
        }
        if let Some(to) = beside.and_then(|p| Self::next_of(g, v, p)) {
            return self.send(g, v, Some(to), orders);
        }
        let to = goal.and_then(|p| Self::next(g, v, p));
        self.send(g, v, to, orders);
    }

    fn send(&mut self, g: &Game, v: &View, to: Option<Pos>, orders: &mut Vec<Command>) {
        let all: Vec<_> = g.entities.of(v.player).filter(|e| e.alive && e.owner == v.player && g.on_map(e.id)).filter(|e| g.entities.settler(e.id).is_some_and(|s| s.stype == PIONEER)).collect();
        let idle: Vec<_> = all.iter().filter(|e| g.entities.settler(e.id).is_some_and(|s| s.is_idle())).map(|e| e.id).collect();
        let Some(to) = to else {
            // (their shovels are for the diggers again)
            if !idle.is_empty() && self.sent.is_none_or(|s| s.1 + 120 * SECOND < g.tick) {
                orders.push(Command::DismissSpecialists { player: v.player, ids: idle });
            }
            return;
        };
        self.recruit(g, v, all.len(), orders);
        if !idle.is_empty() {
            self.sent = Some((to, g.tick));
            orders.push(Command::MoveSpecialists { player: v.player, ids: idle, to });
        }
    }
}
