// SPDX-License-Identifier: GPL-3.0-or-later

//! What the script of a match does here (`wusel_match::script`). Players count from 1. What
//! nobody could do in a match (soldiers from nowhere, a tower that is given away) goes the same
//! ways as when it happens in one, so land, statistics and computer players notice it.

use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::{Command, Game, MS_PER_TICK};
use crate::grid::{Pos, Spiral};
use crate::happened::Happened;
use crate::military::{DARK_TRIBE, bt, warrior_type, wt};
use crate::script_api::convert_good;
use crate::vehicle::is_ship;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};

/// A circle a player sees without having anybody there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revealed {
    pub player: u8,
    pub at: Pos,
    pub radius: i32,
    /// Until this tick (`u32::MAX`: for ever).
    pub until: u32,
}

impl Game {
    /// As many people as there is room for around `at`.
    pub fn script_people(&mut self, player: u8, stype: u16, count: usize, at: Pos) -> Vec<Id> {
        let mut all = Vec::new();
        if !self.world.inside(at) || !(1..=self.players.len()).contains(&usize::from(player)) {
            return all;
        }
        let taken = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK;
        for e in &Spiral::get().entries {
            if all.len() == count {
                break;
            }
            let c = at.offset(e.dx.into(), e.dy.into());
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            if self.world.map_obj[i] != 0 || self.world.flags[i] & taken != 0 {
                continue;
            }
            let Some(id) = self.spawn_settler(player, stype, c) else { break };
            if crate::military::is_unit(stype) {
                self.make_unit(id);
                let w = warrior_type(stype);
                if w != 0 && w != wt::DOOR && self.script.is_computer(player.into()) {
                    self.script_new_unit(player, id);
                }
            }
            self.unit_made(id);
            all.push(id);
        }
        all
    }

    /// Vehicles and ships that are ready; ships where there is open water.
    pub fn script_vehicles(&mut self, player: u8, vtype: u8, count: usize, at: Pos) -> Vec<Id> {
        let mut all = Vec::new();
        while all.len() < count && (1..=self.players.len()).contains(&usize::from(player)) {
            let Some(id) = self.add_vehicle(player, vtype, at, -1) else { break };
            if is_ship(vtype) && self.script.is_computer(player.into()) {
                self.script_new_ship(player, id);
            }
            self.happens_to(id, |player, unit, at| Happened::VehicleMade { player, unit, vtype, at });
            all.push(id);
        }
        all
    }

    /// Makes a building at `at` or up to `ring` cells away, also one that is forbidden. A
    /// finished tower may stand on land of nobody, with one swordsman inside.
    pub fn script_building(&mut self, player: u8, btype: u16, at: Pos, ring: usize, finished: bool) -> Option<Id> {
        if !self.world.inside(at) || !(1..=self.players.len()).contains(&usize::from(player)) {
            return None;
        }
        self.building_info(self.tribe_of(player), btype)?;
        let forbidden = std::mem::take(&mut self.forbidden);
        let sp = Spiral::get();
        let mut around = sp.entries[..sp.last(ring)].iter().map(|e| at.offset(e.dx.into(), e.dy.into())).filter(|c| !self.world.near_edge(*c, 16));
        let made = if !finished {
            let around: Vec<Pos> = around.collect();
            around.into_iter().find_map(|c| self.place_site(player, btype, c))
        } else if crate::shore::at_shore(btype) {
            // (the water says which way it faces)
            let there = around.find_map(|c| self.check_build(player, crate::ids::building::plain(btype), c).map(|b| (c, b.btype)));
            there.and_then(|(c, btype)| self.place_finished_building(player, btype, c))
        } else {
            Some(self.script_add_building(at.x, at.y, player, btype, ring, true)).filter(|&id| id != 0)
        };
        self.forbidden = forbidden;
        made
    }

    /// Another soldier in a tower; `None` if there is no place for this kind.
    pub fn script_man(&mut self, tower: Id, stype: u16) -> Option<Id> {
        if !self.script_is_tower(tower) || !self.ensure_tower(tower) {
            return None;
        }
        let before = self.mil.towers[&tower].slots.clone();
        self.add_soldier_to_start_tower(tower, stype);
        let new = self.mil.towers.get(&tower)?.slots.iter().copied().find(|s| *s != 0 && !before.contains(s))?;
        self.unit_made(new);
        Some(new)
    }

    fn script_is_tower(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| e.alive) && self.entities.building(id).is_some_and(|b| bt::is_tower(b.btype) && b.site.is_none())
    }

    /// A tower with everybody inside belongs to `heir` now, and the land around it.
    pub fn script_give_tower(&mut self, tower: Id, heir: u8) -> bool {
        let Some((old, at)) = self.entities.get(tower).map(|e| (e.owner, e.pos)) else { return false };
        let may = (1..=self.players.len()).contains(&usize::from(heir)) && heir != old && !self.is_guest(heir) && !self.is_guest(old);
        let dark = self.tribe_of(heir) == DARK_TRIBE && !self.dark_playable(heir);
        if !may || dark || !self.script_is_tower(tower) || !self.ensure_tower(tower) {
            return false;
        }
        self.release_ordered(tower);
        let t = &self.mil.towers[&tower];
        let all: Vec<Id> = t.slots.iter().copied().chain([tower, t.door, t.guard]).filter(|&id| id != 0).collect();
        for id in all {
            self.entities.set_owner(id, heir);
        }
        let btype = self.entities.building(tower).map_or(0, |b| b.btype);
        let ground: Vec<Pos> = match self.building_info(self.entities.get(tower).map_or(0, |e| e.tribe), btype) {
            Some(info) => info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).filter(|&c| self.world.inside(c)).collect(),
            None => Vec::new(),
        };
        let mut changed = Vec::new();
        for c in ground {
            let i = self.world.idx(c);
            if self.world.owner[i] != heir {
                self.world.owner[i] = heir;
                changed.push(c);
            }
        }
        self.apply_owner_changes(&changed, &[]);
        // (in peace nobody takes land; this is a gift)
        let peace = std::mem::take(&mut self.tweaks.agreed.peace);
        self.territory_update(at, 0);
        self.tweaks.agreed.peace = peace;
        if let Some(building) = self.named(tower) {
            self.happens(Happened::Taken { building, from: old, to: heir, at });
        }
        true
    }

    /// The building is gone, with everybody inside.
    pub fn script_remove_building(&mut self, id: Id) {
        if self.entities.get(id).is_some_and(|e| e.alive) {
            self.burn_building(id);
        }
    }

    /// Somebody outside, or a vehicle, is gone. Who works in a house or carries something for one
    /// stays: `false`.
    pub fn script_remove_unit(&mut self, id: Id) -> bool {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else { return false };
        let pos = e.pos;
        match &e.kind {
            Kind::Vehicle(_) => self.destroy_vehicle(id, 0),
            Kind::Settler(_) if self.unit(id).is_some() => {
                if !self.on_map(id) {
                    return false;
                }
                self.leave_groups(id);
                self.remove_from_map(id);
            }
            Kind::Settler(s) => {
                if !matches!(s.activity, Activity::Idle | Activity::GoTo { .. }) || s.home != 0 {
                    return false;
                }
                let carries = s.carrying;
                if carries != 0 {
                    self.drop_goods(pos, carries, 1);
                }
                self.remove_from_map(id);
            }
            _ => return false,
        }
        true
    }

    /// A building works or stands still, as its owner could order.
    pub(crate) fn set_working(&mut self, id: Id, on: bool) {
        let before = self.entities.building_mut(id).map(|b| std::mem::replace(&mut b.working, on));
        if before == Some(!on) {
            // nobody brings something to a house that stops; what lies there is there for the
            // others until it goes on
            let input = |p: &Id| self.entities.pile(*p).is_some_and(|p| matches!(p.role, PileRole::Deliver | PileRole::Trade));
            let own = self.entities.building(id).map_or(&[][..], |b| &b.piles[..]);
            let own: Vec<Id> = own.iter().copied().filter(input).collect();
            self.carriers_let_go(&own, false);
        }
        if !on {
            // a stopped building's requests are removed
            for r in &mut self.requests {
                r.retain(|&b| b != id);
            }
            self.stop_site(id);
        }
    }

    pub fn script_stop(&mut self, id: Id, on: bool) {
        if self.entities.get(id).is_some_and(|e| e.alive) && self.entities.building(id).is_some() {
            self.set_working(id, !on);
        }
    }

    /// A unit or a vehicle has so much health, in percent of all it can have. Without any it dies,
    /// killed by nobody; who is inside somewhere keeps a little.
    pub fn script_health(&mut self, id: Id, percent: u8) {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else { return };
        let drives = matches!(e.kind, Kind::Vehicle(_));
        let full = match &e.kind {
            Kind::Settler(s) if self.unit(id).is_some() => self.full_hp(e.owner, e.tribe, s.stype),
            Kind::Vehicle(v) => self.vehicle_max_hp(e.tribe, v.vtype),
            _ => return,
        };
        if percent == 0 && drives {
            self.destroy_vehicle(id, 0);
        } else if percent == 0 && self.on_map(id) {
            self.kill_entity(id, 0);
        } else if let Some(e) = self.entities.get_mut(id) {
            e.health = (full * i32::from(percent.min(100)) + 99) / 100;
        }
    }

    /// Goods for everybody of the player's, in his people's way (honey instead of grain). Answers
    /// how many found room.
    pub fn script_give(&mut self, player: u8, good: u8, amount: u32, at: Pos) -> u32 {
        let good = convert_good(self.tribe_of(player), good);
        let limit = self.numbers().pile as u8;
        let full = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::REPELLING;
        let mut left = amount;
        for e in &Spiral::get().entries {
            if left == 0 {
                break;
            }
            let c = at.offset(e.dx.into(), e.dy.into());
            if !self.world.inside(c) || self.world.owner_at(c) != player {
                continue;
            }
            let i = self.world.idx(c);
            let room = |has: u8, left: u32| left.min(limit.saturating_sub(has).into()) as u8;
            let pile = self.world.pile[i];
            if pile != 0 {
                if let Some(p) = self.entities.pile_mut(pile).filter(|p| p.role == PileRole::Anywhere && p.good == good) {
                    let more = room(p.amount + p.coming, left);
                    p.amount += more;
                    left -= u32::from(more);
                }
                continue;
            }
            let free = self.world.deco[i] == 0 && self.world.map_obj[i] == 0 && !ground::is_water(self.world.ground[i]) && self.world.flags[i] & full == 0;
            let more = room(0, left);
            if free && self.create_pile(c, good, more, PileRole::Anywhere, 0).is_some() {
                left -= u32::from(more);
            }
        }
        amount - left
    }

    /// Takes goods of the player's that lie there for everybody; what somebody is on his way for
    /// stays. Answers how many it were.
    pub fn script_take(&mut self, player: u8, good: u8, most: u32) -> u32 {
        let good = convert_good(self.tribe_of(player), good);
        let lie = |k: &Kind| matches!(k, Kind::Pile(p) if p.good == good && p.amount > p.leaving && !matches!(p.role, PileRole::Deliver | PileRole::Site));
        let piles: Vec<Id> = self.entities.of(player).filter(|e| e.alive && lie(&e.kind)).map(|e| e.id).collect();
        let mut left = most;
        for id in piles {
            let Some(p) = self.entities.pile_mut(id) else { continue };
            let less = left.min((p.amount - p.leaving).into()) as u8;
            p.amount -= less;
            left -= u32::from(less);
            if p.amount == 0 && p.coming == 0 && p.role == PileRole::Anywhere {
                self.remove_pile(id);
            }
        }
        most - left
    }

    /// Peace among all, or war from now on.
    pub fn script_peace(&mut self, on: bool) {
        self.tweaks.agreed.peace = if on { u16::MAX } else { 0 };
    }

    /// The player sees a circle for so many milliseconds, or for ever.
    pub fn script_reveal(&mut self, player: u8, at: Pos, radius: i32, time: Option<u32>) {
        let tick = self.tick;
        let until = time.map_or(u32::MAX, |t| tick.saturating_add(t.div_ceil(MS_PER_TICK)));
        self.revealed.retain(|r| r.until > tick && (r.player, r.at, r.radius) != (player, at, radius));
        self.revealed.push(Revealed { player, at, radius, until });
    }

    /// Units and vehicles go there and attack whom they meet. (A tower of their own is manned.)
    pub fn script_send(&mut self, player: u8, ids: &[Id], to: Pos) {
        if !self.world.inside(to) {
            return;
        }
        let drives = |id: &Id| self.entities.vehicle(*id).is_some();
        let (vehicles, units): (Vec<Id>, Vec<Id>) = ids.iter().copied().partition(drives);
        for some in units.chunks(self.max_group().max(1)) {
            self.apply_military(&Command::MoveUnits { player, ids: some.to_vec(), to, flags: 0 });
        }
        if !vehicles.is_empty() {
            self.apply_vehicle(&Command::MoveVehicles { player, ids: vehicles, to });
        }
    }

    /// Whether anybody could walk from one place to the other.
    pub fn connects(&self, from: Pos, to: Pos) -> bool {
        let sector = |p: Pos| if self.world.inside(p) && self.tiling.is_some() { self.tiling().sector(&self.world, p) } else { 0 };
        sector(from) != 0 && sector(from) == sector(to)
    }
}
