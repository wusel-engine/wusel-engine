//! Ferries: settlers and wheeled vehicles board at the shore, the ferry
//! sails, and unloads at a landing (landing zones, the scripts' ferry functions).
//! Passengers stay entities (counted by `Settlers.Amount`) but leave the
//! map while aboard.

use crate::entity::{Activity, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::military::{is_unit, warrior_type};
use crate::trade::Courier;
use crate::vehicle::{BOARD_DIST, LANDING_RING, Order, WHEELER_LOAD, is_wheeler, vt};
use std::collections::BTreeSet;

/// Give up a boarding walk after this many ticks.
pub(crate) const BOARD_TIMEOUT: u32 = 3000;
/// A ferry under way has its passengers wait on land that is at most this far away; whoever still
/// waits when it is further away than that is free again.
pub(crate) const SHORE_DIST: i32 = 12;
/// A place on the water, on a house or on a rock means the land so near to it.
const MEANT: usize = 20;
/// So far from a place a ferry lands those who are to go there.
const INLAND: usize = 60;
/// A ferry that found its place at the shore taken lies so much further away from the land.
const BESIDE: usize = 2;

/// Who would get into a ferry or manakopter now ([`Game::ride`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ride {
    /// Seats in all, and those nobody has and nobody else is on the way to. A wheeled vehicle needs
    /// [`WHEELER_LOAD`] of them.
    pub seats: i32,
    pub free: i32,
    /// Who of those asked about comes along: whoever is on the way already, then the nearest.
    pub who: Vec<Id>,
}

/// Somebody who goes to a ferry.
struct Boarder {
    id: Id,
    /// The cell at the shore where he waits for it.
    at: Pos,
    wheeler: bool,
    /// The ferry rests too far away from there for him to get in.
    far: bool,
}

fn drives_to(order: &Order, ferry: Id, uid: u32) -> bool {
    matches!(order, Order::Board { ferry: f, uid: u, .. } if (*f, *u) == (ferry, uid))
}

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

    /// Seats on a ferry that nobody has, and nobody is on the way to.
    fn ferry_seats(&self, ferry: Id, uid: u32) -> i32 {
        let walking = self.veh.couriers.values().filter(|c| matches!(c, Courier::Board { ferry: f, ferry_uid, .. } if (*f, *ferry_uid) == (ferry, uid)));
        let driving = self.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Vehicle(v) if drives_to(&v.order, ferry, uid)));
        let coming = walking.count() + driving.count() * usize::from(WHEELER_LOAD);
        self.numbers().ferry_load - i32::from(self.ferry_load(ferry)) - coming as i32
    }

    fn is_ferry(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| e.alive)
            && self
                .entities
                .vehicle(id)
                .is_some_and(|v| v.vtype == vt::FERRY && v.ready() && v.aboard == 0)
    }

    /// Land cell next to the ferry where passenger `who` waits (spiral, nearest): settlers go where
    /// they can walk to.
    fn shore_cell(&self, ferry: Id, who: Id, wheeler: bool) -> Option<Pos> {
        let fp = self.entities.get(ferry)?.pos;
        let land = |c: Pos| self.tiling.as_ref().map_or(0, |t| t.sector(&self.world, c));
        let home = land(self.entities.get(who)?.pos);
        Spiral::get()
            .up_to(SHORE_DIST as usize)
            .iter()
            .map(|e| fp.offset(e.dx as i32, e.dy as i32))
            .find(|&c| {
                self.world.inside(c)
                    && !self.world.blocked(c)
                    && !self.is_water(c)
                    && if wheeler {
                        self.wheeler_fits(c, 0) || self.wheeler_passable(c)
                    } else {
                        land(c) == home
                    }
            })
    }

    /// The ferry stays where it is.
    fn at_rest(&self, ferry: Id) -> bool {
        self.entities.vehicle(ferry).is_some_and(|v| matches!(v.order, Order::None))
    }

    /// Somebody waits as near to `at` as he gets, because others stand there.
    fn waits_at(&self, id: Id, pos: Pos, at: Pos) -> bool {
        let there = self.world.map_obj[self.world.idx(at)];
        there != 0 && there != id && pos.dist(at) <= 3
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

    /// Who of `player`'s `ids` goes aboard a ferry now: the nearest first, as many as there are seats.
    fn boarders(&self, player: u8, ferry: Id, ids: &[Id]) -> Vec<Boarder> {
        let Some((fuid, fpos)) = self.entities.get(ferry).map(|f| (f.uid, f.pos)) else {
            return Vec::new();
        };
        let mut seats = self.ferry_seats(ferry, fuid);
        let rests = self.at_rest(ferry);
        let mut near: Vec<(i32, Id)> = ids.iter().filter_map(|&id| Some((self.entities.get(id)?.pos.dist(fpos), id))).collect();
        near.sort_unstable();
        near.dedup();
        // (all who come from the same land go to the same cell)
        let mut shore: Option<((bool, u32), Option<Pos>)> = None;
        let mut out = Vec::new();
        for (_, id) in near {
            let Some(e) = self.entities.get(id) else {
                continue;
            };
            if !e.alive || e.owner != player || id == ferry {
                continue;
            }
            let wheeler = match self.entities.vehicle(id) {
                Some(v) if !is_wheeler(v.vtype) || !v.ready() || v.aboard != 0 || drives_to(&v.order, ferry, fuid) => continue,
                v => v.is_some(),
            };
            let needs = if wheeler { i32::from(WHEELER_LOAD) } else { 1 };
            if seats < needs || !wheeler && !self.may_board(id) {
                continue;
            }
            let from = (wheeler, self.tiling.as_ref().map_or(0, |t| t.sector(&self.world, e.pos)));
            let at = match shore {
                Some((f, at)) if f == from => at,
                _ => self.shore_cell(ferry, id, wheeler),
            };
            shore = Some((from, at));
            let Some(at) = at else {
                continue;
            };
            let far = !wheeler && rests && at.dist(fpos) > BOARD_DIST;
            if !far || self.tweaks.seats_count {
                seats -= needs;
            }
            out.push(Boarder { id, at, wheeler, far });
        }
        out
    }

    /// Who of `player`'s `ids` would come along if they were sent into this ferry or manakopter now.
    /// `None`: it takes nobody of his.
    pub fn ride(&self, player: u8, boat: Id, ids: &[Id]) -> Option<Ride> {
        if self.dark.kopters.contains_key(&boat) {
            return self.kopter_ride(player, boat, ids);
        }
        if !self.is_ferry(boat) || !self.takes_aboard(boat, player) {
            return None;
        }
        let uid = self.entities.get(boat)?.uid;
        let comes = |id: Id| self.entities.get(id).is_some_and(|e| e.alive && e.owner == player) && self.goes_aboard(id, boat, uid);
        let coming: BTreeSet<Id> = ids.iter().copied().filter(|&id| comes(id)).collect();
        let needs = |id: &Id| if self.entities.vehicle(*id).is_some() { i32::from(WHEELER_LOAD) } else { 1 };
        Some(Ride {
            seats: self.numbers().ferry_load,
            free: (self.ferry_seats(boat, uid) + coming.iter().map(needs).sum::<i32>()).max(0),
            who: coming.iter().copied().chain(self.boarders(player, boat, ids).into_iter().map(|b| b.id)).collect(),
        })
    }

    /// Somebody is on the way to this ferry.
    fn goes_aboard(&self, id: Id, ferry: Id, uid: u32) -> bool {
        match self.entities.vehicle(id) {
            Some(v) => drives_to(&v.order, ferry, uid),
            None => matches!(self.veh.couriers.get(&id), Some(Courier::Board { ferry: f, ferry_uid, .. }) if (*f, *ferry_uid) == (ferry, uid)),
        }
    }

    /// `Command::BoardFerry`: the settlers walk to the shore next to the
    /// ferry and step aboard when within `BOARD_DIST`; wheeled vehicles
    /// drive there. Only as many go as there are seats, the nearest first; the others stay as
    /// they are.
    pub(crate) fn board_ferry(&mut self, player: u8, ferry: Id, ids: &[Id]) {
        if !self.is_ferry(ferry) || !self.takes_aboard(ferry, player) {
            return;
        }
        let fuid = self.entities.get(ferry).map_or(0, |f| f.uid);
        let tick = self.tick;
        let mut ashore = Vec::new();
        for Boarder { id, at, wheeler, far } in self.boarders(player, ferry, ids) {
            if wheeler {
                let Some(vtype) = self.entities.vehicle(id).map(|v| v.vtype) else {
                    continue;
                };
                let at = self.vehicle_goal_near(vtype, at);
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
            if far {
                // nobody gets aboard from there: they go to the shore as with any other order
                ashore.push((at, id));
                continue;
            }
            let uid = self.entities.get(id).map_or(0, |e| e.uid);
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
        if let Some(&(to, _)) = ashore.first() {
            let unit = |id: &Id| self.unit(*id).is_some();
            let (units, others): (Vec<Id>, Vec<Id>) = ashore.into_iter().map(|x| x.1).partition(unit);
            self.send_units(player, &units, to, 0, false);
            self.order_specialists(player, &others, to);
        }
    }

    /// Every 4 ticks: boarders close enough to their ferry step aboard. If it has come to rest
    /// at another place they go there; those whom it is too far away for are free again.
    pub(crate) fn boarding_check(&mut self) {
        let boarders: Vec<(Id, u32, Id, u32, Pos, u32)> = self
            .veh
            .couriers
            .iter()
            .filter_map(|(&id, c)| match *c {
                Courier::Board {
                    uid,
                    ferry,
                    ferry_uid,
                    at,
                    until,
                } => Some((id, uid, ferry, ferry_uid, at, until)),
                _ => None,
            })
            .collect();
        for (id, uid, ferry, fuid, at, until) in boarders {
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
            let near = at.dist(fp) <= BOARD_DIST;
            if sp.dist(fp) > BOARD_DIST && !(near && self.waits_at(id, sp, at)) {
                if !cart && !near && self.at_rest(ferry) {
                    match self.shore_cell(ferry, id, false).filter(|c| c.dist(fp) <= BOARD_DIST) {
                        Some(c) => {
                            if let Some(Courier::Board { at, .. }) = self.veh.couriers.get_mut(&id) {
                                *at = c;
                            }
                        }
                        None => self.courier_released(id),
                    }
                } else if !cart && at.dist(fp) > SHORE_DIST {
                    self.courier_released(id);
                }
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

    /// The connected land a cell is on; 0: nobody can stand there.
    fn land_at(&self, c: Pos) -> u32 {
        let dry = self.world.inside(c) && !self.world.blocked(c) && !self.is_water(c);
        self.tiling.as_ref().filter(|_| dry).map_or(0, |t| t.sector(&self.world, c))
    }

    /// The land somebody means who points at a place: that one; or what is near it, the nearest first.
    fn lands_meant(&self, to: Pos) -> Vec<u32> {
        let here = self.land_at(to);
        if here != 0 {
            return vec![here];
        }
        let mut all = Vec::new();
        for e in Spiral::get().up_to(MEANT) {
            let land = self.land_at(to.offset(e.dx as i32, e.dy as i32));
            if land != 0 && !all.contains(&land) {
                all.push(land);
            }
        }
        all
    }

    fn lands_on(&self, ship: Pos, ring: usize, land: u32) -> bool {
        Spiral::get().up_to(ring).iter().any(|e| self.land_at(ship.offset(e.dx as i32, e.dy as i32)) == land)
    }

    /// Where a ferry goes to let people out near a place ([`Command::UnloadAt`](crate::game::Command)): the
    /// nearest cell of its own water beside that land, where no ship is and none of `taken`. `None`: it
    /// cannot bring anybody there.
    pub fn landing_for(&self, ferry: Id, to: Pos, taken: &[Pos]) -> Option<Pos> {
        let sea = self.sea(self.entities.get(ferry).filter(|_| self.is_ferry(ferry))?.pos);
        if sea == 0 || !self.world.inside(to) {
            return None;
        }
        // (nor is it on the other side of the axis while there is peace)
        let owner = self.entities.get(ferry).map_or(0, |e| e.owner);
        let free = |c: Pos| self.ship_nav(c) > 0 && self.sea(c) == sea && self.ship_fits(c, ferry) && !taken.contains(&c) && !self.beyond_axis(owner, c);
        let around = Spiral::get().up_to(INLAND).iter().map(|e| to.offset(e.dx as i32, e.dy as i32));
        let water: Vec<Pos> = around.filter(|&c| free(c)).collect();
        (self.lands_meant(to).into_iter()).find_map(|land| water.iter().copied().find(|&c| self.lands_on(c, LANDING_RING, land)))
    }

    /// A ferry has reached the shore ([`Order::Unload`]). Whoever finds no room there stays aboard.
    pub(crate) fn unload_near(&mut self, ferry: Id, to: Pos) {
        let Some((pos, v)) = self.entities.get(ferry).map(|e| e.pos).zip(self.entities.vehicle_mut(ferry)) else {
            return;
        };
        v.order = Order::None;
        let land = self.lands_meant(to).into_iter().find(|&land| self.lands_on(pos, LANDING_RING + BESIDE, land));
        if land.is_some() {
            self.let_out(ferry, land);
        }
    }

    /// `Command::UnloadFerry`: passengers go ashore on free land near the
    /// ferry (needs a landing). Returns the number unloaded.
    pub fn unload_ferry(&mut self, ferry: Id) -> usize {
        match self.entities.get(ferry) {
            Some(e) if self.at_landing(e.pos) => self.let_out(ferry, None),
            _ => 0,
        }
    }

    /// Passengers go ashore, as many as find room; `land`: only there.
    fn let_out(&mut self, ferry: Id, land: Option<u32>) -> usize {
        let Some(fe) = self.entities.get(ferry) else {
            return 0;
        };
        let fpos = fe.pos;
        let Some(v) = self.entities.vehicle(ferry).cloned() else {
            return 0;
        };
        if v.aboard != 0 {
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
            let (whose, crosses) = (self.entities.get(p).map_or(0, |e| e.owner), self.is_thief(p));
            let cell = sp
                .iter()
                .map(|e| fpos.offset(e.dx as i32, e.dy as i32))
                .find(|&c| {
                    self.world.inside(c)
                        && !self.is_water(c)
                        && land.is_none_or(|l| self.land_at(c) == l)
                        && (crosses || !self.beyond_wall(whose, c))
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
            self.put_down(p);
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
