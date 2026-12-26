//! Ferries: settlers and wheeled vehicles board at the shore, the ferry
//! sails, and unloads at a landing (landing zones, the scripts' ferry functions).
//! Passengers stay entities (counted by `Settlers.Amount`) but leave the
//! map while aboard.

use crate::entity::{Activity, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::military::{is_unit, warrior_type};
use crate::trade::Courier;
use crate::vehicle::{BOARD_DIST, Order, WHEELER_LOAD, is_wheeler, vt};

/// Give up a boarding walk after this many ticks.
pub(crate) const BOARD_TIMEOUT: u32 = 3000;

impl Game {
    /// Seats in use on a ferry: settlers 1, wheeled vehicles 5.
    pub fn ferry_load(&self, ferry: Id) -> u8 {
        let Some(v) = self.entities.vehicle(ferry) else {
            return 0;
        };
        v.passengers
            .iter()
            .filter(|&&(p, uid)| {
                self.entities
                    .get(p)
                    .is_some_and(|e| e.alive && e.uid == uid)
            })
            .map(|&(p, _)| {
                if self.entities.vehicle(p).is_some() {
                    WHEELER_LOAD
                } else {
                    1
                }
            })
            .sum()
    }

    fn is_ferry(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| e.alive)
            && self
                .entities
                .vehicle(id)
                .is_some_and(|v| v.vtype == vt::FERRY && v.ready() && v.aboard == 0)
    }

    /// Land cell next to the ferry where passengers wait (spiral, nearest).
    fn shore_cell(&self, ferry: Id, wheeler: bool) -> Option<Pos> {
        let fp = self.entities.get(ferry)?.pos;
        Spiral::get()
            .up_to(12)
            .iter()
            .map(|e| fp.offset(e.dx as i32, e.dy as i32))
            .find(|&c| {
                self.world.inside(c)
                    && !self.world.blocked(c)
                    && !self.is_water(c)
                    && if wheeler {
                        self.wheeler_fits(c, 0) || self.wheeler_passable(c)
                    } else {
                        true
                    }
            })
    }

    /// May settler `s` board (free unit, specialist or idle civilian)?
    pub(crate) fn may_board(&self, s: Id) -> bool {
        let Some(st) = self.entities.settler(s) else {
            return false;
        };
        if warrior_type(st.stype) == crate::military::wt::DOOR || st.home != 0 {
            return false;
        }
        if is_unit(st.stype) {
            return self.unit(s).is_some_and(|u| u.free()) && self.on_map(s);
        }
        matches!(st.activity, Activity::Idle | Activity::GoTo { .. }) && self.on_map(s)
    }

    /// `player`'s people may go aboard: it is his, or allies share them (`agreed.rs`).
    pub fn takes_aboard(&self, ferry: Id, player: u8) -> bool {
        let owner = self.entities.get(ferry).map_or(0, |e| e.owner);
        owner == player
            || (self.tweaks.agreed.allied_ferries || self.numbers().ferry_allies != 0) && owner != 0 && self.alliance(owner) == self.alliance(player)
    }

    /// `Command::BoardFerry`: the settlers walk to the shore next to the
    /// ferry and step aboard when within `BOARD_DIST`; wheeled vehicles
    /// drive there.
    pub(crate) fn board_ferry(&mut self, player: u8, ferry: Id, ids: &[Id]) {
        if !self.is_ferry(ferry) || !self.takes_aboard(ferry, player) {
            return;
        }
        let fuid = self.entities.get(ferry).unwrap().uid;
        let tick = self.tick;
        for &id in ids {
            let Some(e) = self.entities.get(id) else {
                continue;
            };
            if !e.alive || e.owner != player || id == ferry {
                continue;
            }
            if let Some(v) = self.entities.vehicle(id) {
                if !is_wheeler(v.vtype) || !v.ready() || v.aboard != 0 {
                    continue;
                }
                let Some(at) = self.shore_cell(ferry, true) else {
                    continue;
                };
                let at = self.vehicle_goal_near(v.vtype, at);
                let v = self.entities.vehicle_mut(id).unwrap();
                v.order = Order::Board {
                    ferry,
                    uid: fuid,
                    at,
                };
                v.path.clear();
                self.heed(id);
                continue;
            }
            if !self.may_board(id) {
                continue;
            }
            let Some(at) = self.shore_cell(ferry, false) else {
                continue;
            };
            let uid = e.uid;
            self.mil.units.remove(&id);
            self.veh.couriers.insert(
                id,
                Courier::Board {
                    uid,
                    ferry,
                    ferry_uid: fuid,
                    at,
                    until: tick + BOARD_TIMEOUT,
                },
            );
            self.start_activity(id, Activity::Courier);
        }
    }

    /// Every 4 ticks: boarders close enough to their ferry step aboard.
    pub(crate) fn boarding_check(&mut self) {
        let boarders: Vec<(Id, u32, Id, u32, u32)> = self
            .veh
            .couriers
            .iter()
            .filter_map(|(&id, c)| match *c {
                Courier::Board {
                    uid,
                    ferry,
                    ferry_uid,
                    until,
                    ..
                } => Some((id, uid, ferry, ferry_uid, until)),
                _ => None,
            })
            .collect();
        for (id, uid, ferry, fuid, until) in boarders {
            if !self
                .entities
                .get(id)
                .is_some_and(|e| e.alive && e.uid == uid)
            {
                self.veh.couriers.remove(&id);
                continue;
            }
            let cart = self.foundation_loading(ferry);
            if !self.vehicle_alive(ferry, fuid) || !(cart || self.is_ferry(ferry)) || self.tick > until
            {
                self.courier_released(id);
                continue;
            }
            let (sp, fp) = (
                self.entities.get(id).unwrap().pos,
                self.entities.get(ferry).unwrap().pos,
            );
            if sp.dist(fp) > BOARD_DIST {
                continue;
            }
            if !cart && self.ferry_load(ferry) + 1 > self.numbers().ferry_load as u8 {
                self.courier_released(id);
                continue;
            }
            self.put_aboard(id, ferry);
        }
    }

    /// Take a settler off the map onto the ferry.
    pub(crate) fn put_aboard(&mut self, id: Id, ferry: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (pos, uid) = (e.pos, e.uid);
        let Some(fe) = self.entities.get(ferry) else {
            return;
        };
        let (fpos, fuid) = (fe.pos, fe.uid);
        if self.world.inside(pos) {
            let i = self.world.idx(pos);
            if self.world.map_obj[i] == id {
                self.world.map_obj[i] = 0;
            }
        }
        self.mil.units.remove(&id);
        self.sched.unregister(id);
        if let Some(e) = self.entities.get_mut(id) {
            e.pos = fpos;
            if let Kind::Settler(s) = &mut e.kind {
                s.walker.stop();
                s.visible = false;
                s.activity = Activity::Courier;
                s.from = fpos;
            }
        }
        self.veh.couriers.insert(
            id,
            Courier::Aboard {
                uid,
                ferry,
                ferry_uid: fuid,
            },
        );
        if let Some(v) = self.entities.vehicle_mut(ferry) {
            v.passengers.push((id, uid));
        }
    }

    /// A wheeled vehicle that drove to the shore boards its ferry.
    pub(crate) fn try_board_wheeler(&mut self, id: Id, ferry: Id, fuid: u32) {
        if !self.vehicle_alive(ferry, fuid) || !self.is_ferry(ferry) {
            return;
        }
        let (pos, fpos) = (
            self.entities.get(id).unwrap().pos,
            self.entities.get(ferry).unwrap().pos,
        );
        if pos.dist(fpos) > BOARD_DIST + 2 || self.ferry_load(ferry) + WHEELER_LOAD > self.numbers().ferry_load as u8
        {
            return;
        }
        self.wheeler_aboard(id, ferry);
    }

    fn wheeler_aboard(&mut self, id: Id, ferry: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (pos, uid) = (e.pos, e.uid);
        let fpos = self.entities.get(ferry).unwrap().pos;
        self.lift_vehicle(id, pos, true);
        self.sched.unregister(id);
        if let Some(e) = self.entities.get_mut(id) {
            e.pos = fpos;
        }
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.aboard = ferry;
            v.order = Order::None;
            v.path.clear();
            v.path_goal = None;
            v.target = 0;
        }
        if let Some(v) = self.entities.vehicle_mut(ferry) {
            v.passengers.push((id, uid));
        }
    }

    /// `Command::UnloadFerry`: passengers go ashore on free land near the
    /// ferry (needs a landing). Returns the number unloaded.
    pub fn unload_ferry(&mut self, ferry: Id) -> usize {
        let Some(fe) = self.entities.get(ferry) else {
            return 0;
        };
        let fpos = fe.pos;
        let Some(v) = self.entities.vehicle(ferry).cloned() else {
            return 0;
        };
        if v.aboard != 0 || !self.at_landing(fpos) {
            return 0;
        }
        let sp = Spiral::get().up_to(14);
        let mut left = Vec::new();
        let mut done = 0;
        for (p, uid) in v.passengers {
            if !self
                .entities
                .get(p)
                .is_some_and(|e| e.alive && e.uid == uid)
            {
                continue;
            }
            let wheeler = self.entities.vehicle(p).is_some();
            let cell = sp
                .iter()
                .map(|e| fpos.offset(e.dx as i32, e.dy as i32))
                .find(|&c| {
                    self.world.inside(c)
                        && !self.is_water(c)
                        && if wheeler {
                            self.wheeler_fits(c, 0)
                        } else {
                            let i = self.world.idx(c);
                            self.world.free(c)
                                && self.world.flags[i] & crate::world::flag::BUILDING == 0
                        }
                });
            let Some(c) = cell else {
                left.push((p, uid));
                continue;
            };
            if wheeler {
                if let Some(e) = self.entities.get_mut(p) {
                    e.pos = c;
                }
                self.place_vehicle(p, c, true);
                let tick = self.tick;
                if let Some(w) = self.entities.vehicle_mut(p) {
                    w.aboard = 0;
                    w.from = c;
                    w.step_start = tick;
                }
                self.sched.register(p, 1);
            } else if !self.put_ashore(p, c) {
                continue;
            }
            done += 1;
        }
        if let Some(v) = self.entities.vehicle_mut(ferry) {
            v.passengers = left;
        }
        done
    }

    /// A settler aboard a ferry or foundation cart steps onto free cell `c`.
    pub(crate) fn put_ashore(&mut self, p: Id, c: Pos) -> bool {
        if self.entities.settler(p).is_none() {
            return false;
        }
        self.veh.couriers.remove(&p);
        let i = self.world.idx(c);
        self.world.map_obj[i] = p;
        let tick = self.tick;
        let stype = {
            let e = self.entities.get_mut(p).unwrap();
            e.pos = c;
            let Kind::Settler(s) = &mut e.kind else {
                return false;
            };
            s.visible = true;
            s.from = c;
            s.step_start = tick;
            s.walker.stop();
            s.activity = Activity::Idle;
            s.idle_since = tick;
            s.stype
        };
        if is_unit(stype) {
            self.make_unit(p);
        } else {
            self.sched.register(p, 1);
        }
        true
    }

    /// Script `Settlers.AddSettlersToFerry`: new settlers of the ferry's
    /// owner aboard while seats are free.
    pub fn add_settlers_to_ferry(&mut self, ferry: Id, stype: u16, n: i32) -> usize {
        if !self.is_ferry(ferry)
            || !(1..=66).contains(&stype)
            || crate::military::DOOR_TYPE == stype
        {
            return 0;
        }
        let (owner, fpos) = {
            let e = self.entities.get(ferry).unwrap();
            (e.owner, e.pos)
        };
        let tribe = self.tribe_of(owner);
        let mut added = 0;
        for _ in 0..n.max(1) {
            if self.ferry_load(ferry) + 1 > self.numbers().ferry_load as u8 {
                break;
            }
            let mut s = crate::entity::Settler::new(stype);
            s.from = fpos;
            s.visible = false;
            s.activity = Activity::Courier;
            let Some(id) = self.entities.create(owner, tribe, fpos, Kind::Settler(s)) else {
                break;
            };
            if is_unit(stype) {
                let hp = self.full_hp(owner, tribe, stype);
                self.entities.get_mut(id).unwrap().health = hp;
            }
            let uid = self.entities.get(id).unwrap().uid;
            self.veh.couriers.insert(
                id,
                Courier::Aboard {
                    uid,
                    ferry,
                    ferry_uid: self.entities.get(ferry).unwrap().uid,
                },
            );
            self.entities
                .vehicle_mut(ferry)
                .unwrap()
                .passengers
                .push((id, uid));
            added += 1;
        }
        added
    }

    /// Script `Vehicles.AddWheelerToFerry`: a new war machine or cart aboard.
    pub fn add_wheeler_to_ferry(&mut self, ferry: Id, vtype: u8) -> Option<Id> {
        if !self.is_ferry(ferry) || !is_wheeler(vtype) {
            return None;
        }
        if self.ferry_load(ferry) + WHEELER_LOAD > self.numbers().ferry_load as u8 {
            return None;
        }
        let (owner, fpos) = {
            let e = self.entities.get(ferry).unwrap();
            (e.owner, e.pos)
        };
        let tribe = self.tribe_of(owner);
        let mut v = crate::vehicle::Vehicle::new(vtype);
        v.aboard = ferry;
        v.from = fpos;
        let id = self.entities.create(owner, tribe, fpos, Kind::Vehicle(v))?;
        let hp = self.vehicle_max_hp(tribe, vtype);
        let e = self.entities.get_mut(id)?;
        e.health = hp;
        let uid = e.uid;
        self.veh.ids.insert(id, uid);
        self.entities
            .vehicle_mut(ferry)
            .unwrap()
            .passengers
            .push((id, uid));
        Some(id)
    }

    /// `Vehicles.GetFerryCargoInArea`: over p's ferries within `r`:
    /// [passengers (settlers), soldiers level 1, 2, 3, squad leaders,
    /// carts].
    pub fn ferry_cargo_in_area(&self, player: u8, at: Pos, r: i32) -> [i32; 6] {
        let mut out = [0; 6];
        for id in self.vehicles_of(player) {
            let e = self.entities.get(id).unwrap();
            let v = self.entities.vehicle(id).unwrap();
            if v.vtype != vt::FERRY || v.aboard != 0 || e.pos.dist(at) > r {
                continue;
            }
            for &(p, uid) in &v.passengers {
                let Some(pe) = self.entities.get(p).filter(|x| x.alive && x.uid == uid) else {
                    continue;
                };
                match &pe.kind {
                    Kind::Settler(s) => {
                        out[0] += 1;
                        let w = warrior_type(s.stype);
                        if w == crate::military::wt::LEADER {
                            out[4] += 1;
                        } else if (2..=4).contains(&w) {
                            let l = crate::military::level(s.stype).clamp(1, 3) as usize;
                            out[l] += 1;
                        }
                    }
                    Kind::Vehicle(w) if w.vtype == vt::CART => out[5] += 1,
                    _ => {}
                }
            }
        }
        out
    }

    /// Settlers of `stype` aboard a player's ferries (counted as settlers).
    pub fn passengers_of(&self, player: u8, stype: u16) -> usize {
        self.veh
            .couriers
            .iter()
            .filter(|&(&id, c)| {
                matches!(c, Courier::Aboard { .. })
                    && self
                        .entities
                        .get(id)
                        .is_some_and(|e| e.alive && e.owner == player)
                    && self.entities.settler(id).is_some_and(|s| s.stype == stype)
            })
            .count()
    }
}
