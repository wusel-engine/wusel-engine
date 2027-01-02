//! The manakopter: the Dark Tribe's flying transport. An entity of pseudo
//! settler type 70 that is not on the cell map (it flies), with
//! `DTManakopterHitpoints` health and armour `DTManakopterArmor`; healed to
//! full when landed on dark land. Only bowmen (and tower bowmen) can shoot
//! it, and they prefer it.

use super::{DARK_GARDENER, DarkEvent, Kopter, MANAKOPTER, SLAVE, Task};
use crate::entity::{Activity, Id, Kind, Settler};
use crate::ferry::Ride;
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::military::Mode;
use crate::orders::mv;

/// Units board when they stand this close to the landed manakopter.
const BOARD_DIST: i32 = 2;
/// Slaves do not walk there; they get in from so far away.
const SLAVE_DIST: i32 = 6;
/// Somebody who found others in his way on the last steps stands no further away than this.
const CROWD: i32 = 9;

impl Game {
    pub fn kopter_armor(&self) -> i32 {
        self.ai_cfg("DTManakopterArmor", 10).max(0)
    }

    pub fn kopter_max_hp(&self) -> i32 {
        self.ai_cfg("DTManakopterHitpoints", 250).max(1)
    }

    /// Create a manakopter for `owner` at `at` (landed).
    pub fn create_kopter(&mut self, owner: u8, at: Pos, hall: Id) -> Option<Id> {
        if !self.world.inside(at) || owner == 0 {
            return None;
        }
        let tribe = self.tribe_of(owner);
        let mut s = Settler::new(MANAKOPTER);
        s.from = at;
        s.activity = Activity::Dark;
        let id = self.entities.create(owner, tribe, at, Kind::Settler(s))?;
        let hp = self.kopter_max_hp();
        let e = self.entities.get_mut(id)?;
        e.health = hp;
        let uid = e.uid;
        self.dark.kopters.insert(
            id,
            Kopter {
                uid,
                hall,
                passengers: Vec::new(),
                boarding: Vec::new(),
                dest: None,
                landed: true,
                unload: false,
            },
        );
        self.sched.register(id, 1);
        Some(id)
    }

    pub(super) fn kopter_rec(&self, id: Id) -> Option<&Kopter> {
        let uid = self.entities.get(id).filter(|e| e.alive)?.uid;
        self.dark.kopters.get(&id).filter(|k| k.uid == uid)
    }

    /// Nearest enemy manakopter of `owner` within `max` cells of `pos`.
    pub fn kopter_near(&self, pos: Pos, owner: u8, max: i32) -> Option<Id> {
        if self.dark.kopters.is_empty() {
            return None;
        }
        self.dark
            .kopters
            .iter()
            .filter_map(|(&id, k)| {
                let e = self.entities.get(id)?;
                (e.alive && e.uid == k.uid && self.at_war(owner, e.owner))
                    .then(|| (e.pos.dist(pos), id))
            })
            .filter(|&(d, _)| d <= max)
            .min()
            .map(|(_, id)| id)
    }

    pub fn kopter_fly(&mut self, id: Id, to: Pos) {
        if !self.world.inside(to) || self.kopter_rec(id).is_none() {
            return;
        }
        let all_get_in = self.tweaks.seats_count;
        let k = self.dark.kopters.get_mut(&id).unwrap();
        k.dest = Some(to);
        if all_get_in {
            // (it does not fetch somebody later who has been sent elsewhere meanwhile)
            k.boarding.clear();
        }
        self.heed(id);
    }

    /// Somebody who was sent to a manakopter at `kpos` still comes: nobody has sent him somewhere else. He may
    /// stand a little way off without an order, because others were in his way.
    fn comes_to_kopter(&self, kpos: Pos, id: Id) -> bool {
        let Some(u) = self.unit(id).filter(|u| u.free()) else {
            return false;
        };
        if let Some(d) = u.dest {
            return d.dist(kpos) <= BOARD_DIST;
        }
        let at = self.entity_pos(id);
        let land = |c: Pos| if self.world.inside(c) { self.tiling().sector(&self.world, c) } else { 0 };
        let gets_there = || {
            let mut door = Spiral::get().up_to(BOARD_DIST as usize).iter().map(|s| land(kpos.offset(s.dx as i32, s.dy as i32)));
            land(at) != 0 && door.any(|l| l == land(at))
        };
        u.mode == Mode::Idle && (at.dist(kpos) <= BOARD_DIST || at.dist(kpos) <= CROWD && gets_there())
    }

    /// A unit walks to a manakopter; with `Tweaks::seats_count` also if an own tower stands beside it.
    fn walk_to_kopter(&mut self, player: u8, id: Id, kpos: Pos) {
        self.send_units(player, &[id], kpos, mv::FORCED, !self.tweaks.seats_count);
    }

    /// Who of `player`'s `ids` gets into a manakopter or sets out for it: whoever is on the way to
    /// it already, then the nearest, as many as there are seats nobody else is on the way to.
    pub(crate) fn kopter_ride(&self, player: u8, kopter: Id, ids: &[Id]) -> Option<Ride> {
        let kpos = self.entities.get(kopter).filter(|e| e.owner == player)?.pos;
        let k = self.kopter_rec(kopter)?;
        let full = self.dark_full(player);
        // (who got another order since does not come any more)
        let comes = |id: Id| k.boarding.iter().any(|&(b, uid)| b == id && self.target_alive(b, uid)) && self.comes_to_kopter(kpos, id);
        let still = |&&(b, uid): &&(Id, u32)| if full { self.kopter_expects(kopter, b, uid) } else { comes(b) };
        let coming: Vec<Id> = k.boarding.iter().filter(still).map(|b| b.0).collect();
        let others = coming.iter().filter(|b| !ids.contains(b)).count();
        let seats = self.numbers().kopter_load;
        let free = (seats - k.passengers.len() as i32 - others as i32).max(0);
        let may = |id: Id, pos: Pos| {
            if full {
                return self.may_ride(id);
            }
            let stype = self.entities.settler(id).map_or(0, |s| s.stype);
            let at_once = k.landed && pos.dist(kpos) <= if stype == SLAVE { SLAVE_DIST } else { BOARD_DIST };
            stype != MANAKOPTER && self.on_map(id) && (at_once || self.unit(id).is_some_and(|u| u.free()))
        };
        let mut who: Vec<(bool, i32, Id)> = (ids.iter())
            .filter_map(|&id| Some((id, self.entities.get(id).filter(|e| e.alive && e.owner == player)?.pos)))
            .filter(|&(id, pos)| may(id, pos))
            .map(|(id, pos)| (!coming.contains(&id), pos.dist(kpos), id))
            .collect();
        who.sort_unstable();
        who.dedup();
        who.truncate(free as usize);
        Some(Ride { seats, free, who: who.into_iter().map(|w| w.2).collect() })
    }

    /// Order units (and slaves) into a manakopter: those close enough board
    /// at once, units further away walk there first. With `Tweaks::seats_count` only as many as it
    /// has room for.
    pub fn kopter_board(&mut self, player: u8, kopter: Id, ids: &[Id]) {
        let Some(kpos) = self
            .entities
            .get(kopter)
            .filter(|e| e.owner == player)
            .map(|e| e.pos)
        else {
            return;
        };
        if self.kopter_rec(kopter).is_none() {
            return;
        }
        let ride = if self.tweaks.seats_count { self.kopter_ride(player, kopter, ids) } else { None };
        for id in ride.map_or_else(|| ids.to_vec(), |r| r.who) {
            let Some(e) = self
                .entities
                .get(id)
                .filter(|e| e.alive && e.owner == player)
            else {
                continue;
            };
            let (pos, uid) = (e.pos, e.uid);
            let stype = self.entities.settler(id).map_or(0, |s| s.stype);
            if stype == MANAKOPTER || !self.on_map(id) {
                continue;
            }
            let landed = self.kopter_rec(kopter).is_some_and(|k| k.landed);
            if landed && pos.dist(kpos) <= BOARD_DIST {
                self.kopter_enter(kopter, id);
            } else if self.unit(id).is_some_and(|u| u.free()) {
                self.walk_to_kopter(player, id, kpos);
                let k = self.dark.kopters.get_mut(&kopter).unwrap();
                if !k.boarding.iter().any(|b| b.0 == id) {
                    k.boarding.push((id, uid));
                }
            } else if stype == SLAVE && landed && pos.dist(kpos) <= SLAVE_DIST {
                self.kopter_enter(kopter, id);
            }
        }
    }

    /// A unit / slave enters the manakopter (leaves the map).
    pub(super) fn kopter_enter(&mut self, kopter: Id, id: Id) {
        // (our choice; the AI loads a shaman group of 3 plus an escort cut to
        // `DTMaxSoldiersPerTaskForce`, HE 16)
        let load = self.numbers().kopter_load as usize;
        if self
            .kopter_rec(kopter)
            .is_none_or(|k| k.passengers.len() >= load)
        {
            return;
        }
        let Some(pos) = self.entities.get(id).map(|e| e.pos) else {
            return;
        };
        let i = self.world.idx(pos);
        if self.world.map_obj[i] == id {
            self.world.map_obj[i] = 0;
        }
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        // (the gardeners of the campaigns and of the matches before go on as they always did)
        let full = self.entities.get(kopter).is_some_and(|e| self.dark_full(e.owner));
        if stype == SLAVE || full && stype == DARK_GARDENER {
            // parked: a record with task `Inside` (not updated until unloaded)
            if let Some(r) = self.dark.workers.get_mut(&id) {
                if r.reserved {
                    let t = r.target;
                    r.reserved = false;
                    self.release_cell(t);
                }
            }
            if let Some(r) = self.dark.workers.get_mut(&id) {
                r.task = Task::Inside;
                r.building = kopter;
                r.stay = false;
            }
        }
        if let Some(s) = self.entities.settler_mut(id) {
            s.visible = false;
            s.walker.stop();
            s.anim = 0;
            s.displacement = 0;
        }
        if let Some(u) = self.unit_mut(id) {
            u.inside = true;
            u.building = 0;
            u.mode = crate::military::Mode::Idle;
            u.dest = None;
            u.queue.clear();
            u.patrol = None;
            u.target = 0;
            u.chasing = false;
        }
        self.leave_groups(id);
        self.sched.unregister(id);
        let k = self.dark.kopters.get_mut(&kopter).unwrap();
        k.passengers.push(id);
        k.boarding.retain(|b| b.0 != id);
    }

    /// A landed manakopter sets its passengers down around itself.
    pub fn kopter_unload(&mut self, id: Id) {
        let Some(k) = self.kopter_rec(id) else {
            return;
        };
        if !k.landed {
            return;
        }
        let passengers = std::mem::take(&mut self.dark.kopters.get_mut(&id).unwrap().passengers);
        let keep = self.kopter_set_down(id, passengers);
        self.dark.kopters.get_mut(&id).unwrap().passengers = keep;
    }

    /// Lets these passengers out around a manakopter; gives back who finds no room.
    pub(super) fn kopter_set_down(&mut self, id: Id, passengers: Vec<Id>) -> Vec<Id> {
        let (at, owner) = self.entities.get(id).map(|e| (e.pos, e.owner)).unwrap();
        let full = self.dark_full(owner);
        let mut keep = Vec::new();
        for p in passengers {
            let Some(e) = self.entities.get(p).filter(|e| e.alive) else {
                continue;
            };
            let owner = e.owner;
            let Some(c) = Spiral::get()
                .up_to(6)
                .iter()
                .map(|s| at.offset(s.dx as i32, s.dy as i32))
                .find(|&c| self.world.inside(c) && self.world.free(c) && (!full || self.kopter_sets_on(at, c)) && !self.beyond_wall(owner, c))
            else {
                keep.push(p);
                continue;
            };
            let i = self.world.idx(c);
            self.world.map_obj[i] = p;
            let tick = self.tick;
            let uid;
            {
                let e = self.entities.get_mut(p).unwrap();
                e.pos = c;
                uid = e.uid;
                if let Kind::Settler(s) = &mut e.kind {
                    s.visible = true;
                    s.from = c;
                    s.step_start = tick;
                }
            }
            if let Some(u) = self.unit_mut(p) {
                u.inside = false;
                u.next_full = tick;
            }
            if self.entities.settler(p).is_some_and(|s| s.stype == SLAVE) {
                if let Some(s) = self.entities.settler_mut(p) {
                    s.activity = Activity::Dark;
                }
                self.dark
                    .workers
                    .insert(p, super::Worker::new(uid, Task::Search));
            }
            if full && self.entities.settler(p).is_some_and(|s| s.stype == DARK_GARDENER) {
                self.dark_goes_on(p);
            }
            self.sched.register(p, 1 + self.rng.modulo(4));
        }
        keep
    }

    /// Scheduler entry of a manakopter: flight, boarding, healing.
    pub(crate) fn update_kopter(&mut self, id: Id) {
        let tick = self.tick;
        let Some(k) = self.kopter_rec(id).cloned() else {
            self.remove_from_map(id);
            return;
        };
        let (pos, owner) = self.entities.get(id).map(|e| (e.pos, e.owner)).unwrap();
        let full = self.dark_full(owner);
        if let Some(dest) = k.dest {
            if full && pos == dest {
                return self.kopter_docks(id, pos);
            }
            if pos == dest {
                let k = self.dark.kopters.get_mut(&id).unwrap();
                k.dest = None;
                k.landed = true;
                self.sched.register(id, 1);
                return;
            }
            // cell by cell straight toward the destination
            let ticks = self.numbers().kopter_step as u32;
            let d = (0..6u8)
                .min_by_key(|&d| (pos.step(d).dist(dest), d))
                .unwrap_or(0);
            let to = pos.step(d);
            if self.world.inside(to) && self.world.walled_off(pos, to) && !self.may_cross(id) {
                // the wall of peace: it lands before it
                self.dark.kopters.get_mut(&id).unwrap().dest = Some(pos);
                self.sched.register(id, 1);
                return;
            }
            if self.world.inside(to) {
                let e = self.entities.get_mut(id).unwrap();
                e.pos = to;
                if let Kind::Settler(s) = &mut e.kind {
                    s.dir = d;
                    s.from = pos;
                    s.step_start = tick;
                    s.step_ticks = ticks as u8;
                }
            } else {
                self.dark.kopters.get_mut(&id).unwrap().dest = None;
            }
            self.dark.kopters.get_mut(&id).unwrap().landed = false;
            self.sched.register(id, ticks);
            return;
        }
        // landed
        if self.is_dark(pos) {
            let max = self.kopter_max_hp();
            if let Some(e) = self.entities.get_mut(id) {
                e.health = max;
            }
        }
        if full {
            self.kopter_gathers(id);
            self.sched.register(id, 15);
            return;
        }
        let boarding: Vec<(Id, u32)> = k.boarding.clone();
        let all_get_in = self.tweaks.seats_count;
        for (b, buid) in boarding {
            let ok = self.target_alive(b, buid) && self.unit(b).is_some_and(|u| !u.inside) && (!all_get_in || self.comes_to_kopter(pos, b));
            if !ok {
                self.dark
                    .kopters
                    .get_mut(&id)
                    .unwrap()
                    .boarding
                    .retain(|x| x.0 != b);
                continue;
            }
            let (bp, owner) = self.entities.get(b).map(|e| (e.pos, e.owner)).unwrap();
            if bp.dist(pos) <= BOARD_DIST {
                self.kopter_enter(id, b);
            } else if all_get_in && self.unit(b).is_some_and(|u| u.dest.is_none()) {
                // those who stood in his way are in by now
                self.walk_to_kopter(owner, b, pos);
            }
        }
        self.sched.register(id, 15);
    }

    /// The manakopter was shot down: its passengers die with it.
    pub fn kopter_destroyed(&mut self, id: Id, killer: u8) {
        let Some((owner, pos)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else {
            return;
        };
        let passengers = self
            .dark
            .kopters
            .get(&id)
            .map(|k| k.passengers.clone())
            .unwrap_or_default();
        for p in passengers {
            if let Some(e) = self.entities.get_mut(p) {
                e.alive = false;
            }
            self.mil.units.remove(&p);
            self.dark.workers.remove(&p);
            self.sched.bury(p);
            if killer != 0 && killer != owner {
                if let Some(mp) = self.mil_player(killer) {
                    mp.kills += 1;
                }
                if let Some(mp) = self.mil_player(owner) {
                    mp.losses += 1;
                }
            }
        }
        if killer != 0 && killer != owner {
            if let Some(mp) = self.mil_player(killer) {
                mp.kills += 1;
            }
        }
        self.dark.kopters.remove(&id);
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
        }
        self.sched.bury(id);
        self.dark
            .events
            .push(DarkEvent::KopterDestroyed { at: pos });
    }

    /// Passengers of a manakopter.
    pub fn kopter_passengers(&self, id: Id) -> Vec<Id> {
        self.kopter_rec(id)
            .map(|k| k.passengers.clone())
            .unwrap_or_default()
    }
}
