// SPDX-License-Identifier: GPL-3.0-or-later

//! Players of another game on the same map.
//!
//! In a match between games every game keeps its own rules and its own state, and each state
//! knows all players. One who plays by other rules is a *guest* here ([`Slot::GUEST`]): he
//! has no settlers, goods or buildings of his own, but he owns land and towers with soldiers
//! in them. So borders, attacks and computer players work as they do among players of this
//! game.
//!
//! The match is what keeps guests up to date (`wusel_match::mixed`), and it carries the
//! outcome of fights to the other game.

use crate::entity::{Entity, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::military::{MilEvent, bt};
use crate::script::Slot;
use crate::world::flag;

/// Soldiers by level.
pub type Troops = [u32; 3];

/// Swordsman and bowman of level 1.
const SWORD: u16 = 29;
const BOW: u16 = 32;

/// Level (0 to 2) of a soldier.
fn level(stype: u16) -> Option<usize> {
    match stype {
        SWORD..=31 => Some(usize::from(stype - SWORD)),
        BOW..=34 => Some(usize::from(stype - BOW)),
        _ => None,
    }
}

impl Game {
    pub fn is_guest(&self, player: u8) -> bool {
        player != 0 && self.script.setup.slots.get(usize::from(player) - 1).is_some_and(|s| s.kind == Slot::GUEST)
    }

    pub fn has_guests(&self) -> bool {
        self.script.setup.slots.iter().any(|s| s.kind == Slot::GUEST)
    }

    /// Land of guests has changed hands; 0: it is free now, and towers of this game that
    /// reach it get it.
    pub fn set_guest_land(&mut self, changes: &[(Pos, u8)]) {
        let held: Vec<(Pos, u8, bool)> = changes.iter().map(|&(c, owner)| (c, owner, true)).collect();
        self.share_guest_land(&held);
    }

    /// The same for guests who also own land that no tower of theirs holds (the last value is
    /// `false` there): towers and pioneers of this game may take that.
    pub fn share_guest_land(&mut self, changes: &[(Pos, u8, bool)]) {
        let (mut changed, mut burn, mut free) = (Vec::new(), Vec::new(), Vec::new());
        for &(c, owner, held) in changes {
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let old = self.world.owner[i];
            if owner == 0 && !self.is_guest(old) {
                continue;
            }
            let was_held = self.world.flags[i] & flag::MILITARY != 0;
            let held = held && owner != 0;
            if old == owner && was_held == held {
                continue;
            }
            if held {
                self.world.flags[i] |= flag::MILITARY;
            } else {
                self.world.flags[i] &= !flag::MILITARY;
                if was_held {
                    free.push(c);
                }
            }
            if old == owner {
                continue;
            }
            if owner != 0 {
                if self.world.flags[i] & flag::BUILDING != 0 && old != 0 && !self.is_guest(old) {
                    burn.push(c);
                }
            }
            self.world.owner[i] = owner;
            changed.push(c);
        }
        self.apply_owner_changes(&changed, &burn);
        let Some(&first) = free.first() else { return };
        let (low, high) = free.iter().fold((first, first), |(low, high), c| {
            (Pos::new(low.x.min(c.x), low.y.min(c.y)), Pos::new(high.x.max(c.x), high.y.max(c.y)))
        });
        let mut near = Vec::new();
        for (&id, tower) in &self.mil.towers {
            let Some(e) = self.entities.get(id).filter(|e| e.alive && e.uid == tower.uid) else { continue };
            let Some(b) = self.entities.building(id) else { continue };
            let nearest = Pos::new(e.pos.x.clamp(low.x, high.x), e.pos.y.clamp(low.y, high.y));
            // (diagonals count once or twice, so twice the reach is on the safe side)
            if tower.occupied
                && !self.is_guest(e.owner)
                && e.pos.dist(nearest) <= 2 * self.numbers().territory_reach(b.btype)
            {
                near.push(e.pos);
            }
        }
        for at in near {
            self.territory_update(at, 0);
        }
    }

    /// Is the land claimed by a tower? If not, its owner has only been the last one there.
    pub fn land_is_held(&self, c: Pos) -> bool {
        self.world.inside(c) && self.world.flags[self.world.idx(c)] & flag::MILITARY != 0
    }

    /// Ground on which something of the other game stands now, or no longer does. Soldiers
    /// walk around it.
    pub fn block_for_guests(&mut self, changes: &[(Pos, bool)]) {
        let mut changed = Vec::new();
        for &(c, blocked) in changes {
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            // Never the ground of a building here, that has its own marks.
            if self.world.flags[i] & flag::BUILDING != 0 {
                continue;
            }
            if blocked {
                self.world.flags[i] |= flag::BLOCKED;
            } else {
                self.world.flags[i] &= !flag::BLOCKED;
            }
            changed.push(c);
        }
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, &changed);
        }
    }

    /// Something of the other game is built here: small things that only lie around go.
    pub fn guest_clears(&mut self, p: Pos) {
        self.guest_fells(p);
        if !self.world.inside(p) {
            return;
        }
        let i = self.world.idx(p);
        let thing = self.world.deco[i];
        if thing != 0 && !crate::nature::is_tree(thing) && crate::nature::stone_size(thing).is_none() {
            self.world.deco[i] = 0;
            self.world.flags[i] &= !(flag::BLOCKED | flag::DECO);
            self.world.deco_version += 1;
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &[p]);
            }
        }
    }

    /// The other game has dug here or heaped something up.
    pub fn guest_levels(&mut self, p: Pos, height: u8) {
        if !self.world.inside(p) {
            return;
        }
        let i = self.world.idx(p);
        self.world.height[i] = height;
        self.world.relight(p);
        self.world.ground_changed(i);
    }

    /// The ground a building stands on.
    pub fn ground_of(&self, id: Id) -> Vec<Pos> {
        let Some((e, b)) = self.entities.get(id).zip(self.entities.building(id)) else { return Vec::new() };
        let Some(info) = self.building_info(e.tribe, b.btype) else { return Vec::new() };
        info.footprint.cells(info.hotspot).map(|(dx, dy)| e.pos.offset(dx, dy)).collect()
    }

    /// From a building's place to its door.
    pub fn door_offset(&self, player: u8, btype: u16) -> (i32, i32) {
        self.building_info(self.tribe_of(player), btype).map_or((0, 0), |i| i.door)
    }

    /// Somebody of the other game has cut the tree at `p`.
    pub fn guest_fells(&mut self, p: Pos) {
        if !self.world.inside(p) {
            return;
        }
        let i = self.world.idx(p);
        if !crate::nature::is_tree(self.world.deco[i]) {
            return;
        }
        if self.world.deco_stage[i] >= 3 {
            self.world.resource[i] = 0;
            self.world.deco_stage[i] = self.world.deco_stage[i].max(4);
            self.gather_from(p);
        } else {
            // (what makes it grow notices that it is gone)
            let obj = self.world.deco[i];
            self.world.deco[i] = 0;
            self.world.deco_version += 1;
            self.unmark_object(p, obj);
        }
    }

    /// Is there room for a guest's tower with its hotspot at `at`?
    fn guest_tower_fits(&self, info: &wusel_formats::gamedata::BuildingInfo, at: Pos) -> bool {
        info.footprint.cells(info.hotspot).all(|(dx, dy)| {
            let c = at.offset(dx, dy);
            self.world.inside(c) && !self.world.near_edge(c, 1) && !self.world.flag(c, flag::BUILDING)
        })
    }

    /// A guest has a new military building as close to `near` as possible; nobody is inside
    /// yet.
    pub fn add_guest_tower(&mut self, player: u8, btype: u16, near: Pos) -> Option<Id> {
        const REACH: usize = 4;
        debug_assert!(self.is_guest(player) && bt::is_tower(btype));
        let info = self.building_info(self.tribe_of(player), btype)?;
        let places = Spiral::get().up_to(REACH).iter().map(|e| near.offset(i32::from(e.dx), i32::from(e.dy)));
        let at = places.into_iter().find(|&at| self.guest_tower_fits(&info, at))?;
        let cells: Vec<Pos> = info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).collect();
        for c in cells {
            let i = self.world.idx(c);
            self.guest_fells(c);
            match self.world.map_obj[i] {
                0 => {}
                // Whoever stands there goes a step aside, or he is run over.
                somebody => {
                    self.push_at_once(somebody, at);
                    if self.world.map_obj[i] == somebody && self.entities.settler(somebody).is_some() {
                        self.remove_from_map(somebody);
                    }
                }
            }
        }
        let id = self.place_finished_building(player, btype, at)?;
        self.ensure_tower(id);
        Some(id)
    }

    /// It is gone in the other game.
    pub fn remove_guest_tower(&mut self, id: Id) {
        if self.is_guest_tower(id) {
            self.destroy_military(id, true);
        }
    }

    pub fn is_guest_tower(&self, id: Id) -> bool {
        self.mil.towers.contains_key(&id) && self.entities.get(id).is_some_and(|e| e.alive && self.is_guest(e.owner))
    }

    /// Soldiers in a tower by level, the one in its door too.
    pub fn tower_troops(&self, id: Id) -> Troops {
        let mut troops = [0; 3];
        if let Some(t) = self.mil.towers.get(&id) {
            for &s in t.slots.iter().chain(std::iter::once(&t.guard)) {
                if let Some(level) = self.entities.settler(s).and_then(|s| level(s.stype)) {
                    troops[level] += 1;
                }
            }
        }
        troops
    }

    /// Soldiers that fit in.
    pub fn tower_room(&self, id: Id) -> u32 {
        self.mil.towers.get(&id).map_or(0, |t| t.slots.len() as u32)
    }

    /// Makes the number of soldiers in a guest's tower right, as far as they fit in. The one
    /// who fights in the door stays.
    pub fn set_guest_troops(&mut self, id: Id, wanted: Troops) {
        if !self.is_guest_tower(id) {
            return;
        }
        let there = self.tower_troops(id);
        for level in 0..3 {
            for _ in wanted[level]..there[level] {
                if !self.one_falls_inside(id, level) {
                    break;
                }
            }
        }
        for level in (0..3).rev() {
            for _ in there[level]..wanted[level] {
                self.guest_moves_in(id, level);
            }
        }
        if let Some(t) = self.mil.towers.get_mut(&id) {
            t.wish = [0, 0];
        }
    }

    /// In the rooms with a view he is a bowman, elsewhere a swordsman.
    fn guest_moves_in(&mut self, id: Id, level: usize) {
        let Some(t) = self.mil.towers.get(&id) else { return };
        let free = |top: bool| (0..t.slots.len()).any(|i| t.top[i] == top && t.slots[i] == 0);
        let stype = if free(false) {
            SWORD
        } else if free(true) {
            BOW
        } else {
            return;
        };
        self.add_soldier_to_start_tower(id, stype + level as u16);
    }

    fn one_falls_inside(&mut self, id: Id, lvl: usize) -> bool {
        let Some(t) = self.mil.towers.get(&id) else { return false };
        let fallen = t.slots.iter().copied().find(|&s| {
            self.entities.settler(s).and_then(|s| level(s.stype)) == Some(lvl)
        });
        let Some(fallen) = fallen else { return false };
        self.leave_slot(id, fallen);
        self.remove_from_map(fallen);
        true
    }

    /// A soldier has fallen in the other game's fight for this tower. The levels are asked in
    /// this order. The last one inside stays: without him the tower would be open to
    /// everybody here, while in the other game nobody has walked in yet.
    pub fn defender_falls(&mut self, id: Id, levels: impl IntoIterator<Item = usize>) -> bool {
        if self.tower_troops(id).iter().sum::<u32>() <= 1 {
            return false;
        }
        levels.into_iter().any(|level| self.one_falls_inside(id, level))
    }

    /// All soldiers of a player who plays here, in towers and outside.
    pub fn soldiers_of(&self, player: u8) -> u32 {
        let is_soldier = |id: Id| self.entities.settler(id).is_some_and(|s| crate::military::warrior_type(s.stype) != 0);
        let own = self.mil.units.iter().filter(|&(&id, u)| {
            u.recruit.is_none() && self.entities.get(id).is_some_and(|e| e.alive && e.uid == u.uid && e.owner == player) && is_soldier(id)
        });
        own.count() as u32
    }

    /// How many soldiers a guest has and how strong they are together, for the evaluation by the
    /// computer players: they know that of everybody else, too. The match tells it after every tick
    /// and after loading.
    pub fn set_guest_army(&mut self, player: u8, soldiers: i32, fighters: i32) {
        let index = usize::from(player) - 1;
        if self.is_guest(player) {
            let armies = &mut self.ai.guest_armies;
            armies.resize(armies.len().max(index + 1), (0, 0));
            armies[index] = (soldiers, fighters);
        }
    }

    // The time of the match

    /// Beside another game more time may pass here than in the match: `percent` more. Whoever
    /// runs the match says so at its beginning and after loading.
    pub fn set_ahead(&mut self, percent: u32) {
        self.ahead = percent;
    }

    /// How many ticks have passed by the clock of the match.
    pub fn clock(&self) -> u32 {
        (u64::from(self.tick) * 100 / u64::from(100 + self.ahead)) as u32
    }

    /// The hills of a map of another game may be steeper than those here ever are. Houses may
    /// stand and fields may lie on slopes that are `percent` steeper there. Whoever runs the
    /// match says so at its beginning and after loading.
    pub fn set_steeper(&mut self, percent: u32) {
        self.steeper = percent;
    }

    pub fn steeper(&self) -> u32 {
        self.steeper
    }

    /// How far the ground may fall and rise from a cell to the row above it where somebody
    /// levels it: 5 and 7 steps on the maps of this game.
    pub(crate) fn slopes(&self) -> (i32, i32) {
        let steep = |steps: u32| (steps * (100 + self.steeper)).div_ceil(100) as i32;
        (steep(5), steep(7))
    }

    // Soldiers in the open

    /// The soldiers outside whose player plays here.
    pub fn field_soldiers(&self) -> impl Iterator<Item = (&Entity, u16)> {
        self.mil.units.iter().filter(|(_, u)| !u.inside && !u.guard && u.recruit.is_none()).filter_map(|(&id, u)| {
            let e = self.entities.get(id).filter(|e| e.alive && e.uid == u.uid && !self.is_guest(e.owner))?;
            self.entities.settler(id).filter(|s| s.visible).map(|s| (e, s.stype))
        })
    }

    /// He stands in the open; those in towers and doors are not meant.
    pub fn is_guest_soldier(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| self.is_guest(e.owner)) && self.unit(id).is_some_and(|u| !u.inside && !u.guard)
    }

    /// Where a soldier of a guest can stand who is at `at` in the other game; `own` is he.
    fn room_near(&self, at: Pos, own: Id) -> Option<Pos> {
        const REACH: usize = 3;
        let is_free = |c: &Pos| {
            self.world.inside(*c) && !self.world.blocked(*c) && matches!(self.world.map_obj[self.world.idx(*c)], id if id == 0 || id == own)
        };
        Spiral::get().up_to(REACH).iter().map(|e| at.offset(i32::from(e.dx), i32::from(e.dy))).find(is_free)
    }

    /// A soldier of a guest stands at `at`, or as near as there is room. He does nothing by
    /// himself, but he can be attacked: the match says where he goes and carries his wounds over.
    pub fn add_guest_soldier(&mut self, player: u8, stype: u16, at: Pos) -> Option<Id> {
        debug_assert!(self.is_guest(player));
        let at = self.room_near(at, 0)?;
        let id = self.spawn_settler(player, stype, at)?;
        self.make_unit(id);
        Some(id)
    }

    /// He has gone on.
    pub fn move_guest_soldier(&mut self, id: Id, at: Pos) {
        let Some(from) = self.entities.get(id).map(|e| e.pos).filter(|&from| from != at) else { return };
        if let Some(to) = self.room_near(at, id).filter(|&to| to != from) {
            self.teleport(id, to);
        }
    }

    /// He is gone, which the other game shows.
    pub fn remove_guest_soldier(&mut self, id: Id) {
        if self.is_guest_soldier(id) {
            self.remove_from_map(id);
        }
    }

    /// Health of a soldier in thousandths, `None` if he is gone. Whoever lives has at least one.
    pub fn health_share(&self, id: Id) -> Option<u32> {
        self.entities.get(id).filter(|e| e.alive)?;
        let (hp, full) = self.settler_hp(id)?;
        Some((hp * 1000 / full).clamp(1, 1000) as u32)
    }

    /// Somebody has so much health now; 0: he falls. `by`: who did it, if a guest did.
    pub fn set_health_share(&mut self, id: Id, share: u32, by: Option<u8>) {
        let Some((owner, tribe, at)) = self.entities.get(id).filter(|e| e.alive).map(|e| (e.owner, e.tribe, e.pos)) else { return };
        let Some(stype) = self.entities.settler(id).map(|s| s.stype) else { return };
        // (upwards, so that nobody dies of rounding)
        let health = (share as i32 * self.full_hp(owner, tribe, stype) + 999) / 1000;
        if let Some(e) = self.entities.get_mut(id) {
            e.health = health;
        }
        if by.is_some() {
            self.notice(owner, at, crate::notices::Notice::Attacked);
            self.happens(crate::happened::Happened::Hit { player: owner, at, by: by.unwrap_or(0) });
        }
        if share == 0 {
            self.kill_entity(id, by.unwrap_or(0));
        }
    }

    /// A guest has taken a tower in the other game; it stays, as his, and nobody is inside
    /// yet. What land goes with it, the other game says.
    pub fn guest_takes(&mut self, id: Id, player: u8) {
        debug_assert!(self.is_guest(player));
        let Some(t) = self.mil.towers.get(&id).cloned() else { return };
        let Some((old, at)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else { return };
        for s in t.slots.iter().copied().chain(std::iter::once(t.guard)).filter(|&s| s != 0) {
            self.remove_from_map(s);
        }
        self.release_ordered(id);
        if let Some(t) = self.mil.towers.get_mut(&id) {
            t.slots.fill(0);
            t.guard = 0;
            t.wish = [0, 0];
            t.occupied = false;
            t.door_invulnerable = false;
        }
        self.territory_update(at, id);
        for e in [id, t.door] {
            if self.entities.get(e).is_some_and(|e| matches!(e.kind, Kind::Building(_) | Kind::Settler(_))) {
                self.entities.set_owner(e, player);
            }
        }
        if let Some(p) = self.mil_player(player) {
            p.towers_captured += 1;
        }
        if let Some(p) = self.mil_player(old) {
            p.towers_lost += 1;
        }
        self.notice(old, at, crate::notices::Notice::Captured);
        self.mil.events.push(MilEvent::Captured { building: id, from: old, to: player });
    }
}
