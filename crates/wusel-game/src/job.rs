//! Settler behaviour: walking, job lists, digging and building, tool
//! conversions.

use crate::entity::{Activity, Entity, Id, JobRun, Kind};
use crate::game::Game;
use crate::grid::{Pos, direction_of};
use crate::ids::{settler, task};
use crate::path::WalkerKind;
use crate::rules::Rules;
use crate::walk::{Ctx, WalkResult, wflag};
use crate::world::{cost, flag};
use wusel_formats::gamedata::JobNode;

/// Outcome of a walk tick.
pub(crate) enum Walked {
    Stepped(u32),
    Waiting,
    Arrived,
    Failed,
}

/// Ticks of a way inside the house, which nobody sees.
pub(crate) fn way_ticks(dx: i32, dy: i32) -> u32 {
    (9 * dy.abs().max((dx - dy).abs())).max(1) as u32
}

/// Ticks of a node in which somebody stays where he is; its animation has `frames`.
fn standing_ticks(node: &JobNode, frames: u32) -> u32 {
    let wanted = if node.duration == 0 { frames as i32 } else { node.duration }.max(1) as u32;
    match node.task {
        task::WAIT_VIRTUAL | task::WAIT => wanted,
        // both halves of the movement, one tick less except for taking something in the house
        task::GET_GOOD_VIRTUAL => 2 * (frames / 2).max(1),
        task::PUT_GOOD_VIRTUAL | task::GET_GOOD | task::PUT_GOOD => (2 * (frames / 2)).saturating_sub(1).max(1),
        task::CHECKIN => 0,
        // the whole animation, as often as it takes
        _ => (wanted.div_ceil(frames).max(1) * frames).saturating_sub(1).max(1),
    }
}

/// Ticks of a job list for somebody who begins at `from` (counted from his house) and never
/// leaves it. None: there are real ways in it, or no such list.
pub fn list_ticks(rules: &Rules, tribe: u8, list: i32, from: (i32, i32)) -> Option<u32> {
    nodes_ticks(rules, tribe, rules.data.job(tribe.into(), list)?, from)
}

pub(crate) fn nodes_ticks(rules: &Rules, tribe: u8, nodes: &[JobNode], from: (i32, i32)) -> Option<u32> {
    let mut at = from;
    let mut ticks = 0;
    for node in nodes {
        ticks += match node.task {
            task::GO_TO_SOURCE_PILE | task::GO_TO_DESTINATION_PILE | task::GO_TO_TARGET | task::GO_TO_POS | task::GO_HOME => return None,
            task::GO_VIRTUAL => {
                let way = way_ticks(node.x - at.0, node.y - at.1);
                at = (node.x, node.y);
                way
            }
            _ => standing_ticks(node, rules.frames(tribe, node.job_part, node.dir)),
        };
    }
    Some(ticks)
}

impl Game {
    pub fn start_activity(&mut self, id: Id, act: Activity) {
        let tick = self.tick;
        let Some(s) = self.entities.settler_mut(id) else {
            return;
        };
        s.walker.stop();
        // (whoever stood bent down there has not yet begun to take up the tool)
        if matches!(act, Activity::Convert { .. }) && !s.strike {
            s.anim = 0;
        }
        s.activity = act;
        s.anim_start = tick;
        self.sched.register(id, 1);
    }

    /// A settler that just took a step outside a job list (idle, going
    /// somewhere, levelling or building at a site) walks with his walk
    /// animation, not with the last one he worked or put a good down with.
    /// Job lists set their own walk animations per node; soldiers,
    /// specialists, couriers and Dark Tribe units manage theirs.
    fn walk_pose(&mut self, id: Id) {
        let Some(s) = self.entities.settler(id) else { return };
        let free = matches!(
            s.activity,
            Activity::Idle
                | Activity::GoTo { .. }
                | Activity::Dig { .. }
                | Activity::Build { .. }
                | Activity::Convert { .. }
        );
        if s.anim != 0 && matches!(s.activity, Activity::Military) {
            // soldiers walk with anim 0 (combat.rs); one shoved a step while
            // in his fight pose walks, too
            let walking = wusel_formats::defines::name(
                wusel_formats::defines::SETTLER_JOB_PARTS_ANIMATIONS,
                s.anim as i32,
            )
            .is_some_and(|n| n.contains("WALK"));
            if !walking {
                let tick = self.tick;
                let s = self.entities.settler_mut(id).unwrap();
                s.anim = 0;
                s.anim_start = tick;
            }
            return;
        }
        if !free || s.strike || s.anim == 0 {
            return;
        }
        let walk = self.walk_anim(s.stype, s.carrying).max(0) as u16;
        let tick = self.tick;
        let s = self.entities.settler_mut(id).unwrap();
        if s.anim != walk {
            s.anim = walk;
            s.anim_start = tick;
        }
    }

    /// A settler still in the middle of a step (e.g. swapped onto his cell
    /// by a passer-by this tick) finishes it before he starts working: true
    /// if he has to wait (he is rescheduled for the rest of the step).
    fn finish_step(&mut self, id: Id) -> bool {
        let left = self.step_left(id);
        if let Some(left) = left {
            self.sched.register(id, left);
        }
        left.is_some()
    }

    /// Ticks until a settler or a vehicle in the middle of a step has made it.
    pub(crate) fn step_left(&self, id: Id) -> Option<u32> {
        let e = self.entities.get(id)?;
        let (from, end) = match &e.kind {
            Kind::Settler(s) if s.vpos.is_none() => (s.from, s.step_start + s.step_ticks as u32),
            Kind::Vehicle(v) => (v.from, v.step_start + v.step_ticks as u32),
            _ => return None,
        };
        (from.dist(e.pos) == 1).then(|| end.saturating_sub(self.tick)).filter(|&left| left > 0)
    }

    /// `id` got an order. As in the original it looks at it with its next update: the step it is
    /// in the middle of is made to its end, however many orders come meanwhile, and whoever only
    /// stands about does not wait longer than a tick.
    pub(crate) fn heed(&mut self, id: Id) {
        let due = self.sched.due(id);
        match self.step_left(id) {
            // (after the updates of a tick the next one is counted from there)
            Some(left) if due.is_some_and(|d| d == left || d + 1 == left) => {}
            Some(left) => self.sched.register(id, left),
            None if due.is_some_and(|d| d <= 1) => {}
            None => self.sched.register(id, 1),
        }
    }

    /// A settler's way ends here: he is sent somewhere else ([`crate::walk::Walker::again`]).
    pub(crate) fn sent_on(&mut self, id: Id) {
        let Some(e) = self.entities.get_mut(id) else { return };
        let pos = e.pos;
        if let Kind::Settler(s) = &mut e.kind {
            s.walker.again(pos);
        }
    }

    /// Where somebody may walk: workers on their own land only.
    fn walker_kind(&self, id: Id) -> WalkerKind {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let worker = self.entities.settler(id).is_some_and(|s| {
            // specialists walk anywhere, like soldiers (specialists.rs); couriers (trade,
            // ammunition, ferry passengers) too (trade.rs), and gardeners and Dark Tribe
            // workers (dark land has no owner)
            !crate::military::is_unit(s.stype)
                && !crate::specialists::is_specialist(s.stype)
                && s.activity != Activity::Courier
                && !crate::dark::walks_freely(s.stype)
        });
        // (whoever has to get off it walks on any land)
        let worker = worker && !self.flees(id);
        match worker && owner > 0 {
            true => WalkerKind::Worker { owner },
            false if self.may_cross(id) => WalkerKind::Crossing,
            false => WalkerKind::Normal,
        }
    }

    /// One walking step toward the walker's target.
    pub(crate) fn walk_step(&mut self, id: Id) -> Walked {
        if let Some(left) = self.step_left(id) {
            return Walked::Stepped(left);
        }
        let (pos, carrier) = {
            let e = self.entities.get(id).unwrap();
            let Kind::Settler(s) = &e.kind else {
                return Walked::Failed;
            };
            (e.pos, s.is_carrier())
        };
        let kind = self.walker_kind(id);
        // (he gets it back below)
        let mut walker = std::mem::take(&mut self.entities.settler_mut(id).unwrap().walker);
        let r = {
            let ents = &self.entities;
            let world = &self.world;
            // Whoever is after a machine walks straight up to it. For all others machines (the
            // marks around them, too) and building sites are in the way like busy settlers, or
            // they would wait there for ever.
            let goal = walker.target;
            let machine = |o: Id| (1..=6).contains(&o) || ents.vehicle(o).is_some();
            let occ = |p: Pos| -> Option<u8> {
                let o = world.map_obj[world.idx(p)];
                match ents.settler(o) {
                    _ if o == 0 || o == id => None,
                    Some(s) => Some(s.displacement),
                    None => (p.dist(goal) > 1 || !machine(o)).then_some(10),
                }
            };
            let next_of = |p: Pos| -> Option<Pos> {
                let o = world.map_obj[world.idx(p)];
                ents.settler(o).and_then(|s| s.walker.next)
            };
            let ctx = Ctx {
                world,
                tiling: self.tiling.as_ref().unwrap(),
                kind,
                occ: &occ,
                next_of: &next_of,
            };
            walker.walk(pos, &ctx)
        };
        self.entities.settler_mut(id).unwrap().walker = walker;
        match r {
            WalkResult::Step(d) => {
                let to = pos.step(d);
                if !self.world.free(to) {
                    // He waits. Nobody is pushed: people who only stand about step apart by
                    // themselves as soon as he is next to them (`idle_walk`).
                    let other = if self.world.inside(to) {
                        self.world.map_obj[self.world.idx(to)]
                    } else {
                        0
                    };
                    if !self.world.blocked(to) && !self.world.walled_off(to, pos) && self.in_a_jam(id, other) {
                        return self.swap_step(id, other, pos, to, d);
                    }
                    return Walked::Waiting;
                }
                let (fi, ti) = (self.world.idx(pos), self.world.idx(to));
                if self.world.map_obj[fi] == id {
                    self.world.map_obj[fi] = 0;
                }
                self.world.map_obj[ti] = id;
                // (the ground he leaves counts, not the one he enters)
                let ticks = match self.world.move_class(pos) {
                    cost::PAVED if carrier => self.numbers().step_road as u8,
                    cost::DUSTY if carrier => self.numbers().step_path as u8,
                    _ => self.step_ticks(id),
                };
                let loaded = self
                    .entities
                    .settler(id)
                    .is_some_and(|s| s.carrying != 0 || !s.is_idle());
                if carrier && loaded && self.tweaks.agreed.ground < 2 {
                    self.world.increase_walk_count(to);
                }
                let tick = self.tick;
                let e = self.entities.get_mut(id).unwrap();
                e.pos = to;
                if let Kind::Settler(s) = &mut e.kind {
                    s.dir = d;
                    s.from = pos;
                    s.step_start = tick;
                    s.step_ticks = ticks;
                }
                self.walk_pose(id);
                Walked::Stepped(ticks as u32)
            }
            WalkResult::Wait => Walked::Waiting,
            WalkResult::Aside => self.idle_walk(id, pos).map_or(Walked::Waiting, Walked::Stepped),
            WalkResult::Arrived => Walked::Arrived,
            WalkResult::Failed => Walked::Failed,
            WalkResult::Idle => Walked::Arrived,
        }
    }

    /// Two who have blocked each other for a while change places (only for those who make way:
    /// in the original they step apart, look for a new way, and can stand there for ever).
    fn swap_step(&mut self, id: Id, other: Id, pos: Pos, to: Pos, d: u8) -> Walked {
        let tick = self.tick;
        let (fi, ti) = (self.world.idx(pos), self.world.idx(to));
        self.world.map_obj[fi] = other;
        self.world.map_obj[ti] = id;
        for (who, from, at, dir) in [(id, pos, to, d), (other, to, pos, crate::grid::opposite(d))] {
            let ticks = self.step_ticks(who);
            let e = self.entities.get_mut(who).unwrap();
            e.pos = at;
            if let Kind::Settler(s) = &mut e.kind {
                s.from = from;
                s.dir = dir;
                s.step_start = tick;
                s.step_ticks = ticks;
            }
        }
        self.walk_pose(id);
        self.walk_pose(other);
        Walked::Stepped(self.step_ticks(id) as u32)
    }

    /// Ticks for one field on open ground, outside of a fight.
    fn step_ticks(&self, id: Id) -> u8 {
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        self.numbers().step_ticks(stype, false)
    }

    /// Whoever has nothing to do and has stepped aside looks about again after the length of his
    /// animation: later than he has made the step.
    fn pause_after_idle_step(&self, id: Id) -> u32 {
        let Some(e) = self.entities.get(id) else { return 0 };
        let Kind::Settler(s) = &e.kind else { return 0 };
        let rules = self.rules();
        let part = if s.strike { i32::from(s.anim) } else { rules.names().g("C_WALK") };
        rules.frames(e.tribe, part, i32::from(s.dir)).saturating_sub(1)
    }

    /// One step of the idle walker: crowd avoidance, then leaving repelling
    /// (class 7) cells. Returns the step's ticks, or None if the settler
    /// stays.
    pub(crate) fn idle_walk(&mut self, id: Id, pos: Pos) -> Option<u32> {
        if let Some(left) = self.step_left(id) {
            return Some(left);
        }
        let w = &self.world;
        let kind = self.walker_kind(id);
        let behind = |c: Pos| w.walled_off(pos, c) && kind != WalkerKind::Crossing;
        let foreign = |c: Pos| matches!(kind, WalkerKind::Worker { owner } if w.owner_at(c) != owner) || behind(c);
        // how much room there is in the six directions
        let mut room = [0u32; 6];
        let (mut occupied, mut blocked) = (0, 0);
        for d in 0..6u8 {
            let c = pos.step(d);
            if !w.inside(c) || w.blocked(c) || foreign(c) {
                blocked += 1;
            } else if w.map_obj[w.idx(c)] != 0 {
                occupied += 1;
            } else {
                room[usize::from(d)] = if w.move_class(c) == cost::REPELLED { 1 } else { 4 };
            }
        }
        let crowded = occupied >= 1 && (blocked > 0 || occupied > 2);
        // a building (site) or a plant put onto his cell: he gets out
        // like off a repelling cell (the blocked cell has no sector)
        let on_blocked = w.blocked(pos);
        let on_repel = on_blocked || w.move_class(pos) == cost::REPELLED;
        let dir = if !on_blocked && (!on_repel || crowded) {
            // rule 1: step apart from neighbours, towards open space
            if occupied == 0 || room == [0; 6] {
                return None;
            }
            if room.iter().filter(|r| **r == 4).count() >= 3 {
                room.iter_mut().filter(|r| **r == 1).for_each(|r| *r = 0);
            }
            // the ring behind the neighbours; 2d lies straight ahead
            let mut ahead = [0u32; 12];
            for (n, (dx, dy)) in ahead.iter_mut().zip(crate::grid::hex_ring(2)) {
                let c = pos.offset(dx, dy);
                *n = match w.inside(c) && w.free(c) {
                    false => 0,
                    true if w.move_class(c) == cost::REPELLED => 1,
                    true => 2,
                };
            }
            let weight = |d: usize| {
                let sides = room[(d + 5) % 6] + room[(d + 1) % 6];
                room[d] * (ahead[(2 * d + 11) % 12] + ahead[2 * d] + ahead[2 * d + 1] + sides + 2 * room[d])
            };
            let weights: [u32; 6] = std::array::from_fn(weight);
            let mut r = self.rng.modulo(weights.iter().sum::<u32>().max(1));
            let pick = weights.iter().position(|&n| {
                let here = r < n;
                r = r.saturating_sub(n);
                here
            });
            pick? as u8
        } else {
            // rule 2: towards the nearest free non-repelling cell (r ≤ 15)
            let sector = (!on_blocked).then(|| self.tiling.as_ref().map_or(0, |t| t.sector(w, pos)));
            let mut target = None;
            'rings: for r in 1..=15 {
                for (dx, dy) in crate::grid::hex_ring(r) {
                    let c = pos.offset(dx, dy);
                    if w.inside(c)
                        && w.free(c)
                        && w.move_class(c) != cost::REPELLED
                        && !behind(c)
                        && sector.is_none_or(|sec| self.tiling.as_ref().map_or(0, |t| t.sector(w, c)) == sec)
                    {
                        target = Some((dx, dy));
                        break 'rings;
                    }
                }
            }
            let (dx, dy) = target?;
            let d = crate::grid::direction_of(dx, dy);
            // out of a footprint he may cross its other blocked cells
            let ok = |d: u8| {
                let c = pos.step(d);
                w.inside(c)
                    && !behind(c)
                    && if on_blocked {
                        w.map_obj[w.idx(c)] == 0
                    } else {
                        w.free(c)
                    }
            };
            if ok(d) {
                d
            } else if ok(crate::grid::turn_left(d)) {
                crate::grid::turn_left(d)
            } else if ok(crate::grid::turn_right(d)) {
                crate::grid::turn_right(d)
            } else {
                return None;
            }
        };
        let c = pos.step(dir);
        let (fi, ti) = (self.world.idx(pos), self.world.idx(c));
        if self.world.map_obj[fi] == id {
            // (a building put onto his cell owns it now)
            self.world.map_obj[fi] = 0;
        }
        self.world.map_obj[ti] = id;
        let (stype, fighter) =
            self.entities.settler(id).map_or((0, false), |s| (s.stype, matches!(s.activity, Activity::Military)));
        let (tick, ticks) = (self.tick, self.numbers().step_ticks(stype, fighter));
        let e = self.entities.get_mut(id).unwrap();
        e.pos = c;
        if let Kind::Settler(s) = &mut e.kind {
            s.from = pos;
            s.dir = dir;
            s.step_start = tick;
            s.step_ticks = ticks;
        }
        self.walk_pose(id);
        Some(ticks as u32)
    }

    /// Builders who worked rest 2–3 cells away when freed: the first cell
    /// of spiral rings 3 then 2, walked backwards, in the same eco-sector
    /// without flags 0x77.
    pub(crate) fn builder_rest(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else { return };
        let pos = e.pos;
        let eco = self.eco_of(pos);
        let sp = crate::grid::Spiral::get();
        let (a, b) = (sp.first(2), sp.last(3));
        let mut to = None;
        for k in (a..=b).rev() {
            let en = &sp.entries[k];
            let c = pos.offset(en.dx as i32, en.dy as i32);
            if self.world.inside(c)
                && self.eco_of(c) == eco
                && self.world.flags[self.world.idx(c)] & 0x77 == 0
            {
                to = Some(c);
                break;
            }
        }
        if let (Some(to), Some(s)) = (to, self.entities.settler_mut(id)) {
            s.walker.go(to, wflag::CLOSE_ENOUGH);
        }
    }

    /// Somebody who only stands about.
    fn may_be_pushed(&self, id: Id) -> bool {
        self.entities.settler(id).is_some_and(|s| (s.is_idle() || self.unit_pushable(id)) && !s.wander)
    }

    /// Move an idle settler one cell out of the way (not onto `avoid`). Whoever is still on
    /// his way to his cell gets there first, or he would jump: ask again in the next tick.
    pub fn push_aside(&mut self, id: Id, avoid: Pos) -> bool {
        self.step_left(id).is_none() && self.push_at_once(id, avoid)
    }

    /// The same for a place that is needed now, also in the middle of a step.
    pub(crate) fn push_at_once(&mut self, id: Id, avoid: Pos) -> bool {
        if !self.may_be_pushed(id) {
            return false;
        }
        let pos = self.entity_pos(id);
        let start = self.rng.modulo(6) as u8;
        // prefer normal cells; in a crowd also step onto repelled ones
        for k in 0..12u8 {
            let d = (start + k) % 6;
            let c = pos.step(d);
            if c != avoid
                && self.world.inside(c)
                && self.world.free(c)
                && !self.world.walled_off(pos, c)
                && (k >= 6 || self.world.move_class(c) != cost::REPELLED)
            {
                let (fi, ti) = (self.world.idx(pos), self.world.idx(c));
                if self.world.map_obj[fi] == id {
                    self.world.map_obj[fi] = 0;
                }
                self.world.map_obj[ti] = id;
                let (tick, ticks) = (self.tick, self.step_ticks(id));
                let e = self.entities.get_mut(id).unwrap();
                e.pos = c;
                if let Kind::Settler(s) = &mut e.kind {
                    s.from = pos;
                    s.dir = d;
                    s.step_start = tick;
                    s.step_ticks = ticks;
                    s.walker.next = None;
                }
                self.walk_pose(id);
                return true;
            }
        }
        false
    }

    /// Walk toward `to`; returns Some(ticks to wait) while walking, None on arrival.
    pub(crate) fn go(&mut self, id: Id, to: Pos, flags: u32) -> Result<Option<u32>, ()> {
        {
            let s = self.entities.settler_mut(id).unwrap();
            if s.walker.state == crate::walk::State::Idle || s.walker.target != to {
                s.walker.go(to, flags);
            }
        }
        match self.walk_step(id) {
            Walked::Stepped(t) => Ok(Some(t)),
            Walked::Waiting => Ok(Some(1)),
            Walked::Arrived => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                Ok(None)
            }
            Walked::Failed => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                Err(())
            }
        }
    }

    /// Where somebody stands who has nothing to do and whom nothing else looks after.
    fn stands_about(&self, id: Id) -> Option<Pos> {
        let e = self.entities.get(id)?;
        let Kind::Settler(s) = &e.kind else { return None };
        let stands = matches!(s.activity, Activity::Idle) && s.walker.state == crate::walk::State::Idle && s.visible && !s.wander && !s.strike;
        let own_rules = crate::military::is_unit(s.stype) || crate::dark::autonomous(s.stype) || s.stype == crate::specialists::SABOTEUR;
        (stands && !own_rules && !self.is_managed(id)).then_some(e.pos)
    }

    /// He is on a list of soldiers, specialists or workers of the Dark Tribe.
    fn is_managed(&self, id: Id) -> bool {
        self.mil.units.contains_key(&id) || self.specialists.units.contains_key(&id) || self.dark.workers.contains_key(&id)
    }

    /// Settlers without work step apart and off repelling cells; they look again every 1..4 ticks.
    fn stand_about(&mut self, id: Id, pos: Pos) {
        let on_his_way = self.step_left(id).is_some();
        let d = match self.idle_walk(id, pos) {
            Some(t) if on_his_way => t,
            Some(t) => t.max(self.pause_after_idle_step(id)),
            None => 1 + self.rng.modulo(4),
        };
        self.sched.register(id, d);
    }

    pub fn update_settler(&mut self, id: Id) {
        // (most updates of soldiers end here)
        if self.stands_alone(id) {
            self.sched.register(id, 1);
            return;
        }
        // (and most of the others only stand about)
        if let Some(pos) = self.stands_about(id) {
            self.stand_about(id, pos);
            return;
        }
        let Some(Entity { kind: Kind::Settler(s), pos, .. }) = self.entities.get(id) else { return };
        let (pos, s) = (*pos, s.outline());
        match s.activity {
            Activity::Idle => {
                // (priests of a temple in saves up to format 10)
                if crate::military::is_unit(s.stype) && !self.mil.units.contains_key(&id) {
                    self.make_unit(id);
                    return;
                }
                // gardeners, Dark Tribe workers and slaves work on their own (dark/)
                if !s.wander
                    && s.home == 0
                    && s.visible
                    && s.walker.state == crate::walk::State::Idle
                    && crate::dark::autonomous(s.stype)
                    && !self.rests(id)
                    && self.dark_idle(id)
                {
                    return;
                }
                if !s.wander
                    && s.stype == crate::specialists::SABOTEUR
                    && !self.rests(id)
                    && s.visible
                    && s.walker.state == crate::walk::State::Idle
                {
                    self.idle_saboteur(id);
                    return;
                }
                if s.wander && s.walker.state == crate::walk::State::Idle {
                    let r = 12;
                    let to = pos.offset(
                        self.rng.modulo(2 * r + 1) as i32 - r as i32,
                        self.rng.modulo(2 * r + 1) as i32 - r as i32,
                    );
                    // (at the end of the map no farther than that)
                    let last = Pos::new(self.world.w - 1, self.world.h - 1);
                    let to = if self.world.inside(to) { to } else { Pos::new(to.x.clamp(0, last.x), to.y.clamp(0, last.y)) };
                    self.entities
                        .settler_mut(id)
                        .unwrap()
                        .walker
                        .go(to, wflag::CLOSE_ENOUGH | wflag::NEAREST);
                }
                if !s.wander && s.walker.state == crate::walk::State::Idle && s.visible && !self.is_managed(id) {
                    if s.strike {
                        self.strike_pose(id);
                    }
                    self.stand_about(id, pos);
                    return;
                }
                if s.walker.state != crate::walk::State::Idle || s.wander {
                    match self.walk_step(id) {
                        Walked::Stepped(t) => self.sched.register(id, t),
                        Walked::Waiting => self.sched.register(id, 1),
                        Walked::Arrived | Walked::Failed => {
                            self.entities.settler_mut(id).unwrap().walker.stop();
                            if s.wander {
                                let d = 1 + self.rng.modulo(30);
                                self.sched.register(id, d);
                            } else {
                                // back to the idle rules (step apart, off
                                // repelling or newly built-over cells)
                                self.sched.register(id, 1);
                            }
                        }
                    }
                }
            }
            // (into a house only by its door)
            Activity::GoTo { to, enter } => match self.go(id, to, if enter { 0 } else { wflag::CLOSE_ENOUGH }) {
                Ok(Some(t)) => self.sched.register(id, t),
                Ok(None) | Err(()) => {
                    let home = s.home;
                    if enter
                        && home != 0
                        && self.entities.get(home).is_some_and(|e| e.alive)
                        && self.entities.building(home).is_some_and(|b| b.worker == id)
                    {
                        self.check_in(home, id);
                    } else {
                        self.release_settler(id);
                    }
                }
            },
            Activity::Job(run) => self.run_job(id, run),
            Activity::Convert { profession, tool_pile, then } => {
                // he has it in his hands
                if tool_pile == 0 {
                    self.takes_up_trade(id, profession, then);
                    return;
                }
                let Some(ppos) = self.entities.get(tool_pile).filter(|e| e.alive).map(|e| e.pos) else {
                    self.conversion_failed(id, profession, then);
                    return;
                };
                // he bends down for it as for any other good (JOB_CARRIER_GET_GOOD_CHANGE_JOB)
                let rules = self.rules();
                let stoop = rules.names().g("C_DOWN_NONE");
                let half = rules.frames(self.tribe_of(self.entities.get(id).map_or(0, |e| e.owner)), stoop, s.dir.into()) / 2;
                if i32::from(s.anim) == stoop {
                    let Some(p) = self.entities.pile_mut(tool_pile) else { return self.conversion_failed(id, profession, then) };
                    let (took, good) = (p.amount > 0, p.good);
                    p.amount = p.amount.saturating_sub(1);
                    p.leaving = p.leaving.saturating_sub(1);
                    self.release_slot_if_empty(tool_pile);
                    if !took {
                        self.conversion_failed(id, profession, then);
                        return;
                    }
                    let s = self.entities.settler_mut(id).unwrap();
                    s.carrying = good;
                    s.activity = Activity::Convert { profession, tool_pile: 0, then };
                    self.sched.register(id, half.max(1));
                    return;
                }
                match self.go(id, ppos, wflag::TARGET_OBJECT) {
                    Ok(Some(t)) => self.sched.register(id, t),
                    Ok(None) => {
                        let tick = self.tick;
                        let s = self.entities.settler_mut(id).unwrap();
                        (s.anim, s.anim_start) = (stoop as u16, tick);
                        self.sched.register(id, half.saturating_sub(1).max(1));
                    }
                    Err(()) => {
                        if let Some(p) = self.entities.pile_mut(tool_pile) {
                            p.leaving = p.leaving.saturating_sub(1);
                        }
                        self.release_slot_if_empty(tool_pile);
                        self.conversion_failed(id, profession, then);
                    }
                }
            }
            Activity::Dig { site, cell, until } => self.dig(id, pos, site, cell, until),
            Activity::Build { site, slot, until } => self.build(id, site, slot, until),
            Activity::Military => self.update_military_settler(id),
            Activity::Specialist => self.update_specialist(id),
            Activity::Courier => self.update_courier(id), // trade.rs
            Activity::Dark => self.update_dark_settler(id),
        }
    }

    /// A carrier with the tool in his hands is one of the trade from now on (the tool is used
    /// up), and goes to the house `then` that waits for him.
    fn takes_up_trade(&mut self, id: Id, profession: u16, then: Id) {
        let s = self.entities.settler_mut(id).unwrap();
        (s.stype, s.carrying, s.anim) = (profession, 0, 0);
        crate::script_api::settler_changed_type(self, profession);
        self.unit_made(id);
        if then != 0 {
            if let (Some(e), Some(owner)) = (self.entities.get(then), self.entities.get(id).map(|e| e.owner)) {
                let at = e.pos;
                let btype = self.entities.building(then).map_or(0, |b| b.btype);
                if let Some(info) = self.building_info(self.tribe_of(owner), btype) {
                    self.assign_worker(then, id, at.offset(info.door.0, info.door.1));
                    return;
                }
            }
        }
        self.release_settler(id);
    }

    /// The tool somebody has just taken up lies on the ground again.
    pub(crate) fn lays_tool_down(&mut self, id: Id) {
        let Some(e) = self.entities.get_mut(id) else { return };
        let at = e.pos;
        let Kind::Settler(s) = &mut e.kind else { return };
        if matches!(s.activity, Activity::Convert { .. }) && s.carrying != 0 {
            let tool = std::mem::take(&mut s.carrying);
            self.drop_goods(at, tool, 1);
        }
    }

    /// A carrier's conversion failed (tool gone, unreachable): he stays a
    /// carrier, the wanted delta is restored or the building asks again.
    pub(crate) fn conversion_failed(&mut self, id: Id, profession: u16, then: Id) {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        self.lays_tool_down(id);
        if then == 0 {
            if let Some(w) = self.want_mut(owner, profession) {
                *w = w.saturating_add(1);
            }
        } else if let Some(b) = self.entities.building_mut(then) {
            if b.worker == id {
                b.worker = 0;
                b.role = crate::entity::RoleState::NeedWorker;
                self.sched.register(then, 31);
            }
        }
        self.release_settler(id);
    }

    // ------------------------------------------------------------- jobs

    fn job_done(&mut self, id: Id, run: &JobRun) {
        // hunter: hunt list → harvest list (animals.rs)
        match self.hunt_finished(id, run) {
            Some(true) => return,
            Some(false) => return self.job_failed(id, run),
            None => {}
        }
        // (a carrier stays where he has put his good down, until he is called again or stands in the way)
        self.release_settler(id);
    }

    pub(crate) fn release_work_cell(&mut self, p: Pos) {
        if self.world.inside(p) {
            let i = self.world.idx(p);
            self.world.flags[i] &= !flag::WORK;
            self.leave_object(p);
        }
    }

    /// What a carrier was to fetch is there for others again, and nobody waits for it any more.
    fn nobody_comes(&mut self, run: &JobRun, carrying: u8) {
        if carrying == 0 {
            if let Some(p) = self.entities.pile_mut(run.source) {
                p.leaving = p.leaving.saturating_sub(1);
            }
            self.release_slot_if_empty(run.source);
        }
        if let Some(p) = self.entities.pile_mut(run.dest) {
            p.coming = p.coming.saturating_sub(1);
        }
        self.release_slot_if_empty(run.dest);
    }

    /// Somebody who was on his way for a good or a tool is no more: others may have it.
    pub(crate) fn never_arrives(&mut self, id: Id) {
        let Some((activity, carrying)) = self.entities.settler(id).map(|s| (s.activity.clone(), s.carrying)) else { return };
        match activity {
            Activity::Job(run) if run.return_to.is_some() => self.nobody_comes(&run, carrying),
            Activity::Convert { tool_pile, .. } => {
                if let Some(p) = self.entities.pile_mut(tool_pile) {
                    p.leaving = p.leaving.saturating_sub(1);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn job_failed(&mut self, id: Id, run: &JobRun) {
        if run.return_to.is_some() {
            let carrying = self.entities.settler(id).map_or(0, |s| s.carrying);
            self.no_way_for_goods(run, carrying);
        }
        self.leave_job(id, run);
    }

    /// Does something with which many houses stop or fall at once. Who is on his way with goods is
    /// looked up once for all of them: nobody sets out in between, and for every house to go
    /// through all that is on the map takes long when a large town falls.
    pub(crate) fn many_houses<T>(&mut self, what: impl FnOnce(&mut Game) -> T) -> T {
        let goes = |e: &&Entity| {
            let Kind::Settler(s) = &e.kind else { return false };
            e.alive && matches!(&s.activity, Activity::Job(run) if run.return_to.is_some())
        };
        self.underway = Some(self.entities.iter().filter(goes).map(|e| e.id).collect());
        let done = what(self);
        self.underway = None;
        done
    }

    /// Whoever carries something to these piles or is on his way to fetch something there puts
    /// down what he has and is free where he is; with `brings_on` a good in his hands still gets there.
    pub(crate) fn carriers_let_go(&mut self, piles: &[Id], brings_on: bool) {
        let there = |e: &Entity| match &e.kind {
            Kind::Settler(s) => match &s.activity {
                Activity::Job(run) if run.return_to.is_some() => {
                    let fetches = s.carrying == 0 && run.source != 0 && piles.contains(&run.source);
                    let brings = run.dest != 0 && piles.contains(&run.dest) && !(brings_on && s.carrying != 0);
                    (fetches || brings).then(|| (e.id, run.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        let on_the_way: Vec<(Id, JobRun)> = match &self.underway {
            _ if piles.is_empty() => return,
            Some(known) => known.iter().filter_map(|&id| self.entities.get(id)).filter(|e| e.alive).filter_map(there).collect(),
            None => self.entities.iter().filter(|e| e.alive).filter_map(there).collect(),
        };
        for (carrier, run) in on_the_way {
            self.leave_job(carrier, &run);
        }
    }

    /// Whoever carries something from these piles to a storage brings it back: the house needs it after all.
    pub(crate) fn carriers_turn_back(&mut self, piles: &[Id]) {
        let is_store = |p: Id| {
            let of = self.entities.pile(p).and_then(|p| self.entities.building(p.building));
            of.is_some_and(|b| b.btype == crate::ids::building::STORAGEAREA)
        };
        let there = |e: &Entity| match &e.kind {
            Kind::Settler(s) => match &s.activity {
                Activity::Job(run) if run.return_to.is_some() && s.carrying != 0 && piles.contains(&run.source) && is_store(run.dest) => {
                    // (he puts it down there already)
                    let task = self.rules().data.job(e.tribe as usize, run.list).and_then(|n| n.get(run.node)).map(|n| n.task);
                    (task != Some(task::PUT_GOOD)).then(|| (e.id, run.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        let limit = self.numbers().pile as u8;
        let on_the_way: Vec<(Id, JobRun)> = self.entities.iter().filter(|e| e.alive).filter_map(there).collect();
        for (carrier, mut run) in on_the_way {
            let Some(p) = self.entities.pile_mut(run.source).filter(|p| p.has_space(limit)) else { continue };
            p.coming += 1;
            if let Some(p) = self.entities.pile_mut(run.dest) {
                p.coming = p.coming.saturating_sub(1);
            }
            self.release_slot_if_empty(run.dest);
            // (he turns round after the step he is making)
            run.dest = run.source;
            if let Some(s) = self.entities.settler_mut(carrier) {
                s.activity = Activity::Job(run);
            }
        }
    }

    pub(crate) fn leave_job(&mut self, id: Id, run: &JobRun) {
        if let (Some(t), true) = (run.target, run.reserved) {
            self.release_work_cell(t);
        }
        // undo reservations (carriers: before pick-up the source is still
        // reserved, afterwards only the destination)
        let carrying = self.entities.settler(id).map_or(0, |s| s.carrying);
        if run.return_to.is_some() {
            self.nobody_comes(run, carrying);
        }
        let carrying = self.entities.settler(id).map_or(0, |s| s.carrying);
        if carrying != 0 {
            let pos = self.entities.get(id).unwrap().pos;
            self.drop_goods(pos, carrying, 1);
            self.entities.settler_mut(id).unwrap().carrying = 0;
        }
        // a building's worker gives up and goes home (check-in restarts the cycle)
        let home = run.building;
        let alive = self.entities.get(home).is_some_and(|e| e.alive)
            && self.entities.building(home).is_some_and(|b| b.worker == id);
        if home != 0 && alive {
            let (at, btype, tribe) = {
                let e = self.entities.get(home).unwrap();
                (e.pos, self.entities.building(home).unwrap().btype, e.tribe)
            };
            if let Some(info) = self.building_info(tribe, btype) {
                let door = at.offset(info.door.0, info.door.1);
                if let Some(b) = self.entities.building_mut(home) {
                    b.role = crate::entity::RoleState::WorkerComing;
                    b.worker_inside = false;
                }
                if let Some(s) = self.entities.settler_mut(id) {
                    s.vpos = None;
                    s.visible = true;
                    s.home = home;
                }
                self.start_activity(
                    id,
                    Activity::GoTo {
                        to: door,
                        enter: true,
                    },
                );
                return;
            }
        }
        self.release_settler(id);
    }

    /// Put goods on the ground near `at`.
    pub fn drop_goods(&mut self, at: Pos, good: u8, n: u8) {
        self.drop_goods_beside(at, good, n, &[]);
    }

    /// The same, but on none of these cells.
    pub(crate) fn drop_goods_beside(&mut self, at: Pos, good: u8, mut n: u8, not: &[Pos]) {
        let limit = self.numbers().pile as u8;
        let spiral = crate::grid::Spiral::get();
        for (i, e) in spiral.entries.iter().enumerate().take(10_000) {
            if n == 0 {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let pid = self.world.pile[self.world.idx(c)];
            if let Some(p) = self.entities.pile_mut(pid).filter(|_| !not.contains(&c)) {
                if p.role == crate::entity::PileRole::Anywhere && p.good == good && p.has_space(limit) {
                    let k = n.min(limit - p.amount - p.coming);
                    p.amount += k;
                    n -= k;
                }
            }
            if n > 0 && i >= 50 {
                let e2 = spiral.entries[i - 50];
                let c2 = at.offset(e2.dx as i32, e2.dy as i32);
                if self.world.inside(c2) && !not.contains(&c2) {
                    let ci = self.world.idx(c2);
                    if self.world.pile[ci] == 0
                        && self.world.deco[ci] == 0
                        && self.world.map_obj[ci] == 0
                        && self.world.flags[ci] & (flag::BLOCKED | flag::BUILDING | flag::REPELLING)
                            == 0
                        && self.eco_of(c2) != 0
                    {
                        let k = n.min(limit);
                        self.create_pile(c2, good, k, crate::entity::PileRole::Anywhere, 0);
                        n -= k;
                    }
                }
            }
        }
    }

    fn walk_anim(&self, stype: u16, carrying: u8) -> i32 {
        let r = self.rules();
        let names = r.names();
        if stype == settler::CARRIER && carrying != 0 {
            if let Some(g) = wusel_formats::defines::name(wusel_formats::defines::GOODS, carrying as i32)
            {
                let part = names.g(&format!("C_WALK_{}", g.trim_start_matches("GOOD_")));
                if part > 0 {
                    return part;
                }
            }
        }
        -1
    }

    fn run_job(&mut self, id: Id, mut run: JobRun) {
        let rules = self.rules();
        let (owner, tribe, pos, stype) = {
            let e = self.entities.get(id).unwrap();
            let Kind::Settler(s) = &e.kind else { return };
            (e.owner, e.tribe, e.pos, s.stype)
        };
        let Some(nodes) = rules.data.job(tribe as usize, run.list) else {
            self.job_failed(id, &run);
            return;
        };
        let Some(node) = nodes.get(run.node).cloned() else {
            self.job_done(id, &run);
            return;
        };
        let tick = self.tick;
        let begins = !run.walking && !run.half_done && run.until == 0;
        if begins && node.trigger > 0 && run.building != 0 {
            self.stirs.push((run.building, node.trigger));
        }
        let frames = |part: i32, dir: i32| rules.frames(tribe, part, dir);
        // set the animation of this node
        {
            let carrying = self.entities.settler(id).unwrap().carrying;
            let walk_part = self.walk_anim(stype, carrying);
            let s = self.entities.settler_mut(id).unwrap();
            let part = if walk_part > 0
                && matches!(
                    node.task,
                    task::GO_TO_DESTINATION_PILE | task::GO_TO_SOURCE_PILE
                ) {
                walk_part
            } else {
                node.job_part
            };
            if s.anim != part.max(0) as u16 {
                s.anim = part.max(0) as u16;
                s.anim_start = tick;
            }
            s.visible = node.visible;
            if (0..6).contains(&node.dir) {
                s.dir = node.dir as u8;
            }
        }
        let next = |g: &mut Game, mut run: JobRun| {
            run.node += 1;
            run.started = 0;
            run.until = 0;
            run.half_done = false;
            run.walking = false;
            g.entities.settler_mut(id).unwrap().activity = Activity::Job(run.clone());
            // still in this tick: a list takes exactly as long as its nodes together
            g.run_job(id, run);
        };
        let b_at = self.entities.get(run.building).map(|e| e.pos);
        // real walks
        let walk_target = match node.task {
            task::GO_TO_SOURCE_PILE => self
                .entities
                .get(run.source)
                .map(|e| (e.pos, wflag::TARGET_OBJECT)),
            task::GO_TO_DESTINATION_PILE => {
                if run.dest == 0 {
                    // a worker's own output pile
                    run.dest = self
                        .output_pile(run.building, node.entity.max(0) as u8)
                        .unwrap_or(0);
                }
                self.entities
                    .get(run.dest)
                    .map(|e| (e.pos, wflag::TARGET_OBJECT))
            }
            // to the very cell he works on, in the middle of the grain, too; jobs without one
            // (the hunter's) approach the target
            task::GO_TO_TARGET => match (run.work, run.target) {
                (Some(w), _) => Some((w, 0)),
                (None, t) => t.map(|t| (t, wflag::TARGET_OBJECT)),
            },
            task::GO_TO_POS => Some((run.anchor.offset(node.x, node.y), 0)),
            task::GO_HOME => b_at.and_then(|at| {
                let btype = self.entities.building(run.building)?.btype;
                let info = self.building_info(tribe, btype)?;
                Some((at.offset(info.door.0, info.door.1), 0))
            }),
            _ => None,
        };
        if matches!(
            node.task,
            task::GO_TO_SOURCE_PILE
                | task::GO_TO_DESTINATION_PILE
                | task::GO_TO_TARGET
                | task::GO_TO_POS
                | task::GO_HOME
        ) {
            let Some((to, f)) = walk_target else {
                self.job_failed(id, &run);
                return;
            };
            {
                let s = self.entities.settler_mut(id).unwrap();
                s.vpos = None;
                if !run.walking {
                    s.walker.stop();
                }
            }
            if let (task::GO_TO_TARGET, Some(prey)) = (node.task, self.in_shot(id, &run, pos)) {
                // the hunter shoots from where he is
                let s = self.entities.settler_mut(id).unwrap();
                s.walker.stop();
                if prey != pos {
                    s.dir = direction_of(prey.x - pos.x, prey.y - pos.y);
                }
                run.anchor = pos;
                next(self, run);
                return;
            }
            run.walking = true;
            // to the very cell, or next to a pile: nobody takes a crowd before the door for it
            match self.go(id, to, f) {
                Ok(Some(t)) => {
                    self.entities.settler_mut(id).unwrap().activity = Activity::Job(run);
                    self.sched.register(id, t);
                }
                Ok(None) => {
                    if node.task == task::GO_TO_TARGET {
                        // virtual offsets stay relative to the object; the
                        // worker is shown where he stands
                        run.anchor = run.target.unwrap_or(to);
                        let at = if run.work.is_some() {
                            self.entities.get(id).map_or(to, |e| e.pos)
                        } else {
                            to
                        };
                        self.entities.settler_mut(id).unwrap().vpos = Some(at);
                    } else if node.task == task::GO_HOME {
                        // back home: virtual positions are relative to the building again
                        if let Some(at) = b_at {
                            run.anchor = at;
                        }
                        self.entities.settler_mut(id).unwrap().vpos = Some(to);
                    }
                    next(self, run)
                }
                Err(()) => self.job_failed(id, &run),
            }
            return;
        }
        // timed tasks
        let f = frames(node.job_part, node.dir);
        if run.until == 0 {
            let dur = match node.task {
                task::GO_VIRTUAL => {
                    let to = run.anchor.offset(node.x, node.y);
                    let from = self.entities.settler(id).unwrap().vpos.unwrap_or(pos);
                    let (dx, dy) = (to.x - from.x, to.y - from.y);
                    let s = self.entities.settler_mut(id).unwrap();
                    s.from = from;
                    s.vpos = Some(to);
                    s.step_start = tick;
                    let n = way_ticks(dx, dy);
                    s.step_ticks = n.min(255) as u8;
                    if dx != 0 || dy != 0 {
                        s.dir = direction_of(dx, dy);
                    }
                    n
                }
                task::CHECKIN => {
                    let b = run.building;
                    if let (Some(t), true) = (run.target, run.reserved) {
                        self.release_work_cell(t);
                    }
                    let alive = self.entities.get(b).is_some_and(|e| e.alive)
                        && self.entities.building(b).is_some_and(|x| x.worker == id);
                    if b != 0 && alive {
                        self.job_finished(b);
                        if let Some(bld) = self.entities.building_mut(b) {
                            bld.role = crate::entity::RoleState::Rest { counter: 0 };
                        }
                        self.check_in(b, id);
                    } else {
                        self.job_done(id, &run);
                    }
                    return;
                }
                _ => standing_ticks(&node, f),
            };
            run.started = tick;
            run.until = tick + dur;
        }
        // half-way actions
        let half = run.started
            + match node.task {
                task::GET_GOOD_VIRTUAL | task::PUT_GOOD_VIRTUAL | task::PUT_GOOD => (f / 2).min(run.until - run.started),
                task::GET_GOOD => (f / 2).saturating_sub(1).min(run.until - run.started),
                _ => (run.until - run.started) / 2,
            };
        if !run.half_done && tick >= half {
            run.half_done = true;
            match node.task {
                task::GET_GOOD => {
                    let ok = self
                        .entities
                        .pile(run.source)
                        .is_some_and(|p| p.amount > 0 && p.good == run.good);
                    if !ok {
                        self.job_failed(id, &run);
                        return;
                    }
                    if let Some(p) = self.entities.pile_mut(run.source) {
                        p.amount -= 1;
                        p.leaving = p.leaving.saturating_sub(1);
                    }
                    self.release_slot_if_empty(run.source);
                    self.entities.settler_mut(id).unwrap().carrying = run.good;
                }
                task::PUT_GOOD => {
                    let carrying = self.entities.settler(id).unwrap().carrying;
                    // outdoor workers put the node's good (e.g. grain, fish, water)
                    let g = if carrying != 0 {
                        carrying
                    } else {
                        node.entity.max(0) as u8
                    };
                    let carrier = run.return_to.is_some();
                    let dest = if run.dest != 0 {
                        run.dest
                    } else {
                        self.output_pile(run.building, g).unwrap_or(0)
                    };
                    // a carrier brings one, a worker what he made
                    let n = if carrier { 1 } else { self.output_of(run.building) };
                    let limit = self.numbers().pile as u8;
                    if let Some(p) = self.entities.pile_mut(dest) {
                        p.add(n, limit);
                        if carrier {
                            p.coming = p.coming.saturating_sub(1);
                        }
                    }
                    if !carrier && dest != 0 {
                        self.count_produced(owner, g, n);
                    }
                    if carrier {
                        let b = self.entities.pile(dest).map_or(0, |p| p.building);
                        // goods for export do not count as arrived (trade.rs)
                        let export = self.trade_unit_arrived(b, dest, g, 1);
                        let bt = self.entities.building(b).map(|b| b.btype);
                        if let Some(bt) = bt.filter(|_| !export) {
                            crate::script_api::good_arrived(self, bt, g);
                        }
                        // (both piles are done with him, whatever becomes of them)
                        (run.source, run.dest) = (0, 0);
                    }
                    self.entities.settler_mut(id).unwrap().carrying = 0;
                }
                task::GET_GOOD_VIRTUAL => {
                    let g = node.entity.max(0) as u8;
                    if let Some(p) = self
                        .input_of(run.building, g)
                        .and_then(|p| self.entities.pile_mut(p))
                    {
                        if p.amount > 0 {
                            p.amount -= 1;
                        }
                    }
                    self.entities.settler_mut(id).unwrap().carrying = g;
                }
                task::PUT_GOOD_VIRTUAL => {
                    // smiths put the selected product
                    let g = match node.entity.max(0) as u8 {
                        0 => self
                            .entities
                            .building(run.building)
                            .map_or(0, |b| b.product),
                        g => g,
                    };
                    let n = self.output_of(run.building);
                    let limit = self.numbers().pile as u8;
                    if let Some(p) = self
                        .output_pile(run.building, g)
                        .and_then(|p| self.entities.pile_mut(p))
                    {
                        p.add(n, limit);
                        self.count_produced(owner, g, n);
                        let weaponsmith = self
                            .entities
                            .building(run.building)
                            .is_some_and(|b| b.btype == crate::ids::building::WEAPONSMITH);
                        if weaponsmith {
                            if let Some(c) = self
                                .player_mut(owner)
                                .and_then(|p| p.weapons_made.get_mut(g as usize))
                            {
                                *c += n as u32;
                            }
                        }
                    }
                    self.entities.settler_mut(id).unwrap().carrying = 0;
                }
                _ => {}
            }
        }
        if tick >= run.until {
            // end-of-task effects
            let anchor_target = run.target.unwrap_or(run.anchor);
            match node.task {
                task::WORK_ON_ENTITY | task::WORK_ON_ENTITY_VIRTUAL => {
                    if !self.work_on_object(anchor_target) {
                        self.job_failed(id, &run);
                        return;
                    }
                }
                task::WORK_VIRTUAL => {
                    let hut = self.entities.building(run.building);
                    if hut.is_some_and(|b| b.btype == crate::ids::building::HEALERHUT) {
                        self.healer_done(run.building);
                    }
                }
                task::RESOURCE_GATHERING | task::RESOURCE_GATHERING_VIRTUAL => {
                    let g = node.entity.max(0) as u8;
                    let water = self.world.inside(anchor_target)
                        && self.world.ground[self.world.idx(anchor_target)] >> 4 == 6;
                    if water || self.gather_from(anchor_target) {
                        self.entities.settler_mut(id).unwrap().carrying = g;
                    } else {
                        self.job_failed(id, &run);
                        return;
                    }
                    if run.reserved {
                        self.release_work_cell(anchor_target);
                        run.reserved = false;
                    }
                }
                task::PRODUCE_VIRTUAL if self.veh.workshops.contains_key(&run.building) => {
                    // workshop: the carried unit goes into the vehicle (workshop.rs)
                    let carried = self.entities.settler(id).map_or(0, |s| s.carrying);
                    self.workshop_produce(run.building, carried);
                    self.entities.settler_mut(id).unwrap().carrying = 0;
                }
                task::PLANT => {
                    let plant = rules
                        .data
                        .settlers
                        .get(tribe as usize)
                        .and_then(|m| m.get(&(stype as i32)))
                        .map_or(crate::ids::plant::TREE, |s| s.plant);
                    // (the place was free when he set out; a building site may have come there since)
                    if !self.is_built_on(anchor_target) {
                        self.plant(anchor_target, plant, tribe);
                    }
                    if run.reserved {
                        self.release_work_cell(anchor_target);
                        run.reserved = false;
                    }
                }
                _ => {}
            }
            next(self, run);
        } else {
            let wait = if run.half_done {
                run.until - tick
            } else {
                half.max(tick + 1) - tick
            };
            self.entities.settler_mut(id).unwrap().activity = Activity::Job(run);
            self.sched.register(id, wait.max(1));
        }
        let _ = owner;
    }

    pub fn output_pile(&self, building: Id, good: u8) -> Option<Id> {
        let b = self.entities.building(building)?;
        b.piles.iter().copied().find(|&p| {
            self.entities.pile(p).is_some_and(|pl| {
                pl.role == crate::entity::PileRole::Production && (good == 0 || pl.good == good)
            })
        })
    }

    fn input_of(&self, building: Id, good: u8) -> Option<Id> {
        let b = self.entities.building(building)?;
        b.piles.iter().copied().find(|&p| {
            self.entities
                .pile(p)
                .is_some_and(|pl| pl.role == crate::entity::PileRole::Deliver && pl.good == good)
        })
    }

    // ------------------------------------------------------- construction

    fn leave_site(&mut self, id: Id, site: Id) {
        if let Some(b) = self.entities.building_mut(site) {
            if let Some(s) = b.site.as_mut() {
                s.diggers.retain(|&d| d != id);
                s.builders.retain(|b| b.1 != id);
            }
        }
        self.release_settler(id);
        self.step_off(id);
    }

    /// Walk to a free cell on spiral ring 3 around the settler.
    pub fn step_off(&mut self, id: Id) {
        let Some(pos) = self.entities.get(id).map(|e| e.pos) else {
            return;
        };
        let eco = self.eco_of(pos);
        let sp = crate::grid::Spiral::get();
        let ring3 = &sp.entries[sp.first(3)..=sp.last(3)];
        for e in ring3 {
            let c = pos.offset(e.dx as i32, e.dy as i32);
            if self.world.inside(c)
                && self.world.free(c)
                && self.world.flags[self.world.idx(c)] & 0x77 == 0
                && self.eco_of(c) == eco
            {
                self.entities
                    .settler_mut(id)
                    .unwrap()
                    .walker
                    .go(c, wflag::CLOSE_ENOUGH);
                self.sched.register(id, 1);
                return;
            }
        }
    }

    /// A digger: first to the middle of the site, then from cell to cell; at each he moves the
    /// ground by one step per stroke until it is right.
    fn dig(&mut self, id: Id, pos: Pos, site: Id, cell: Option<Pos>, until: u32) {
        if self.entities.building(site).is_none_or(|b| b.site.is_none()) {
            self.release_settler(id);
            return;
        }
        let Some(c) = cell else {
            self.next_dig(id, site);
            return;
        };
        if self.tick < until {
            self.sched.register(id, until - self.tick);
            return;
        }
        if until == 0 {
            // (the middle of the site belongs to the house to be: next to it is there)
            let middle = self.entity_pos(site) == c;
            match self.go(id, c, if middle { wflag::TARGET_OBJECT } else { 0 }) {
                Ok(Some(t)) => {
                    self.sched.register(id, t);
                    return;
                }
                Ok(None) => {}
                Err(()) => {
                    let i = self.world.idx(c);
                    self.world.flags[i] &= !flag::WORK;
                    self.leave_site(id, site);
                    return;
                }
            }
            if self.finish_step(id) {
                return;
            }
        }
        // one stroke, whose effect shows at its beginning
        let i = self.world.idx(c);
        let target = self.entities.building(site).and_then(|b| b.site.as_ref()).and_then(|s| s.dig.iter().find(|d| d.0 == c)).map(|d| d.1);
        let Some(target) = target.filter(|&t| t != self.world.height[i] && self.can_dig(c, t)) else {
            self.world.flags[i] &= !flag::WORK;
            self.next_dig(id, site);
            return;
        };
        let h = self.world.height[i];
        self.world.height[i] = if h < target { h + 1 } else { h - 1 };
        self.world.bare_earth(c);
        // recompute the brightness of this cell and the one above it
        self.world.relight(c);
        self.world.ground_changed(i);
        let s = self.site_mut(site);
        s.level_left = s.level_left.saturating_sub(1);

        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        let rules = self.rules();
        let part = rules.names().g("D_WORK");
        let f = rules.frames(tribe, part, 0);
        let tick = self.tick;
        let s = self.entities.settler_mut(id).unwrap();
        if until == 0 {
            s.anim = part.max(0) as u16;
            s.anim_start = tick;
            s.dir = direction_of(c.x - pos.x, c.y - pos.y);
        }
        s.activity = Activity::Dig {
            site,
            cell: Some(c),
            until: tick + f,
        };
        self.sched.register(id, f);
    }

    /// Whether a cell can be moved one step towards a height without the slope to the cells of
    /// the rows above and below becoming too steep.
    fn can_dig(&self, c: Pos, target: u8) -> bool {
        let w = &self.world;
        let height = |p: Pos| if w.inside(p) { i32::from(w.height[w.idx(p)]) } else { -100 };
        let h = height(c);
        let (less, more) = self.slopes();
        let (above, below) = if i32::from(target) < h { (h + more, h + less) } else { (h - less, h - more) };
        [(-1, -1, above), (0, -1, above), (0, 1, below), (1, 1, below)].iter().all(|&(dx, dy, limit)| height(c.offset(dx, dy)) != limit)
    }

    /// The digger looks for his next cell, from a random one of the 31 x 31 around the site on,
    /// and sets out at once. If there is none he leaves, and with the last one the levelling is
    /// done.
    fn next_dig(&mut self, id: Id, site: Id) {
        const N: i32 = 31;
        let at = self.entity_pos(site);
        let mut heights = [None; (N * N) as usize];
        for &(p, t) in self.entities.building(site).and_then(|b| b.site.as_ref()).map_or(&[][..], |s| &s.dig[..]) {
            let (x, y) = (p.x - at.x + 15, p.y - at.y + 15);
            if (0..N).contains(&x) && (0..N).contains(&y) {
                heights[(y * N + x) as usize] = Some(t);
            }
        }
        let (x, y) = (self.rng.scaled(N as u32) as i32, self.rng.scaled(N as u32) as i32);
        let found = (1..=N * N).find_map(|k| {
            let n = (y * N + x + 13 * k) % (N * N);
            let t = heights[n as usize]?;
            let p = at.offset(n % N - 15, n / N - 15);
            let i = self.world.idx(p);
            (self.world.height[i] != t && self.world.flags[i] & flag::WORK == 0 && self.can_dig(p, t)).then_some(p)
        });
        let Some(p) = found else {
            let s = self.site_mut(site);
            if s.diggers.len() <= 1 {
                s.level_left = 0;
            }
            self.leave_site(id, site);
            return;
        };
        let i = self.world.idx(p);
        self.world.flags[i] |= flag::WORK;
        self.entities.settler_mut(id).unwrap().activity = Activity::Dig {
            site,
            cell: Some(p),
            until: 0,
        };
        let pos = self.entity_pos(id);
        self.dig(id, pos, site, Some(p), 0);
    }

    fn build(&mut self, id: Id, site: Id, slot: u8, until: u32) {
        let Some((owner, at, btype)) = self
            .entities
            .get(site)
            .and_then(|e| Some((e.owner, e.pos, self.entities.building(site)?.btype)))
        else {
            self.release_settler(id);
            return;
        };
        let Some(info) = self.building_info(self.tribe_of(owner), btype) else {
            return;
        };
        let (dx, dy, dir) = info
            .builders
            .get(slot as usize)
            .copied()
            .unwrap_or((0, 0, 4));
        let spot = at.offset(dx, dy);
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        if until == 0 && self.tweaks.small_repairs && !self.builder_needed(site, id) {
            self.leave_site(id, site);
            return;
        }
        if until == 0 {
            match self.go(id, spot, 0) {
                Ok(Some(t)) => {
                    self.sched.register(id, t);
                    return;
                }
                Ok(None) if self.finish_step(id) => return,
                Ok(None) => {}
                Err(()) => {
                    self.leave_site(id, site);
                    return;
                }
            }
        } else if self.tick < until {
            self.sched.register(id, until - self.tick);
            return;
        } else {
            let f = until - self.entities.settler(id).unwrap().anim_start;
            if !self.site_work(site, f.max(1)) {
                self.leave_site(id, site);
                return;
            }
            if self
                .entities
                .building(site)
                .and_then(|b| b.site.as_ref())
                .is_none()
            {
                return;
            }
        }
        let names = self.rules();
        let part = names.names().g("B_WORK");
        let f = names.frames(tribe, part, dir);
        let tick = self.tick;
        let s = self.entities.settler_mut(id).unwrap();
        s.anim = part.max(0) as u16;
        s.anim_start = tick;
        s.dir = dir.clamp(0, 5) as u8;
        s.activity = Activity::Build {
            site,
            slot,
            until: tick + f,
        };
        self.sched.register(id, f);
    }
}
