//! Dark land (flag 0x04,landscape bit 0x40): turning cells dark or green,
//! Dark Tribe placement and the collapse
//! of Dark Tribe buildings when the ground around their walls was turned green.

use super::{DarkEvent, SLAVE, Task, bt};
use crate::build::{BuildCheck, cells};
use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::world::{flag, ground};
use std::collections::BTreeSet;
use wusel_formats::gamedata::BuildingInfo;

/// Landscape byte 2 bit of dark land.
pub const SHADE_DARK: u8 = 0x40;

/// Green tree (objects 1..22) ↔ dark tree (23..40).
pub fn swap_tree(obj: u16, dark: bool) -> u16 {
    if dark && (1..=22).contains(&obj) {
        23 + (obj - 1) % 18
    } else if !dark && (23..=40).contains(&obj) {
        obj - 22
    } else {
        obj
    }
}

/// So far from its hotspot a building's ground plan reaches at most.
const PLAN_REACH: i32 = 32;

impl Game {
    /// The cell is land (dark land never covers water).
    pub fn is_land_cell(&self, p: Pos) -> bool {
        self.world.inside(p)
            && ground::props(self.world.ground[self.world.idx(p)]) & ground::LAND != 0
    }

    pub fn is_dark(&self, p: Pos) -> bool {
        self.world.flag(p, flag::DARK)
    }

    /// Turn a cell dark or green (both the world flag and the landscape bit
    /// the renderer reads). Grown trees swap their look; mushrooms on a
    /// cell turned green rot. Returns whether it changed.
    pub fn set_land_dark(&mut self, p: Pos, dark: bool) -> bool {
        if !self.is_land_cell(p) || self.is_dark(p) == dark {
            return false;
        }
        let i = self.world.idx(p);
        if dark {
            self.world.flags[i] |= flag::DARK;
            self.world.shade[i] |= SHADE_DARK;
        } else {
            self.world.flags[i] &= !flag::DARK;
            self.world.shade[i] &= !SHADE_DARK;
        }
        self.world.ground_version += 1;
        let obj = self.world.deco[i];
        if self.world.deco_stage[i] == 3 {
            // only grown (static) trees: growing and felled ones are entities
            let t = swap_tree(obj, dark);
            if t != obj {
                self.world.deco[i] = t;
                self.world.deco_version += 1;
            }
        }
        if !dark
            && crate::crops::is_mushroom(obj)
            && self.world.deco_stage[i] < crate::crops::STAGE_CUT
        {
            self.crop_to_stage(p, crate::crops::STAGE_ROT);
        }
        self.dark.events.push(DarkEvent::Land { at: p, dark });
        true
    }

    /// A gardener's work: the cell he stands on turns green, and each of the six next to it that
    /// has only green ones around itself then. Returns the cells that changed.
    pub fn turn_green(&mut self, at: Pos) -> Vec<Pos> {
        if !self.set_land_dark(at, false) {
            return Vec::new();
        }
        let mut changed = vec![at];
        for (dx, dy) in DIRS {
            let hole = at.offset(dx, dy);
            if self.is_dark(hole) && DIRS.iter().all(|&(x, y)| !self.is_dark(hole.offset(x, y))) && self.set_land_dark(hole, false) {
                changed.push(hole);
            }
        }
        self.dark_gives_up(&changed);
        changed
    }

    /// Land dark gardeners turn dark: not mountains, not what nobody can walk on.
    pub(crate) fn may_darken(&self, p: Pos) -> bool {
        self.is_land_cell(p) && !self.stays_green(p) && {
            let g = self.world.ground[self.world.idx(p)];
            ground::props(g) & ground::BLOCKED == 0 && g & 0xF0 != 0x20
        }
    }

    /// A dark gardener's work, or a shadow herb's (`around`: its cell and most of the six next to
    /// it). Green cells that have only dark ones around them turn dark, too.
    pub(crate) fn darken(&mut self, at: Pos, around: bool) {
        let cells = Spiral::get().up_to(1);
        for (k, e) in cells.iter().enumerate().take(if around { 7 } else { 1 }) {
            if k > 0 && k != 6 && self.rng.next() & 0xFFFF < 0x4000 {
                continue;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.may_darken(c) || self.world.walled_off(at, c) || !self.set_land_dark(c, true) {
                continue;
            }
            for (dx, dy) in DIRS {
                let hole = c.offset(dx, dy);
                let closed = |q: Pos| !self.world.inside(q) || self.is_dark(q);
                if self.is_land_cell(hole) && !self.stays_green(hole) && !self.world.walled_off(at, hole) && DIRS.iter().all(|&(x, y)| closed(hole.offset(x, y))) {
                    self.set_land_dark(hole, true);
                }
            }
        }
    }

    /// A grown mushroom of the Dark Tribe a gardener at `p` beats down.
    pub(crate) fn mushroom_before(&self, p: Pos) -> Option<Pos> {
        let c = p.offset(1, -1);
        (self.mushroom_at(c) && self.world.deco_stage[self.world.idx(c)] == crate::crops::STAGE_RIPE).then_some(c)
    }

    /// A growing or grown Dark Tribe mushroom stands on `p`.
    pub fn mushroom_at(&self, p: Pos) -> bool {
        if !self.world.inside(p) {
            return false;
        }
        let i = self.world.idx(p);
        crate::crops::is_mushroom(self.world.deco[i])
            && self.world.deco_stage[i] < crate::crops::STAGE_CUT
    }

    /// A building of the Dark Tribe may stand here: every footprint cell is dark land, free
    /// (no flags but the dark one among the placement mask) and not owned
    /// by another player. No levelling. (Rule chosen;.)
    pub fn check_build_dark(&self, player: u8, btype: u16, at: Pos) -> Option<BuildCheck> {
        let info = self.building_info(crate::military::DARK_TRIBE, btype)?;
        if self.world.near_edge(at, 16) {
            return None;
        }
        let mask = flag::PLACEMENT & !flag::DARK;
        for (dx, dy) in info.footprint.cells(info.hotspot) {
            let c = at.offset(dx, dy);
            if !self.is_land_cell(c) {
                return None;
            }
            let i = self.world.idx(c);
            let f = self.world.flags[i];
            let o = self.world.owner[i];
            if f & mask != 0 || f & flag::DARK == 0 || (o != 0 && o != player) {
                return None;
            }
            if self.world.map_obj[i] != 0 || self.world.pile[i] != 0 {
                return None;
            }
        }
        Some(BuildCheck {
            btype,
            level: 1,
            cost: 1,
            dig: Vec::new(),
        })
    }

    /// What `Game::script_takes` says for the Dark Tribe. Their rules answer how far to the right
    /// in the ground plan the first bad cell is, and only 0 is a "no" for a script.
    pub(crate) fn script_takes_dark(&self, player: u8, info: &BuildingInfo, at: Pos) -> bool {
        let w = &self.world;
        if w.near_edge(at, 15) {
            return false;
        }
        let good = |c: Pos| {
            let i = w.idx(c);
            let firm = matches!(w.ground[i], 0x10..=0x14 | 0x16..=0x1F | 0x30 | 0x40..=0x4F | 0x90..=0x9F);
            w.flags[i] & flag::PLACEMENT == flag::DARK && firm
        };
        let bad = info.footprint.cells(info.hotspot).find(|&(dx, dy)| !w.inside(at.offset(dx, dy)) || !good(at.offset(dx, dy)));
        bad.map_or_else(|| self.levelling(player, player, info, at).is_some(), |(dx, _)| dx != -info.hotspot.0)
    }

    /// Dark Tribe buildings are placed finished: no digging, no
    /// material.
    pub fn place_dark_building(&mut self, player: u8, btype: u16, at: Pos) -> Option<Id> {
        self.check_build_dark(player, btype, at)?;
        let id = self.place_finished_building(player, btype, at)?;
        self.register_dark_building(id);
        Some(id)
    }

    pub(crate) fn register_dark_building(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let uid = e.uid;
        let Some(b) = self.entities.building(id) else {
            return;
        };
        if b.btype == bt::KOPTER_HALL {
            const PLACES: usize = 20;
            let (at, owner) = (e.pos, e.owner);
            self.dark.halls.entry(id).or_insert(super::Hall { uid, ..Default::default() });
            if let Some(p) = self.dark_player(owner).filter(|p| p.halls.len() < PLACES && !p.halls.contains(&at)) {
                p.halls.push(at);
            }
        }
        self.dark.buildings.insert(id, uid);
    }

    /// Dark Tribe buildings whose hotspot is within `r` of `p` (id order).
    pub fn dark_buildings_near(&self, p: Pos, r: i32) -> Vec<Id> {
        self.dark
            .buildings
            .iter()
            .filter_map(|(&id, &uid)| {
                let e = self.entities.get(id)?;
                (e.alive && e.uid == uid && e.pos.dist(p) <= r).then_some(id)
            })
            .collect()
    }

    /// The open ground right around the walls of building `id`: the cells of its ground plan that
    /// are not blocked and touch one that is.
    pub fn ground_around(&self, id: Id) -> Vec<Pos> {
        let Some((e, b)) = self.entities.get(id).zip(self.entities.building(id)) else {
            return Vec::new();
        };
        let Some(info) = self.building_info(e.tribe, b.btype) else {
            return Vec::new();
        };
        let walls: BTreeSet<Pos> = cells(&info, &info.block, e.pos).into_iter().collect();
        let mut around = cells(&info, &info.footprint, e.pos);
        around.retain(|&c| {
            self.world.inside(c) && !self.world.blocked(c) && !walls.contains(&c) && DIRS.iter().any(|&(dx, dy)| walls.contains(&c.offset(dx, dy)))
        });
        around
    }

    /// `turned` has become green or another Dark Tribe's (by a gardener of `by`): a Dark Tribe building falls
    /// when the last dark cell right around its walls is among it.
    pub(crate) fn check_collapse(&mut self, turned: &[Pos], by: u8) {
        for &c in turned {
            for id in self.dark_buildings_near(c, PLAN_REACH) {
                let (around, owner) = (self.ground_around(id), self.entities.get(id).map_or(0, |e| e.owner));
                if around.contains(&c) && !around.iter().any(|&c| self.dark_holds(owner, c)) {
                    self.collapse_dark_building(id, by);
                }
            }
        }
        self.dark_sites_fall(turned, PLAN_REACH);
    }

    /// A Dark Tribe building collapses (destroyed by `by`, 0 = nobody):
    /// counted as a destroyed mushroom farm, its slaves are freed.
    pub fn collapse_dark_building(&mut self, id: Id, by: u8) {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else {
            return;
        };
        let (at, owner) = (e.pos, e.owner);
        let Some(btype) = self.entities.building(id).map(|b| b.btype) else {
            return;
        };
        if btype == bt::MUSHROOM_FARM {
            if by != 0 && by != owner {
                if let Some(p) = self.dark_player(by) {
                    p.farms_destroyed += 1;
                }
            }
            self.free_slaves(id, by);
        }
        let tick = self.tick;
        if let Some(p) = self.dark_player(owner).filter(|_| btype == bt::KOPTER_HALL) {
            p.hall_lost = tick;
        }
        self.dark.events.push(DarkEvent::Collapsed {
            building: id,
            btype,
            at,
            by,
        });
        self.dark.buildings.remove(&id);
        self.dark.halls.remove(&id);
        self.dark.farms.remove(&id);
        self.notice(owner, at, crate::notices::Notice::Destroyed);
        self.demolish(id, false);
    }

    /// The slaves working at farm `farm` are freed: they become carriers of
    /// player `by` (with `by` = 0 they look for another farm).
    pub(crate) fn free_slaves(&mut self, farm: Id, by: u8) {
        let slaves: Vec<Id> = self
            .dark
            .workers
            .iter()
            .filter(|(_, w)| w.building == farm && matches!(w.task, Task::GoFarm | Task::Polish))
            .map(|(&id, _)| id)
            .filter(|&id| self.entities.settler(id).is_some_and(|s| s.stype == SLAVE))
            .collect();
        let by_ok = by != 0 && self.tribe_of(by) != crate::military::DARK_TRIBE;
        for s in slaves {
            if !by_ok {
                if let Some(w) = self.dark.workers.get_mut(&s) {
                    w.task = Task::Search;
                    w.building = 0;
                }
                continue;
            }
            self.free_slave(s, by);
        }
    }

    /// A slave becomes a free carrier of player `to`.
    pub fn free_slave(&mut self, s: Id, to: u8) {
        let tribe = self.tribe_of(to);
        self.dark.workers.remove(&s);
        let tick = self.tick;
        self.entities.set_owner(s, to);
        let Some(e) = self.entities.get_mut(s) else {
            return;
        };
        e.tribe = tribe;
        e.health = 0;
        if let Kind::Settler(st) = &mut e.kind {
            st.stype = crate::ids::settler::CARRIER;
            st.idle_since = tick;
        }
        self.release_settler(s);
        if let Some(p) = self.dark_player(to) {
            p.servants_freed += 1;
        }
    }
}
