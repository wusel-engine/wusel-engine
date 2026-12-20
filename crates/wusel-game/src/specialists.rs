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
use crate::military::{DARK_TRIBE, MilEvent, bt};
use crate::walk::wflag;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SABOTEUR: u16 = 46;
pub const PIONEER: u16 = 47;
pub const THIEF: u16 = 48;
pub const GEOLOGIST: u16 = 49;
pub const GARDENER: u16 = 50;

/// Settler types 46..=50.
pub fn is_specialist(stype: u16) -> bool {
    (SABOTEUR..=GARDENER).contains(&stype)
}

/// Geologist: probes per order, area radius around the ordered cell.
pub const GEO_PROBES: u16 = 16;
pub const GEO_RADIUS: usize = 5;
/// Pioneer / gardener work radius around the ordered cell.
pub const WORK_RADIUS: usize = 6;
/// Thief: spiral entries searched for a pile.
pub const THIEF_SEARCH: usize = 80;
/// Saboteur: building search radius and decision period.
pub const SABOTEUR_RADIUS: usize = 21;
pub const SABOTEUR_PERIOD: u32 = 45;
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
    /// Work cycles done for this order.
    pub done: u16,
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
        for &id in ids.iter().take(crate::orders::MAX_GROUP) {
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
            let sector = self.tiling().sector(&self.world, pos);
            let to = Spiral::get()
                .up_to(6)
                .iter()
                .map(|e| to.offset(e.dx as i32, e.dy as i32))
                .find(|&c| {
                    self.world.inside(c)
                        && !self.world.blocked(c)
                        && self.world.flags[self.world.idx(c)] & flag::BUILDING == 0
                        && self.tiling().sector(&self.world, c) == sector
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
                    done: 0,
                },
            );
            let s = self.entities.settler_mut(id).unwrap();
            s.activity = Activity::Specialist;
            s.walker.stop();
            s.anim = 0;
            self.sched.register(id, 1);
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
    fn release_spec_target(&mut self, id: Id) {
        let Some(sp) = self.specialists.units.get(&id).cloned() else {
            return;
        };
        if let Some(c) = sp.cell {
            if matches!(sp.phase, Phase::GoWork | Phase::Work { .. }) && self.world.inside(c) {
                let i = self.world.idx(c);
                self.world.flags[i] &= !flag::WORK;
            }
        }
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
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

    /// Play a work animation; returns its length in ticks (`duration` 0 =
    /// one animation run, else whole runs covering `duration`).
    fn spec_anim(&mut self, id: Id, part: &str, duration: u32, toward: Option<Pos>) -> u32 {
        let Some(e) = self.entities.get(id) else {
            return 1;
        };
        let (tribe, pos) = (e.tribe, e.pos);
        let mut dir = self.entities.settler(id).map_or(0, |s| s.dir);
        if let Some(t) = toward.filter(|&t| t != pos) {
            dir = direction_of(t.x - pos.x, t.y - pos.y);
        }
        let (p, f) = self.part_frames(tribe, part, dir);
        let n = if duration == 0 {
            f
        } else {
            duration.div_ceil(f).max(1) * f
        };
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

    fn reserve_cell(&mut self, id: Id, c: Pos) {
        let i = self.world.idx(c);
        self.world.flags[i] |= flag::WORK;
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.cell = Some(c);
        }
    }

    fn free_cell(&mut self, c: Pos) {
        if self.world.inside(c) {
            let i = self.world.idx(c);
            self.world.flags[i] &= !flag::WORK;
        }
    }

    /// Walking to a reserved work cell; `Some(true)` when there.
    fn go_work_cell(&mut self, id: Id, sp: &Spec) -> Option<bool> {
        let c = sp.cell?;
        match self.spec_walk(id, c, wflag::CLOSE_ENOUGH, "") {
            None => None,
            Some(ok) => {
                self.entities.settler_mut(id).unwrap().walker.stop();
                let pos = self.entities.get(id).unwrap().pos;
                Some(ok && pos.dist(c) <= 1)
            }
        }
    }

    // ------------------------------------------------------- geologist

    /// Geologist: probes up to `GEO_PROBES` cells around the ordered cell
    /// and marks the cell one row above each probe with a resource sign.
    fn update_geologist(&mut self, id: Id, sp: Spec) {
        let tick = self.tick;
        match sp.phase {
            Phase::GoOrder => {
                if self.walk_to_order(id, &sp, "") {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                }
            }
            Phase::Decide => {
                if sp.done >= GEO_PROBES {
                    return self.spec_finish(id);
                }
                let area = Spiral::get().up_to(GEO_RADIUS).len() as u32;
                let mut found = None;
                for _ in 0..12 {
                    let e = Spiral::get().entries[self.rng.modulo(area) as usize];
                    let c = sp.order.offset(e.dx as i32, e.dy as i32);
                    if self.geologist_cell_ok(id, c) {
                        found = Some(c);
                        break;
                    }
                }
                match found {
                    Some(c) => {
                        self.reserve_cell(id, c);
                        self.set_phase(id, Phase::GoWork, 0);
                        self.sched.register(id, 1);
                    }
                    None => self.spec_finish(id),
                }
            }
            Phase::GoWork => match self.go_work_cell(id, &sp) {
                None => {}
                Some(true) => {
                    let t = self.spec_anim(id, "G_SEARCH", 0, None);
                    self.set_phase(id, Phase::Work { step: 0 }, tick + t);
                    self.sched.register(id, t);
                }
                Some(false) => {
                    if let Some(c) = sp.cell {
                        self.free_cell(c);
                    }
                    self.bump_done(id);
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                }
            },
            Phase::Work { step: 0 } => {
                let t = self.spec_anim(id, "G_WORK", 0, None);
                self.set_phase(id, Phase::Work { step: 1 }, tick + t);
                self.sched.register(id, t);
            }
            Phase::Work { .. } => {
                if let Some(c) = sp.cell {
                    self.free_cell(c);
                }
                let pos = self.entities.get(id).unwrap().pos;
                self.place_sign(pos);
                self.bump_done(id);
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.cell = None;
                }
                self.entities.settler_mut(id).unwrap().anim = 0;
                self.set_phase(id, Phase::Decide, 0);
                self.sched.register(id, 1);
            }
            _ => self.spec_finish(id),
        }
    }

    fn bump_done(&mut self, id: Id) {
        if let Some(s) = self.specialists.units.get_mut(&id) {
            s.done += 1;
        }
    }

    fn geologist_cell_ok(&self, id: Id, c: Pos) -> bool {
        let s = c.offset(0, -1);
        if !self.world.inside(c) || !self.world.inside(s) || self.world.blocked(c) {
            return false;
        }
        let (i, j) = (self.world.idx(c), self.world.idx(s));
        let o = self.world.map_obj[i];
        (o == 0 || o == id)
            && self.world.flags[i] & flag::WORK == 0
            && self.world.deco[j] == 0
            && self.world.pile[j] == 0
            && self.world.map_obj[j] == 0
            && self.world.flags[j] & (flag::BLOCKED | flag::BUILDING) == 0
            && ground::props(self.world.ground[j]) & ground::LAND != 0
    }

    /// Put the sign for the resource under `p` on the cell above it.
    pub fn place_sign(&mut self, p: Pos) {
        let s = p.offset(0, -1);
        if !self.world.inside(p) || !self.world.inside(s) {
            return;
        }
        let j = self.world.idx(s);
        if self.world.deco[j] != 0 || self.world.pile[j] != 0 {
            return;
        }
        let r = self.world.resource[self.world.idx(p)];
        self.world.deco[j] = sign_for(r);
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

    /// Pioneer: claims neutral land cells next to own land around the
    /// ordered cell, one per work cycle (nearest first). Gardener (normal
    /// tribes): works dark cells around the ordered cell; the effect on the
    /// cell is `gardener_heals` (Dark Tribe land conversion, dark/land.rs).
    fn update_land_worker(&mut self, id: Id, stype: u16, sp: Spec) {
        let tick = self.tick;
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        match sp.phase {
            Phase::GoOrder => {
                if self.walk_to_order(id, &sp, "") {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                }
            }
            Phase::Decide => {
                let found = Spiral::get()
                    .up_to(WORK_RADIUS)
                    .iter()
                    .map(|e| sp.order.offset(e.dx as i32, e.dy as i32))
                    .find(|&c| {
                        if stype == PIONEER {
                            self.pioneer_cell_ok(id, owner, c)
                        } else {
                            self.gardener_cell_ok(id, c)
                        }
                    });
                match found {
                    Some(c) => {
                        self.reserve_cell(id, c);
                        self.set_phase(id, Phase::GoWork, 0);
                        self.sched.register(id, 1);
                    }
                    None => self.spec_finish(id),
                }
            }
            Phase::GoWork => match self.go_work_cell(id, &sp) {
                None => {}
                Some(true) => {
                    let (part, d) = if stype == PIONEER {
                        ("P_SHOVEL", 31)
                    } else {
                        ("GA_WORK", 31)
                    };
                    let t = self.spec_anim(id, part, d, sp.cell);
                    self.set_phase(id, Phase::Work { step: 0 }, tick + t);
                    self.sched.register(id, t);
                }
                Some(false) => {
                    // unreachable: give up this order
                    self.spec_finish(id);
                }
            },
            Phase::Work { step: 0 } if stype == PIONEER => {
                let t = self.spec_anim(id, "P_WORK", 0, sp.cell);
                self.set_phase(id, Phase::Work { step: 1 }, tick + t);
                self.sched.register(id, t);
            }
            Phase::Work { .. } => {
                if let Some(c) = sp.cell {
                    self.free_cell(c);
                    if stype == PIONEER {
                        self.pioneer_claim(owner, c);
                    } else {
                        self.gardener_heals(c, owner);
                    }
                }
                self.bump_done(id);
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.cell = None;
                }
                self.entities.settler_mut(id).unwrap().anim = 0;
                self.set_phase(id, Phase::Decide, 0);
                self.sched.register(id, 1);
            }
            _ => self.spec_finish(id),
        }
    }

    fn walkable_for(&self, id: Id, c: Pos) -> bool {
        if !self.world.inside(c) || self.world.blocked(c) {
            return false;
        }
        let i = self.world.idx(c);
        let o = self.world.map_obj[i];
        (o == 0 || o == id || self.entities.settler(o).is_some())
            && self.world.flags[i] & (flag::WORK | flag::BUILDING) == 0
    }

    /// Neutral land touching land of `owner`.
    fn pioneer_cell_ok(&self, id: Id, owner: u8, c: Pos) -> bool {
        self.walkable_for(id, c)
            && self.world.owner_at(c) == 0
            && ground::props(self.world.ground[self.world.idx(c)]) & ground::LAND != 0
            && DIRS
                .iter()
                .any(|&(dx, dy)| self.world.owner_at(c.offset(dx, dy)) == owner)
    }

    /// A pioneer's work cycle ends: the cell becomes his owner's land
    /// (only while still neutral). Military influence later overrides it
    /// like any land.
    pub fn pioneer_claim(&mut self, owner: u8, c: Pos) {
        if !self.world.inside(c) || self.world.owner_at(c) != 0 || owner == 0 {
            return;
        }
        let i = self.world.idx(c);
        self.world.owner[i] = owner;
        self.apply_owner_changes(&[c], &[]);
    }

    fn gardener_cell_ok(&self, id: Id, c: Pos) -> bool {
        self.walkable_for(id, c) && self.world.flags[self.world.idx(c)] & flag::DARK != 0
    }

    /// A gardener of `owner` finished a cell of dark land: the Dark Tribe
    /// land module turns it and its neighbours green (dark/land.rs) and
    /// Dark Tribe buildings that lost their land collapse.
    pub fn gardener_heals(&mut self, c: Pos, owner: u8) {
        if self.convert_patch(c, false) > 0 {
            self.check_collapse(c, owner);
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

    /// First pile in the first 80 spiral entries around the thief on
    /// non-allied land (or a ground pile on his own land) that can still
    /// give a unit.
    fn thief_find_pile(&self, id: Id, owner: u8) -> Option<Id> {
        let pos = self.entities.get(id)?.pos;
        Spiral::get()
            .entries
            .iter()
            .take(THIEF_SEARCH)
            .map(|e| pos.offset(e.dx as i32, e.dy as i32))
            .filter(|c| self.world.inside(*c))
            .find_map(|c| {
                let pid = self.world.pile[self.world.idx(c)];
                let p = self.entities.pile(pid)?;
                if p.available() == 0 || p.good == 0 || p.role == crate::entity::PileRole::Site {
                    return None;
                }
                let land = self.world.owner_at(c);
                let foreign = land == 0 || self.alliance(land) != self.alliance(owner);
                let own_ground = land == owner && p.role == crate::entity::PileRole::Anywhere;
                (foreign || own_ground).then_some(pid)
            })
    }

    // ------------------------------------------------------- saboteur

    /// Saboteur.
    fn update_saboteur(&mut self, id: Id, sp: Spec) {
        let tick = self.tick;
        match sp.phase {
            Phase::GoOrder => {
                if self.walk_to_order(id, &sp, "") {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                }
            }
            Phase::Decide => match self.saboteur_target(id) {
                Some((b, spot)) => {
                    let uid = self.entities.get(b).unwrap().uid;
                    if let Some(s) = self.specialists.units.get_mut(&id) {
                        s.obj = b;
                        s.obj_uid = uid;
                        s.cell = Some(spot);
                    }
                    self.set_phase(id, Phase::GoWork, 0);
                    self.sched.register(id, 1);
                }
                None => {
                    self.entities.settler_mut(id).unwrap().anim = 0;
                    self.set_phase(id, Phase::Decide, tick + SABOTEUR_PERIOD);
                    self.sched.register(id, SABOTEUR_PERIOD);
                }
            },
            Phase::GoWork => {
                let Some(spot) = sp.cell else {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                    return;
                };
                let alive = self
                    .entities
                    .get(sp.obj)
                    .is_some_and(|e| e.alive && e.uid == sp.obj_uid);
                if !alive {
                    self.set_phase(id, Phase::Decide, 0);
                    self.sched.register(id, 1);
                    return;
                }
                if let Some(ok) = self.spec_walk(id, spot, wflag::CLOSE_ENOUGH, "") {
                    self.entities.settler_mut(id).unwrap().walker.stop();
                    let pos = self.entities.get(id).unwrap().pos;
                    if ok && pos == spot {
                        // attacking exposes a disguised saboteur
                        self.specialists.disguised.remove(&id);
                        let at = self.entities.get(sp.obj).unwrap().pos;
                        let t = self.spec_anim(id, "SA_WORK_PICKAXE", 0, Some(at));
                        self.set_phase(id, Phase::Work { step: 0 }, tick + t);
                        self.sched.register(id, t);
                    } else {
                        self.set_phase(id, Phase::Decide, tick + SABOTEUR_PERIOD);
                        self.sched.register(id, SABOTEUR_PERIOD);
                    }
                }
            }
            Phase::Work { .. } => {
                self.sabotage(id, sp.obj, sp.obj_uid);
                self.entities.settler_mut(id).unwrap().anim = 0;
                if let Some(s) = self.specialists.units.get_mut(&id) {
                    s.done = s.done.saturating_add(1);
                }
                let next = sp.until.max(tick) + SABOTEUR_PERIOD;
                self.set_phase(id, Phase::Decide, next);
                self.sched.register(id, next - tick);
            }
            _ => self.spec_finish(id),
        }
    }

    /// Nearest non-Dark enemy building within 21 cells and its preferred
    /// builder spot (nearest; +8 if occupied, +2 per occupied neighbour).
    fn saboteur_target(&self, id: Id) -> Option<(Id, Pos)> {
        let e = self.entities.get(id)?;
        let (pos, owner) = (e.pos, e.owner);
        let b = Spiral::get()
            .up_to(SABOTEUR_RADIUS)
            .iter()
            .map(|s| pos.offset(s.dx as i32, s.dy as i32))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .find(|&o| {
                self.entities.get(o).is_some_and(|b| {
                    b.alive
                        && b.tribe != DARK_TRIBE
                        && matches!(b.kind, Kind::Building(_))
                        && self.enemies(owner, b.owner)
                        && b.pos.dist(pos) <= SABOTEUR_RADIUS as i32
                })
            })?;
        let be = self.entities.get(b)?;
        let btype = self.entities.building(b)?.btype;
        let info = self.building_info(be.tribe, btype)?;
        let occupied = |c: Pos| -> bool {
            self.world.inside(c) && {
                let o = self.world.map_obj[self.world.idx(c)];
                o != 0 && o != id
            }
        };
        let spots: Vec<Pos> = if info.builders.is_empty() {
            vec![be.pos.offset(info.door.0, info.door.1)]
        } else {
            info.builders
                .iter()
                .map(|&(dx, dy, _)| be.pos.offset(dx, dy))
                .collect()
        };
        spots
            .into_iter()
            .filter(|&c| self.world.inside(c) && !self.world.blocked(c))
            .min_by_key(|&c| {
                let mut cost = c.dist(pos);
                if occupied(c) {
                    cost += 8;
                }
                cost += 2 * DIRS
                    .iter()
                    .filter(|&&(dx, dy)| occupied(c.offset(dx, dy)))
                    .count() as i32;
                cost
            })
            .map(|c| (b, c))
    }

    /// End of the sabotage animation: with the hit chance the building
    /// takes the saboteur's damage (military buildings: 1) and the owner
    /// is warned.
    fn sabotage(&mut self, id: Id, b: Id, uid: u32) {
        let Some(be) = self.entities.get(b).filter(|e| e.alive && e.uid == uid) else {
            return;
        };
        let (bowner, bpos) = (be.owner, be.pos);
        let Some(bl) = self.entities.building(b) else {
            return;
        };
        if bl.site.is_some() {
            return;
        }
        let tower = bt::is_tower(bl.btype);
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
        self.mil.events.push(MilEvent::UnderAttack {
            player: bowner,
            at: bpos,
        });
        if tower {
            if self.ensure_tower(b) {
                self.decrease(b, dmg, owner);
            }
            return;
        }
        let e = self.entities.get_mut(b).unwrap();
        e.health -= dmg;
        if e.health <= 0 {
            e.health = 0;
            self.kill_entity(b, owner);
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
                        self.free_cell(c);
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
