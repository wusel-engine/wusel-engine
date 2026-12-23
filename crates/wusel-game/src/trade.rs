//! Trade between market places / ports, couriers (trade bearers, ammunition
//! carriers, ferry passengers).
//!
//! The model: a trade building
//! has a destination (another own trade building: market → market over
//! land, port → port over water) and per-good export orders. Its 8 trade
//! slots request the ordered goods through the normal transport pass
//! (export slots are not offered to the economy); the goods are then
//! carried to the destination by a transport ship (ports), a cart (≥ 16
//! units waiting), a donkey (≥ 7) or a carrier and put into the
//! destination's slots as imports, which are offered to its eco-sector.

use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{building, good, settler};
use crate::notices::Notice;
use crate::vehicle::{Order, VehEvent, is_wheeler, vt};
use crate::walk::wflag;
use serde::{Deserialize, Serialize};

/// Trade state of a market place or port.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeBuilding {
    pub uid: u32,
    /// Destination trade building (0 = none).
    pub target: Id,
    pub target_uid: u32,
    /// Export orders per good: 0..99, 100 = continuously.
    pub orders: Vec<u8>,
    /// Slots holding imported goods (offered to the eco-sector).
    pub imports: Vec<Id>,
}

/// A vehicle's trade run: load at `from`, unload at `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub from: Id,
    pub to: Id,
    pub to_uid: u32,
    /// 0 = driving to the source, 1 = loaded, driving to the destination.
    pub phase: u8,
    /// Current goal cell.
    pub at: Pos,
    /// Reserved units: (pile, good, n).
    pub res: Vec<(Id, u8, u8)>,
}

/// What a settler under `Activity::Courier` does.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Courier {
    /// Walking to the shore to board a ferry.
    Board {
        uid: u32,
        ferry: Id,
        ferry_uid: u32,
        at: Pos,
        until: u32,
    },
    /// Aboard a ferry (off the map, not scheduled).
    Aboard { uid: u32, ferry: Id, ferry_uid: u32 },
    /// Brings one unit of ammunition from a pile to a war machine.
    Ammo {
        uid: u32,
        pile: Id,
        vehicle: Id,
        vehicle_uid: u32,
        good: u8,
        phase: u8,
    },
    /// A donkey on its way to a finished cart.
    Harness { uid: u32, cart: Id, cart_uid: u32 },
    /// Trade bearer (carrier or donkey).
    Trade {
        uid: u32,
        from: Id,
        to: Id,
        to_uid: u32,
        /// Reserved units at the source: (pile, good, n).
        res: Vec<(Id, u8, u8)>,
        /// Goods carried.
        load: Vec<(u8, u8)>,
        /// 0 to the source, 1 to the destination, 2 donkey walking home.
        phase: u8,
        home: Pos,
    },
}

pub fn is_trade_building(btype: u16) -> bool {
    let c = building::canonical(btype);
    c == building::MARKETPLACE || c == building::PORTA
}

pub fn is_port(btype: u16) -> bool {
    building::canonical(btype) == building::PORTA
}

impl Game {
    fn flag_of(&self, b: Id) -> Option<Pos> {
        let e = self.entities.get(b)?;
        let info = self.building_info(e.tribe, self.entities.building(b)?.btype)?;
        Some(e.pos.offset(info.flag.0, info.flag.1))
    }

    /// Where ships berth at a port/shipyard: the navigable cell nearest to
    /// the centre of the building's water mask.
    pub fn dock_of(&self, b: Id) -> Option<Pos> {
        let e = self.entities.get(b)?;
        let info = self.building_info(e.tribe, self.entities.building(b)?.btype)?;
        let cells: Vec<(i32, i32)> = info.water.cells(info.hotspot).collect();
        let c = if cells.is_empty() {
            e.pos
        } else {
            let n = cells.len() as i32;
            let (sx, sy) = cells.iter().fold((0, 0), |a, &(x, y)| (a.0 + x, a.1 + y));
            e.pos.offset(sx / n, sy / n)
        };
        Some(self.vehicle_goal_near(vt::TRANSPORT, c))
    }

    fn trade_alive(&self, b: Id, uid: u32) -> bool {
        self.entities
            .get(b)
            .is_some_and(|e| e.alive && e.uid == uid)
            && self
                .entities
                .building(b)
                .is_some_and(|x| x.site.is_none() && is_trade_building(x.btype))
    }

    fn trade_entry(&mut self, b: Id) -> Option<&mut crate::trade::TradeBuilding> {
        let e = self.entities.get(b)?;
        let uid = e.uid;
        let bt = self.entities.building(b)?;
        if bt.site.is_some() || !is_trade_building(bt.btype) {
            return None;
        }
        let t = self.veh.trade.entry(b).or_insert_with(|| TradeBuilding {
            uid,
            target: 0,
            target_uid: 0,
            orders: vec![0; good::COUNT],
            imports: Vec::new(),
        });
        if t.uid != uid {
            *t = TradeBuilding {
                uid,
                target: 0,
                target_uid: 0,
                orders: vec![0; good::COUNT],
                imports: Vec::new(),
            };
        }
        Some(t)
    }

    pub(crate) fn set_trade_target(&mut self, b: Id, target: Id) {
        let Some((owner, bt)) = self
            .entities
            .get(b)
            .and_then(|e| Some((e.owner, self.entities.building(b)?.btype)))
        else {
            return;
        };
        let (tuid, ok) = if target == 0 {
            (0, true)
        } else {
            match self.entities.get(target) {
                Some(te) if te.alive && te.owner == owner && target != b => {
                    let tb = self.entities.building(target).map_or(0, |x| x.btype);
                    let ok = self
                        .entities
                        .building(target)
                        .is_some_and(|x| x.site.is_none())
                        && is_trade_building(tb)
                        && is_port(tb) == is_port(bt);
                    (te.uid, ok)
                }
                _ => (0, false),
            }
        };
        if !ok {
            return;
        }
        if let Some(t) = self.trade_entry(b) {
            t.target = target;
            t.target_uid = tuid;
        }
    }

    pub(crate) fn set_trade_order(&mut self, b: Id, g: u8, count: u8) {
        if g == 0 || g as usize >= good::COUNT {
            return;
        }
        if let Some(t) = self.trade_entry(b) {
            t.orders[g as usize] = count.min(100);
        }
    }

    /// Trade state of a building (UI).
    pub fn trade_state(&self, b: Id) -> Option<&TradeBuilding> {
        let t = self.veh.trade.get(&b)?;
        self.trade_alive(b, t.uid).then_some(t)
    }

    /// Script `Buildings.GetTarget`: the trade destination (0 = none).
    pub fn trade_target(&self, b: Id) -> Id {
        self.trade_state(b)
            .filter(|t| self.trade_alive(t.target, t.target_uid))
            .map_or(0, |t| t.target)
    }

    /// Is this trade slot offered to the eco-sector? Storage areas: yes;
    /// market places/ports: only import slots.
    pub fn trade_slot_offered(&self, pile: Id, b: Id) -> bool {
        let Some(bt) = self.entities.building(b) else {
            return true;
        };
        if !is_trade_building(bt.btype) {
            return true;
        }
        self.veh
            .trade
            .get(&b)
            .is_some_and(|t| t.imports.contains(&pile))
    }

    /// Export slot of trade building `b` that takes a delivery of `g`.
    pub fn trade_input_slot(&self, b: Id, g: u8) -> Option<Id> {
        let bt = self.entities.building(b)?;
        if !is_trade_building(bt.btype) {
            return None;
        }
        let t = self.veh.trade.get(&b)?;
        bt.piles.iter().copied().find(|&p| {
            !t.imports.contains(&p)
                && self
                    .entities
                    .pile(p)
                    .is_some_and(|x| x.role == PileRole::Trade && x.good == g && x.has_space(self.numbers().pile as u8))
        })
    }

    fn export_slots(&self, b: Id) -> Vec<Id> {
        let imports = self
            .veh
            .trade
            .get(&b)
            .map(|t| t.imports.clone())
            .unwrap_or_default();
        self.entities.building(b).map_or(Vec::new(), |x| {
            x.piles
                .iter()
                .copied()
                .filter(|p| !imports.contains(p))
                .filter(|&p| {
                    self.entities
                        .pile(p)
                        .is_some_and(|x| x.role == PileRole::Trade)
                })
                .collect()
        })
    }

    fn slot_is_free(&self, p: Id) -> bool {
        self.entities
            .pile(p)
            .is_some_and(|s| s.good == 0 || (s.amount == 0 && s.coming == 0 && s.leaving == 0))
    }

    /// Every 31 ticks: requests for export goods and dispatch of bearers.
    pub(crate) fn trade_update(&mut self) {
        let ids: Vec<Id> = self.veh.trade.keys().copied().collect();
        for b in ids {
            let Some(t) = self.veh.trade.get(&b).cloned() else {
                continue;
            };
            if !self.trade_alive(b, t.uid) {
                self.veh.trade.remove(&b);
                continue;
            }
            // emptied import slots become export slots again
            let imports: Vec<Id> = t
                .imports
                .iter()
                .copied()
                .filter(|&p| {
                    self.entities.pile(p).is_some_and(|s| {
                        s.good != 0 && (s.amount > 0 || s.coming > 0 || s.leaving > 0)
                    })
                })
                .collect();
            for &p in &t.imports {
                if !imports.contains(&p) {
                    if let Some(s) = self.entities.pile_mut(p) {
                        if s.amount == 0 && s.coming == 0 && s.leaving == 0 {
                            s.good = 0;
                        }
                    }
                }
            }
            self.veh.trade.get_mut(&b).unwrap().imports = imports;
            let working = self.entities.building(b).is_some_and(|x| x.working);
            if !working || !self.trade_alive(t.target, t.target_uid) {
                continue;
            }
            self.trade_requests(b);
            self.trade_dispatch(b);
        }
    }

    /// Export slots request the ordered goods.
    fn trade_requests(&mut self, b: Id) {
        let orders = self.veh.trade[&b].orders.clone();
        let slots = self.export_slots(b);
        for (g, &o) in orders.iter().enumerate() {
            if o == 0 {
                continue;
            }
            let g = g as u8;
            let held: u32 = slots
                .iter()
                .filter_map(|&p| self.entities.pile(p))
                .filter(|s| s.good == g)
                .map(|s| (s.amount - s.leaving.min(s.amount)) as u32 + s.coming as u32)
                .sum();
            if o != 100 && held >= o as u32 {
                continue;
            }
            let has = slots.iter().any(|&p| {
                self.entities
                    .pile(p)
                    .is_some_and(|s| s.good == g && s.has_space(self.numbers().pile as u8))
            });
            if !has {
                let Some(&free) = slots.iter().find(|&&p| self.slot_is_free(p)) else {
                    continue;
                };
                self.entities.pile_mut(free).unwrap().good = g;
            }
            self.requests[g as usize].push(b);
        }
    }

    /// Reserve up to `cap` waiting export units of `b` (orders count down).
    fn reserve_exports(&mut self, b: Id, cap: u32) -> Vec<(Id, u8, u8)> {
        let mut left = cap;
        let mut res = Vec::new();
        for p in self.export_slots(b) {
            if left == 0 {
                break;
            }
            let Some(s) = self.entities.pile(p) else {
                continue;
            };
            let (g, avail) = (s.good, s.available());
            if g == 0 || avail == 0 {
                continue;
            }
            let k = (avail as u32).min(left) as u8;
            self.entities.pile_mut(p).unwrap().leaving += k;
            left -= k as u32;
            res.push((p, g, k));
            if let Some(o) = self
                .veh
                .trade
                .get_mut(&b)
                .and_then(|t| t.orders.get_mut(g as usize))
            {
                if *o != 100 {
                    *o = o.saturating_sub(k);
                }
            }
        }
        res
    }

    fn waiting_exports(&self, b: Id) -> u32 {
        self.export_slots(b)
            .iter()
            .filter_map(|&p| self.entities.pile(p))
            .filter(|s| s.good != 0)
            .map(|s| s.available() as u32)
            .sum()
    }

    /// Send waiting exports on their way (transport means).
    fn trade_dispatch(&mut self, b: Id) {
        let t = self.veh.trade[&b].clone();
        let Some((owner, btype)) = self
            .entities
            .get(b)
            .and_then(|e| Some((e.owner, self.entities.building(b)?.btype)))
        else {
            return;
        };
        let (Some(sflag), Some(dflag)) = (self.flag_of(b), self.flag_of(t.target)) else {
            return;
        };
        // the job size: units still ordered (the waiting ones included)
        let ordered: u32 = t
            .orders
            .iter()
            .map(|&o| if o == 100 { 1000 } else { o as u32 })
            .sum();
        for _ in 0..4 {
            let n = self.waiting_exports(b);
            if n == 0 {
                return;
            }
            let total = n.max(ordered);
            if is_port(btype) {
                // a transport ship of the owner, nearest to the dock
                let Some(dock) = self.dock_of(b) else { return };
                let ship = self
                    .vehicles_of(owner)
                    .into_iter()
                    .filter(|&id| {
                        let v = self.entities.vehicle(id).unwrap();
                        v.vtype == vt::TRANSPORT
                            && v.ready()
                            && v.aboard == 0
                            && v.order == Order::None
                            && v.goods.is_empty()
                    })
                    .min_by_key(|&id| (self.entities.get(id).unwrap().pos.dist(dock), id));
                let Some(ship) = ship else { return };
                let load = self.numbers().ship_load as u32;
                if n < total.min(if load > 0 { load.min(16) } else { 16 }) {
                    return; // the ship waits for a load
                }
                let piles = self
                    .rules()
                    .config
                    .int("Vehicle", "TransportShipMaxPiles", 8)
                    .clamp(1, 64) as u32;
                let res = self.reserve_exports(b, if load > 0 { load } else { piles * 8 });
                let v = self.entities.vehicle_mut(ship).unwrap();
                v.order = Order::Trade(Run {
                    from: b,
                    to: t.target,
                    to_uid: t.target_uid,
                    phase: 0,
                    at: dock,
                    res,
                });
                v.path.clear();
                self.sched.register(ship, 1);
                continue;
            }
            // land: same land sector required
            let sec = |g: &Game, p: Pos| {
                if g.world.inside(p) {
                    g.tiling().sector(&g.world, p)
                } else {
                    0
                }
            };
            let s0 = sec(self, sflag);
            if s0 == 0 || s0 != sec(self, dflag) {
                return;
            }
            let eco = self.entity_eco(b);
            let (cart_load, donkey_load) = (self.numbers().cart_load as u32, self.numbers().donkey_load as u8);
            if total >= cart_load {
                let cart = self
                    .vehicles_of(owner)
                    .into_iter()
                    .filter(|&id| {
                        let v = self.entities.vehicle(id).unwrap();
                        let p = self.entities.get(id).unwrap().pos;
                        v.vtype == vt::CART
                            && !v.foundation
                            && v.ready()
                            && v.aboard == 0
                            && v.order == Order::None
                            && v.goods.is_empty()
                            && sec(self, p) == s0
                    })
                    .min_by_key(|&id| (self.entities.get(id).unwrap().pos.dist(sflag), id));
                if let Some(cart) = cart {
                    if n < total.min(cart_load) {
                        return; // the cart waits for a full load
                    }
                    let res = self.reserve_exports(b, cart_load);
                    let at = self.vehicle_goal_near(vt::CART, sflag);
                    let v = self.entities.vehicle_mut(cart).unwrap();
                    v.order = Order::Trade(Run {
                        from: b,
                        to: t.target,
                        to_uid: t.target_uid,
                        phase: 0,
                        at,
                        res,
                    });
                    v.path.clear();
                    self.sched.register(cart, 1);
                    continue;
                }
            }
            let donkey = self.nearest_free(owner, eco, settler::DONKEY, sflag);
            let carrier = self.nearest_free(owner, eco, settler::CARRIER, sflag);
            let (bearer, cap) = match (donkey, carrier) {
                (Some(d), _) if total >= 7 => {
                    if n < total.min(donkey_load as u32) {
                        return; // the donkey waits for its load
                    }
                    (d, donkey_load)
                }
                (_, Some(c)) => (c, 1),
                (Some(d), None) => (d, donkey_load),
                (None, None) => return,
            };
            let res = self.reserve_exports(b, cap as u32);
            let (uid, home) = {
                let e = self.entities.get(bearer).unwrap();
                (e.uid, e.pos)
            };
            self.veh.couriers.insert(
                bearer,
                Courier::Trade {
                    uid,
                    from: b,
                    to: t.target,
                    to_uid: t.target_uid,
                    res,
                    load: Vec::new(),
                    phase: 0,
                    home,
                },
            );
            self.start_activity(bearer, Activity::Courier);
        }
    }

    /// Take reserved units out of their piles.
    fn take_reserved(&mut self, res: &[(Id, u8, u8)]) -> Vec<(u8, u8)> {
        let mut load: Vec<(u8, u8)> = Vec::new();
        for &(p, g, k) in res {
            let got = match self.entities.pile_mut(p) {
                Some(s) if s.good == g => {
                    let k = k.min(s.amount);
                    s.amount -= k;
                    s.leaving = s.leaving.saturating_sub(k);
                    k
                }
                Some(s) => {
                    s.leaving = s.leaving.saturating_sub(k);
                    0
                }
                None => 0,
            };
            self.release_slot_if_empty(p);
            if got > 0 {
                match load.iter_mut().find(|x| x.0 == g) {
                    Some(x) => x.1 += got,
                    None => load.push((g, got)),
                }
            }
        }
        load
    }

    fn unreserve(&mut self, res: &[(Id, u8, u8)]) {
        for &(p, _, k) in res {
            if let Some(s) = self.entities.pile_mut(p) {
                s.leaving = s.leaving.saturating_sub(k);
            }
            self.release_slot_if_empty(p);
        }
    }

    /// Put traded goods into the destination's slots (imports); what does
    /// not fit is put on the ground near `at`.
    fn deposit_trade(&mut self, to: Id, load: &[(u8, u8)], at: Pos) {
        let btype = self.entities.building(to).map_or(0, |b| b.btype);
        let owner = self.entities.get(to).map_or(0, |e| e.owner);
        for &(g, mut n) in load {
            while n > 0 {
                let slots: Vec<Id> = self
                    .entities
                    .building(to)
                    .map_or(Vec::new(), |b| b.piles.clone());
                let imports = self
                    .veh
                    .trade
                    .get(&to)
                    .map(|t| t.imports.clone())
                    .unwrap_or_default();
                let slot = slots
                    .iter()
                    .copied()
                    .find(|&p| {
                        imports.contains(&p)
                            && self
                                .entities
                                .pile(p)
                                .is_some_and(|s| s.good == g && s.has_space(self.numbers().pile as u8))
                    })
                    .or_else(|| {
                        slots.iter().copied().find(|&p| {
                            self.slot_is_free(p)
                                && self
                                    .entities
                                    .pile(p)
                                    .is_some_and(|s| s.role == PileRole::Trade)
                        })
                    });
                let Some(slot) = slot else {
                    self.drop_goods(at, g, n);
                    break;
                };
                let limit = self.numbers().pile as u8;
                let s = self.entities.pile_mut(slot).unwrap();
                s.good = g;
                let k = n.min(limit.saturating_sub(s.amount + s.coming));
                s.amount += k;
                n -= k;
                if let Some(t) = self.trade_entry(to) {
                    if !t.imports.contains(&slot) {
                        t.imports.push(slot);
                    }
                }
                crate::script_api::good_arrived(self, btype, g);
            }
        }
        self.veh.events.push(VehEvent::TradeArrived {
            building: to,
            owner,
        });
    }

    // ------------------------------------------------------------ vehicles

    pub(crate) fn vehicle_trade_arrived(&mut self, id: Id) {
        let Some(Order::Trade(mut run)) = self.entities.vehicle(id).map(|v| v.order.clone()) else {
            return;
        };
        if run.phase == 0 {
            let load = self.take_reserved(&run.res);
            run.res.clear();
            let dest = if is_wheeler(self.entities.vehicle(id).unwrap().vtype) {
                self.flag_of(run.to)
                    .map(|f| self.vehicle_goal_near(vt::CART, f))
            } else {
                self.dock_of(run.to)
            };
            let alive = self.trade_alive(run.to, run.to_uid);
            let v = self.entities.vehicle_mut(id).unwrap();
            v.goods = load;
            match dest {
                Some(at) if alive => {
                    run.phase = 1;
                    run.at = at;
                    v.order = Order::Trade(run);
                    v.path.clear();
                }
                _ => v.order = Order::None,
            }
        } else {
            let load = std::mem::take(&mut self.entities.vehicle_mut(id).unwrap().goods);
            self.entities.vehicle_mut(id).unwrap().order = Order::None;
            if self.trade_alive(run.to, run.to_uid) {
                let at = self.flag_of(run.to).unwrap_or(run.at);
                self.deposit_trade(run.to, &load, at);
            } else {
                self.entities.vehicle_mut(id).unwrap().goods = load;
            }
        }
    }

    pub(crate) fn vehicle_trade_failed(&mut self, id: Id) {
        self.vehicle_trade_cancel(id);
    }

    /// Abort a vehicle's trade run; loaded goods stay aboard.
    pub(crate) fn vehicle_trade_cancel(&mut self, id: Id) {
        if let Some(Order::Trade(run)) = self.entities.vehicle(id).map(|v| v.order.clone()) {
            self.unreserve(&run.res);
            self.entities.vehicle_mut(id).unwrap().order = Order::None;
        }
    }

    // ------------------------------------------------------------ couriers

    /// War machine: carriers bring the missing ammunition, one unit each.
    pub(crate) fn request_ammo(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let Some(v) = self.entities.vehicle(id) else {
            return;
        };
        if !is_wheeler(v.vtype) || !crate::vehicle::is_armed(v.vtype) || !v.ready() || v.aboard != 0
        {
            return;
        }
        let Some(g) = Self::ammo_good(tribe) else {
            return;
        };
        let max = self.max_ammo(id);
        let shots = self.numbers().shots_per_good(max) as i32;
        let have = v.ammo as i32 + v.ammo_coming as i32 * shots;
        let need = (max as i32 - have) / shots;
        // the eco-sector of the vehicle, or of the nearest own land
        let eco = crate::grid::Spiral::get()
            .up_to(30)
            .iter()
            .map(|s| pos.offset(s.dx as i32, s.dy as i32))
            .filter(|&c| self.world.owner_at(c) == owner)
            .map(|c| self.eco_of(c))
            .find(|&x| x != 0);
        let Some(eco) = eco else { return };
        for _ in 0..need.max(0) {
            if !self.send_good_to_vehicle(id, owner, eco, g) {
                return;
            }
            self.entities.vehicle_mut(id).unwrap().ammo_coming += 1;
        }
    }

    /// One carrier of `eco` brings one unit of `good` from the nearest
    /// offered pile to vehicle `id`: ammunition, or a foundation cart's
    /// cargo.
    pub(crate) fn send_good_to_vehicle(&mut self, id: Id, owner: u8, eco: u32, g: u8) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        let (pos, uid) = (e.pos, e.uid);
        let Some(src) = self.nearest_offered_pile(eco, g, pos, 0) else {
            return false;
        };
        let sp = self.entities.get(src).unwrap().pos;
        let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, sp) else {
            return false;
        };
        self.entities.pile_mut(src).unwrap().leaving += 1;
        let cuid = self.entities.get(c).unwrap().uid;
        self.veh.couriers.insert(
            c,
            Courier::Ammo {
                uid: cuid,
                pile: src,
                vehicle: id,
                vehicle_uid: uid,
                good: g,
                phase: 0,
            },
        );
        self.start_activity(c, Activity::Courier);
        true
    }

    /// The courier gives up: reservations are undone, carried goods are put
    /// down, he becomes free again (units return to military control).
    pub(crate) fn courier_released(&mut self, id: Id) {
        let Some(c) = self.veh.couriers.remove(&id) else {
            return;
        };
        let pos = self.entities.get(id).map_or(Pos::default(), |e| e.pos);
        match c {
            Courier::Ammo {
                pile,
                vehicle,
                vehicle_uid,
                phase,
                good,
                ..
            } => {
                if phase == 0 {
                    if let Some(p) = self.entities.pile_mut(pile) {
                        p.leaving = p.leaving.saturating_sub(1);
                    }
                } else {
                    self.drop_goods(pos, good, 1);
                }
                if self.vehicle_alive(vehicle, vehicle_uid) {
                    let v = self.entities.vehicle_mut(vehicle).unwrap();
                    if !v.foundation {
                        v.ammo_coming = v.ammo_coming.saturating_sub(1);
                    }
                }
            }
            Courier::Trade { res, load, .. } => {
                self.unreserve(&res);
                for (g, n) in load {
                    self.drop_goods(pos, g, n);
                }
            }
            Courier::Board { .. } | Courier::Aboard { .. } | Courier::Harness { .. } => {}
        }
        let Some(s) = self.entities.settler_mut(id) else {
            return;
        };
        s.carrying = 0;
        s.visible = true;
        let stype = s.stype;
        if crate::military::is_unit(stype) {
            if let Some(s) = self.entities.settler_mut(id) {
                s.walker.stop();
            }
            self.make_unit(id);
        } else {
            self.release_settler(id);
        }
    }

    /// A vehicle vanished: couriers heading for it give up.
    pub(crate) fn couriers_vehicle_gone(&mut self, vid: Id) {
        let ids: Vec<Id> = self
            .veh
            .couriers
            .iter()
            .filter(|(_, c)| match c {
                Courier::Ammo { vehicle, .. } => *vehicle == vid,
                Courier::Board { ferry, .. } => *ferry == vid,
                Courier::Harness { cart, .. } => *cart == vid,
                _ => false,
            })
            .map(|(&i, _)| i)
            .collect();
        for i in ids {
            self.courier_released(i);
        }
    }

    /// Walk one step of a courier (normal walker, any land).
    fn courier_go(&mut self, id: Id, to: Pos, flags: u32) -> Result<Option<u32>, ()> {
        self.go(id, to, flags)
    }

    /// Update of a settler under `Activity::Courier`.
    pub fn update_courier(&mut self, id: Id) {
        let Some(c) = self.veh.couriers.get(&id).cloned() else {
            // stray: back to normal life
            if let Some(s) = self.entities.settler_mut(id) {
                s.activity = Activity::Idle;
            }
            self.release_settler(id);
            return;
        };
        let uid_ok =
            |g: &Game, uid: u32| g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid);
        match c {
            Courier::Aboard { .. } => {}
            Courier::Harness { uid, cart, cart_uid } => {
                if !uid_ok(self, uid) {
                    self.veh.couriers.remove(&id);
                    return;
                }
                if !self.vehicle_alive(cart, cart_uid) {
                    self.courier_released(id);
                    return;
                }
                let at = self.entities.get(cart).unwrap().pos;
                let there = |g: &Game, near: i32| g.entities.get(id).is_some_and(|e| e.pos.dist(at) <= near);
                if there(self, 2) {
                    self.harness(id, cart);
                    return;
                }
                match self.courier_go(id, at, wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH) {
                    Ok(Some(t)) => self.sched.register(id, t),
                    Ok(None) | Err(()) if there(self, 3) => self.harness(id, cart),
                    Ok(None) | Err(()) => self.courier_released(id),
                }
            }
            Courier::Board { uid, at, .. } => {
                if !uid_ok(self, uid) {
                    self.veh.couriers.remove(&id);
                    return;
                }
                match self.courier_go(id, at, wflag::CLOSE_ENOUGH) {
                    Ok(Some(t)) => self.sched.register(id, t),
                    Ok(None) => self.sched.register(id, 8),
                    Err(()) => {
                        let pos = self.entities.get(id).unwrap().pos;
                        if pos.dist(at) <= 3 {
                            self.sched.register(id, 8);
                        } else {
                            self.courier_released(id);
                        }
                    }
                }
            }
            Courier::Ammo {
                uid,
                pile,
                vehicle,
                vehicle_uid,
                good,
                phase,
            } => {
                if !uid_ok(self, uid) {
                    self.veh.couriers.remove(&id);
                    return;
                }
                if !self.vehicle_alive(vehicle, vehicle_uid) {
                    self.courier_released(id);
                    return;
                }
                if phase == 0 {
                    let Some(pp) = self.entities.get(pile).filter(|e| e.alive).map(|e| e.pos)
                    else {
                        self.courier_released(id);
                        return;
                    };
                    match self.courier_go(id, pp, wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH) {
                        Ok(Some(t)) => self.sched.register(id, t),
                        Ok(None) => {
                            let ok = self
                                .entities
                                .pile(pile)
                                .is_some_and(|p| p.good == good && p.amount > 0);
                            if !ok {
                                self.courier_released(id);
                                return;
                            }
                            let p = self.entities.pile_mut(pile).unwrap();
                            p.amount -= 1;
                            p.leaving = p.leaving.saturating_sub(1);
                            self.release_slot_if_empty(pile);
                            self.entities.settler_mut(id).unwrap().carrying = good;
                            if let Some(Courier::Ammo { phase, .. }) =
                                self.veh.couriers.get_mut(&id)
                            {
                                *phase = 1;
                            }
                            self.sched.register(id, 2);
                        }
                        Err(()) => self.courier_released(id),
                    }
                } else {
                    let vp = self.entities.get(vehicle).unwrap().pos;
                    let here = self.entities.get(id).unwrap().pos;
                    let arrived = |g: &mut Game| {
                        if g.entities.vehicle(vehicle).is_some_and(|v| v.foundation) {
                            g.foundation_good_arrived(vehicle, good);
                        } else {
                            let max = g.max_ammo(vehicle);
                            let shots = g.numbers().shots_per_good(max);
                            let v = g.entities.vehicle_mut(vehicle).unwrap();
                            v.ammo = (v.ammo + shots).min(max.max(v.ammo));
                            v.ammo_coming = v.ammo_coming.saturating_sub(1);
                        }
                        g.veh.couriers.remove(&id);
                        g.entities.settler_mut(id).unwrap().carrying = 0;
                        g.release_settler(id);
                    };
                    if here.dist(vp) <= 2 {
                        arrived(self);
                        return;
                    }
                    match self.courier_go(id, vp, wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH) {
                        Ok(Some(t)) => self.sched.register(id, t),
                        Ok(None) | Err(()) => {
                            let here = self.entities.get(id).unwrap().pos;
                            if here.dist(vp) <= 3 {
                                arrived(self);
                            } else {
                                self.courier_released(id);
                            }
                        }
                    }
                }
            }
            Courier::Trade {
                uid,
                from,
                to,
                to_uid,
                res,
                load,
                phase,
                home,
            } => {
                if !uid_ok(self, uid) {
                    self.veh.couriers.remove(&id);
                    return;
                }
                let goal = match phase {
                    0 => self.flag_of(from),
                    1 => self
                        .trade_alive(to, to_uid)
                        .then(|| self.flag_of(to))
                        .flatten(),
                    _ => Some(home),
                };
                let Some(goal) = goal else {
                    self.courier_released(id);
                    return;
                };
                match self.courier_go(id, goal, wflag::CLOSE_ENOUGH) {
                    Ok(Some(t)) => self.sched.register(id, t),
                    Ok(None) => match phase {
                        0 => {
                            let got = self.take_reserved(&res);
                            if got.is_empty() {
                                self.courier_released(id);
                                return;
                            }
                            let first = got[0].0;
                            if let Some(s) = self.entities.settler_mut(id) {
                                s.carrying = first;
                            }
                            if let Some(Courier::Trade {
                                res, load, phase, ..
                            }) = self.veh.couriers.get_mut(&id)
                            {
                                res.clear();
                                *load = got;
                                *phase = 1;
                            }
                            self.sched.register(id, 4);
                        }
                        1 => {
                            self.deposit_trade(to, &load, goal);
                            let donkey = self
                                .entities
                                .settler(id)
                                .is_some_and(|s| s.stype == settler::DONKEY);
                            if let Some(s) = self.entities.settler_mut(id) {
                                s.carrying = 0;
                            }
                            if donkey {
                                if let Some(Courier::Trade { load, phase, .. }) =
                                    self.veh.couriers.get_mut(&id)
                                {
                                    load.clear();
                                    *phase = 2;
                                }
                                self.sched.register(id, 4);
                            } else {
                                self.veh.couriers.remove(&id);
                                self.release_settler(id);
                            }
                        }
                        _ => {
                            self.veh.couriers.remove(&id);
                            self.release_settler(id);
                        }
                    },
                    Err(()) => self.courier_released(id),
                }
            }
        }
    }
}

/// Is `id` a settler on a courier errand (not available for other work)?
pub fn is_courier(g: &Game, id: Id) -> bool {
    g.veh.couriers.contains_key(&id)
        && matches!(g.entities.get(id).map(|e| &e.kind), Some(Kind::Settler(_)))
}
