//! Military buildings: soldier slots, ordering soldiers, entering and
//! "occupied", tower soldiers' fire, the door and the tower guard, capture,
//! destruction, start towers, lookout towers.

use crate::entity::{Activity, Id, Kind, Settler};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::military::{
    DOOR_TYPE, MilEvent, Mode, SlotShot, Tower, bt, class_of, tf, warrior_type, wt,
};
use crate::happened::Happened;
use crate::notices::Notice;

/// Swordsman (0) or bowman (1) slot kind of a unit type.
fn slot_kind(stype: u16) -> Option<usize> {
    match warrior_type(stype) {
        wt::SWORD => Some(0),
        wt::BOW => Some(1),
        _ => None,
    }
}

const PERIOD: u32 = 15;
/// From so far away a tower calls its soldiers, one circle after the other.
const CALLS: [i32; 3] = [20, 40, 80];

impl Game {
    pub(crate) fn tower_info(&self, id: Id) -> Option<(u8, Pos, wusel_formats::gamedata::BuildingInfo)> {
        let e = self.entities.get(id).filter(|e| e.alive)?;
        let b = self.entities.building(id)?;
        let info = self.building_info(e.tribe, b.btype)?;
        Some((e.owner, e.pos, info))
    }

    fn door_pos(&self, id: Id) -> Option<Pos> {
        let (_, at, info) = self.tower_info(id)?;
        Some(at.offset(info.door.0, info.door.1))
    }

    /// Tower record of a finished military building (created on demand).
    pub fn ensure_tower(&mut self, id: Id) -> bool {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else {
            return false;
        };
        let uid = e.uid;
        if self.mil.towers.get(&id).is_some_and(|t| t.uid == uid) {
            return true;
        }
        let Some((_, _, info)) = self.tower_info(id) else {
            return false;
        };
        let n = info.soldiers.len();
        let top: Vec<bool> = info.soldiers.iter().map(|s| s.top).collect();
        let above_door = top.iter().position(|&t| t).unwrap_or(0);
        // health = Hitpoints/2 of buildingInfo.xml; the loader doubles it
        let max_hp = (info.hitpoints / 4).max(1);
        // (what a site has suffered stays, if it can be attacked)
        let grown = self.numbers().sites_attacked != 0;
        let e = self.entities.get_mut(id).unwrap();
        e.health = if grown { e.health.clamp(1, max_hp) } else { max_hp };
        let tick = self.tick;
        self.mil.towers.insert(
            id,
            Tower {
                uid,
                occupied: false,
                slots: vec![0; n],
                top,
                above_door,
                wish: [0, 0],
                door: 0,
                door_invulnerable: false,
                fortified_until: 0,
                guard: 0,
                guard_since: 0,
                next_periodic: tick + PERIOD,
                shots: vec![SlotShot::default(); n],
                max_hp,
            },
        );
        self.create_door(id, false);
        true
    }

    /// The invisible door pseudo-settler on the door cell.
    fn create_door(&mut self, tower: Id, invulnerable: bool) {
        let Some((owner, _, _)) = self.tower_info(tower) else {
            return;
        };
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        if let Some(t) = self.mil.towers.get_mut(&tower) {
            t.door_invulnerable = invulnerable;
        }
        let old = self.mil.towers.get(&tower).map_or(0, |t| t.door);
        if old != 0 && self.entities.get(old).is_some_and(|e| e.alive) {
            let max = self.door_max_hp();
            self.entities.get_mut(old).unwrap().health = max;
            return;
        }
        if !self.world.inside(door) {
            return;
        }
        let i = self.world.idx(door);
        let o = self.world.map_obj[i];
        if o != 0 {
            self.push_aside(o, door);
            if self.world.map_obj[i] != 0 {
                return; // try again at the next periodic update
            }
        }
        let tribe = self.entities.get(tower).map_or(0, |e| e.tribe);
        let mut s = Settler::new(DOOR_TYPE);
        s.visible = false;
        s.activity = Activity::Military;
        s.home = tower;
        s.displacement = 10;
        s.from = door;
        let Some(d) = self.entities.create(owner, tribe, door, Kind::Settler(s)) else {
            return;
        };
        self.entities.get_mut(d).unwrap().health = self.door_max_hp();
        self.world.map_obj[i] = d;
        if let Some(t) = self.mil.towers.get_mut(&tower) {
            t.door = d;
        }
    }

    fn remove_door(&mut self, tower: Id) {
        let d = self.mil.towers.get(&tower).map_or(0, |t| t.door);
        if d != 0
            && self
                .entities
                .settler(d)
                .is_some_and(|s| s.stype == DOOR_TYPE)
        {
            self.remove_from_map(d);
        }
        if let Some(t) = self.mil.towers.get_mut(&tower) {
            t.door = 0;
        }
    }

    /// Scheduler entry for finished military buildings and barracks;
    /// returns false for other buildings.
    pub fn update_military_building(&mut self, id: Id) -> bool {
        let Some(btype) = self.entities.building(id).map(|b| b.btype) else {
            return false;
        };
        if bt::is_tower(btype) {
            self.update_tower(id);
            true
        } else if btype == bt::BARRACKS {
            self.update_barracks(id);
            true
        } else {
            false
        }
    }

    fn update_tower(&mut self, id: Id) {
        if !self.ensure_tower(id) {
            return;
        }
        let tick = self.tick;
        if tick >= self.mil.towers[&id].next_periodic {
            self.mil.towers.get_mut(&id).unwrap().next_periodic = tick + PERIOD;
            self.tower_periodic(id);
            if !self.mil.towers.contains_key(&id) {
                return;
            }
        }
        self.tower_shots(id);
        let Some(t) = self.mil.towers.get(&id) else {
            return;
        };
        let mut due = t.next_periodic;
        for (i, sh) in t.shots.iter().enumerate() {
            if t.top[i] && t.slots[i] != 0 {
                due = due.min(if sh.until != 0 { sh.until } else { sh.next });
            }
        }
        self.sched
            .register(id, due.saturating_sub(tick).clamp(1, 31));
    }

    /// Every 15 ticks: order soldiers, throw out surplus, repair.
    fn tower_periodic(&mut self, id: Id) {
        let Some((owner, at, _)) = self.tower_info(id) else {
            return;
        };
        let max_door = self.door_max_hp();
        // repair
        let max_hp = self.mil.towers[&id].max_hp;
        if self.entities.get(id).unwrap().health < max_hp && self.rng.percent(self.numbers().tower_repair as u32) {
            self.entities.get_mut(id).unwrap().health += 1;
        }
        // door: regenerate, or re-create if missing
        let t = self.mil.towers[&id].clone();
        if t.door != 0 && self.entities.get(t.door).is_some_and(|e| e.alive) {
            let e = self.entities.get_mut(t.door).unwrap();
            if e.health < max_door {
                e.health += 1;
            }
        } else if t.guard == 0 {
            let inv = t.door_invulnerable;
            self.create_door(id, inv);
        }
        // an invulnerable door needs an enemy soldier on his way
        if t.door_invulnerable && !self.ordered_units(id).iter().any(|&u| self.entities.get(u).is_some_and(|e| e.owner != owner))
        {
            self.mil.towers.get_mut(&id).unwrap().door_invulnerable = false;
        }
        // (the soldiers of a guest are his own game's business)
        if !self.is_guest(owner) {
            self.order_warriors(id);
            self.throw_out(id);
        }
        let _ = at;
    }

    /// Units walking to this building.
    fn ordered_units(&self, id: Id) -> Vec<Id> {
        self.mil
            .units
            .iter()
            .filter(|(uid, u)| {
                u.building == id && !u.inside && !u.guard && self.unit(**uid).is_some()
            })
            .map(|(&i, _)| i)
            .collect()
    }

    /// Nobody walks to this building any more.
    pub(crate) fn release_ordered(&mut self, id: Id) {
        for u in self.ordered_units(id) {
            self.free_unit(u);
        }
    }

    /// (inside, ordered) per slot kind.
    pub fn tower_counts(&self, id: Id) -> ([u8; 2], [u8; 2]) {
        let mut ordered = [0u8; 2];
        for u in self.ordered_units(id) {
            if let Some(k) = self.entities.settler(u).and_then(|s| slot_kind(s.stype)) {
                ordered[k] += 1;
            }
        }
        (self.inside_tower(id), ordered)
    }

    /// Who is in there, per slot kind.
    pub fn inside_tower(&self, id: Id) -> [u8; 2] {
        let t = &self.mil.towers[&id];
        let mut inside = [0u8; 2];
        for &s in t.slots.iter().chain(std::iter::once(&t.guard)) {
            if let Some(k) = self.entities.settler(s).and_then(|s| slot_kind(s.stype)) {
                inside[k] += 1;
            }
        }
        inside
    }

    /// Calls soldiers to a tower that wants more of them.
    fn order_warriors(&mut self, id: Id) {
        if self.tower_info(id).is_none() {
            return;
        }
        let (inside, ordered) = self.tower_counts(id);
        let wish = self.mil.towers[&id].wish;
        let empty = inside == [0, 0];
        let nothing_wanted = empty && ordered == [0, 0] && wish == [0, 0];
        let mut sword_now = false;
        let mut any = false;
        if inside[0] + ordered[0] < wish[0] || nothing_wanted {
            if let Some(s) = self.strongest_near(id, 0, &CALLS) {
                self.order_into(s, id);
                sword_now = true;
                any = true;
                if nothing_wanted {
                    self.mil.towers.get_mut(&id).unwrap().wish[0] = 1;
                }
            }
        }
        if inside[1] + ordered[1] < wish[1] || (nothing_wanted && !sword_now) {
            if let Some(s) = self.strongest_near(id, 1, &CALLS) {
                self.order_into(s, id);
                any = true;
                if nothing_wanted {
                    self.mil.towers.get_mut(&id).unwrap().wish[1] = 1;
                }
            }
        }
        if empty && ordered == [0, 0] && !any {
            self.notice_for(id, Notice::NoSoldiers);
        }
    }

    /// Whom a tower calls: the strongest swordsman (`kind` 0) or bowman (1) with nothing to do in the
    /// first of the circles `within` in which there is one, and of several the nearest.
    pub fn strongest_near(&self, tower: Id, kind: usize, within: &[i32]) -> Option<Id> {
        let (owner, at, info) = self.tower_info(tower)?;
        let flag = at.offset(info.flag.0, info.flag.1);
        let sector = self.tiling().sector(&self.world, flag);
        let base: u16 = if kind == 0 { 29 } else { 32 };
        let cands: Vec<(Id, u16, i32)> = self
            .mil
            .units
            .iter()
            .filter(|(_, u)| u.free())
            .filter_map(|(&id, _)| {
                let e = self.entities.get(id)?;
                let s = self.entities.settler(id)?;
                (self.unit(id).is_some()
                    && e.owner == owner
                    && (base..base + 3).contains(&s.stype)
                    && self.on_map(id)
                    && self.tiling().sector(&self.world, e.pos) == sector)
                    .then(|| (id, s.stype, e.pos.dist(at)))
            })
            .collect();
        for &limit in within {
            for lvl in (0..3).rev() {
                if let Some(c) = cands
                    .iter()
                    .filter(|c| c.1 == base + lvl && c.2 < limit)
                    .min_by_key(|c| (c.2, c.0))
                {
                    return Some(c.0);
                }
            }
        }
        None
    }

    /// Somebody stands beside a tower who is stronger than the weakest of his kind in it (bowmen
    /// first): the kind, and who it is. When the weakest leaves ([`crate::military::TowerOp::Less`]) and the
    /// tower is filled again ([`crate::military::TowerOp::Fill`]) he takes his place.
    pub fn stronger_beside(&self, tower: Id) -> Option<(usize, Id)> {
        let t = self.mil.towers.get(&tower)?;
        let level = |id: Id| self.entities.settler(id).map(|s| crate::military::level(s.stype));
        [1, 0].into_iter().find_map(|kind| {
            let inside = t.slots.iter().filter(|s| self.entities.settler(**s).and_then(|s| slot_kind(s.stype)) == Some(kind));
            let weakest = inside.filter_map(|s| level(*s)).min()?;
            let best = self.strongest_near(tower, kind, &CALLS[..1])?;
            (level(best)? > weakest).then_some((kind, best))
        })
    }

    /// Attach a soldier to a building; he walks to the door without fighting.
    pub fn order_into(&mut self, unit: Id, tower: Id) {
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        self.leave_groups(unit);
        if let Some(u) = self.unit_mut(unit) {
            u.building = tower;
            u.mode = Mode::Forced;
            u.dest = Some(door);
            u.queue.clear();
            u.patrol = None;
            u.target = 0;
            u.chasing = false;
        }
        self.break_blow(unit);
        self.sent_on(unit);
        if self.unit(unit).is_some_and(|u| u.attack_until == 0) {
            self.heed(unit);
        }
    }

    /// Detach a unit from its building order (it becomes free).
    pub(crate) fn free_unit(&mut self, unit: Id) {
        if let Some(u) = self.unit_mut(unit) {
            u.building = 0;
            u.mode = Mode::Idle;
            u.dest = None;
        }
        self.heed(unit);
    }

    /// Surplus soldiers leave when no enemy is near.
    fn throw_out(&mut self, id: Id) {
        let Some((owner, at, _)) = self.tower_info(id) else {
            return;
        };
        let inside = self.inside_tower(id);
        let wish = self.mil.towers[&id].wish;
        if (inside[0] <= wish[0] && inside[1] <= wish[1])
            || self.enemy_fighter_within(at, owner, 10)
        {
            return;
        }
        let t = &self.mil.towers[&id];
        let pick = |want_top: bool| {
            (0..t.slots.len())
                .rev()
                .find(|&i| t.top[i] == want_top && t.slots[i] != 0)
        };
        let top = inside[0] <= wish[0];
        let slot = if self.mans_towers_well(owner) {
            let there = (0..t.slots.len()).rev().filter(|&i| t.top[i] == top && t.slots[i] != 0);
            there.min_by_key(|&i| self.entities.settler(t.slots[i]).map_or(0, |s| crate::military::level(s.stype)))
        } else {
            pick(top)
        };
        if let Some(i) = slot {
            let s = t.slots[i];
            self.mil.towers.get_mut(&id).unwrap().slots[i] = 0;
            self.step_out(s, id);
            self.reseat(id);
        }
    }

    /// A tower soldier reappears near the door as a free soldier.
    fn step_out(&mut self, s: Id, tower: Id) {
        let door = self
            .door_pos(tower)
            .or_else(|| self.entities.get(tower).map(|e| e.pos));
        let Some(door) = door else {
            return;
        };
        let Some(p) = self.free_cell_near(door) else {
            self.remove_from_map(s);
            return;
        };
        let i = self.world.idx(p);
        self.world.map_obj[i] = s;
        let tick = self.tick;
        if let Some(e) = self.entities.get_mut(s) {
            e.pos = p;
        }
        if let Some(st) = self.entities.settler_mut(s) {
            st.visible = true;
            st.from = p;
            st.step_start = tick;
            st.walker.stop();
            st.anim = 0;
        }
        if let Some(u) = self.unit_mut(s) {
            u.inside = false;
            u.guard = false;
            u.building = 0;
            u.mode = Mode::Idle;
            u.dest = None;
            u.next_full = tick;
        }
        self.sched.register(s, 1);
    }

    /// A soldier reached the door of the building he was ordered to.
    pub fn enter_building(&mut self, unit: Id, tower: Id) {
        self.enter(unit, tower, false);
    }

    /// `of_map`: the map puts him there, and the map says whose the land is too.
    fn enter(&mut self, unit: Id, tower: Id, of_map: bool) {
        if !self.ensure_tower(tower) {
            self.free_unit(unit);
            return;
        }
        let Some((b_owner, at, _)) = self.tower_info(tower) else {
            self.free_unit(unit);
            return;
        };
        let Some(e) = self.entities.get(unit) else {
            return;
        };
        let u_owner = e.owner;
        let Some(kind) = self.entities.settler(unit).and_then(|s| slot_kind(s.stype)) else {
            self.free_unit(unit);
            return;
        };
        let t = &self.mil.towers[&tower];
        let Some(slot) = (0..t.slots.len()).find(|&i| t.top[i] == (kind == 1) && t.slots[i] == 0)
        else {
            self.free_unit(unit);
            return;
        };
        if u_owner != b_owner {
            if !self.at_war(u_owner, b_owner) || t.occupied || t.guard != 0 {
                self.free_unit(unit);
                return;
            }
            if self.tribe_of(u_owner) == crate::military::DARK_TRIBE && !self.dark_playable(u_owner) {
                // Dark soldiers cannot capture: the soldier is deleted and
                // the building destroyed
                self.remove_from_map(unit);
                if let Some(p) = self.mil_player(b_owner) {
                    p.towers_lost += 1;
                }
                self.destroy_military(tower, true);
                return;
            }
            if self.dark_full(u_owner) {
                return self.dark_razes(unit, tower);
            }
            self.capture(tower, u_owner, kind);
        }
        // leave the map
        let pos = self.entities.get(unit).unwrap().pos;
        let i = self.world.idx(pos);
        if self.world.map_obj[i] == unit {
            self.world.map_obj[i] = 0;
        }
        if let Some(s) = self.entities.settler_mut(unit) {
            s.visible = false;
            s.walker.stop();
            s.anim = 0;
            s.displacement = 0;
        }
        self.entities.get_mut(unit).unwrap().pos = at;
        if let Some(u) = self.unit_mut(unit) {
            u.inside = true;
            u.mode = Mode::Idle;
            u.dest = None;
            u.target = 0;
            u.chasing = false;
            u.building = tower;
        }
        self.sched.unregister(unit);
        let t = self.mil.towers.get_mut(&tower).unwrap();
        t.slots[slot] = unit;
        if !t.occupied {
            // first entry: fresh door, the building claims land
            t.occupied = true;
            self.remove_door(tower);
            self.create_door(tower, false);
            if of_map {
                self.hold_land(tower);
            } else {
                self.claims_around(at, 0, if u_owner == b_owner { 0 } else { u_owner });
            }
        }
        self.reseat(tower);
        if !self.sched.is_registered(tower) {
            self.sched.register(tower, 1);
        }
    }

    /// Swordsmen packed into the lowest non-top slots; the above-door slot
    /// gets the highest-level bowman, who goes on with his shot there.
    fn reseat(&mut self, tower: Id) {
        let t = self.mil.towers.get(&tower).unwrap().clone();
        let mut slots = t.slots.clone();
        let mut shots = t.shots.clone();
        let swords: Vec<Id> = (0..slots.len())
            .filter(|&i| !t.top[i] && slots[i] != 0)
            .map(|i| slots[i])
            .collect();
        let mut it = swords.into_iter();
        for i in 0..slots.len() {
            if !t.top[i] {
                slots[i] = it.next().unwrap_or(0);
            }
        }
        let ad = t.above_door;
        if ad < slots.len() && t.top[ad] && slots[ad] == 0 {
            let best = (0..slots.len())
                .filter(|&i| t.top[i] && slots[i] != 0)
                .max_by_key(|&i| self.entities.settler(slots[i]).map_or(0, |s| s.stype));
            if let Some(b) = best {
                slots[ad] = slots[b];
                slots[b] = 0;
                shots[ad] = std::mem::take(&mut shots[b]);
            }
        }
        // whoever left his place shoots no more from there
        for (shot, _) in shots.iter_mut().zip(&slots).filter(|(_, s)| **s == 0) {
            shot.until = 0;
        }
        let t = self.mil.towers.get_mut(&tower).unwrap();
        (t.slots, t.shots) = (slots, shots);
    }

    /// The building changes owner.
    fn capture(&mut self, tower: Id, new_owner: u8, kind: usize) {
        let Some((old, at, info)) = self.tower_info(tower) else {
            return;
        };
        // resolution while the building is out of the world (no influence, no burning)
        self.territory_update(at, tower);
        self.entities.set_owner(tower, new_owner);
        self.entities.set_owner(self.mil.towers[&tower].door, new_owner);
        // footprint forced to the new owner
        let cells: Vec<Pos> = info
            .footprint
            .cells(info.hotspot)
            .map(|(dx, dy)| at.offset(dx, dy))
            .filter(|&c| self.world.inside(c))
            .collect();
        let mut changed = Vec::new();
        for c in cells {
            let i = self.world.idx(c);
            if self.world.owner[i] != new_owner {
                self.world.owner[i] = new_owner;
                changed.push(c);
            }
        }
        self.apply_owner_changes(&changed, &[]);
        if let Some(p) = self.mil_player(new_owner) {
            p.towers_captured += 1;
        }
        if let Some(p) = self.mil_player(old) {
            p.towers_lost += 1;
        }
        self.notice(old, at, Notice::Captured);
        if let Some(building) = self.named(tower) {
            self.happens(Happened::Taken { building, from: old, to: new_owner, at });
        }
        self.mil.events.push(MilEvent::Captured {
            building: tower,
            from: old,
            to: new_owner,
        });
        // pending orders of the former owner are cancelled
        for u in self.ordered_units(tower) {
            if self.entities.get(u).is_some_and(|e| e.owner == old) {
                self.free_unit(u);
            }
        }
        let t = self.mil.towers.get_mut(&tower).unwrap();
        t.wish = [0, 0];
        t.wish[kind] = 1;
        t.door_invulnerable = false;
    }

    // ------------------------------------------------------- door & guard

    /// The door was broken.
    pub fn door_killed(&mut self, tower: Id) {
        if let Some(t) = self.mil.towers.get_mut(&tower) {
            t.door = 0;
        } else {
            return;
        }
        self.next_guard(tower);
    }

    /// Put the next soldier into the door, or the building becomes empty.
    fn next_guard(&mut self, tower: Id) {
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        let t = &self.mil.towers[&tower];
        let pick = (0..t.slots.len())
            .rev()
            .find(|&i| !t.top[i] && t.slots[i] != 0)
            .or_else(|| (0..t.slots.len()).rev().find(|&i| t.slots[i] != 0));
        let Some(i) = pick else {
            self.tower_emptied(tower);
            return;
        };
        let g = t.slots[i];
        let tick = self.tick;
        let di = self.world.idx(door);
        let o = self.world.map_obj[di];
        if o != 0 && o != g {
            self.push_aside(o, door);
        }
        if self.world.map_obj[di] != 0 {
            return; // retried when the door is checked again
        }
        let t = self.mil.towers.get_mut(&tower).unwrap();
        t.slots[i] = 0;
        t.shots[i].until = 0;
        t.guard = g;
        t.guard_since = tick;
        self.world.map_obj[di] = g;
        // facing: first non-blocked neighbour counting down from 5, default 2
        let face = (0..6u8)
            .rev()
            .find(|&d| !self.world.blocked(door.step(d)))
            .unwrap_or(2);
        self.entities.get_mut(g).unwrap().pos = door;
        if let Some(s) = self.entities.settler_mut(g) {
            s.visible = true;
            s.from = door;
            s.dir = face;
            s.anim = 0;
            s.walker.stop();
        }
        if let Some(u) = self.unit_mut(g) {
            u.inside = false;
            u.guard = true;
            u.attack_until = 0;
        }
        self.sched.register(g, 1);
    }

    /// The tower guard died or left the door.
    pub fn guard_gone(&mut self, tower: Id, g: Id) {
        let Some(t) = self.mil.towers.get_mut(&tower) else {
            return;
        };
        if t.guard == g {
            t.guard = 0;
            self.next_guard(tower);
        }
    }

    /// A soldier inside died (building destroyed, spells).
    pub fn leave_slot(&mut self, tower: Id, s: Id) {
        if let Some(t) = self.mil.towers.get_mut(&tower) {
            for x in t.slots.iter_mut() {
                if *x == s {
                    *x = 0;
                }
            }
        }
    }

    /// No soldier left (step 3): the claim ends; an enemy nearby may
    /// capture the building.
    fn tower_emptied(&mut self, tower: Id) {
        let Some((owner, _, _)) = self.tower_info(tower) else {
            return;
        };
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        self.mil.towers.get_mut(&tower).unwrap().occupied = false;
        let capturer = Spiral::get()
            .up_to(3)
            .iter()
            .map(|s| door.offset(s.dx as i32, s.dy as i32))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .find(|&o| {
                o >= 7
                    && self.unit(o).is_some_and(|u| u.free())
                    && self.on_map(o)
                    && self
                        .entities
                        .get(o)
                        .is_some_and(|e| self.at_war(owner, e.owner))
                    && self
                        .entities
                        .settler(o)
                        .is_some_and(|s| slot_kind(s.stype).is_some())
            });
        match capturer {
            Some(c) => {
                self.create_door(tower, true);
                for u in self.ordered_units(tower) {
                    self.free_unit(u);
                }
                let kind = slot_kind(self.entities.settler(c).unwrap().stype).unwrap();
                let t = self.mil.towers.get_mut(&tower).unwrap();
                t.wish = [0, 0];
                t.wish[kind] = 1;
                self.order_into(c, tower);
            }
            None => self.create_door(tower, false),
        }
    }

    /// Tower guard behaviour: melee at the door (position 3).
    pub fn update_guard(&mut self, g: Id) {
        let tick = self.tick;
        let u = self.unit(g).unwrap().clone();
        let tower = u.building;
        let Some((owner, _, _)) = self.tower_info(tower) else {
            self.free_unit(g);
            if let Some(u) = self.unit_mut(g) {
                u.guard = false;
            }
            return;
        };
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        if u.attack_until != 0 {
            if tick < u.attack_until {
                self.sched.register(g, u.attack_until - tick);
                return;
            }
            let (t, tuid) = (u.attack_target, u.attack_uid);
            if let Some(u) = self.unit_mut(g) {
                u.attack_until = 0;
            }
            if let Some(s) = self.entities.settler_mut(g) {
                s.anim = 0;
            }
            if self.target_alive(t, tuid) && self.on_map(t) {
                let extra = self
                    .rules()
                    .config
                    .int("LOGIC", "TowerDoorGuardExtraDmg", 0);
                self.tower_hit(g, t, extra);
            }
            if !self.entities.get(g).is_some_and(|e| e.alive) {
                return;
            }
        }
        if let Some(t) = self.door_target(door, owner, false) {
            let stype = self.entities.settler(g).map_or(0, |s| s.stype);
            let tribe = self.entities.get(g).map_or(0, |e| e.tribe);
            let part = match stype {
                32 => "BML01_FIGHT",
                33 => "BML02_FIGHT",
                34 => "BML03_FIGHT",
                s => crate::military::fight_part(s, false),
            };
            let tp = self.entities.get(t).unwrap().pos;
            let dir = crate::grid::direction_of(tp.x - door.x, tp.y - door.y);
            let (p, f) = self.attack_frames(tribe, stype, part, dir);
            if let Some(s) = self.entities.settler_mut(g) {
                s.anim = p;
                s.anim_start = tick;
                s.dir = dir;
            }
            let tuid = self.entities.get(t).unwrap().uid;
            if let Some(u) = self.unit_mut(g) {
                u.attack_until = tick + f;
                u.attack_target = t;
                u.attack_uid = tuid;
            }
            if let Some(tw) = self.mil.towers.get_mut(&tower) {
                tw.guard_since = tick;
            }
            self.sched.register(g, f);
            return;
        }
        let since = self.mil.towers[&tower].guard_since;
        if tick >= since + 45 {
            // walk back in, a fresh door is made
            let kind = self
                .entities
                .settler(g)
                .and_then(|s| slot_kind(s.stype))
                .unwrap_or(0);
            let t = self.mil.towers.get_mut(&tower).unwrap();
            let slot = (0..t.slots.len())
                .find(|&i| t.top[i] == (kind == 1) && t.slots[i] == 0)
                .or_else(|| (0..t.slots.len()).find(|&i| t.slots[i] == 0));
            t.guard = 0;
            let di = self.world.idx(door);
            if self.world.map_obj[di] == g {
                self.world.map_obj[di] = 0;
            }
            match slot {
                Some(i) => {
                    self.mil.towers.get_mut(&tower).unwrap().slots[i] = g;
                    if let Some(s) = self.entities.settler_mut(g) {
                        s.visible = false;
                        s.anim = 0;
                    }
                    if let Some(u) = self.unit_mut(g) {
                        u.guard = false;
                        u.inside = true;
                    }
                    self.create_door(tower, false);
                    self.reseat(tower);
                }
                None => {
                    self.world.map_obj[di] = g;
                    self.step_out(g, tower);
                    self.create_door(tower, false);
                }
            }
            return;
        }
        let d = 4u32.saturating_sub(self.rng.next() & 3).max(1);
        self.sched.register(g, d);
    }

    /// An enemy standing on one of the six cells around the door.
    fn door_target(&self, door: Pos, owner: u8, ranged: bool) -> Option<Id> {
        (0..6u8).map(|d| door.step(d)).find_map(|c| {
            if !self.world.inside(c) {
                return None;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            if o < 7 || !self.on_map(o) {
                return None;
            }
            let e = self.entities.get(o)?;
            // (a guest's game has this tower as well and shoots from there)
            if !self.at_war(owner, e.owner) || self.is_guest_soldier(o) {
                return None;
            }
            let (w, f) = self.target_props(o)?;
            let need = if ranged {
                tf::RANGED
            } else {
                tf::MELEE | tf::RANGED
            };
            (w != 0 && f & need != 0).then_some(o)
        })
    }

    /// Damage of a tower soldier: `(Defence·(damage + extra) + 127) >> 8`.
    fn tower_hit(&mut self, soldier: Id, target: Id, extra: i32) {
        let Some(e) = self.entities.get(soldier) else {
            return;
        };
        let (owner, tribe) = (e.owner, e.tribe);
        let stype = self.entities.settler(soldier).map_or(0, |s| s.stype);
        let d = (self.defence(owner) * (self.base_damage(tribe, stype) + extra) + 127) >> 8;
        self.notice_for(target, Notice::Attacked);
        self.decrease(target, d, owner);
    }

    /// Bowmen on the battlement and above the door. While one shoots, he turns to the target
    /// and moves (`Settler::anim`); who throws a stone keeps looking where his place looks.
    fn tower_shots(&mut self, id: Id) {
        let tick = self.tick;
        let Some((owner, at, info)) = self.tower_info(id) else {
            return;
        };
        let n = self.mil.towers[&id].slots.len();
        for i in 0..n {
            let t = &self.mil.towers[&id];
            let s = t.slots[i];
            if !t.top[i] || s == 0 {
                continue;
            }
            let mut sh = t.shots[i];
            if sh.until != 0 {
                if tick < sh.until {
                    continue;
                }
                if self.target_alive(sh.target, sh.target_uid)
                    && self.on_map(sh.target)
                    && self
                        .target_props(sh.target)
                        .is_some_and(|p| p.1 & tf::RANGED != 0)
                {
                    let key = if sh.stone {
                        "TowerStoneThrowerExtraDmg"
                    } else {
                        "TowerBowmanExtraDmg"
                    };
                    let extra = self
                        .rules()
                        .config
                        .int("LOGIC", key, if sh.stone { 2 } else { 1 });
                    self.tower_hit(s, sh.target, extra);
                }
                sh.until = 0;
                sh.next = tick;
                if let Some(s) = self.entities.settler_mut(s) {
                    s.anim = 0;
                }
            }
            if tick >= sh.next {
                let above = i == self.mil.towers[&id].above_door;
                let door = self.door_pos(id).unwrap_or(at);
                let mut target = None;
                let mut stone = false;
                if above {
                    if let Some(t) = self.door_target(door, owner, true) {
                        target = Some(t);
                        stone = true;
                    }
                }
                if target.is_none() {
                    target = self.tower_bow_target(at, owner);
                }
                match target {
                    Some(t) => {
                        let stype = self.entities.settler(s).map_or(32, |s| s.stype);
                        let tribe = self.entities.get(s).map_or(0, |e| e.tribe);
                        let lvl = crate::military::level(stype).clamp(1, 3);
                        let part = if stone {
                            format!("BML0{lvl}_THROW_STONE")
                        } else {
                            format!("BML0{lvl}_SHOOT")
                        };
                        let tp = self.entities.get(t).unwrap().pos;
                        let spot = info.soldiers.get(i);
                        let dir = match spot {
                            Some(spot) if stone => spot.direction.rem_euclid(6) as u8,
                            _ => crate::grid::direction_of(tp.x - at.x, tp.y - at.y),
                        };
                        let (part, f) = self.attack_frames(tribe, stype, &part, dir);
                        if let Some(s) = self.entities.settler_mut(s) {
                            s.anim = part;
                            s.anim_start = tick;
                            s.dir = dir;
                        }
                        sh.until = tick + f;
                        sh.next = sh.until;
                        sh.target = t;
                        sh.target_uid = self.entities.get(t).unwrap().uid;
                        sh.stone = stone;
                        self.mil.events.push(MilEvent::Missile {
                            from: at,
                            to: tp,
                            start: tick + 15,
                            kind: if stone { 0 } else { wt::BOW },
                            missile: if stone {
                                crate::military::missile::TOWER_STONE
                            } else {
                                crate::military::missile::ARROW
                            },
                            lift: spot.map_or((0, 0), |s| s.offset),
                        });
                    }
                    None => {
                        sh.next = tick + 31 - (self.rng.next() & 3);
                    }
                }
            }
            self.mil.towers.get_mut(&id).unwrap().shots[i] = sh;
        }
    }

    /// First enemy in spiral order within range (20 cells) standing on own or
    /// neutral land.
    fn tower_bow_target(&self, at: Pos, owner: u8) -> Option<Id> {
        if !self.enemy_near(at, owner) {
            return None;
        }
        let range = self.numbers().tower_range;
        // the nearest enemy manakopter first
        if let Some(k) = self.kopter_near(at, owner, range) {
            return Some(k);
        }
        let me = self.alliance(owner);
        Spiral::get().up_to(range as usize).iter().find_map(|s| {
            let (dx, dy) = (s.dx as i32, s.dy as i32);
            if crate::grid::hex_dist(dx, dy) > range {
                return None;
            }
            let c = at.offset(dx, dy);
            if !self.world.inside(c) {
                return None;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            if o < 7 || !self.on_map(o) {
                return None;
            }
            let e = self.entities.get(o)?;
            // (a guest's game has this tower as well and shoots from there)
            if !self.at_war(owner, e.owner) || self.is_guest_soldier(o) {
                return None;
            }
            let (w, f) = self.target_props(o)?;
            let land = self.world.owner_at(c);
            (w != 0
                && f & tf::RANGED != 0
                && f & tf::INVISIBLE == 0
                && (land == 0 || self.alliance(land) == me))
                .then_some(o)
        })
    }

    // ------------------------------------------------------- lifecycle

    /// Start resources: a soldier created and entered at once.
    pub fn add_soldier_to_start_tower(&mut self, tower: Id, stype: u16) {
        self.add_soldier_inside(tower, stype, false);
    }

    pub(crate) fn add_soldier_inside(&mut self, tower: Id, stype: u16, of_map: bool) {
        let Some((owner, _, _)) = self.tower_info(tower) else {
            return;
        };
        let Some(door) = self.door_pos(tower) else {
            return;
        };
        let Some(kind) = slot_kind(stype) else {
            return;
        };
        let Some(p) = self.free_cell_near(door) else {
            return;
        };
        let tribe = self.tribe_of(owner);
        let mut s = Settler::new(stype);
        s.from = p;
        let Some(id) = self.entities.create(owner, tribe, p, Kind::Settler(s)) else {
            return;
        };
        let i = self.world.idx(p);
        self.world.map_obj[i] = id;
        self.make_unit(id);
        let t = self.mil.towers.get_mut(&tower).unwrap();
        t.wish[kind] = t.wish[kind].saturating_add(1);
        if let Some(u) = self.unit_mut(id) {
            u.building = tower;
        }
        self.enter(id, tower, of_map);
    }

    /// Destroy a military building (0 hp, burnt).
    pub fn destroy_military(&mut self, id: Id, kill_inside: bool) {
        self.raze_military(id, kill_inside, false);
    }

    /// Its owner pulls it down: everybody steps out, and as with every other house half of the
    /// material lies there.
    pub(crate) fn pull_down_military(&mut self, id: Id) {
        self.raze_military(id, false, true);
    }

    fn raze_military(&mut self, id: Id, kill_inside: bool, by_player: bool) {
        let at = self.entities.get(id).map(|e| e.pos);
        if kill_inside {
            self.notice_for(id, Notice::Destroyed);
        }
        let t = self.mil.towers.get(&id).cloned();
        if let Some(t) = &t {
            let people: Vec<Id> = t
                .slots
                .iter()
                .copied()
                .chain(std::iter::once(t.guard))
                .filter(|&s| s != 0)
                .collect();
            for s in people {
                if kill_inside {
                    self.remove_from_map(s);
                } else {
                    let di = self.door_pos(id).map(|d| self.world.idx(d));
                    if let Some(di) = di {
                        if self.world.map_obj[di] == s {
                            self.world.map_obj[di] = 0;
                        }
                    }
                    self.step_out(s, id);
                }
            }
            self.remove_door(id);
            for u in self.ordered_units(id) {
                self.free_unit(u);
            }
        }
        let was_occupied = t.as_ref().is_some_and(|t| t.occupied);
        self.mil.towers.remove(&id);
        self.demolish(id, by_player);
        if was_occupied {
            if let Some(at) = at {
                self.territory_update(at, 0);
            }
        }
    }

    /// Whether this finished tower has enemies about: it cannot be pulled down then.
    pub fn besieged(&self, id: Id) -> bool {
        self.finished_tower(id).is_some_and(|(at, owner)| self.enemy_fighter_within(at, owner, 10))
    }

    /// Whether this is the last tower its owner has soldiers in.
    pub fn last_tower(&self, id: Id) -> bool {
        self.mil.towers.get(&id).is_some_and(|t| t.occupied)
            && self.finished_tower(id).is_some_and(|(_, owner)| self.occupied_towers(owner) == 1)
    }

    /// Whether a player has no tower with soldiers left when all of these buildings of theirs are pulled down
    /// together. (Those with enemies about stay.)
    pub fn last_towers(&self, ids: &[Id]) -> bool {
        let goes = |id: &&Id| self.mil.towers.get(*id).is_some_and(|t| t.occupied) && !self.besieged(**id);
        let owners: Vec<u8> = ids.iter().filter(goes).filter_map(|id| Some(self.finished_tower(*id)?.1)).collect();
        owners.first().is_some_and(|owner| owners.len() >= self.occupied_towers(*owner))
    }

    fn finished_tower(&self, id: Id) -> Option<(Pos, u8)> {
        let e = self.entities.get(id).filter(|e| e.alive)?;
        self.entities.building(id).filter(|b| bt::is_tower(b.btype) && b.site.is_none())?;
        Some((e.pos, e.owner))
    }

    /// Player demolishes a building (game command;for military ones).
    pub fn demolish_cmd(&mut self, id: Id) {
        if self.entities.get(id).is_none_or(|e| !e.alive) {
            return;
        }
        let Some(b) = self.entities.building(id) else {
            return;
        };
        // (whoever loses the temple has lost: nobody does that by a click)
        if b.btype == crate::dark::bt::DARK_TEMPLE && self.entities.get(id).is_some_and(|e| self.dark_full(e.owner)) {
            return;
        }
        if bt::is_tower(b.btype) && b.site.is_none() {
            if !self.besieged(id) {
                self.pull_down_military(id);
            }
            return;
        }
        self.mil.barracks.remove(&id);
        self.recruits_give_up(id);
        self.demolish(id, true);
    }

    /// Player commands of the building menu.
    pub fn tower_command(&mut self, id: Id, op: crate::military::TowerOp) {
        use crate::military::TowerOp;
        if !self.ensure_tower(id) {
            return;
        }
        let (inside, ordered) = self.tower_counts(id);
        let caps = {
            let t = &self.mil.towers[&id];
            [
                t.top.iter().filter(|&&x| !x).count() as u8,
                t.top.iter().filter(|&&x| x).count() as u8,
            ]
        };
        let t = self.mil.towers.get_mut(&id).unwrap();
        match op {
            TowerOp::More { kind } => {
                let k = (kind as usize).min(1);
                t.wish[k] = (t.wish[k] + 1).min(caps[k]);
            }
            TowerOp::Less { kind } => {
                let k = (kind as usize).min(1);
                let o = 1 - k;
                if t.wish[k] > 1 || (t.wish[k] == 1 && t.wish[o] > 0 && inside[o] > 0) {
                    t.wish[k] -= 1;
                }
            }
            TowerOp::Fill => t.wish = caps,
            TowerOp::ReleaseAllButOne => {
                let units = self.ordered_units(id);
                for u in units {
                    self.free_unit(u);
                }
                let t = self.mil.towers.get_mut(&id).unwrap();
                t.wish = if inside[0] > 0 || (inside[1] == 0 && ordered[0] > 0) {
                    [1, 0]
                } else if inside[1] > 0 || ordered[1] > 0 {
                    [0, 1]
                } else {
                    [1, 0]
                };
            }
        }
        self.sched.register(id, 1);
    }

    /// Lookout towers ring the bell when enemies come near.
    pub fn lookout_alarms(&mut self) {
        let towers: Vec<(Id, u32, u8, Pos)> = self
            .entities
            .iter()
            .filter(|e| {
                e.alive
                    && matches!(&e.kind, Kind::Building(b)
                        if b.btype == bt::LOOKOUT && b.site.is_none() && b.worker_inside)
            })
            .map(|e| (e.id, e.uid, e.owner, e.pos))
            .collect();
        for (id, uid, owner, at) in towers {
            let n = self.numbers();
            let near = if n.alarm_all != 0 {
                self.enemy_force_within(at, owner, n.alarm_radius)
            } else {
                self.enemy_fighter_within(at, owner, n.alarm_radius)
                    || self.tweaks.small_repairs && self.enemy_machine_within(at, owner, n.alarm_radius)
            };
            let on = self
                .mil
                .lookouts
                .get(&id)
                .is_some_and(|l| l.0 == uid && l.1);
            if near && !on {
                self.notice(owner, at, Notice::Alarm);
                self.stirs.push((id, wusel_formats::gamedata::trigger::LOOKOUT));
            }
            self.mil.lookouts.insert(id, (uid, near));
        }
    }

    /// Soldiers inside a building (for the UI).
    pub fn tower_soldiers(&self, id: Id) -> Vec<Id> {
        self.mil
            .towers
            .get(&id)
            .map(|t| t.slots.iter().copied().filter(|&s| s != 0).collect())
            .unwrap_or_default()
    }

    /// Class of a unit (for the UI).
    pub fn unit_class(&self, id: Id) -> Option<crate::military::Class> {
        self.entities.settler(id).and_then(|s| class_of(s.stype))
    }
}
