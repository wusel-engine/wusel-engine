//! Specialists sent by the player: geologist, pioneer, thief, saboteur,
//! gardener, plus the thief/saboteur disguise and dismissal.
//!
//! A specialist given a move order (`Command::MoveSpecialists`, or
//! `Command::Move` on a specialist) is under the control of this module
//! (`Activity::Specialist`, state in [`Specialists`]) until his work there
//! is done; then he becomes an ordinary idle settler again. The job lists
//! of `SettlerValues.xml`/`jobInfo.xml` give the animations; the work
//! loops are this module's own.

use crate::entity::{Activity, Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral, direction_of};
use crate::military::bt;
use crate::notices::Notice;
use crate::walk::wflag;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ticks between two looks of a saboteur.
const LOOK: u32 = 30;
pub const SABOTEUR: u16 = 46;
pub const PIONEER: u16 = 47;
pub const THIEF: u16 = 48;
pub const GEOLOGIST: u16 = 49;
pub const GARDENER: u16 = 50;

/// A pioneer takes so many cells to either side of a way,
const WAY_SIDE: usize = 1;
/// looks at so many steps of it per tick,
const WAY_STEPS: usize = 48;
/// and it has so many corners at most.
const CORNERS: usize = 24;

/// Settler types 46..=50.
pub fn is_specialist(stype: u16) -> bool {
    (SABOTEUR..=GARDENER).contains(&stype)
}

/// Geologist sign objects: none, then three sizes each.
pub const SIGN_NONE: u16 = 193;
pub const SIGN_LAST: u16 = 208;

/// A geologist sign object.
pub fn is_sign(obj: u16) -> bool {
    (SIGN_NONE..=SIGN_LAST).contains(&obj)
}

/// Sign object for a resource byte.
pub fn sign_for(resource: u8) -> u16 {
    let amount = resource & 15;
    let s = (amount.max(1) as u16 - 1) / 5;
    let s = s.min(2);
    if amount == 0 {
        return SIGN_NONE;
    }
    match resource >> 4 {
        0x1 => 194 + s,
        0x3 => 197 + s,
        0x2 => 200 + s,
        0x5 => 203 + s,
        0x4 => 206 + s,
        _ => SIGN_NONE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Walking to the ordered cell.
    GoOrder,
    /// Choose the next work target (at `until` or later).
    Decide,
    /// Walking to the work cell / pile / builder spot.
    GoWork,
    /// Work animation `step` running until `until`.
    Work { step: u8 },
    /// Thief: carrying a stolen good home.
    GoHome,
    /// Thief: putting the good down until `until`.
    Drop,
}

/// Ground distance of two cells squared, in hundredths of a cell.
fn square(a: Pos, b: Pos) -> i64 {
    let (x, y) = (i64::from(a.x - b.x), i64::from(a.y - b.y));
    87 * 87 * y * y + (100 * x - 50 * y) * (100 * x - 50 * y)
}

/// State of a specialist under orders.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spec {
    pub uid: u32,
    pub order: Pos,
    /// Thief: the last own/allied position he was ordered from.
    pub home: Option<Pos>,
    pub phase: Phase,
    /// Work cell (geologist, pioneer, gardener), builder spot (saboteur).
    pub cell: Option<Pos>,
    /// Target pile (thief) or building (saboteur) with its unique id.
    pub obj: Id,
    pub obj_uid: u32,
    pub until: u32,
    /// Saboteur: when he looks about again.
    pub look: u32,
    /// Work cycles done for this order.
    pub done: u16,
    /// Geologist, pioneer, gardener: how far out he has looked for the next cell without finding
    /// one (index into the spiral around him).
    pub from: u16,
    /// Pioneer: the corners of the way he takes the land of, from the one he has passed on; none:
    /// he takes what is around `order`.
    pub way: Vec<Pos>,
    /// Geologist: room between his signs if he was told so (as `Tweaks::sign_room`), or 0.
    pub room: u8,
    /// Geologist: the resource he reported last (for the messages only).
    #[serde(skip)]
    pub told: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Specialists {
    pub units: BTreeMap<Id, Spec>,
    /// Disguised thieves and saboteurs: id → unique id.
    pub disguised: BTreeMap<Id, u32>,
}

impl Game {
    /// The settler is a disguised thief/saboteur (cannot be targeted).
    pub fn is_disguised(&self, id: Id) -> bool {
        self.specialists.disguised.get(&id).is_some_and(|&uid| {
            self.entities
                .get(id)
                .is_some_and(|e| e.alive && e.uid == uid)
        })
    }

    /// Order state of a specialist (for the UI).
    pub fn specialist(&self, id: Id) -> Option<&Spec> {
        let s = self.specialists.units.get(&id)?;
        self.entities
            .get(id)
            .is_some_and(|e| e.alive && e.uid == s.uid)
            .then_some(s)
    }

    /// Send specialists to a cell (`Command::MoveSpecialists`).
    pub fn order_specialists(&mut self, player: u8, ids: &[Id], to: Pos) {
        if !self.world.inside(to) {
            return;
        }
        for &id in ids.iter().take(self.max_group()) {
            let Some(e) = self
                .entities
                .get(id)
                .filter(|e| e.alive && e.owner == player)
            else {
                continue;
            };
            let (pos, uid) = (e.pos, e.uid);
            let Some(s) = self.entities.settler(id) else {
                continue;
            };
            let free = matches!(
                s.activity,
                Activity::Idle | Activity::GoTo { .. } | Activity::Specialist
            ) && s.home == 0;
            if !is_specialist(s.stype) || !free || !self.on_map(id) {
                continue;
            }
            let (stype, carrying) = (s.stype, s.carrying);
            // a blocked target (building, tree…): the nearest free cell of
            // the specialist's sector
            let (sector, crosses) = (self.tiling().sector(&self.world, pos), self.may_cross(id));
            let same = |c: Pos| {
                let s = self.tiling().sector(&self.world, c);
                s == sector || crosses && s != 0
            };
            let to = Spiral::get()
                .up_to(6)
                .iter()
                .map(|e| to.offset(e.dx as i32, e.dy as i32))
                .find(|&c| {
                    self.world.inside(c)
                        && !self.world.blocked(c)
                        && self.world.flags[self.world.idx(c)] & flag::BUILDING == 0
                        && same(c)
                })
                .unwrap_or(to);
            self.release_spec_target(id);
            let mut home = self.specialists.units.get(&id).and_then(|x| x.home);
            if stype == THIEF {
                if self.own_or_allied(player, pos) {
                    home = Some(pos);
                }
                // sent into foreign land with a good: drop it here
                if carrying != 0 && !self.own_or_allied(player, to) {
                    self.drop_goods(pos, carrying, 1);
                    self.entities.settler_mut(id).unwrap().carrying = 0;
                }
            }
            self.specialists.units.insert(
                id,
                Spec {
                    uid,
                    order: to,
                    home,
                    phase: Phase::GoOrder,
                    cell: None,
                    obj: 0,
                    obj_uid: 0,
                    until: 0,
                    look: 0,
                    done: 0,
                    from: 0,
                    way: Vec::new(),
                    room: 0,
                    told: 0,
                },
            );
            let walks = self.step_left(id).is_some();
            self.sent_on(id);
            let s = self.entities.settler_mut(id).unwrap();
            s.activity = Activity::Specialist;
            if !walks {
                s.anim = 0;
            }
            self.heed(id);
        }
    }

    /// `Command::PioneerWay`.
    pub(crate) fn order_way(&mut self, player: u8, ids: &[Id], to: Pos) {
        if !self.tweaks.pioneer_ways || !self.world.inside(to) {
            return;
        }
        for &id in ids.iter().take(self.max_group()) {
            let Some(from) = self.entities.get(id).filter(|e| e.alive && e.owner == player).map(|e| e.pos) else { continue };
            if self.entities.settler(id).is_none_or(|s| s.stype != PIONEER) {
                continue;
            }
            if let Some(s) = self.specialists.units.get_mut(&id).filter(|s| !s.way.is_empty()) {
                if s.way.len() < CORNERS {
                    s.way.push(to);
                }
                continue;
            }
            self.order_specialists(player, &[id], to);
            let ordered = self.entities.settler(id).is_some_and(|s| matches!(s.activity, Activity::Specialist));
            if let Some(s) = self.specialists.units.get_mut(&id).filter(|_| ordered) {
                (s.way, s.phase) = (vec![from, s.order], Phase::Decide);
            }
        }
    }

    /// `Command::Probe`.
    pub(crate) fn order_probe(&mut self, player: u8, ids: &[Id], to: Pos, room: u8) {
        self.order_specialists(player, ids, to);
        if self.tweaks.sign_room == 0 || room > 2 {
            return;
        }
        for &id in ids.iter().take(self.max_group()) {
            let his = self.entities.settler(id).is_some_and(|s| s.stype == GEOLOGIST)
                && self.entities.get(id).is_some_and(|e| e.alive && e.owner == player);
            if let Some(s) = self.specialists.units.get_mut(&id).filter(|_| his) {
                s.room = room;
            }
        }
    }

    /// The room between the signs of a geologist (as `Tweaks::sign_room`).
    fn room_of_signs(&self, id: Id) -> u8 {
        self.specialists.units.get(&id).map(|s| s.room).filter(|&r| r != 0).unwrap_or(self.tweaks.sign_room)
    }

    /// The next cell of a pioneer who takes the land of a way: the first one along it that is not
    /// his owner's yet. When there is none left, he goes on to the next corner.
    fn next_on_way(&mut self, id: Id, sp: &Spec) {
        let (Some(pos), &[a, b, ..]) = (self.entities.get(id).map(|e| e.pos), &sp.way[..]) else {
            return self.spec_finish(id);
        };
        let sector = self.tiling().sector(&self.world, pos);
        let steps = a.dist(b).max(1);
        let ok = |g: &Game, c: &Pos| g.pioneer_cell_ok(id, *c) && g.tiling().sector(&g.world, *c) == sector;
        let found = (i32::from(sp.from)..=steps).take(WAY_STEPS).find_map(|k| {
            let at = |a: i32, b: i32| a + ((b - a) * k * 2 + steps).div_euclid(steps * 2);
            let middle = Pos::new(at(a.x, b.x), at(a.y, b.y));
            let near = Spiral::get().up_to(WAY_SIDE).iter().map(|e| middle.offset(e.dx.into(), e.dy.into()));
            near.filter(|c| ok(self, c)).min_by_key(|c| c.dist(pos)).map(|c| (k, c))
        });
        let Some(s) = self.specialists.units.get_mut(&id) else { return };
        if let Some((k, c)) = found {
            s.from = k as u16;
            self.reserve_cell(id, PIONEER, c);
            return self.goes_on(id, Phase::GoWork);
        }
        s.from += WAY_STEPS as u16;
        if i32::from(s.from) > steps {
            s.from = 0;
            s.way.remove(0);
            if s.way.len() < 2 {
                return self.spec_finish(id);
            }
        }
        self.sched.register(id, 1);
    }

    /// Those who have just been sent somewhere with [`Game::order_specialists`] only go
    /// there and wait.
    pub(crate) fn only_walk(&mut self, ids: &[Id]) {
        for &id in ids {
            let Some(to) = self.specialists.units.get(&id).filter(|x| x.phase == Phase::GoOrder).map(|x| x.order) else {
                continue;
            };
            self.specialists.units.remove(&id);
            if let Some(s) = self.entities.settler_mut(id) {
                s.activity = Activity::GoTo { to, enter: false };
            }
        }
    }

    /// Selected specialists standing in their own eco-sector become
    /// carriers again (message 5021).
    pub fn dismiss_specialists(&mut self, player: u8, ids: &[Id]) {
        for &id in ids {
            let Some(e) = self
                .entities
                .get(id)
                .filter(|e| e.alive && e.owner == player)
            else {
                continue;
            };
            let pos = e.pos;
            let Some(s) = self.entities.settler(id) else {
                continue;
            };
            if !is_specialist(s.stype) || s.home != 0 || !self.on_map(id) {
                continue;
            }
            if self.world.owner_at(pos) != player || self.eco_of(pos) == 0 {
                continue;
            }
            if !matches!(
                s.activity,
                Activity::Idle | Activity::GoTo { .. } | Activity::Specialist
            ) {
                continue;
            }
            let carrying = s.carrying;
            self.release_spec_target(id);
            self.specialists.units.remove(&id);
            self.specialists.disguised.remove(&id);
            if carrying != 0 {
                self.drop_goods(pos, carrying, 1);
            }
            self.release_settler(id);
            if let Some(s) = self.entities.settler_mut(id) {
                s.carrying = 0;
                s.anim = 0;
            }
            self.to_carrier(id, pos);
        }
    }

    fn own_or_allied(&self, player: u8, p: Pos) -> bool {
        let o = self.world.owner_at(p);
        o != 0 && self.alliance(o) == self.alliance(player)
    }

    /// Undo the reservations of the current target.
    pub(crate) fn release_spec_target(&mut self, id: Id) {
        let Some(sp) = self.specialists.units.get(&id).cloned() else {
            return;
        };
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        if let Some(c) = sp.cell {
            if matches!(sp.phase, Phase::GoWork | Phase::Work { .. }) {
                self.free_cell(stype, c);
            }
        }
        if stype == THIEF
            && sp.obj != 0
            && matches!(sp.phase, Phase::GoWork | Phase::Work { .. })
            && self
                .entities
                .get(sp.obj)
                .is_some_and(|e| e.uid == sp.obj_uid)
        {
            if let Some(p) = self.entities.pile_mut(sp.obj) {
                p.leaving = p.leaving.saturating_sub(1);
            }
            self.release_slot_if_empty(sp.obj);
        }
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.cell = None;
            s.obj = 0;
        }
    }

    /// The order is done: the specialist becomes an idle settler.
    fn spec_finish(&mut self, id: Id) {
        self.release_spec_target(id);
        self.specialists.units.remove(&id);
        if let Some(s) = self.entities.settler_mut(id) {
            s.anim = 0;
        }
        self.release_settler(id);
    }

    /// He leaves his work as it is and puts down what he has stolen.
    pub(crate) fn spec_lays_down(&mut self, id: Id) {
        let carrying = self.entities.settler_mut(id).map_or(0, |s| std::mem::take(&mut s.carrying));
        if carrying != 0 {
            self.drop_goods(self.entity_pos(id), carrying, 1);
        }
        self.spec_finish(id);
    }

    /// Scheduler entry for `Activity::Specialist`.
    pub fn update_specialist(&mut self, id: Id) {
        let Some((uid, stype)) = self
            .entities
            .get(id)
            .and_then(|e| Some((e.uid, self.entities.settler(id)?.stype)))
        else {
            return;
        };
        let Some(sp) = self.specialists.units.get(&id).cloned() else {
            self.release_settler(id);
            return;
        };
        if sp.uid != uid {
            self.specialists.units.remove(&id);
            self.release_settler(id);
            return;
        }
        let tick = self.tick;
        if sp.until > tick {
            self.sched.register(id, sp.until - tick);
            return;
        }
        match stype {
            GEOLOGIST => self.update_geologist(id, sp),
            PIONEER | GARDENER => self.update_land_worker(id, stype, sp),
            THIEF => self.update_thief(id, sp),
            SABOTEUR => self.update_saboteur(id, sp),
            _ => self.spec_finish(id),
        }
    }

    fn set_phase(&mut self, id: Id, phase: Phase, until: u32) {
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.phase = phase;
            s.until = until;
        }
    }

    /// The next phase, still in this tick: he does not stand about between two pieces of work.
    fn goes_on(&mut self, id: Id, phase: Phase) {
        self.set_phase(id, phase, 0);
        self.update_specialist(id);
    }

    /// Walk one step toward `goal`; `Some(arrived?)` when walking ended.
    fn spec_walk(&mut self, id: Id, goal: Pos, flags: u32, part: &str) -> Option<bool> {
        let walk_part = if part.is_empty() {
            0
        } else {
            let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
            self.part_frames(tribe, part, 0).0
        };
        {
            let tick = self.tick;
            let s = self.entities.settler_mut(id).unwrap();
            if s.anim != walk_part {
                s.anim = walk_part;
                s.anim_start = tick;
            }
        }
        match self.go(id, goal, flags) {
            Ok(Some(t)) => {
                self.sched.register(id, t);
                None
            }
            Ok(None) => Some(true),
            Err(()) => Some(false),
        }
    }

    /// Play a work animation; returns its length in ticks (`duration` 0 = one animation run).
    fn spec_anim(&mut self, id: Id, part: &str, duration: u32, toward: Option<Pos>) -> u32 {
        let Some(e) = self.entities.get(id) else {
            return 1;
        };
        let pos = e.pos;
        let dir = match toward.filter(|&t| t != pos) {
            Some(t) => direction_of(t.x - pos.x, t.y - pos.y),
            None => self.entities.settler(id).map_or(0, |s| s.dir),
        };
        self.spec_anim_facing(id, part, duration, dir)
    }

    /// [`Game::spec_anim`] with his face to one side, wherever he came from.
    fn spec_anim_facing(&mut self, id: Id, part: &str, duration: u32, dir: u8) -> u32 {
        let Some(tribe) = self.entities.get(id).map(|e| e.tribe) else {
            return 1;
        };
        let (p, f) = self.part_frames(tribe, part, dir);
        let n = if duration == 0 { f } else { duration };
        let tick = self.tick;
        let s = self.entities.settler_mut(id).unwrap();
        s.anim = p;
        s.anim_start = tick;
        s.dir = dir;
        s.displacement = 10;
        n.max(1)
    }

    /// Phase `GoOrder` common to all: walk to the ordered cell.
    fn walk_to_order(&mut self, id: Id, sp: &Spec, part: &str) -> bool {
        // an occupied or blocked target cell: close by is there
        let pos = self.entities.get(id).map_or(sp.order, |e| e.pos);
        if pos.dist(sp.order) <= 2 && !self.world.free(sp.order) && pos != sp.order {
            self.entities.settler_mut(id).unwrap().walker.stop();
            return true;
        }
        match self.spec_walk(id, sp.order, wflag::CLOSE_ENOUGH | wflag::NEAREST, part) {
            None => false,
            Some(_) => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                true
            }
        }
    }

    /// The cells a specialist works at: the geologist's sign stands above him.
    fn work_cells(stype: u16, c: Pos) -> impl Iterator<Item = Pos> {
        std::iter::once(c).chain((stype == GEOLOGIST).then(|| c.offset(0, -1)))
    }

    fn reserve_cell(&mut self, id: Id, stype: u16, c: Pos) {
        for p in Self::work_cells(stype, c).filter(|&p| self.world.inside(p)).collect::<Vec<_>>() {
            let i = self.world.idx(p);
            self.world.flags[i] |= flag::WORK;
        }
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.cell = Some(c);
        }
    }

    fn free_cell(&mut self, stype: u16, c: Pos) {
        for p in Self::work_cells(stype, c).filter(|&p| self.world.inside(p)).collect::<Vec<_>>() {
            let i = self.world.idx(p);
            self.world.flags[i] &= !flag::WORK;
        }
    }

    /// Pioneer and gardener choose their next cell: the one they were sent to first, if they can
    /// work there, later (and a geologist always) the nearest both to it and to themselves. They look outwards
    /// around where they stand, a block of the spiral per tick, until they find something or have
    /// seen `radius`; then the order is done.
    fn next_cell(&mut self, id: Id, stype: u16, sp: &Spec, radius: i32) {
        // cells of a block, fits after which he looks no further, weight of his own way
        let (block, enough, own) = match stype {
            GEOLOGIST => (64, 32, 3),
            PIONEER => (32, 17, 3),
            _ => (48, 32, 2),
        };
        let Some(pos) = self.entities.get(id).map(|e| e.pos) else {
            return;
        };
        // what he looks for in each block, one after the other: a gardener for mushrooms first
        let looks: &[fn(&Game, Id, Pos) -> bool] = match stype {
            GEOLOGIST => &[Game::geologist_cell_ok],
            PIONEER => &[Game::pioneer_cell_ok],
            _ => &[Game::beats_mushroom_from, Game::gardener_cell_ok],
        };
        // (a geologist finds no room where somebody stands, himself included; by the option for the
        // room between signs his first one stands just where he is sent to)
        let here = stype != GEOLOGIST || self.tweaks.sign_room != 0;
        let mut found = (here && sp.done == 0 && sp.from == 0 && looks.iter().any(|ok| ok(self, id, sp.order))).then_some(sp.order);
        if found.is_none() && stype == GARDENER && sp.from == 0 {
            found = self.dark_wall_cell(id, pos, sp.order);
        }
        let far = Spiral::get().up_to(radius.clamp(1, crate::grid::SPIRAL_MAX_RING) as usize);
        let from = sp.from as usize;
        if found.is_none() {
            let sector = self.tiling().sector(&self.world, pos);
            for ok in looks {
                let mut best = i64::MAX;
                let mut fits = 0;
                for e in far.iter().skip(from).take(block) {
                    let c = pos.offset(e.dx as i32, e.dy as i32);
                    if !self.world.inside(c) {
                        if stype == PIONEER {
                            found = None;
                            break;
                        }
                        continue;
                    }
                    if c != pos && self.tiling().sector(&self.world, c) == sector && ok(self, id, c) {
                        fits += 1;
                        let score = square(c, sp.order) + own * square(c, pos);
                        if score < best {
                            (best, found) = (score, Some(c));
                        }
                        if fits == enough {
                            break;
                        }
                    }
                }
                if found.is_some() {
                    break;
                }
            }
        }
        let next = match found {
            Some(_) if stype == PIONEER => from % 6,
            Some(_) => 0,
            None => from + block,
        };
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.from = next as u16;
        }
        if let Some(c) = found {
            self.reserve_cell(id, stype, c);
            return self.goes_on(id, Phase::GoWork);
        } else if next >= far.len() {
            return self.spec_finish(id);
        }
        self.sched.register(id, 1);
    }

    /// He cannot get to his cell: he looks further out for another one.
    fn cell_missed(&mut self, id: Id, stype: u16, sp: &Spec) {
        if let Some(c) = sp.cell {
            self.free_cell(stype, c);
        }
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.cell = None;
            s.done += 1;
            s.from += if s.way.is_empty() { 32 } else { 1 };
        }
        self.set_phase(id, Phase::Decide, 0);
        self.sched.register(id, 1);
    }

    /// Walking to a reserved work cell; `Some(true)` when there.
    fn go_work_cell(&mut self, id: Id, sp: &Spec) -> Option<bool> {
        let c = sp.cell?;
        match self.spec_walk(id, c, 0, "") {
            None => None,
            Some(ok) => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                let pos = self.entities.get(id).unwrap().pos;
                Some(ok && pos == c)
            }
        }
    }

    // ------------------------------------------------------- geologist

    /// Geologist: probes the mountain cell by cell, beginning where he was sent, and leaves a sign
    /// above each probe, until there is no room for another one.
    fn update_geologist(&mut self, id: Id, mut sp: Spec) {
        let tick = self.tick;
        if self.tweaks.sign_room != 0 {
            // (the first sign where he was sent to, not himself)
            sp.order = sp.order.offset(0, 1);
        }
        match sp.phase {
            Phase::GoOrder => {
                if self.walk_to_order(id, &sp, "") {
                    self.goes_on(id, Phase::Decide);
                }
            }
            Phase::Decide => {
                let n = self.numbers();
                let (probes, radius) = (n.geologist_probes, n.geologist_radius);
                if probes > 0 && sp.done as i32 >= probes {
                    return self.spec_finish(id);
                }
                self.next_cell(id, GEOLOGIST, &sp, radius);
            }
            Phase::GoWork => match self.go_work_cell(id, &sp) {
                None => {}
                Some(true) => {
                    // (he looks at the cell his sign will stand on)
                    let t = self.spec_anim_facing(id, "G_SEARCH", 0, 5);
                    self.set_phase(id, Phase::Work { step: 0 }, tick + t);
                    self.sched.register(id, t);
                }
                Some(false) => self.cell_missed(id, GEOLOGIST, &sp),
            },
            Phase::Work { step: 0 } => {
                let t = self.spec_anim_facing(id, "G_WORK", 0, 5);
                self.set_phase(id, Phase::Work { step: 1 }, tick + t);
                self.sched.register(id, t);
            }
            Phase::Work { .. } => {
                if let Some(c) = sp.cell {
                    self.free_cell(GEOLOGIST, c);
                }
                let pos = self.entities.get(id).unwrap().pos;
                self.place_sign(pos);
                self.report_sign(id, pos, sp.told);
                self.bump_done(id);
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.cell = None;
                }
                self.entities.settler_mut(id).unwrap().anim = 0;
                self.goes_on(id, Phase::Decide);
            }
            _ => self.spec_finish(id),
        }
    }

    fn bump_done(&mut self, id: Id) {
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.done += 1;
        }
    }

    /// Rock with nothing on it, around it or above it, where nobody stands. The rule for signs
    /// close together or far apart (`Game::room_of_signs`) asks for less room around, or for more.
    fn geologist_cell_ok(&self, id: Id, c: Pos) -> bool {
        const TAKEN: u8 = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK;
        let w = &self.world;
        let room = self.room_of_signs(id);
        let (close, far) = (room == 1, room == 2);
        let sign = c.offset(0, -1);
        let free = [c, sign].into_iter().all(|p| {
            if !w.inside(p) {
                return false;
            }
            let i = w.idx(p);
            w.ground[i] >> 4 == 2
                && w.flags[i] & TAKEN == 0
                && (w.map_obj[i] == 0 || w.map_obj[i] == id && self.tweaks.sign_room != 0)
                && w.pile[i] == 0
                // (close together he stands between the signs that are there)
                && (close && p == c && is_sign(w.deco[i]) || w.deco[i] == 0 && w.flags[i] & flag::DECO == 0)
                && (close
                    || DIRS.iter().all(|&(dx, dy)| {
                        let n = p.offset(dx, dy);
                        !w.inside(n) || (w.deco[w.idx(n)] == 0 && w.pile[w.idx(n)] == 0)
                    }))
        });
        // nor where another one works
        free && (!far
            || Spiral::get().up_to(3).iter().map(|e| sign.offset(e.dx as i32, e.dy as i32)).all(|p| {
                !w.inside(p) || !is_sign(w.deco[w.idx(p)]) && w.flags[w.idx(p)] & flag::WORK == 0
            }))
    }

    /// The owner hears of a find: the first signs of another resource than last time, and when
    /// there are five of them close together.
    fn report_sign(&mut self, id: Id, at: Pos, told: u8) {
        let s = at.offset(0, -1);
        if !self.world.inside(s) {
            return;
        }
        let sign = self.world.deco[self.world.idx(s)];
        if !is_sign(sign) || sign == SIGN_NONE {
            return;
        }
        let kind = self.world.resource[self.world.idx(s)] >> 4;
        let first = SIGN_NONE + 1 + (sign - SIGN_NONE - 1) / 3 * 3;
        // (signs far apart have as many others around them in seven cells)
        let near = if self.room_of_signs(id) == 2 { 7 } else { 3 };
        let like = Spiral::get()
            .up_to(near)
            .iter()
            .skip(1)
            .map(|e| s.offset(e.dx as i32, e.dy as i32))
            .filter(|&c| self.world.inside(c) && (first..=first + 3).contains(&self.world.deco[self.world.idx(c)]))
            .count();
        if like >= 5 {
            self.notice_for(id, Notice::Mine(kind));
        } else if like > 0 && kind != told {
            if let Some(s) = self.specialists.units.get_mut(&id) {
                s.told = kind;
            }
            self.notice_for(id, Notice::Found(kind));
            self.happens_to(id, |player, _, at| crate::happened::Happened::Found { player, what: kind, at });
        }
    }

    /// Put a sign on the cell above `p`: it shows what lies under itself.
    pub fn place_sign(&mut self, p: Pos) {
        let s = p.offset(0, -1);
        if !self.world.inside(p) || !self.world.inside(s) {
            return;
        }
        let j = self.world.idx(s);
        if self.world.deco[j] != 0 || self.world.pile[j] != 0 {
            return;
        }
        self.world.deco[j] = sign_for(self.world.resource[j]);
        self.world.deco_stage[j] = 0;
        self.world.deco_version += 1;
    }

    /// World-time cursor: a sign is removed with 7 % per visit.
    pub(crate) fn remove_sign(&mut self, i: usize) {
        if is_sign(self.world.deco[i]) {
            self.world.deco[i] = 0;
            self.world.deco_version += 1;
        }
    }

    // ------------------------------------------------ pioneer, gardener

    /// Pioneer: claims neutral land around the ordered cell, one cell per
    /// work cycle, also border stones of an enemy. Gardener (normal
    /// tribes): beats down mushrooms and works dark cells around the ordered cell; the effect on
    /// the cell is `gardener_heals` (Dark Tribe land conversion, dark/land.rs).
    fn update_land_worker(&mut self, id: Id, stype: u16, sp: Spec) {
        let tick = self.tick;
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        match sp.phase {
            Phase::GoOrder => {
                if self.walk_to_order(id, &sp, "") {
                    self.goes_on(id, Phase::Decide);
                }
            }
            Phase::Decide if !sp.way.is_empty() => self.next_on_way(id, &sp),
            Phase::Decide => {
                let n = self.numbers();
                let radius = if stype == PIONEER { n.pioneer_radius } else { n.gardener_radius };
                self.next_cell(id, stype, &sp, radius);
            }
            Phase::GoWork => match self.go_work_cell(id, &sp) {
                None => {}
                Some(true) => {
                    let beats = stype != PIONEER && sp.cell.is_some_and(|c| self.mushroom_before(c).is_some());
                    let t = if stype == PIONEER {
                        self.spec_anim_facing(id, "P_SHOVEL", 31, 2)
                    } else if beats {
                        self.spec_anim_facing(id, "GA_BEAT_MUSHROOM", 12, 5)
                    } else {
                        self.spec_anim(id, "GA_WORK", 31, sp.cell)
                    };
                    self.set_phase(id, Phase::Work { step: beats.into() }, tick + t);
                    self.sched.register(id, t);
                }
                Some(false) => self.cell_missed(id, stype, &sp),
            },
            Phase::Work { step: 0 } if stype == PIONEER => {
                let t = self.spec_anim_facing(id, "P_WORK", 0, 2);
                self.set_phase(id, Phase::Work { step: 1 }, tick + t);
                self.sched.register(id, t);
            }
            Phase::Work { step } => {
                if let Some(c) = sp.cell {
                    self.free_cell(stype, c);
                    if stype == PIONEER {
                        self.pioneer_claim(owner, c);
                    } else if step == 1 {
                        // (it may be gone already)
                        if let Some(m) = self.mushroom_before(c) {
                            self.crop_to_stage(m, crate::crops::STAGE_ROT);
                        }
                    } else {
                        self.gardener_heals(c, owner);
                    }
                }
                self.bump_done(id);
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.cell = None;
                }
                self.entities.settler_mut(id).unwrap().anim = 0;
                self.goes_on(id, Phase::Decide);
            }
            _ => self.spec_finish(id),
        }
    }

    /// Free ground nobody stands on or works at, not that of a building.
    fn unused_by(&self, id: Id, c: Pos) -> bool {
        self.free_for(id, c) && self.world.flags[self.world.idx(c)] & flag::BUILDING == 0
    }

    /// Free ground nobody stands on or works at.
    fn free_for(&self, id: Id, c: Pos) -> bool {
        if !self.world.inside(c) || self.world.blocked(c) {
            return false;
        }
        let i = self.world.idx(c);
        let o = self.world.map_obj[i];
        (o == 0 || o == id) && self.world.flags[i] & flag::WORK == 0
    }

    /// Nobody's land, or a border stone of an enemy away from his towers (with
    /// `Tweaks::pioneers_allies` of an ally as well).
    fn pioneer_land(&self, owner: u8, c: Pos) -> bool {
        let o = self.world.owner_at(c);
        let ally = self.tweaks.pioneers_allies && o != owner && !self.enemies(owner, o);
        self.world.flags[self.world.idx(c)] & (flag::BLOCKED | flag::BUILDING | flag::DIG | flag::MILITARY) == 0
            && (o == 0 || ((ally || self.at_war(owner, o)) && self.border_stone(c)))
            && !self.beyond_axis(owner, c)
    }

    fn pioneer_cell_ok(&self, id: Id, c: Pos) -> bool {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        self.unused_by(id, c)
            && ground::props(self.world.ground[self.world.idx(c)]) & ground::LAND != 0
            && self.pioneer_land(owner, c)
            && (!self.neat_pioneers(owner) || self.joins_land(owner, c))
    }

    /// A pioneer's work cycle ends: the cell becomes his owner's land. Military influence later
    /// overrides it like any land.
    pub fn pioneer_claim(&mut self, owner: u8, c: Pos) {
        if owner == 0 || !self.world.inside(c) || !self.pioneer_land(owner, c) {
            return;
        }
        let i = self.world.idx(c);
        let had = std::mem::replace(&mut self.world.owner[i], owner);
        self.wrongs(had, owner, crate::ai::grudge::FIELD);
        let mut changed = vec![c];
        if self.neat_pioneers(owner) {
            for gap in self.gaps_beside(owner, c).into_iter().filter(|&gap| !self.beyond_wall(owner, gap)).collect::<Vec<_>>() {
                let i = self.world.idx(gap);
                self.world.owner[i] = owner;
                changed.push(gap);
            }
        }
        self.apply_owner_changes(&changed, &[]);
    }

    /// He can beat down a mushroom from here.
    fn beats_mushroom_from(&self, id: Id, c: Pos) -> bool {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        self.mushroom_before(c).is_some() && self.free_for(id, c) && self.may_heal(owner, c)
    }

    /// Dark land, also the open ground around the walls of a building.
    pub(crate) fn gardener_cell_ok(&self, id: Id, c: Pos) -> bool {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        self.free_for(id, c) && self.world.flags[self.world.idx(c)] & flag::DARK != 0 && self.may_heal(owner, c)
    }

    /// Dark land he could turn green if nobody stood there.
    pub(crate) fn gardener_cell_taken(&self, id: Id, c: Pos) -> bool {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let i = self.world.idx(c);
        self.entities.settler(self.world.map_obj[i]).is_some() && self.world.flags[i] & (flag::DARK | flag::WORK) == flag::DARK && self.may_heal(owner, c)
    }

    /// In peace the Dark Tribe keeps its land and what it has built on it, and a player who plays it keeps
    /// what is his from his allies.
    fn may_heal(&self, owner: u8, c: Pos) -> bool {
        let whose = self.world.owner_at(c);
        if self.dark_full(whose) && !self.enemies(owner, whose) {
            return false;
        }
        let hostile = |&b: &Id| self.entities.get(b).is_some_and(|e| self.enemies(owner, e.owner));
        let near = || self.dark_buildings_near(c, 12);
        !self.peace() || !self.spared(owner, c) && !near().iter().any(hostile)
    }

    /// A gardener of `owner` finished a cell of dark land: it turns green, and Dark Tribe buildings
    /// with nothing but green ground around their walls collapse (dark/land.rs).
    pub fn gardener_heals(&mut self, c: Pos, owner: u8) {
        if self.may_heal(owner, c) {
            let turned = self.turn_green(c);
            self.check_collapse(&turned, owner);
        }
    }

    // ------------------------------------------------------- thief

    /// Thief.
    fn update_thief(&mut self, id: Id, sp: Spec) {
        let tick = self.tick;
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let carrying = self.entities.settler(id).map_or(0, |s| s.carrying);
        let walk_part = if carrying != 0 { "TH_WALK_GOOD" } else { "" };
        match sp.phase {
            Phase::GoOrder => {
                if !self.walk_to_order(id, &sp, walk_part) {
                    return;
                }
                let pos = self.entities.get(id).unwrap().pos;
                if self.own_or_allied(owner, sp.order) {
                    // sent into own land: put a carried good down there
                    if carrying != 0 {
                        let t = self.spec_anim(id, "TH_DROP_GOOD", 0, None);
                        self.set_phase(id, Phase::Drop, tick + t);
                        if let Some(s) = self.specialists.units.get_mut(&id) {
                            s.home = Some(pos);
                        }
                        self.sched.register(id, t);
                    } else {
                        self.spec_finish(id);
                    }
                    return;
                }
                self.set_phase(id, Phase::Decide, 0);
                self.sched.register(id, 1);
            }
            Phase::Decide => {
                if carrying != 0 {
                    self.set_phase(id, Phase::GoHome, 0);
                    self.sched.register(id, 1);
                    return;
                }
                match self.thief_find_pile(id, owner) {
                    Some(p) => {
                        let uid = self.entities.get(p).unwrap().uid;
                        if let Some(pl) = self.entities.pile_mut(p) {
                            pl.leaving += 1;
                        }
                        if let Some(s) = self.specialists.units.get_mut(&id) {
                            s.obj = p;
                            s.obj_uid = uid;
                        }
                        self.set_phase(id, Phase::GoWork, 0);
                        self.sched.register(id, 1);
                    }
                    None => {
                        // nothing (more) to steal: back home empty-handed
                        if sp.home.is_some() && sp.done > 0 {
                            self.set_phase(id, Phase::GoHome, 0);
                            if let Some(s) = self.specialists.units.get_mut(&id) {
                                s.done = u16::MAX;
                            }
                            self.sched.register(id, 1);
                        } else {
                            self.spec_finish(id);
                        }
                    }
                }
            }
            Phase::GoWork => {
                let alive = self
                    .entities
                    .get(sp.obj)
                    .is_some_and(|e| e.alive && e.uid == sp.obj_uid);
                if !alive {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                    return;
                }
                let at = self.entities.get(sp.obj).unwrap().pos;
                match self.spec_walk(id, at, wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH, "") {
                    None => {}
                    Some(ok) => {
                        self.entities.settler_mut(id).unwrap().walker.stop();
                        let pos = self.entities.get(id).unwrap().pos;
                        if ok && pos.dist(at) <= 1 {
                            let t = self.spec_anim(id, "TH_STEAL", 0, Some(at));
                            self.set_phase(id, Phase::Work { step: 0 }, tick + t);
                            self.sched.register(id, t);
                        } else {
                            self.release_spec_target(id);
                            self.spec_finish(id);
                        }
                    }
                }
            }
            Phase::Work { .. } => {
                let p = sp.obj;
                let alive = self
                    .entities
                    .get(p)
                    .is_some_and(|e| e.alive && e.uid == sp.obj_uid);
                let mut good = 0;
                if alive {
                    if let Some(pl) = self.entities.pile_mut(p) {
                        pl.leaving = pl.leaving.saturating_sub(1);
                        if pl.amount > 0 {
                            pl.amount -= 1;
                            good = pl.good;
                        }
                    }
                    self.release_slot_if_empty(p);
                }
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.obj = 0;
                    s.done = s.done.saturating_add(1);
                }
                self.entities.settler_mut(id).unwrap().carrying = good;
                let next = if good != 0 {
                    Phase::GoHome
                } else {
                    Phase::Decide
                };
                self.set_phase(id, next, 0);
                self.sched.register(id, 1);
            }
            Phase::GoHome => {
                let home = sp.home.unwrap_or_else(|| {
                    self.players
                        .get(owner as usize - 1)
                        .map_or(sp.order, |p| p.start)
                });
                if self
                    .spec_walk(id, home, wflag::CLOSE_ENOUGH | wflag::NEAREST, walk_part)
                    .is_none()
                {
                    return;
                }
                self.entities.settler_mut(id).unwrap().walker.stop();
                if carrying == 0 {
                    return self.spec_finish(id);
                }
                let t = self.spec_anim(id, "TH_DROP_GOOD", 0, None);
                self.set_phase(id, Phase::Drop, tick + t);
                self.sched.register(id, t);
            }
            Phase::Drop => {
                let pos = self.entities.get(id).unwrap().pos;
                if carrying != 0 {
                    self.drop_goods(pos, carrying, 1);
                    self.entities.settler_mut(id).unwrap().carrying = 0;
                }
                self.entities.settler_mut(id).unwrap().anim = 0;
                if self.own_or_allied(owner, sp.order) || sp.done == u16::MAX {
                    return self.spec_finish(id);
                }
                // and back for more
                self.set_phase(id, Phase::GoOrder, 0);
                self.sched.register(id, 1);
            }
        }
    }

    /// A thief who is hit loses what he carries and goes on without it.
    pub(crate) fn thief_hurt(&mut self, id: Id) {
        let at = self.entity_pos(id);
        let Some(s) = self.entities.settler_mut(id).filter(|s| s.stype == THIEF && s.carrying != 0) else {
            return;
        };
        let good = std::mem::take(&mut s.carrying);
        self.drop_goods(at, good, 1);
    }

    /// First pile near the thief (the first 80 spiral entries) on
    /// non-allied land (or a ground pile on his own land) that can still
    /// give a unit.
    fn thief_find_pile(&self, id: Id, owner: u8) -> Option<Id> {
        let pos = self.entities.get(id)?.pos;
        Spiral::get()
            .entries
            .iter()
            .take(self.numbers().thief_entries())
            .map(|e| pos.offset(e.dx as i32, e.dy as i32))
            .filter(|c| self.world.inside(*c))
            .find_map(|c| {
                let pid = self.world.pile[self.world.idx(c)];
                let p = self.entities.pile(pid)?;
                if p.available() == 0 || p.good == 0 || p.role == crate::entity::PileRole::Site {
                    return None;
                }
                let land = self.world.owner_at(c);
                // (he only looks about beyond the wall of peace)
                let foreign = land == 0 && !self.beyond_wall(owner, c) || self.at_war(land, owner);
                let own_ground = land == owner && p.role == crate::entity::PileRole::Anywhere;
                (foreign || own_ground).then_some(pid)
            })
    }

    // ------------------------------------------------------- saboteur

    /// An idle saboteur looks about by himself (every 30 ticks); true if he found something.
    pub(crate) fn idle_saboteur(&mut self, id: Id) -> bool {
        let Some((b, spot)) = self.saboteur_target(id) else {
            // he steps away from whoever stands next to him
            let step = self.idle_walk(id, self.entity_pos(id));
            self.sched.register(id, step.unwrap_or(LOOK));
            return false;
        };
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        self.specialists.units.insert(
            id,
            Spec {
                uid,
                order: Pos::default(),
                home: None,
                phase: Phase::GoWork,
                cell: Some(spot),
                obj: b,
                obj_uid: self.entities.get(b).map_or(0, |e| e.uid),
                until: 0,
                look: 0,
                done: 0,
                from: 0,
                told: 0,
                way: Vec::new(),
                room: 0,
            },
        );
        self.entities.settler_mut(id).unwrap().activity = Activity::Specialist;
        self.sched.register(id, 1);
        true
    }

    /// Saboteur: on his way and wherever he stands he looks for enemy buildings, breaks them down
    /// one after the other and goes on to where he was sent.
    fn update_saboteur(&mut self, id: Id, mut sp: Spec) {
        let tick = self.tick;
        if let Phase::Work { .. } = sp.phase {
            self.sabotage(id, sp.obj, sp.obj_uid);
            self.entities.settler_mut(id).unwrap().anim = 0;
            sp.done = sp.done.saturating_add(1);
            let pause = self.numbers().saboteur_ticks as u32;
            (sp.phase, sp.look) = (Phase::GoWork, tick + pause);
            sp.until = sp.look;
            self.specialists.units.insert(id, sp);
            self.sched.register(id, pause.max(1));
            if pause > 0 {
                return;
            }
            sp = self.specialists.units[&id].clone();
        }
        let pos = self.entities.get(id).map_or(sp.order, |e| e.pos);
        if tick >= sp.look {
            sp.look = tick + LOOK;
            match self.saboteur_target(id) {
                Some((b, spot)) => {
                    let d = pos.dist(spot);
                    if d <= 8 {
                        sp.look = tick + (4 * d - 4).max(1) as u32;
                    }
                    sp.obj = b;
                    sp.obj_uid = self.entities.get(b).map_or(0, |e| e.uid);
                    (sp.cell, sp.phase) = (Some(spot), Phase::GoWork);
                }
                None => (sp.cell, sp.obj, sp.phase) = (None, 0, Phase::GoOrder),
            }
            self.specialists.units.insert(id, sp.clone());
        }
        let Some(spot) = sp.cell.filter(|_| sp.phase == Phase::GoWork) else {
            // nothing to do here: on to the place he was sent to
            if sp.order == Pos::default() || self.walk_to_order(id, &sp, "") {
                self.spec_finish(id);
            }
            return;
        };
        if pos != spot {
            match self.spec_walk(id, spot, wflag::CLOSE_ENOUGH, "") {
                None => return,
                Some(_) => self.entities.settler_mut(id).unwrap().walker.stop(),
            }
        }
        let there = self.entities.get(id).is_some_and(|e| e.pos == spot);
        let alive = self.entities.get(sp.obj).is_some_and(|e| e.alive && e.uid == sp.obj_uid);
        if !there || !alive {
            // somebody else has the place, or is done with the building: he looks again soon
            self.entities.settler_mut(id).unwrap().anim = 0;
            self.sched.register(id, sp.look.saturating_sub(tick).max(1));
            return;
        }
        // attacking exposes a disguised saboteur
        self.specialists.disguised.remove(&id);
        self.entities.settler_mut(id).unwrap().walker.stop();
        let at = self.entities.get(sp.obj).unwrap().pos;
        let t = self.spec_anim(id, "SA_WORK_PICKAXE", 0, Some(at));
        self.set_phase(id, Phase::Work { step: 0 }, tick + t);
        self.sched.register(id, t);
    }

    /// The enemy building (not of the Dark Tribe) within 21 cells whose place for a builder is
    /// nearest, at most 12 cells away: +8 if somebody stands there, +2 for everybody beside it.
    fn saboteur_target(&self, id: Id) -> Option<(Id, Pos)> {
        if self.arms_wait() {
            return None;
        }
        let e = self.entities.get(id)?;
        let (pos, owner) = (e.pos, e.owner);
        let radius = self.numbers().saboteur_radius;
        let reach = (radius * 12 / 21).max(1);
        let occupied = |c: Pos| -> bool {
            self.world.inside(c) && {
                let o = self.world.map_obj[self.world.idx(c)];
                o != 0 && o != id
            }
        };
        let sites = self.numbers().sites_attacked != 0;
        let beside = Spiral::get().up_to(self.numbers().saboteur_reach.clamp(0, 5) as usize);
        let mut best: Option<(i32, Id, Pos)> = None;
        for s in Spiral::get().up_to(radius as usize) {
            let at = pos.offset(s.dx as i32, s.dy as i32);
            if !self.world.inside(at) {
                continue;
            }
            let b = self.world.map_obj[self.world.idx(at)];
            let Some(be) = self.entities.get(b).filter(|b| b.alive && b.pos == at) else {
                continue;
            };
            let Kind::Building(building) = &be.kind else {
                continue;
            };
            if self.dark_untouchable(be) || building.site.is_some() && !sites || !self.at_war(owner, be.owner) {
                continue;
            }
            let Some(info) = self.building_info(be.tribe, building.btype) else {
                continue;
            };
            let door = [(info.door.0, info.door.1)];
            let builders = info.builders.iter().map(|b| (b.0, b.1));
            let spots = builders.chain(door.into_iter().filter(|_| info.builders.is_empty()));
            for (dx, dy) in spots.flat_map(|(x, y)| beside.iter().map(move |e| (x + e.dx as i32, y + e.dy as i32))) {
                let c = at.offset(dx, dy);
                let d = c.dist(pos);
                if d > reach || !self.world.inside(c) || d > 0 && self.world.blocked(c) {
                    continue;
                }
                let mut cost = d;
                if d > 0 {
                    let others = DIRS.iter().filter(|&&(dx, dy)| occupied(c.offset(dx, dy))).count();
                    cost += if occupied(c) { 8 } else { 0 } + 2 * others as i32;
                }
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, b, c));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// End of the sabotage animation: with the hit chance the building
    /// takes the saboteur's damage as from any fighter (1 point) and the
    /// owner is warned.
    fn sabotage(&mut self, id: Id, b: Id, uid: u32) {
        if self.entities.get(b).is_none_or(|e| !e.alive || e.uid != uid) {
            return;
        }
        let Some(bl) = self.entities.building(b) else {
            return;
        };
        if bl.site.is_some() && self.numbers().sites_attacked == 0 {
            return;
        }
        let tower = bt::is_tower(bl.btype) && bl.site.is_none();
        let (owner, tribe) = self.entities.get(id).map_or((0, 0), |e| (e.owner, e.tribe));
        let chance = self
            .settler_values(0, SABOTEUR)
            .map_or(75, |s| if s.misc > 0 { s.misc } else { 75 })
            .clamp(0, 100) as u32;
        if !self.rng.percent(chance) {
            return;
        }
        let dmg = self
            .settler_values(tribe, SABOTEUR)
            .map_or(6, |s| if s.damage > 0 { s.damage } else { 6 });
        if !tower || self.ensure_tower(b) {
            self.notice_for(b, Notice::Sabotaged);
            self.decrease(b, dmg, owner);
        }
    }

    // ------------------------------------------------------- tick

    /// Disguise checks and record clean-up.
    pub fn specialists_tick(&mut self) {
        let tick = self.tick;
        if tick % 15 == 0 {
            let check_new = tick % 45 == 0;
            let cands: Vec<(Id, u32, u8, Pos)> = self
                .entities
                .iter()
                .filter(|e| e.alive)
                .filter_map(|e| match &e.kind {
                    Kind::Settler(s) if s.stype == THIEF || s.stype == SABOTEUR => {
                        Some((e.id, e.uid, e.owner, e.pos))
                    }
                    _ => None,
                })
                .collect();
            for (id, uid, owner, pos) in cands {
                if !self.on_map(id) {
                    continue;
                }
                if self.is_disguised(id) {
                    if self.enemy_fighter_within(pos, owner, 6) {
                        self.specialists.disguised.remove(&id);
                    }
                } else if check_new {
                    let land = self.world.owner_at(pos);
                    let friendly = land == 0 || self.alliance(land) == self.alliance(owner);
                    if friendly && !self.enemy_fighter_within(pos, owner, 15) {
                        self.specialists.disguised.insert(id, uid);
                    }
                }
            }
        }
        if tick % 64 == 41 {
            let ents = &self.entities;
            let alive = |id: Id, uid: u32| ents.get(id).is_some_and(|e| e.alive && e.uid == uid);
            self.specialists
                .disguised
                .retain(|&id, &mut uid| alive(id, uid));
            let dead: Vec<Id> = self
                .specialists
                .units
                .iter()
                .filter(|(id, s)| !alive(**id, s.uid))
                .map(|(&id, _)| id)
                .collect();
            for id in dead {
                // a killed specialist leaves his reservations
                if let Some(sp) = self.specialists.units.remove(&id) {
                    if let Some(c) = sp.cell {
                        self.free_cell(0, c);
                    }
                    if sp.obj != 0 && matches!(sp.phase, Phase::GoWork | Phase::Work { .. }) {
                        if let Some(p) = self
                            .entities
                            .get(sp.obj)
                            .filter(|e| e.uid == sp.obj_uid)
                            .map(|e| e.id)
                        {
                            if let Some(pl) = self.entities.pile_mut(p) {
                                pl.leaving = pl.leaving.saturating_sub(1);
                            }
                        }
                    }
                }
            }
        }
    }
}
