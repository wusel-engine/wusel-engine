//! Combat behaviour of mobile fighters: the soldier state machine,
//! target searches, attacks and their resolution, special attacks; plus
//! the walk of recruits to the barracks.

use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral, direction_of, hex_ring};
use crate::job::Walked;
use crate::notices::Notice;
use crate::military::{
    Class, DARK_TRIBE, DOOR_TYPE, MilEvent, Mode, bt, class_of, fight_part, level, tf,
    warrior_type,
};
use crate::walk::{State, wflag};
use std::sync::OnceLock;

/// Hex rings 0..=20 in table order with ring start indices.
pub struct Rings {
    pub cells: Vec<(i32, i32)>,
    pub start: Vec<usize>,
}

pub const MAX_RING: i32 = 20;

pub fn rings() -> &'static Rings {
    static R: OnceLock<Rings> = OnceLock::new();
    R.get_or_init(|| {
        let mut cells = Vec::new();
        let mut start = Vec::new();
        for r in 0..=MAX_RING {
            start.push(cells.len());
            cells.extend(hex_ring(r));
        }
        start.push(cells.len());
        Rings { cells, start }
    })
}

/// The same place as seen by somebody who begins to look on the other side ([`Game::looks_round`]).
fn seen(round: bool, (dx, dy): (i32, i32)) -> (i32, i32) {
    if round { (-dx, -dy) } else { (dx, dy) }
}

impl Rings {
    /// Cells of rings `a..=b`.
    pub fn range(&self, a: i32, b: i32) -> &[(i32, i32)] {
        let a = a.clamp(0, MAX_RING) as usize;
        let b = b.clamp(0, MAX_RING) as usize;
        &self.cells[self.start[a]..self.start[b + 1]]
    }
}

impl Game {
    /// Scheduler entry for settlers with `Activity::Military`.
    pub fn update_military_settler(&mut self, id: Id) {
        let Some(stype) = self.entities.settler(id).map(|s| s.stype) else {
            return;
        };
        if stype == DOOR_TYPE {
            return;
        }
        let Some(u) = self.unit(id) else {
            if crate::military::is_unit(stype) {
                self.make_unit(id);
            } else {
                self.release_settler(id);
            }
            return;
        };
        if u.recruit.is_some() {
            self.update_recruit(id);
        } else if u.inside {
        } else if u.guard {
            self.update_guard(id);
        } else if self.is_guest_soldier(id) {
            // (he does nothing by himself)
            self.sched.register(id, 16);
        } else if u.spell.is_some() {
            self.update_priest(id);
        } else if stype == crate::dark::SHAMAN && self.update_shaman(id) {
        } else {
            self.update_fighter(id);
        }
    }

    /// Soldier `id` stands about, nobody is next to him, and it is not time
    /// to look for enemies yet: nothing to do in this tick.
    pub(crate) fn stands_alone(&self, id: Id) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        let Kind::Settler(s) = &e.kind else {
            return false;
        };
        if !matches!(s.activity, crate::entity::Activity::Military)
            || s.anim != 0
            || s.displacement != 0
            || !matches!(s.walker.state, State::Idle | State::Failed | State::Arrived)
        {
            return false;
        }
        let (tick, w, pos) = (self.tick, &self.world, e.pos);
        self.unit(id).is_some_and(|u| {
            tick < u.next_full
                && u.dest.is_none()
                && u.target == 0
                && u.building == 0
                && u.attack_until == 0
                && u.frozen_until <= tick
                && u.frightened_until <= tick
                && !u.inside
                && !u.guard
                && u.recruit.is_none()
                && u.spell.is_none()
        }) && !w.blocked(pos)
            && w.move_class(pos) != crate::world::cost::REPELLED
            && (0..6u8).all(|d| {
                let c = pos.step(d);
                !w.inside(c) || w.map_obj[w.idx(c)] == 0
            })
    }

    /// An idle unit standing around may be pushed aside by passers, like
    /// idle civilians.
    pub fn unit_pushable(&self, id: Id) -> bool {
        let is_guest = || self.entities.get(id).is_some_and(|e| self.is_guest(e.owner));
        self.unit(id).is_some_and(|u| {
            u.mode == Mode::Idle
                && u.dest.is_none()
                && u.attack_until == 0
                && !u.chasing
                && !u.inside
                && !u.guard
                && u.recruit.is_none()
                && u.spell.is_none()
                && !is_guest()
        })
    }

    pub(crate) fn target_alive(&self, t: Id, uid: u32) -> bool {
        t != 0
            && self
                .entities
                .get(t)
                .is_some_and(|e| e.alive && e.uid == uid)
    }

    pub(crate) fn entity_pos(&self, id: Id) -> Pos {
        self.entities.get(id).map_or(Pos::default(), |e| e.pos)
    }

    /// One walk step toward `goal`; `replan` forces a new path.
    pub(crate) fn unit_walk(&mut self, id: Id, goal: Pos, flags: u32, replan: bool) -> Walked {
        {
            let s = self.entities.settler_mut(id).unwrap();
            let stale = matches!(s.walker.state, State::Idle | State::Failed | State::Arrived);
            if replan || stale || s.walker.target != goal {
                s.walker.go(goal, flags);
            }
        }
        if let Some(left) = self.step_left(id) {
            return Walked::Stepped(left);
        }
        let r = self.walk_step(id);
        if let Walked::Stepped(_) = r {
            let stype = self.entities.settler(id).map_or(0, |s| s.stype);
            let t = self.numbers().step_ticks(stype, true);
            let s = self.entities.settler_mut(id).unwrap();
            s.step_ticks = t;
            s.displacement = 5;
            return Walked::Stepped(t as u32);
        }
        r
    }

    /// The fighter state machine.
    fn update_fighter(&mut self, id: Id) {
        let tick = self.tick;
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (pos, owner) = (e.pos, e.owner);
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        if self.unit(id).is_some_and(|u| u.attack_until != 0) {
            let until = self.unit(id).unwrap().attack_until;
            if tick < until {
                self.sched.register(id, until - tick);
                return;
            }
            self.resolve_attack(id);
            if !self.entities.get(id).is_some_and(|e| e.alive) {
                return;
            }
        }
        // medic charges regenerate
        if let Some(Class::M) = class_of(stype) {
            let max = self
                .rules()
                .config
                .int("LOGIC", "MedicNumberOfHealings", 1)
                .max(0) as u8;
            let regen = self
                .rules()
                .config
                .int("LOGIC", "MedicTicksToRegeneration", 28)
                .max(1) as u32;
            let u = self.unit_mut(id).unwrap();
            if u.heal_charges < max && tick >= u.heal_regen {
                if u.heal_regen != 0 {
                    u.heal_charges += 1;
                }
                u.heal_regen = tick + regen;
            }
        }
        let u = self.unit(id).unwrap().clone();
        if u.frozen_until > tick {
            self.set_still(id);
            // he looks every 8 ticks whether he is free, no sooner
            self.sched.register(id, 8);
            return;
        }
        if u.frightened_until > tick {
            self.wander(id);
            return;
        }
        // shaman and saboteur behaviour (civilians, buildings) is not implemented
        let cls = class_of(stype).filter(|c| !matches!(c, Class::S | Class::Sab));
        let mut full = tick >= u.next_full;
        let mut chasing = u.chasing;
        // where a full update sends him: to a target, a spot at a building or
        // away from somebody too close
        let mut heading: Option<(Pos, u32)> = None;
        let mut target = if self.target_alive(u.target, u.target_uid) {
            u.target
        } else {
            0
        };
        let mut next_full = u.next_full;
        match (u.mode, cls) {
            (Mode::Idle | Mode::AttackMove, Some(c)) => {
                if !full && u.target != 0 {
                    if target != 0 && self.still_attackable(id, c, target) {
                        self.set_target(id, target, false, next_full);
                        self.start_attack(id, target);
                        return;
                    }
                    // his target fell or stepped away: unless he is on his way
                    // to one, he looks about at once
                    full = !chasing;
                }
                if full {
                    chasing = false;
                    next_full = tick + 30;
                    // axe warriors attack military buildings first (axe.rs)
                    let axe = (c == Class::A).then(|| self.axe_vs_buildings(id)).flatten();
                    if let Some(crate::axe::AxeAct::Attack(b)) = axe {
                        self.set_target(id, b, false, next_full);
                        self.start_attack(id, b);
                        return;
                    }
                    // (a squad leader who helps everybody around him leaves the enemies to them and stays behind)
                    let foe = if self.stays_behind(id) { self.scan(id, c).or_else(|| self.fought_around(id)) } else { None };
                    if let Some(foe) = foe.filter(|_| self.immediate_check(id, c).is_none()) {
                        match self.place_behind(id, self.entity_pos(foe)) {
                            Some(to) => {
                                chasing = true;
                                target = foe;
                                heading = Some((to, wflag::CLOSE_ENOUGH));
                                next_full = tick + (4 * pos.dist(to)).clamp(8, 30) as u32;
                            }
                            None => {
                                self.set_target(id, 0, false, tick + 15);
                                self.set_still(id);
                                self.sched.register(id, 15);
                                return;
                            }
                        }
                    } else if self.enemy_near(pos, owner) || self.medic_has_patient(id, c) {
                        if let Some(t) = self.immediate_check(id, c) {
                            self.set_target(id, t, false, next_full);
                            self.start_attack(id, t);
                            return;
                        }
                        let found = if let Some(crate::axe::AxeAct::Walk(b, spot)) = axe {
                            Some((b, spot, wflag::CLOSE_ENOUGH))
                        } else if let Some(t) = self.scan(id, c) {
                            Some((t, self.entity_pos(t), wflag::TARGET_OBJECT))
                        } else if self.reach(id).first > 1 {
                            self.evade_scan(id, c).map(|(t, to)| (t, to, wflag::CLOSE_ENOUGH))
                        } else {
                            None
                        };
                        if let Some((t, to, flags)) = found {
                            chasing = true;
                            target = t;
                            heading = Some((to, flags));
                            let d = pos.dist(to);
                            if d <= 8 {
                                next_full = tick + (4 * d - 4).max(0) as u32;
                            }
                        }
                    }
                }
                if target != 0 && !chasing {
                    target = 0;
                }
            }
            (Mode::Guard, Some(c)) => {
                if target != 0 && self.attackable(id, c, target) {
                    self.start_attack(id, target);
                    return;
                }
                if full || u.target != 0 {
                    next_full = tick + 30;
                    if let Some(t) = self.immediate_check(id, c) {
                        self.set_target(id, t, false, next_full);
                        self.start_attack(id, t);
                        return;
                    }
                }
                target = 0;
                chasing = false;
            }
            _ => {
                target = 0;
                chasing = false;
            }
        }
        if chasing && target == 0 {
            // the one he is after is gone: he goes on to where that was, until
            // he looks about again
            self.unit_mut(id).unwrap().next_full = next_full;
        } else {
            self.set_target(id, target, chasing, next_full);
        }
        // movement
        let walker = self.entities.settler(id).unwrap().walker.outline();
        let stale = matches!(walker.state, State::Idle | State::Failed | State::Arrived);
        let goal = if let Some((to, flags)) = heading {
            if stale || pos.dist(to) <= 4 || walker.target.dist(to) > 2 {
                Some((to, flags, true, 0u8))
            } else {
                Some((walker.target, flags, false, 0))
            }
        } else if chasing && !stale {
            Some((walker.target, wflag::CLOSE_ENOUGH, false, 0))
        } else {
            let flags = if u.building != 0 {
                wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH
            } else {
                wflag::CLOSE_ENOUGH
            };
            u.dest.map(|d| (d, flags, false, 1))
        };
        let Some((goal, flags, replan, what)) = goal else {
            // nowhere to go: he steps away from whoever stands next to him,
            // from doors and piles and from a building put onto him
            if !self.lets_him_come(owner, pos) && let Some(t) = self.idle_walk(id, pos) {
                self.sched.register(id, t);
                return;
            }
            self.set_still(id);
            self.sched.register(id, 1);
            return;
        };
        // a squad leader waits for followers far behind (squad.rs)
        if what == 1 && self.leader_waits(id) {
            self.set_still(id);
            self.sched.register(id, 4);
            return;
        }
        match self.unit_walk(id, goal, flags, replan) {
            Walked::Stepped(t) => self.sched.register(id, t),
            Walked::Waiting => self.sched.register(id, 1),
            Walked::Arrived => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                match what {
                    0 => self.sched.register(id, 1),
                    _ => self.arrived(id),
                }
            }
            Walked::Failed => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                let u = self.unit_mut(id).unwrap();
                match what {
                    0 => {
                        u.target = 0;
                        u.chasing = false;
                    }
                    _ => {
                        if u.building != 0 {
                            // could not reach the building: give up the order
                            let b = u.building;
                            u.building = 0;
                            u.mode = Mode::Idle;
                            u.dest = None;
                            let _ = b;
                        } else {
                            u.dest = u.queue.pop_front();
                            if u.dest.is_none() && u.mode != Mode::Guard {
                                u.mode = Mode::Idle;
                            }
                        }
                    }
                }
                self.set_still(id);
                self.sched.register(id, 1 + self.rng.modulo(4));
            }
        }
    }

    fn set_target(&mut self, id: Id, t: Id, chasing: bool, next_full: u32) {
        let uid = self.entities.get(t).map_or(0, |e| e.uid);
        if let Some(u) = self.unit_mut(id) {
            u.target = t;
            u.target_uid = if t != 0 { uid } else { 0 };
            u.chasing = chasing && t != 0;
            u.next_full = next_full;
        }
    }

    /// Standing still: no animation, no displacement.
    fn set_still(&mut self, id: Id) {
        if let Some(s) = self.entities.settler_mut(id) {
            s.anim = 0;
            s.displacement = 0;
        }
    }

    /// Reached the destination of the current order.
    fn arrived(&mut self, id: Id) {
        let pos = self.entity_pos(id);
        let u = self.unit_mut(id).unwrap();
        if u.building != 0 {
            let b = u.building;
            self.enter_building(id, b);
            return;
        }
        if let Some(p) = u.patrol {
            let back = u.dest.unwrap_or(pos);
            u.dest = Some(p);
            u.patrol = Some(back);
        } else if let Some(n) = u.queue.pop_front() {
            u.dest = Some(n);
        } else {
            u.dest = None;
            if u.mode != Mode::Guard {
                u.mode = Mode::Idle;
            }
        }
        self.set_still(id);
        self.sched.register(id, 1);
    }

    /// Frightened units wander and do not fight.
    fn wander(&mut self, id: Id) {
        let pos = self.entity_pos(id);
        let d = self.rng.modulo(6) as u8;
        let to = pos.step(d).step(d);
        match self.unit_walk(id, to, wflag::CLOSE_ENOUGH | wflag::NEAREST, true) {
            Walked::Stepped(t) => self.sched.register(id, t),
            _ => self.sched.register(id, 1 + self.rng.modulo(4)),
        }
    }

    // ------------------------------------------------------- searches

    /// `t` is a valid target (or heal patient) within the class's attack range.
    fn attackable(&self, id: Id, c: Class, t: Id) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        if self.is_patient(id, t) {
            return true; // a held heal target counts as in range
        }
        if self.valid_target(e.owner, c, t).is_none() {
            return false;
        }
        let d = e.pos.dist(self.entity_pos(t));
        let p = self.reach(id);
        // a war machine is wide
        let wide = matches!(self.entities.get(t).map(|e| &e.kind), Some(Kind::Vehicle(v)) if v.vtype == crate::vehicle::vt::WARMACHINE);
        d >= p.first && d <= p.last + wide as i32
    }

    /// Whether `id` strikes at his last target again without looking about:
    /// axe warriors always look (for buildings), medics without charges too.
    fn still_attackable(&self, id: Id, c: Class, t: Id) -> bool {
        match c {
            Class::A => false,
            Class::M if self.heal_charges(id) == 0 => false,
            _ => self.attackable(id, c, t),
        }
    }

    /// How far fighter `id` hits and looks.
    fn reach(&self, id: Id) -> crate::numbers::Reach {
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        self.numbers().reach[(stype as usize).min(crate::numbers::SETTLERS - 1)]
    }

    fn heal_charges(&self, id: Id) -> u8 {
        self.unit(id).map_or(0, |u| u.heal_charges)
    }

    /// `t` is a wounded allied settler a medic with a charge may heal.
    fn is_patient(&self, medic: Id, t: Id) -> bool {
        let Some(m) = self.entities.get(medic) else {
            return false;
        };
        if !matches!(
            self.entities.settler(medic).and_then(|s| class_of(s.stype)),
            Some(Class::M)
        ) || self.heal_charges(medic) == 0
            || t == medic
        {
            return false;
        }
        let Some(e) = self.entities.get(t) else {
            return false;
        };
        let Kind::Settler(s) = &e.kind else {
            return false;
        };
        s.stype != DOOR_TYPE
            && self.on_map(t)
            && e.owner != 0
            && self.alliance(e.owner) == self.alliance(m.owner)
            && e.health > 0
            && e.health < self.full_hp(e.owner, e.tribe, s.stype)
    }

    /// A standard bearer who heals `t` heals all others around himself as well.
    fn heal_around(&mut self, id: Id, t: Id, add: i32) {
        let at = self.entity_pos(id);
        let radius = self.numbers().standard_radius.max(0);
        let others: Vec<Id> = Spiral::get()
            .up_to(radius as usize)
            .iter()
            .map(|s| self.occupant(at.offset(s.dx as i32, s.dy as i32)))
            .filter(|&o| o >= 7 && o != t && self.is_patient(id, o))
            .collect();
        for o in others {
            let max = self.entities.get(o).map_or(0, |e| self.full_hp(e.owner, e.tribe, self.entities.settler(o).map_or(0, |s| s.stype)));
            if let Some(e) = self.entities.get_mut(o) {
                e.health = (e.health + add).min(max);
            }
        }
    }

    fn medic_has_patient(&self, id: Id, c: Class) -> bool {
        c == Class::M && self.heal_charges(id) > 0 && self.find_patient(id, 2).is_some()
    }

    fn find_patient(&self, id: Id, max_ring: i32) -> Option<Id> {
        let pos = self.entity_pos(id);
        rings()
            .range(1, max_ring)
            .iter()
            .map(|&(dx, dy)| pos.offset(dx, dy))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .find(|&o| o >= 7 && self.is_patient(id, o))
    }

    /// Everybody looks for enemies in the same order of directions, and so one of two equal armies chooses its targets better
    /// than the other: the one on the right wins three of four fights, in the original as well. With this every second look
    /// begins on the opposite side, whoever it is. (Not by chance: the same on every machine.)
    fn looks_round(&self, id: Id) -> bool {
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        self.tweaks.small_repairs && (uid.wrapping_mul(0x9e37_79b9) ^ (self.tick / 8).wrapping_mul(0x85eb_ca6b)).count_ones() % 2 == 1
    }

    fn occupant(&self, c: Pos) -> Id {
        if self.world.inside(c) {
            self.world.map_obj[self.world.idx(c)]
        } else {
            0
        }
    }

    /// The people of whoever has given up for good do not fight, and they do not run from an enemy
    /// beside them either: stepping away from him again and again, they would never be hit.
    fn lets_him_come(&self, owner: u8, pos: Pos) -> bool {
        let enemy = |c: Pos| self.entities.get(self.occupant(c)).is_some_and(|e| e.alive && self.at_war(owner, e.owner));
        self.stands(owner) && (0..6u8).any(|d| enemy(pos.step(d)))
    }

    /// The class's "immediate" check.
    fn immediate_check(&self, id: Id, c: Class) -> Option<Id> {
        let e = self.entities.get(id)?;
        let (pos, owner) = (e.pos, e.owner);
        match c {
            Class::Sw | Class::SL => self.adjacent_check(id, pos, owner, c),
            Class::M => {
                if self.heal_charges(id) > 0 {
                    if let Some(p) = self.find_patient(id, 2) {
                        return Some(p);
                    }
                }
                self.adjacent_check(id, pos, owner, c)
            }
            // (somebody has destroyed his arrows)
            Class::Bo if self.unit(id).is_some_and(|u| u.no_arrows_until > self.tick) => None,
            Class::Bo | Class::B | Class::C | Class::A => {
                let p = self.reach(id);
                let t = self.ranged_check(id, pos, owner, c, (p.first, p.last));
                if c == Class::Bo {
                    // the nearest enemy manakopter closer than ring `last`
                    // replaces a ground target of priority ≤ 3
                    let low = t.is_none_or(|t| self.valid_target(owner, c, t).unwrap_or(0) <= 3);
                    if low {
                        if let Some(k) = self.kopter_near(pos, owner, p.last - 1) {
                            return Some(k);
                        }
                    }
                }
                t
            }
            Class::S | Class::Sab => None,
        }
    }

    fn adjacent_check(&self, id: Id, pos: Pos, owner: u8, c: Class) -> Option<Id> {
        let mut best: Option<(u8, Id)> = None;
        let first = if self.looks_round(id) { 3 } else { 0 };
        for d in 0..6u8 {
            let o = self.occupant(pos.step((d + first) % 6));
            if o < 7 {
                continue;
            }
            if let Some(p) = self.valid_target(owner, c, o) {
                if p > 0 && best.is_none_or(|b| p > b.0) {
                    best = Some((p, o));
                }
            }
        }
        if best.is_none() {
            // exactly one neighbour holds a wheeled-vehicle marker: the war
            // machine's centre is two cells away
            let markers = (0..6u8)
                .filter(|&d| (1..=6).contains(&self.occupant(pos.step(d))))
                .count();
            if markers == 1 {
                for &(dx, dy) in rings().range(2, 2) {
                    let o = self.occupant(pos.offset(dx, dy));
                    if o >= 7 && self.valid_target(owner, c, o).is_some() {
                        return Some(o);
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    fn ranged_check(&self, id: Id, pos: Pos, owner: u8, c: Class, (first, last): (i32, i32)) -> Option<Id> {
        let mut best: Option<(u8, Id)> = None;
        let mut budget: Option<u32> = None;
        let round = self.looks_round(id);
        for &at in rings().range(first, last) {
            let (dx, dy) = seen(round, at);
            if let Some(b) = budget.as_mut() {
                if *b == 0 {
                    break;
                }
                *b -= 1;
            }
            let o = self.occupant(pos.offset(dx, dy));
            if o < 7 {
                continue;
            }
            let Some(p) = self.valid_target(owner, c, o) else {
                continue;
            };
            if p > 0 && best.is_none_or(|b| p > b.0) {
                best = Some((p, o));
                if p >= 8 {
                    break;
                }
                if p >= 4 && budget.is_none() {
                    budget = Some(200);
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Aggro scan: first valid target from ring first+1 to `sight`.
    fn scan(&self, id: Id, c: Class) -> Option<Id> {
        let e = self.entities.get(id)?;
        if self.stands(e.owner) {
            return None;
        }
        let (pos, owner) = (e.pos, e.owner);
        let p = self.reach(id);
        if c == Class::Bo {
            // an enemy manakopter closer than his sight always wins
            if let Some(k) = self.kopter_near(pos, owner, p.sight - 1) {
                return Some(k);
            }
        }
        let medic = c == Class::M && self.heal_charges(id) > 0;
        let round = self.looks_round(id);
        for &at in rings().range(p.first + 1, p.sight) {
            let (dx, dy) = seen(round, at);
            let o = self.occupant(pos.offset(dx, dy));
            if o < 7 {
                continue;
            }
            if self.valid_target(owner, c, o).is_some() || (medic && self.is_patient(id, o)) {
                return Some(o);
            }
        }
        None
    }

    /// Ranged units leave when an enemy is inside their minimum range: who that is, and
    /// where to.
    fn evade_scan(&mut self, id: Id, c: Class) -> Option<(Id, Pos)> {
        let e = self.entities.get(id)?;
        let (pos, owner) = (e.pos, e.owner);
        let p = self.reach(id);
        let mut found = None;
        let round = self.looks_round(id);
        for &at in rings().range(1, p.first - 1) {
            let (dx, dy) = seen(round, at);
            let o = self.occupant(pos.offset(dx, dy));
            if o >= 7 && self.valid_target(owner, c, o).is_some() {
                found = Some((o, direction_of(dx, dy)));
                break;
            }
        }
        let (near, dir) = found?;
        // away from him; the original does not know where he is and always takes one of the
        // three directions to the left
        let from = if self.tweaks.archers_retreat { dir as u32 } else { 0 };
        let fd = (from + self.rng.modulo(3) + 2) % 6;
        let (sx, sy) = DIRS[fd as usize];
        let aim = pos.offset(6 * sx, 6 * sy);
        let sector = self.tiling().sector(&self.world, pos);
        Spiral::get()
            .up_to(4)
            .iter()
            .map(|s| aim.offset(s.dx as i32, s.dy as i32))
            .find(|&c| {
                self.world.inside(c)
                    && self.world.free(c)
                    && self.tiling().sector(&self.world, c) == sector
            })
            .map(|c| (near, c))
    }

    // ------------------------------------------------------- attacks

    /// Start the attack animation against `t`.
    fn start_attack(&mut self, id: Id, t: Id) {
        let tick = self.tick;
        let e = self.entities.get(id).unwrap();
        let (pos, tribe) = (e.pos, e.tribe);
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        let heal = self.is_patient(id, t);
        let tp = self.entity_pos(t);
        let dir = if tp == pos {
            self.entities.settler(id).map_or(0, |s| s.dir)
        } else {
            direction_of(tp.x - pos.x, tp.y - pos.y)
        };
        let (part, f) = self.attack_frames(tribe, stype, fight_part(stype, heal), dir);
        let s = self.entities.settler_mut(id).unwrap();
        s.anim = part;
        s.anim_start = tick;
        s.dir = dir;
        s.displacement = 10;
        let tuid = self.entities.get(t).map_or(0, |e| e.uid);
        let u = self.unit_mut(id).unwrap();
        u.attack_until = tick + f;
        u.attack_target = t;
        u.attack_uid = tuid;
        u.attack_heal = heal;
        u.invisible_until = 0; // invisibility ends with an attack
        if matches!(class_of(stype), Some(Class::Bo | Class::B | Class::C)) {
            let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
            let missile = crate::military::missile::of_soldier(stype, tribe);
            // the level-2 backpack catapultist throws two stones
            let starts: &[u32] = if stype == 62 { &[10, 20] } else { &[15] };
            for &d in starts {
                self.mil.events.push(MilEvent::Missile {
                    from: pos,
                    to: tp,
                    start: tick + d,
                    kind: warrior_type(stype),
                    missile,
                    lift: (0, 0),
                });
            }
        }
        self.sched.register(id, f);
    }

    /// End of an attack animation: deliver the hit.
    fn resolve_attack(&mut self, id: Id) {
        let tick = self.tick;
        let u = self.unit_mut(id).unwrap();
        let (t, tuid, heal) = (u.attack_target, u.attack_uid, u.attack_heal);
        u.attack_until = 0;
        u.attack_target = 0;
        self.set_still(id);
        if !self.target_alive(t, tuid) || !(self.on_map(t) || crate::dark::is_kopter(self, t)) {
            return;
        }
        let Some((_, f)) = self.target_props(t) else {
            return;
        };
        let e = self.entities.get(id).unwrap();
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        let fighter = crate::folk::soldier(stype).map_or(0, |s| s.0.fighter);
        if heal {
            let misc = self.settler_values(tribe, stype).map_or(0, |s| s.misc);
            let misc = if misc > 0 {
                misc
            } else {
                [3, 5, 7][(level(stype).clamp(1, 3) - 1) as usize]
            };
            let s = if self.numbers().medics_strength != 0 { self.strength_at(owner, pos) } else { 256 };
            let add = ((s * misc + 127) >> 8).max(1);
            let te = self.entities.get(t).unwrap();
            let max = self.full_hp(te.owner, te.tribe, self.entities.settler(t).map_or(0, |s| s.stype));
            let te = self.entities.get_mut(t).unwrap();
            te.health = (te.health + add).min(max);
            if fighter == crate::folk::STANDARDBEARER {
                self.heal_around(id, t, add);
            }
            let u = self.unit_mut(id).unwrap();
            u.heal_charges = u.heal_charges.saturating_sub(1);
            return;
        }
        if f & (tf::MELEE | tf::RANGED) == 0 {
            return;
        }
        let building = matches!(self.entities.get(t).map(|e| &e.kind), Some(Kind::Building(_)));
        let mut d = self.attack_damage(id, building);
        if fighter == crate::folk::SLINGER
            && self.target_props(t).is_some_and(|p| p.0 == crate::military::wt::BOW)
        {
            d += d * self.numbers().versus[level(stype).clamp(1, 3) as usize - 1] / 100;
        }
        let tpos = self.entity_pos(t);
        let target_wt = self.target_props(t).map_or(0, |p| p.0);
        let target_dark = self.entities.get(t).is_some_and(|e| e.tribe == DARK_TRIBE);
        self.notice_for(t, Notice::Attacked);
        self.decrease(t, d, owner);
        match class_of(stype) {
            Some(Class::C) => {
                // backpack catapult splash
                let n = self.numbers();
                let l = (level(stype).clamp(1, 3) - 1) as usize;
                // (a fire lance burns those next to its target only)
                let (pct, radius) = match fighter {
                    crate::folk::FIRELANCER => (n.flame[l], 1),
                    _ => (n.splash[l], n.splash_radius),
                };
                let near = n.splash_near;
                let victims: Vec<(Id, i32)> = Spiral::get()
                    .up_to(radius as usize)
                    .iter()
                    .map(|s| tpos.offset(s.dx as i32, s.dy as i32))
                    .filter_map(|c| {
                        let o = self.occupant(c);
                        (o >= 7 && o != t && self.valid_target(owner, Class::C, o).is_some())
                            .then(|| (o, c.dist(tpos)))
                    })
                    .collect();
                for (v, dist) in victims {
                    let dd = if dist <= near {
                        pct * d / 100
                    } else {
                        pct * d / 200
                    };
                    self.decrease(v, dd, owner);
                }
            }
            Some(Class::B) if fighter != crate::folk::SLINGER => {
                // freeze of a blowgun, or caught in a net
                let ok = if target_dark {
                    matches!(target_wt, 2 | 3)
                } else {
                    (2..=5).contains(&target_wt)
                };
                let frozen = self.unit(t).is_some_and(|u| u.frozen_until > tick);
                if ok && !frozen && self.target_alive(t, tuid) {
                    let n = self.numbers();
                    let chance = if fighter == crate::folk::NETTHROWER { &n.net } else { &n.freeze };
                    let pct = chance[(level(stype).clamp(1, 3) - 1) as usize] as u32;
                    let least = n.freeze_ticks as u32;
                    if self.rng.percent(pct) {
                        let dur = least + (self.rng.next() & 15);
                        if let Some(u) = self.unit_mut(t) {
                            u.frozen_until = tick + dur;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------- recruits

    fn update_recruit(&mut self, id: Id) {
        let r = self.unit(id).unwrap().recruit.clone().unwrap();
        let Some(be) = self.entities.get(r.barracks).filter(|e| e.alive) else {
            self.cancel_recruit(id);
            return;
        };
        let (bpos, btribe) = (be.pos, be.tribe);
        let Some(info) = self
            .entities
            .building(r.barracks)
            .and_then(|b| self.building_info(btribe, b.btype))
        else {
            self.cancel_recruit(id);
            return;
        };
        let door = bpos.offset(info.door.0, info.door.1);
        // (in at the door, not from beside it; close to it when others stand in the way)
        match self.go(id, door, wflag::CLOSE_ENOUGH) {
            Ok(Some(t)) => self.sched.register(id, t),
            Ok(None) => self.recruit_arrived(id, r.barracks, bpos, &info),
            Err(()) => self.cancel_recruit(id),
        }
    }

    /// The carrier picks up weapon (and gold, armour) and becomes a soldier.
    fn recruit_arrived(
        &mut self,
        id: Id,
        barracks: Id,
        bpos: Pos,
        info: &wusel_formats::gamedata::BuildingInfo,
    ) {
        let r = self.unit_mut(id).unwrap().recruit.take().unwrap();
        for &(p, n) in &r.goods {
            if let Some(pl) = self.entities.pile_mut(p) {
                pl.amount = pl.amount.saturating_sub(n);
                pl.leaving = pl.leaving.saturating_sub(n);
            }
        }
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        if let Some(s) = self.entities.settler_mut(id) {
            s.stype = r.stype;
            s.carrying = 0;
            s.anim = 0;
        }
        if let Some(p) = self.mil_player(owner) {
            p.soldiers_produced += 1;
        }
        self.tally_settler(owner, r.stype);
        crate::script_api::settler_changed_type(self, r.stype);
        self.unit_made(id);
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        let hp = self.full_hp(owner, tribe, r.stype);
        self.entities.get_mut(id).unwrap().health = hp;
        // walk to a free cell within 15 of the gathering point
        let wc = self.entities.building(barracks).map_or(
            (info.working_pos.0 as i32, info.working_pos.1 as i32),
            |b| b.work_center,
        );
        let gather = bpos.offset(wc.0, wc.1);
        let pos = self.entity_pos(id);
        self.gather_at(id, pos, gather);
    }

    /// The new soldier or priest `id`, who stands at `pos`, walks to a free cell near the place
    /// where the new ones gather.
    pub(crate) fn gather_at(&mut self, id: Id, pos: Pos, gather: Pos) {
        let sector = self.tiling().sector(&self.world, pos);
        let dest = Spiral::get()
            .up_to(15)
            .iter()
            .map(|s| gather.offset(s.dx as i32, s.dy as i32))
            .find(|&c| {
                self.world.inside(c)
                    && self.world.free(c)
                    && self.world.move_class(c) != crate::world::cost::REPELLED
                    && self.tiling().sector(&self.world, c) == sector
            });
        let tick = self.tick;
        let u = self.unit_mut(id).unwrap();
        u.dest = dest;
        u.mode = if dest.is_some() {
            Mode::AttackMove
        } else {
            Mode::Idle
        };
        u.next_full = tick;
        self.sched.register(id, 1);
    }

    /// The healer waits inside his hut. A wounded soldier in front of it is
    /// the job (`true`); otherwise the hut looks at the next 30 places of
    /// its working area every 31 ticks and calls the first idle wounded one,
    /// and then gives him ten rounds to come.
    ///
    /// With `Tweaks::healed_leave` the area that was moved is where the healed go
    /// ([`Self::healer_done`]). The hut then looks around itself as well, and cures who waits
    /// beside its flag, too, when the crowd lets him no nearer.
    pub(crate) fn healer_update(&mut self, id: Id) -> (bool, u32) {
        const LOOK: u32 = 31;
        let Some(e) = self.entities.get(id) else {
            return (false, LOOK);
        };
        let (owner, at, tribe) = (e.owner, e.pos, e.tribe);
        let Some(b) = self.entities.building(id).cloned() else {
            return (false, LOOK);
        };
        let Some(info) = self.building_info(tribe, b.btype) else {
            return (false, LOOK);
        };
        let flag = at.offset(info.flag.0, info.flag.1);
        let me = self.alliance(owner);
        let wounded = |g: &Game, o: Id| {
            g.unit(o).is_some()
                && g.on_map(o)
                && g.entities.get(o).is_some_and(|e| {
                    e.owner != 0
                        && g.alliance(e.owner) == me
                        && e.health > 0
                        && e.health
                            < g.full_hp(e.owner, e.tribe, g.entities.settler(o).map_or(0, |s| s.stype))
                })
        };
        let leave = self.tweaks.healed_leave;
        // (nobody stays on the Trojans' own place, it is so near to the house that it is kept free: whoever is called
        // ends up beside it)
        let kept_free = self.world.flag(flag, crate::world::flag::REPELLING);
        let beside = crate::grid::DIRS.into_iter().filter(|_| leave || kept_free).map(|(dx, dy)| flag.offset(dx, dy));
        let patient = std::iter::once(flag).chain(beside).map(|c| (c, self.occupant(c))).find(|&(c, o)| {
            // (beside the flag: only whoever has nothing else to do)
            o >= 7 && wounded(self, o) && (c == flag || self.unit_pushable(o))
        });
        if let Some((_, o)) = patient {
            if let Some(b) = self.entities.building_mut(id) {
                (b.counter, b.credits) = (o, 0);
            }
            return (true, 0);
        }
        if b.credits > 0 {
            if let Some(b) = self.entities.building_mut(id) {
                b.credits -= 1;
            }
            return (false, LOOK);
        }
        let center = at.offset(b.work_center.0, b.work_center.1);
        let radius = info.working_area_radius.clamp(1, 30) as usize;
        let sp = Spiral::get();
        let n = sp.up_to(radius).len();
        // (around the hut first, then where the area was moved to; twice the land in the same time)
        let moved = self.first_work_center(owner, b.btype).is_some_and(|first| first != b.work_center);
        let (round, looks) = if leave && moved { (2 * n, 60) } else { (n, 30) };
        let mut cursor = b.search[0].0 as usize % round;
        let mut called = false;
        for _ in 0..looks {
            let s = sp.entries[cursor % n];
            let center = if cursor + n < round { at } else { center };
            cursor = (cursor + 1) % round;
            let o = self.occupant(center.offset(s.dx as i32, s.dy as i32));
            if o >= 7 && wounded(self, o) && self.unit_pushable(o) {
                let u = self.unit_mut(o).unwrap();
                u.dest = Some(flag);
                u.mode = Mode::Forced;
                self.heed(o);
                called = true;
                break;
            }
        }
        if let Some(b) = self.entities.building_mut(id) {
            b.search[0].0 = cursor as u32;
            if called {
                b.credits = 10;
            }
        }
        (false, if called { 14 } else { LOOK })
    }

    /// The healer of `hut` has conjured: his patient is well again. With `Tweaks::healed_leave`
    /// a soldier of the hut's owner makes room for the next one and goes to the area it was given.
    pub(crate) fn healer_done(&mut self, hut: Id) {
        let Some(b) = self.entities.building_mut(hut) else { return };
        let patient = std::mem::take(&mut b.counter);
        let area = b.work_center;
        if self.unit(patient).is_none() {
            return;
        }
        let Some(e) = self.entities.get(patient) else { return };
        let max = self.full_hp(e.owner, e.tribe, self.entities.settler(patient).map_or(0, |s| s.stype));
        if let Some(e) = self.entities.get_mut(patient).filter(|e| e.health > 0) {
            e.health = max;
        }
        let owner = |g: &Self, id: Id| g.entities.get(id).map(|e| e.owner);
        if self.tweaks.healed_leave && area != (0, 0) && owner(self, patient) == owner(self, hut) && self.unit_pushable(patient) {
            let to = self.entities.get(hut).and_then(|h| self.free_cell_near(h.pos.offset(area.0, area.1)));
            if let Some(u) = self.unit_mut(patient).filter(|_| to.is_some()) {
                u.dest = to;
                u.mode = Mode::Forced;
                self.heed(patient);
            }
        }
    }

    /// A recruit gives up: reservations released, back to carrier.
    pub fn cancel_recruit(&mut self, id: Id) {
        if let Some(r) = self.unit_mut(id).and_then(|u| u.recruit.take()) {
            for &(p, n) in &r.goods {
                if let Some(pl) = self.entities.pile_mut(p) {
                    pl.leaving = pl.leaving.saturating_sub(n);
                }
            }
        }
        self.mil.units.remove(&id);
        self.release_settler(id);
    }

    /// These barracks go: the recruits on their way there give up.
    pub(crate) fn recruits_give_up(&mut self, id: Id) {
        if self.entities.building(id).is_none_or(|b| b.btype != bt::BARRACKS) {
            return;
        }
        let there = |u: &crate::military::Unit| u.recruit.as_ref().is_some_and(|r| r.barracks == id);
        let recruits: Vec<Id> = self.mil.units.iter().filter(|(_, u)| there(u)).map(|(&i, _)| i).collect();
        for r in recruits {
            self.cancel_recruit(r);
        }
    }
}
