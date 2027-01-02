//! Trade between market places / ports, couriers (trade bearers, ammunition
//! carriers, ferry passengers).
//!
//! The model: a trade building has a destination (another own trade building:
//! from port to port over water, everything else over land) and orders per
//! good. Every [`PACE`] ticks it asks the economy for the ordered goods (its
//! export slots, at most three of a good), calls one bearer (a transport ship
//! between ports; over land a donkey, for more than it can carry a cart) as
//! soon as something lies there or is on the way, and loads him where he
//! stands with what arrives. When he is full or nothing more comes he leaves;
//! at the destination he is unloaded into its slots, which are offered to the
//! economy there (imports), and goes home.

use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{building, good, settler};
use crate::vehicle::{Order, VehEvent, is_wheeler, vt};
use crate::walk::wflag;
use crate::world::flag;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ticks between two looks of a trade building at its goods and bearers.
const PACE: u32 = 14;
/// Slots with one good for export at most (without `Tweaks::small_repairs`).
const EXPORT_SLOTS: usize = 3;
/// So many full piles of a good are put beside a trade building to make room (`Tweaks::small_repairs`),
/// and so far from it they count.
const BESIDE: (u32, i32) = (3, 14);
/// Slots kept for what others send (`Tweaks::trade_both_ways`).
const IMPORT_SLOTS: usize = 2;
/// Goods ordered "continuously".
pub const ALWAYS: u8 = 100;

/// Trade state of a market place or port.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeBuilding {
    pub uid: u32,
    /// Destination trade building (0 = none).
    pub target: Id,
    pub target_uid: u32,
    /// Units of each good still to be brought here: 0..99, [`ALWAYS`].
    pub orders: Vec<u8>,
    /// Units of each good still to leave: those and the ones that lie here.
    pub leave: Vec<u8>,
    /// Units the export slots have asked the economy for, none on the way yet.
    pub wanted: BTreeMap<Id, u8>,
    /// Slots holding imported goods (offered to the eco-sector).
    pub imports: Vec<Id>,
}

/// Why no goods can go from one trade building to another ([`Game::no_trade`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTrade {
    /// One of them is no finished trade building of this player, or both are the same.
    Building,
    /// No way over land leads there.
    Land,
    /// Two ports, but no ship gets from one to the other.
    Water,
}

/// Where a bearer is on his journey.
pub mod leg {
    pub const TO_SOURCE: u8 = 0;
    pub const TO_TARGET: u8 = 1;
    pub const HOME: u8 = 2;
    /// Stands at the source and is loaded.
    pub const LOADING: u8 = 3;
    /// Stands at the destination and is unloaded.
    pub const UNLOADING: u8 = 4;
}

/// A vehicle's trade run: load at `from`, unload at `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub from: Id,
    pub to: Id,
    pub to_uid: u32,
    /// See [`leg`].
    pub phase: u8,
    /// Current goal cell.
    pub at: Pos,
    /// Reserved units (pile, good, n): only in savegames of old versions.
    pub res: Vec<(Id, u8, u8)>,
    /// Where he was called from.
    pub home: Option<Pos>,
}

/// Who carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bearer {
    Donkey,
    Cart,
    Ship,
}

/// A bearer under way.
#[derive(Debug, Clone, Copy)]
struct Trip {
    id: Id,
    owner: u8,
    by: Bearer,
    from: Id,
    to: Id,
    to_uid: u32,
    leg: u8,
}

/// Units of `g` that still go aboard: every eight of a good take a slot.
fn room(load: &[(u8, u8)], g: u8, cap: u32, pile: u32) -> u32 {
    let slots = cap.div_ceil(pile);
    let used: u32 = load.iter().map(|&(_, n)| (n as u32).div_ceil(pile)).sum();
    let has = load.iter().find(|x| x.0 == g).map_or(0, |x| x.1 as u32);
    let total: u32 = load.iter().map(|x| x.1 as u32).sum();
    let open = has.div_ceil(pile) * pile - has;
    (open + slots.saturating_sub(used) * pile).min(cap.saturating_sub(total))
}

/// The cells of a straight line, both ends included.
fn line(a: Pos, b: Pos) -> Vec<Pos> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let n = dx.abs().max(dy.abs());
    let at = |d: i32, i: i32| if n == 0 { 0 } else { (2 * d * i + n * d.signum()) / (2 * n) };
    (0..=n).map(|i| a.offset(at(dx, i), at(dy, i))).collect()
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
        /// Reserved units at the source (pile, good, n): only in savegames of
        /// old versions.
        res: Vec<(Id, u8, u8)>,
        /// Goods carried.
        load: Vec<(u8, u8)>,
        /// See [`leg`].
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

/// Where donkeys and carts arrive with `trade.outside`, away from the flag of the house, where
/// others are loaded: by people (Romans, Vikings, Mayas, Trojans) for the market place and the
/// eight ports.
const ARRIVAL: [[(i32, i32); 9]; 4] = [
    [(-3, 0), (3, 3), (2, 4), (0, 3), (3, 3), (2, 4), (0, 3), (-2, 0), (2, 0)],
    [(-6, -5), (1, -2), (-1, -3), (2, -2), (-2, 1), (0, 2), (0, 3), (-2, 0), (3, 0)],
    [(-4, -3), (3, 2), (3, 3), (-2, 2), (0, 3), (-5, -3), (-1, 2), (-1, 1), (-2, 0)],
    [(-5, -5), (1, -5), (-2, -4), (0, -4), (-5, -4), (-3, -3), (-3, -3), (-3, 0), (3, 3)],
];

impl Game {
    /// Where those who bring something over land to trade building `b` go.
    fn arrival_of(&self, b: Id) -> Option<Pos> {
        let flag = self.flag_of(b)?;
        if self.numbers().trade_outside == 0 {
            return Some(flag);
        }
        let people = match crate::folk::kin(self.entities.get(b)?.tribe) {
            0 => 0,
            1 => 1,
            2 => 2,
            4 => 3,
            _ => return Some(flag),
        };
        let house = match self.entities.building(b)?.btype {
            t @ 52..=57 => usize::from(t) - 51,
            t @ 78..=79 => usize::from(t) - 71,
            _ => 0,
        };
        let (x, y) = ARRIVAL[people][house];
        let at = flag.offset(x, y);
        // (mostly on the building's own ground, as the flag is)
        let free = self.world.inside(at)
            && self.world.flags[self.world.idx(at)] & flag::BLOCKED == 0
            && self.land_sector(at) == self.land_sector(flag);
        Some(if free { at } else { flag })
    }

    fn flag_of(&self, b: Id) -> Option<Pos> {
        let e = self.entities.get(b)?;
        let info = self.building_info(e.tribe, self.entities.building(b)?.btype)?;
        Some(e.pos.offset(info.flag.0, info.flag.1))
    }

    /// Where ships berth at a port/shipyard. (Those of old savegames may have a berth that is
    /// too shallow: then the nearest place a ship gets to.)
    pub fn dock_of(&self, b: Id) -> Option<Pos> {
        let at = self.berth_of(b).or_else(|| Some(self.entities.get(b)?.pos))?;
        Some(self.vehicle_goal_near(vt::TRANSPORT, at))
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

    /// It is still built, and its owner has set up already what it shall do.
    fn trade_awaited(&self, b: Id, uid: u32) -> bool {
        self.tweaks.site_settings
            && self.entities.get(b).is_some_and(|e| e.alive && e.uid == uid)
            && self.entities.building(b).is_some_and(|x| x.site.is_some() && is_trade_building(x.btype))
    }

    fn trade_entry(&mut self, b: Id) -> Option<&mut crate::trade::TradeBuilding> {
        let e = self.entities.get(b)?;
        let uid = e.uid;
        let bt = self.entities.building(b)?;
        if (bt.site.is_some() && !self.tweaks.site_settings) || !is_trade_building(bt.btype) {
            return None;
        }
        let t = self.veh.trade.entry(b).or_insert_with(|| TradeBuilding {
            uid,
            target: 0,
            target_uid: 0,
            orders: vec![0; good::COUNT],
            leave: vec![0; good::COUNT],
            wanted: BTreeMap::new(),
            imports: Vec::new(),
        });
        if t.uid != uid {
            *t = TradeBuilding {
                uid,
                target: 0,
                target_uid: 0,
                orders: vec![0; good::COUNT],
                leave: vec![0; good::COUNT],
                wanted: BTreeMap::new(),
                imports: Vec::new(),
            };
        }
        Some(t)
    }

    /// May goods go from trade building `b` to `target`? Between ports over
    /// water, otherwise over land, so to the same land sector.
    pub fn trade_possible(&self, b: Id, target: Id) -> bool {
        self.no_trade(b, target).is_none()
    }

    /// Why no goods can go from trade building `b` to `target`; `None` = they can.
    pub fn no_trade(&self, b: Id, target: Id) -> Option<NoTrade> {
        let (Some(e), Some(te)) = (self.entities.get(b), self.entities.get(target)) else {
            return Some(NoTrade::Building);
        };
        let (Some(x), Some(y)) = (self.entities.building(b), self.entities.building(target)) else {
            return Some(NoTrade::Building);
        };
        let good = |b: &crate::entity::Building| b.site.is_none() && is_trade_building(b.btype);
        let sends = good(x) || self.trade_awaited(b, e.uid);
        if b == target || !te.alive || te.owner != e.owner || !sends || !good(y) {
            return Some(NoTrade::Building);
        }
        if is_port(x.btype) && is_port(y.btype) {
            let sea = |id: Id| self.dock_of(id).map_or(0, |p| self.sea(p));
            let known = self.veh.water.is_some();
            return (known && (sea(b) == 0 || sea(b) != sea(target))).then_some(NoTrade::Water);
        }
        let sector = |id: Id| self.flag_of(id).map_or(0, |p| self.land_sector(p));
        (sector(b) == 0 || sector(b) != sector(target)).then_some(NoTrade::Land)
    }

    fn land_sector(&self, p: Pos) -> u32 {
        if self.world.inside(p) { self.tiling().sector(&self.world, p) as u32 } else { 0 }
    }

    pub(crate) fn set_trade_target(&mut self, b: Id, target: Id) {
        if target != 0 && !self.trade_possible(b, target) {
            return;
        }
        let uid = if target == 0 { 0 } else { self.entities.get(target).map_or(0, |e| e.uid) };
        let Some(t) = self.trade_entry(b) else { return };
        t.target = target;
        t.target_uid = uid;
        if target == 0 {
            for t in self.trips().into_iter().filter(|t| t.from == b && t.leg == leg::TO_SOURCE) {
                self.trade_go_home(&t);
            }
        }
    }

    /// The player wants `count` units of `g` to leave from now on
    /// ([`ALWAYS`] = continuously).
    pub(crate) fn set_trade_order(&mut self, b: Id, g: u8, count: u8) {
        if g == 0 || g as usize >= good::COUNT {
            return;
        }
        self.trade_upgrade(b);
        let Some(t) = self.trade_entry(b) else { return };
        let i = g as usize;
        let count = count.min(ALWAYS);
        let change = count as i32 - t.leave[i] as i32;
        let orders = t.orders[i] as i32 + change;
        (t.orders[i], t.leave[i]) = if count == ALWAYS || orders > ALWAYS as i32 {
            (ALWAYS, ALWAYS)
        } else if count == 0 || orders < 0 {
            (0, 0)
        } else {
            (orders as u8, count)
        };
        if t.leave[i] == 0 {
            let slots: Vec<Id> = t.wanted.keys().copied().collect();
            for p in slots {
                if self.entities.pile(p).is_none_or(|s| s.good == g) {
                    self.veh.trade.get_mut(&b).unwrap().wanted.remove(&p);
                    self.release_slot_if_empty(p);
                }
            }
        }
    }

    /// Trade state of a building (UI).
    pub fn trade_state(&self, b: Id) -> Option<&TradeBuilding> {
        let t = self.veh.trade.get(&b)?;
        (self.trade_alive(b, t.uid) || self.trade_awaited(b, t.uid)).then_some(t)
    }

    /// Script `Buildings.GetTarget`: the trade destination (0 = none).
    pub fn trade_target(&self, b: Id) -> Id {
        self.trade_state(b)
            .filter(|t| self.trade_alive(t.target, t.target_uid))
            .map_or(0, |t| t.target)
    }

    /// The way goods take from trade building `b` to its destination, from
    /// building to building (for the map).
    pub fn trade_route(&self, b: Id) -> Vec<Pos> {
        let target = self.trade_target(b);
        let (Some(from), Some(to)) = (self.entities.get(b), self.entities.get(target)) else {
            return Vec::new();
        };
        let port = |id: Id| self.entities.building(id).is_some_and(|x| is_port(x.btype));
        let ships = port(b) && port(target);
        let end = |id: Id| if ships { self.dock_of(id) } else { self.flag_of(id) };
        let (Some(start), Some(goal)) = (end(b), end(target)) else {
            return Vec::new();
        };
        let mut way = line(from.pos, start);
        let mut at = start;
        for d in self.route(ships, 0, start, goal, false).unwrap_or_default().into_iter().rev() {
            at = at.step(d);
            way.push(at);
        }
        way.extend(line(at, to.pos).into_iter().skip(1));
        way
    }

    /// Is this trade slot offered to the eco-sector? Storage areas: yes;
    /// market places/ports: import slots, all while they are stopped.
    pub fn trade_slot_offered(&self, pile: Id, b: Id) -> bool {
        let Some(bt) = self.entities.building(b) else {
            return true;
        };
        if !is_trade_building(bt.btype) || !bt.working {
            return true;
        }
        self.veh
            .trade
            .get(&b)
            .is_some_and(|t| t.imports.contains(&pile))
    }

    /// Units a slot still asks the economy for.
    pub(crate) fn trade_wanted(&self, pile: Id) -> u8 {
        let b = self.entities.pile(pile).map_or(0, |p| p.building);
        self.veh.trade.get(&b).and_then(|t| t.wanted.get(&pile)).copied().unwrap_or(0)
    }

    /// Export slot of trade building `b` that takes a delivery of `g`.
    pub fn trade_input_slot(&self, b: Id, g: u8) -> Option<Id> {
        let t = self.veh.trade.get(&b)?;
        let bt = self.entities.building(b)?;
        bt.piles.iter().copied().find(|p| {
            t.wanted.get(p).is_some_and(|&n| n > 0) && self.entities.pile(*p).is_some_and(|s| s.good == g)
        })
    }

    /// A carrier has been sent with one unit for slot `pile`.
    pub(crate) fn trade_unit_sent(&mut self, pile: Id) {
        let b = self.entities.pile(pile).map_or(0, |p| p.building);
        if let Some(n) = self.veh.trade.get_mut(&b).and_then(|t| t.wanted.get_mut(&pile)) {
            *n = n.saturating_sub(1);
        }
    }

    /// `n` units of `g` have been put into slot `pile` of trade building `b`: an
    /// export slot counts its order down. Returns false for other slots.
    pub(crate) fn trade_unit_arrived(&mut self, b: Id, pile: Id, g: u8, n: u8) -> bool {
        let Some(t) = self.veh.trade.get_mut(&b) else {
            return false;
        };
        if t.imports.contains(&pile) {
            return false;
        }
        if let Some(o) = t.orders.get_mut(g as usize) {
            if *o != ALWAYS {
                *o = o.saturating_sub(n);
            }
        }
        true
    }

    fn trade_slots(&self, b: Id) -> Vec<Id> {
        self.entities.building(b).map_or(Vec::new(), |x| {
            (x.piles.iter().copied())
                .filter(|&p| self.entities.pile(p).is_some_and(|x| x.role == PileRole::Trade))
                .collect()
        })
    }

    fn export_slots(&self, b: Id) -> Vec<Id> {
        let mut slots = self.trade_slots(b);
        let t = self.veh.trade.get(&b);
        slots.retain(|p| {
            t.is_some_and(|t| !t.imports.contains(p)) && self.entities.pile(*p).is_some_and(|s| s.good != 0)
        });
        slots
    }

    /// Room for good `g` in the slots of trade building `b`.
    fn trade_space(&self, b: Id, g: u8) -> u32 {
        let pile = self.numbers().pile as u32;
        (self.trade_slots(b).iter())
            .filter_map(|&p| self.entities.pile(p).map(|s| (p, s)))
            .map(|(p, s)| match s.good {
                0 => pile,
                x if x == g => pile.saturating_sub(s.amount as u32 + s.coming as u32 + self.trade_wanted(p) as u32),
                _ => 0,
            })
            .sum()
    }

    /// The same for those who bring it: with `trade.outside` there is always room.
    fn trade_room(&self, b: Id, g: u8) -> u32 {
        if self.numbers().trade_outside != 0 { u32::MAX } else { self.trade_space(b, g) }
    }

    /// Savegames of old versions know only one number per good.
    fn trade_upgrade(&mut self, b: Id) {
        if self.veh.trade.get(&b).is_none_or(|t| t.leave.len() == good::COUNT) {
            return;
        }
        let slots = self.export_slots(b);
        let held = |g: u8| -> u8 {
            (slots.iter().filter_map(|&p| self.entities.pile(p)))
                .filter(|s| s.good == g)
                .fold(0, |n, s| n.saturating_add(s.amount.saturating_sub(s.leaving)))
        };
        let held: Vec<u8> = (0..good::COUNT).map(|g| held(g as u8)).collect();
        let t = self.veh.trade.get_mut(&b).unwrap();
        t.leave = t.orders.clone();
        for (o, h) in t.orders.iter_mut().zip(held) {
            if *o != ALWAYS {
                *o = o.saturating_sub(h);
            }
        }
    }

    /// Does trade building `b` work? A port needs its worker.
    pub(crate) fn trade_open(&self, b: Id) -> bool {
        let b = self.entities.building(b);
        b.is_some_and(|x| x.working && (x.worker_inside || !is_port(x.btype)))
    }

    /// Every tick: trade buildings look after their goods and bearers, their
    /// export slots ask for goods.
    pub(crate) fn trade_update(&mut self) {
        let ids: Vec<Id> = self.veh.trade.keys().copied().collect();
        for b in ids {
            let now = |every: u32, id: Id| (self.tick + id as u32) % every == 0;
            let asks: Vec<Id> = (self.veh.trade[&b].wanted.iter())
                .filter(|&(&p, &n)| n > 0 && now(crate::eco::PILE_TICKS, p))
                .map(|(&p, _)| p)
                .collect();
            let turn = now(PACE, b);
            let uid = self.veh.trade[&b].uid;
            if self.trade_awaited(b, uid) {
                continue;
            }
            if !self.trade_alive(b, uid) {
                self.trade_closed(b, true);
                self.veh.trade.remove(&b);
                continue;
            }
            if !self.trade_open(b) {
                if turn && self.entities.building(b).is_some_and(|x| !x.working) {
                    self.trade_closed(b, false);
                }
                continue;
            }
            for p in asks {
                if let Some(g) = self.entities.pile(p).map(|s| s.good).filter(|&g| g != 0) {
                    self.requests[g as usize].push(b);
                }
            }
            if !turn {
                continue;
            }
            self.trade_upgrade(b);
            let target = self.trade_target(b);
            // (a way there may be gone: then the goods wait here, and so does the bearer)
            let way = target != 0 && self.trade_possible(b, target);
            let target_open = way && self.trade_open(target);
            let most = self.trade_share(b);
            for g in 1..good::COUNT as u8 {
                self.trade_ask(b, g, most);
            }
            if target_open {
                self.trade_call(b, target);
            }
            if way {
                self.trade_load(b, target);
            }
            self.trade_unload(b);
            if self.tweaks.small_repairs {
                self.trade_make_room(b);
            }
            if target_open && self.tweaks.trade_both_ways {
                // whoever brought something is the first to take something back
                self.trade_call(b, target);
            }
            self.trade_tidy(b);
        }
    }

    /// The export slots of `b` for good `g`: what has been brought here counts,
    /// the rest is asked for in at most `most` slots.
    fn trade_ask(&mut self, b: Id, g: u8, most: usize) {
        let t = &self.veh.trade[&b];
        let i = g as usize;
        if t.orders[i] == 0 {
            return;
        }
        let pile = self.numbers().pile as u32;
        let mut exports = self.export_slots(b);
        exports.retain(|&p| self.entities.pile(p).is_some_and(|s| s.good == g));
        let under_way: u32 = exports
            .iter()
            .map(|&p| self.trade_wanted(p) as u32 + self.entities.pile(p).map_or(0, |s| s.coming as u32))
            .sum();
        let mut open = (t.orders[i] as u32).saturating_sub(under_way);
        if open == 0 {
            return;
        }
        let always = t.orders[i] == ALWAYS;
        let mut spare = self.trade_spare(b);
        // imports of this good travel on
        for p in t.imports.clone() {
            let n = match self.entities.pile(p) {
                Some(s) if s.good == g => s.amount,
                _ => 0,
            };
            if n == 0 || spare == 0 {
                continue;
            }
            spare -= 1;
            exports.push(p);
            let t = self.veh.trade.get_mut(&b).unwrap();
            t.imports.retain(|&x| x != p);
            if !always {
                let k = (n as u32).min(open);
                t.orders[i] = t.orders[i].saturating_sub(k as u8);
                open -= k;
            }
            if exports.len() >= most || open == 0 {
                return;
            }
        }
        // (the original fills none of them up again before one is empty: with a destination that has
        // no room either, neither side gets on any more)
        if exports.len() >= most && !self.tweaks.trade_both_ways && !self.tweaks.small_repairs {
            return;
        }
        for &p in &exports {
            let s = self.entities.pile(p).unwrap();
            let free = pile.saturating_sub(s.amount as u32 + s.coming as u32 + self.trade_wanted(p) as u32);
            let k = free.min(open);
            if k > 0 {
                *self.veh.trade.get_mut(&b).unwrap().wanted.entry(p).or_insert(0) += k as u8;
                open -= k;
            }
        }
        if open == 0 {
            return;
        }
        // new slots only for what the economy has
        let free: Vec<Id> = (self.trade_slots(b).into_iter())
            .filter(|&p| self.entities.pile(p).is_some_and(|s| s.good == 0))
            .collect();
        if free.is_empty() || self.trade_offer(b, g) == 0 {
            return;
        }
        for p in free {
            if exports.len() >= most || open == 0 || spare == 0 {
                return;
            }
            spare -= 1;
            let k = pile.min(open);
            self.entities.pile_mut(p).unwrap().good = g;
            let t = self.veh.trade.get_mut(&b).unwrap();
            t.imports.retain(|&x| x != p);
            t.wanted.insert(p, k as u8);
            exports.push(p);
            if !always {
                open -= k;
            }
        }
    }

    /// Whether trade building `b` gets `good` before the workshops (`Tweaks::trade_first`).
    pub(crate) fn trade_before(&self, b: Id, good: u8) -> bool {
        self.tweaks.trade_first && self.veh.trade.get(&b).is_some_and(|t| (1..ALWAYS).contains(&t.leave[usize::from(good)]))
    }

    /// Slots with one good for export at most. With `Tweaks::small_repairs` the goods that are to
    /// leave, and are there to be brought, share all of them.
    fn trade_share(&self, b: Id) -> usize {
        if !self.tweaks.small_repairs {
            return EXPORT_SLOTS;
        }
        let orders = &self.veh.trade[&b].orders;
        if orders.iter().all(|&n| n == 0) {
            return EXPORT_SLOTS;
        }
        let mut here = [false; good::COUNT];
        for p in self.export_slots(b) {
            if let Some(s) = self.entities.pile(p) {
                here[usize::from(s.good)] = true;
            }
        }
        let eco = self.entity_eco(b);
        let owner = self.entities.get(b).map_or(0, |e| e.owner);
        for e in self.entities.of(owner).filter(|e| e.alive) {
            if let Kind::Pile(p) = &e.kind {
                let g = usize::from(p.good);
                here[g] |= orders[g] > 0 && !here[g] && p.available() > 0 && self.pile_offered(e.id) && self.eco_of(e.pos) == eco;
            }
        }
        let goods = here[1..].iter().filter(|x| **x).count();
        (self.trade_slots(b).len() / goods.max(1)).max(1)
    }

    /// Goods that others send here find no place, as all of them are taken by such as nobody
    /// fetches (`Tweaks::small_repairs`): those of one slot are put beside the building, unless many
    /// of them lie there already.
    fn trade_make_room(&mut self, b: Id) {
        let mut waits = [false; good::COUNT];
        for (&from, t) in &self.veh.trade {
            if self.trade_target(from) != b || !self.trade_open(from) {
                continue;
            }
            for p in self.export_slots(from) {
                if let Some(s) = self.entities.pile(p).filter(|s| s.amount > 0) {
                    waits[usize::from(s.good)] |= t.leave[usize::from(s.good)] > 0;
                }
            }
        }
        for t in self.trips().iter().filter(|t| t.to == b && matches!(t.leg, leg::TO_TARGET | leg::UNLOADING)) {
            for (g, n) in self.trade_goods_of(t.id) {
                waits[usize::from(g)] |= n > 0;
            }
        }
        waits[0] = false;
        let stuck: Vec<usize> = (1..good::COUNT).filter(|&g| waits[g] && self.trade_space(b, g as u8) == 0).collect();
        let Some(flag) = self.flag_of(b).filter(|_| !stuck.is_empty()) else { return };
        let owner = self.entities.get(b).map_or(0, |e| e.owner);
        let mut about = [0u32; good::COUNT];
        for e in self.entities.of(owner).filter(|e| e.alive && e.pos.dist(flag) <= BESIDE.1) {
            if let Kind::Pile(p) = &e.kind {
                about[usize::from(p.good)] += if p.role == PileRole::Anywhere { u32::from(p.amount) } else { 0 };
            }
        }
        let limit = BESIDE.0 * self.numbers().pile as u32;
        let imports = &self.veh.trade[&b].imports;
        let mut slots = [0u8; good::COUNT];
        let mut lying: Vec<(Id, usize, u8)> = Vec::new();
        for &p in imports {
            if let Some(s) = self.entities.pile(p).filter(|s| s.good != 0) {
                slots[usize::from(s.good)] += 1;
                // (nobody is on his way to them, nor with more of them)
                if s.leaving == 0 && s.coming == 0 && s.amount > 0 {
                    lying.push((p, usize::from(s.good), s.amount));
                }
            }
        }
        // a slot of the good that has the most of them
        lying.retain(|&(_, g, n)| about[g] + u32::from(n) <= limit && stuck.iter().any(|&x| x != g));
        let Some(&(p, g, n)) = lying.iter().max_by_key(|&&(p, g, n)| (slots[g], n, std::cmp::Reverse(p))) else { return };
        self.entities.pile_mut(p).unwrap().amount = 0;
        self.release_slot_if_empty(p);
        self.veh.trade.get_mut(&b).unwrap().imports.retain(|&x| x != p);
        self.drop_goods(flag, g as u8, n);
    }

    /// How many more slots may take goods for export. While another trade building sends to
    /// this one, [`IMPORT_SLOTS`] stay free for that (`Tweaks::trade_both_ways`): in the
    /// original two that send to each other can fill up, and then nothing moves any more.
    fn trade_spare(&self, b: Id) -> usize {
        let sends = |(&from, t): (&Id, &TradeBuilding)| self.trade_target(from) == b && t.leave.iter().any(|&n| n > 0);
        if !self.tweaks.trade_both_ways || self.numbers().trade_outside != 0 || !self.veh.trade.iter().any(sends) {
            return usize::MAX;
        }
        let all = self.trade_slots(b).len();
        all.saturating_sub(IMPORT_SLOTS + self.export_slots(b).len())
    }

    /// Units of `g` the economy around `b` offers.
    fn trade_offer(&self, b: Id, g: u8) -> u32 {
        let eco = self.entity_eco(b);
        let owner = self.entities.get(b).map_or(0, |e| e.owner);
        (self.entities.of(owner))
            .filter_map(|e| match &e.kind {
                Kind::Pile(p) if e.alive && p.good == g => Some((e, p.available())),
                _ => None,
            })
            .filter(|(e, n)| *n > 0 && self.pile_offered(e.id) && self.eco_of(e.pos) == eco)
            .map(|(_, n)| n as u32)
            .sum()
    }

    /// All trade bearers under way.
    fn trips(&self) -> Vec<Trip> {
        let owner = |id: Id| self.entities.get(id).filter(|e| e.alive).map(|e| (e.owner, e.uid));
        let mut out: Vec<Trip> = Vec::new();
        for (&id, c) in &self.veh.couriers {
            let &Courier::Trade { uid, from, to, to_uid, phase, .. } = c else {
                continue;
            };
            if let Some((owner, _)) = owner(id).filter(|o| o.1 == uid) {
                out.push(Trip { id, owner, by: Bearer::Donkey, from, to, to_uid, leg: phase });
            }
        }
        for &id in self.veh.ids.keys() {
            let Some(v) = self.entities.vehicle(id) else {
                continue;
            };
            if let (Order::Trade(r), Some((owner, _))) = (&v.order, owner(id)) {
                let by = if is_wheeler(v.vtype) { Bearer::Cart } else { Bearer::Ship };
                out.push(Trip { id, owner, by, from: r.from, to: r.to, to_uid: r.to_uid, leg: r.phase });
            }
        }
        out
    }

    /// Call a bearer to `b` if there is something to carry and nobody comes.
    fn trade_call(&mut self, b: Id, target: Id) {
        let some = (self.export_slots(b).iter())
            .filter_map(|&p| self.entities.pile(p))
            .any(|s| s.amount > 0 || s.coming > 0);
        if !some {
            return;
        }
        let total: u32 = (self.veh.trade[&b].leave.iter().enumerate())
            .filter(|&(g, &n)| n > 0 && self.trade_room(target, g as u8) > 0)
            .map(|(_, &n)| n as u32)
            .sum();
        if total == 0 {
            return;
        }
        let port = |id: Id| self.entities.building(id).is_some_and(|x| is_port(x.btype));
        let ships = port(b) && port(target);
        // (the original's wait for those too who bring something: while they come, one
        // direction stands still, and two full places wait for each other for ever)
        let both = self.tweaks.trade_both_ways;
        let busy = self.trips().iter().any(|t| {
            (t.by == Bearer::Ship) == ships
                && (t.from == b && matches!(t.leg, leg::TO_SOURCE | leg::LOADING)
                    || !both && t.to == b && matches!(t.leg, leg::TO_TARGET | leg::UNLOADING))
        });
        if busy {
            return;
        }
        let order: &[Bearer] = match () {
            _ if ships => &[Bearer::Ship],
            _ if total <= self.numbers().donkey_load as u32 => &[Bearer::Donkey, Bearer::Cart],
            _ => &[Bearer::Cart, Bearer::Donkey],
        };
        for &by in order {
            if let Some(id) = self.nearest_bearer(b, by) {
                self.trade_send_for(b, by, id);
                return;
            }
        }
    }

    /// The nearest donkey, cart or transport ship without work.
    fn nearest_bearer(&self, b: Id, by: Bearer) -> Option<Id> {
        let owner = self.entities.get(b)?.owner;
        let at = if by == Bearer::Ship { self.dock_of(b)? } else { self.flag_of(b)? };
        let sector = self.land_sector(at);
        let near = |id: &Id| (self.entities.get(*id).map_or(i32::MAX, |e| e.pos.dist(at)), *id);
        let here = |id: Id| self.entities.get(id).is_some_and(|e| self.land_sector(e.pos) == sector);
        let sea = if by == Bearer::Ship { self.sea(at) } else { 0 };
        if by == Bearer::Donkey {
            return (self.entities.of(owner))
                .filter(|e| e.alive && e.owner == owner)
                .filter(|e| match &e.kind {
                    Kind::Settler(s) if s.stype == settler::DONKEY && !s.strike && s.carrying == 0 => {
                        match self.veh.couriers.get(&e.id) {
                            None => s.is_idle() && s.home == 0,
                            Some(Courier::Trade { phase, .. }) => *phase == leg::HOME,
                            Some(_) => false,
                        }
                    }
                    _ => false,
                })
                .map(|e| e.id)
                .filter(|&id| here(id))
                .min_by_key(near);
        }
        let vtype = if by == Bearer::Ship { vt::TRANSPORT } else { vt::CART };
        (self.vehicles_of(owner).into_iter())
            .filter(|&id| {
                self.entities.vehicle(id).is_some_and(|v| {
                    let free = match &v.order {
                        Order::None => true,
                        Order::Trade(r) => r.phase == leg::HOME,
                        _ => false,
                    };
                    v.vtype == vtype && !v.foundation && v.ready() && v.aboard == 0 && v.goods.is_empty() && free
                })
            })
            .filter(|&id| match by {
                Bearer::Ship => self.entities.get(id).is_some_and(|e| self.sea(e.pos) == sea),
                _ => here(id),
            })
            .min_by_key(near)
    }

    /// Bearer `id` comes to `b` to be loaded.
    fn trade_send_for(&mut self, b: Id, by: Bearer, id: Id) {
        let e = self.entities.get(id).unwrap();
        let (uid, home) = (e.uid, e.pos);
        if by == Bearer::Donkey {
            let trade = Courier::Trade {
                uid,
                from: b,
                to: 0,
                to_uid: 0,
                res: Vec::new(),
                load: Vec::new(),
                phase: leg::TO_SOURCE,
                home,
            };
            if self.veh.couriers.insert(id, trade).is_none() {
                self.start_activity(id, Activity::Courier);
            }
            return;
        }
        let run = Run {
            from: b,
            to: 0,
            to_uid: 0,
            phase: leg::TO_SOURCE,
            at: home,
            res: Vec::new(),
            home: Some(home),
        };
        self.entities.vehicle_mut(id).unwrap().order = Order::Trade(run);
        let trip = Trip { id, owner: 0, by, from: b, to: 0, to_uid: 0, leg: leg::TO_SOURCE };
        self.start_leg(&trip);
    }

    /// The bearer starts on the leg in `t`.
    fn start_leg(&mut self, t: &Trip) {
        if t.by == Bearer::Donkey {
            if let Some(Courier::Trade { from, to, to_uid, phase, .. }) = self.veh.couriers.get_mut(&t.id) {
                (*from, *to, *to_uid, *phase) = (t.from, t.to, t.to_uid, t.leg);
            }
            return;
        }
        let place = match t.leg {
            leg::TO_SOURCE => t.from,
            leg::TO_TARGET => t.to,
            _ => 0,
        };
        let goal = match t.by {
            _ if place == 0 => None,
            Bearer::Ship => self.dock_of(place),
            _ if t.leg == leg::TO_TARGET => self.arrival_of(place).map(|f| self.vehicle_goal_near(vt::CART, f)),
            _ => self.flag_of(place).map(|f| self.vehicle_goal_near(vt::CART, f)),
        };
        let Some(v) = self.entities.vehicle_mut(t.id) else {
            return;
        };
        if let Order::Trade(r) = &mut v.order {
            (r.from, r.to, r.to_uid, r.phase) = (t.from, t.to, t.to_uid, t.leg);
            r.at = goal.unwrap_or(r.at);
        }
        v.path.clear();
        self.heed(t.id);
    }

    fn trade_goods_of(&self, id: Id) -> Vec<(u8, u8)> {
        match (self.veh.couriers.get(&id), self.entities.vehicle(id)) {
            (Some(Courier::Trade { load, .. }), _) => load.clone(),
            (_, Some(v)) => v.goods.clone(),
            _ => Vec::new(),
        }
    }

    fn set_trade_goods(&mut self, id: Id, mut goods: Vec<(u8, u8)>) {
        goods.retain(|x| x.1 > 0);
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.goods = goods;
        } else if let Some(Courier::Trade { load, .. }) = self.veh.couriers.get_mut(&id) {
            let first = goods.first().map_or(0, |x| x.0);
            *load = goods;
            if let Some(s) = self.entities.settler_mut(id) {
                s.carrying = first;
            }
        }
    }

    /// Put down what bearer `id` carries.
    fn trade_drop(&mut self, id: Id) {
        let pos = self.entities.get(id).map_or(Pos::default(), |e| e.pos);
        for (g, n) in self.trade_goods_of(id) {
            self.drop_goods(pos, g, n);
        }
        self.set_trade_goods(id, Vec::new());
    }

    /// The bearer has no more to do: he puts down what he has and goes back to
    /// where he was called; a donkey only within his own land.
    fn trade_go_home(&mut self, t: &Trip) {
        self.trade_drop(t.id);
        let pos = self.entities.get(t.id).map_or(Pos::default(), |e| e.pos);
        let gone = Trip { from: 0, to: 0, to_uid: 0, leg: leg::HOME, ..*t };
        if t.by == Bearer::Donkey {
            let home = match self.veh.couriers.get(&t.id) {
                Some(&Courier::Trade { home, .. }) => home,
                _ => return,
            };
            if self.eco_of(home) == self.eco_of(pos) {
                self.start_leg(&gone);
            } else {
                self.veh.couriers.remove(&t.id);
                self.release_settler(t.id);
            }
            return;
        }
        let home = match self.entities.vehicle(t.id).map(|v| &v.order) {
            Some(Order::Trade(r)) => r.home,
            _ => return,
        };
        self.start_leg(&gone);
        if let Some(v) = self.entities.vehicle_mut(t.id) {
            match home.filter(|&h| h != pos) {
                Some(h) => {
                    if let Order::Trade(r) = &mut v.order {
                        r.at = h;
                    }
                }
                None => v.order = Order::None,
            }
        }
    }

    /// The destination is gone or closed: back to the source with everything.
    fn trade_turn_back(&mut self, t: &Trip) {
        let uid = self.veh.trade.get(&t.from).map_or(0, |x| x.uid);
        if t.from != 0 && self.trade_alive(t.from, uid) {
            self.start_leg(&Trip { from: 0, to: t.from, to_uid: uid, leg: leg::TO_TARGET, ..*t });
        } else {
            self.trade_go_home(t);
        }
    }

    /// Whether the player can call `t` back to `b`: on the way there to load something, or with
    /// goods to another place.
    fn can_turn(&self, t: &Trip, b: Id) -> bool {
        t.from == b && matches!(t.leg, leg::TO_SOURCE | leg::TO_TARGET)
    }

    /// So many are under way for trade building `b` and could be called back
    /// (`Tweaks::trade_both_ways`).
    pub fn trade_under_way(&self, b: Id) -> usize {
        if !self.tweaks.trade_both_ways || b == 0 {
            return 0;
        }
        self.trips().iter().filter(|t| self.can_turn(t, b)).count()
    }

    /// Those who carry something from `b` bring it back, those who were to fetch it go home.
    pub(crate) fn trade_call_back(&mut self, b: Id) {
        if !self.tweaks.trade_both_ways || b == 0 {
            return;
        }
        for t in self.trips() {
            if self.can_turn(&t, b) {
                if t.leg == leg::TO_SOURCE {
                    self.trade_go_home(&t);
                } else {
                    self.trade_turn_back(&t);
                }
            }
        }
    }

    /// Who is loaded at trade building `b`, has something already and could set out with it.
    fn trade_ready(&self, b: Id) -> Option<Trip> {
        let target = self.trade_target(b);
        if !self.tweaks.trade_both_ways || target == 0 || !self.trade_open(target) || !self.trade_possible(b, target) {
            return None;
        }
        self.trips().into_iter().find(|t| t.from == b && t.leg == leg::LOADING && self.trade_goods_of(t.id).iter().any(|x| x.1 > 0))
    }

    /// What he has who waits at trade building `b` for more, and how much he can take
    /// (`Tweaks::trade_both_ways`).
    pub fn trade_loaded_so_far(&self, b: Id) -> Option<(u32, u32)> {
        let t = self.trade_ready(b)?;
        Some((self.trade_goods_of(t.id).iter().map(|x| u32::from(x.1)).sum(), self.trade_load_limit(t.by)))
    }

    /// He does not wait any longer.
    pub(crate) fn trade_send_off(&mut self, b: Id) {
        if let Some(t) = self.trade_ready(b) {
            let to = self.trade_target(b);
            let to_uid = self.entities.get(to).map_or(0, |e| e.uid);
            self.start_leg(&Trip { to, to_uid, leg: leg::TO_TARGET, ..t });
        }
    }

    /// Trade building `b` is stopped (or `gone`): bearers on their way there
    /// turn round.
    fn trade_closed(&mut self, b: Id, gone: bool) {
        for t in self.trips() {
            let (out, home) = (t.from == b, t.to == b);
            match t.leg {
                leg::TO_SOURCE if out => self.trade_go_home(&t),
                leg::TO_TARGET if home => self.trade_turn_back(&t),
                leg::LOADING if out && gone => {
                    let to = self.veh.trade.get(&b).map_or((0, 0), |x| (x.target, x.target_uid));
                    if self.trade_alive(to.0, to.1) {
                        self.start_leg(&Trip { from: 0, to: to.0, to_uid: to.1, leg: leg::TO_TARGET, ..t });
                    } else {
                        self.trade_go_home(&t);
                    }
                }
                leg::UNLOADING if home && gone => self.trade_go_home(&t),
                _ => {}
            }
        }
    }

    /// Units a bearer takes.
    fn trade_load_limit(&self, by: Bearer) -> u32 {
        let n = self.numbers();
        match by {
            Bearer::Donkey => n.donkey_load as u32,
            Bearer::Cart => n.cart_load as u32,
            Bearer::Ship if n.ship_load > 0 => n.ship_load as u32,
            Bearer::Ship => {
                let piles = self.rules().config.int("Vehicle", "TransportShipMaxPiles", 8);
                piles.clamp(1, 64) as u32 * n.pile as u32
            }
        }
    }

    /// Load the bearer who stands at `b`; he leaves when he is full or
    /// nothing more comes for him.
    fn trade_load(&mut self, b: Id, target: Id) {
        let Some(trip) = self.trips().into_iter().find(|t| t.from == b && t.leg == leg::LOADING) else {
            return;
        };
        let (cap, pile) = (self.trade_load_limit(trip.by), self.numbers().pile as u32);
        let mut load = self.trade_goods_of(trip.id);
        let slots = self.export_slots(b);
        let left = |g: &Game, x: u8| g.veh.trade[&b].leave[x as usize];
        for &p in &slots {
            let s = self.entities.pile(p).unwrap();
            let (g, here) = (s.good, s.amount.saturating_sub(s.leaving));
            if self.trade_room(target, g) == 0 {
                continue;
            }
            let k = (here.min(left(self, g)) as u32).min(room(&load, g, cap, pile)) as u8;
            if k == 0 {
                continue;
            }
            self.entities.pile_mut(p).unwrap().amount -= k;
            match load.iter_mut().find(|x| x.0 == g) {
                Some(x) => x.1 += k,
                None => load.push((g, k)),
            }
            let n = &mut self.veh.trade.get_mut(&b).unwrap().leave[g as usize];
            if *n != ALWAYS {
                *n -= k;
            }
            if trip.by == Bearer::Cart {
                break; // one slot at a time
            }
        }
        // does more come for him?
        let more = slots.iter().any(|&p| {
            let s = self.entities.pile(p).unwrap();
            if left(self, s.good) == 0 || room(&load, s.good, cap, pile) == 0 || self.trade_room(target, s.good) == 0 {
                return false;
            }
            let wanted = self.trade_wanted(p) as u32;
            s.amount > 0 || s.coming > 0 || wanted > 0 && self.trade_offer(b, s.good) >= wanted
        });
        self.set_trade_goods(trip.id, load);
        if !more {
            let to_uid = self.entities.get(target).map_or(0, |e| e.uid);
            self.start_leg(&Trip { to: target, to_uid, leg: leg::TO_TARGET, ..trip });
        }
    }

    /// Unload the bearers who stand at `b`: each good into one slot at a time;
    /// what finds no room is put on the ground. With `trade.outside` all of it is, at once.
    fn trade_unload(&mut self, b: Id) {
        for t in self.trips().into_iter().filter(|t| t.to == b && t.leg == leg::UNLOADING) {
            let mut load = self.trade_goods_of(t.id);
            if self.numbers().trade_outside != 0 {
                self.trade_put_outside(b, &t, std::mem::take(&mut load));
            }
            for (g, n) in &mut load {
                *n -= self.trade_put(b, *g, *n);
                if *n > 0 && self.trade_space(b, *g) == 0 {
                    let at = self.flag_of(b).unwrap_or_default();
                    self.drop_goods(at, *g, std::mem::take(n));
                }
            }
            let done = load.iter().all(|x| x.1 == 0);
            self.set_trade_goods(t.id, load);
            if done {
                self.veh.events.push(VehEvent::TradeArrived { building: b, owner: t.owner });
                self.trade_go_home(&t);
            }
        }
    }

    /// What bearer `t` has brought is put down where he stands, that of a ship at the flag.
    fn trade_put_outside(&mut self, b: Id, t: &Trip, load: Vec<(u8, u8)>) {
        let own = self.entities.get(t.id).map(|e| e.pos).filter(|_| t.by != Bearer::Ship);
        let Some(at) = own.or_else(|| self.flag_of(b)) else { return };
        let btype = self.entities.building(b).map_or(0, |x| x.btype);
        for (g, n) in load {
            self.drop_goods(at, g, n);
            for _ in 0..n {
                crate::script_api::good_arrived(self, btype, g);
            }
        }
    }

    /// Put up to `n` units into one slot of trade building `b`; returns how many.
    fn trade_put(&mut self, b: Id, g: u8, n: u8) -> u8 {
        let pile = self.numbers().pile as u8;
        let slots = self.trade_slots(b);
        let open = |p: Id| {
            let s = self.entities.pile(p).unwrap();
            pile.saturating_sub(s.amount.saturating_add(s.coming).saturating_add(self.trade_wanted(p)))
        };
        let same = (slots.iter().copied())
            .find(|&p| self.entities.pile(p).is_some_and(|s| s.good == g) && open(p) > 0);
        let free = || slots.iter().copied().find(|&p| self.entities.pile(p).is_some_and(|s| s.good == 0));
        let (p, k) = match same {
            Some(p) => (p, n.min(open(p))),
            None => match free() {
                Some(p) => (p, n.min(pile)),
                None => return 0,
            },
        };
        if same.is_none() {
            self.entities.pile_mut(p).unwrap().good = g;
            if let Some(t) = self.trade_entry(b) {
                if !t.imports.contains(&p) {
                    t.imports.push(p);
                }
            }
        }
        self.entities.pile_mut(p).unwrap().amount += k;
        if !self.trade_unit_arrived(b, p, g, k) {
            let btype = self.entities.building(b).map_or(0, |x| x.btype);
            for _ in 0..k {
                crate::script_api::good_arrived(self, btype, g);
            }
        }
        k
    }

    /// Slots that ran empty are free again; what lies in an export slot and
    /// need not leave any more is offered here.
    fn trade_tidy(&mut self, b: Id) {
        for p in self.trade_slots(b) {
            self.release_slot_if_empty(p);
            let s = self.entities.pile(p).unwrap();
            let (g, n) = (s.good, s.amount);
            let t = self.veh.trade.get_mut(&b).unwrap();
            if g == 0 {
                t.imports.retain(|&x| x != p);
                t.wanted.remove(&p);
            } else if n > 0 && t.leave[g as usize] == 0 && !t.imports.contains(&p) {
                t.wanted.remove(&p);
                t.imports.push(p);
            }
        }
    }

    /// A soldier hits a loaded donkey or cart: the goods fall down, nobody is
    /// hurt.
    pub(crate) fn trade_robbed(&mut self, id: Id) {
        self.trade_drop(id);
        let Some(t) = self.trips().into_iter().find(|t| t.id == id && t.leg == leg::TO_TARGET) else {
            return;
        };
        if t.by == Bearer::Donkey {
            self.veh.couriers.remove(&id);
            self.release_settler(id);
        } else {
            self.trade_turn_back(&t);
        }
    }

    /// What a donkey has on its back.
    pub fn donkey_load(&self, id: Id) -> &[(u8, u8)] {
        match self.veh.couriers.get(&id) {
            Some(Courier::Trade { load, .. }) => load,
            _ => &[],
        }
    }

    /// Does `id` carry goods to a trade building? Only then he is worth an
    /// attack.
    pub(crate) fn trade_loaded(&self, id: Id) -> bool {
        match (self.veh.couriers.get(&id), self.entities.vehicle(id)) {
            (Some(Courier::Trade { load, phase, .. }), _) => *phase == leg::TO_TARGET && !load.is_empty(),
            (_, Some(v)) => !v.goods.is_empty(),
            _ => false,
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

    // ------------------------------------------------------------ vehicles

    /// A vehicle reached the goal of its trade run.
    pub(crate) fn vehicle_trade_arrived(&mut self, id: Id) {
        let Some(t) = self.trips().into_iter().find(|t| t.id == id) else {
            return;
        };
        let waits = |g: &mut Game, leg: u8| {
            if let Some(Order::Trade(r)) = g.entities.vehicle_mut(id).map(|v| &mut v.order) {
                r.phase = leg;
            }
        };
        match t.leg {
            leg::TO_SOURCE if self.is_trade(t.from) => {
                let res = match self.entities.vehicle_mut(id).map(|v| &mut v.order) {
                    Some(Order::Trade(r)) => std::mem::take(&mut r.res),
                    _ => Vec::new(),
                };
                if !res.is_empty() {
                    let load = self.take_reserved(&res);
                    self.set_trade_goods(id, load);
                }
                waits(self, leg::LOADING);
            }
            leg::TO_SOURCE => self.trade_go_home(&t),
            leg::TO_TARGET if self.trade_alive(t.to, t.to_uid) => {
                self.trade_entry(t.to);
                waits(self, leg::UNLOADING);
            }
            leg::TO_TARGET => self.trade_turn_back(&t),
            leg::HOME => self.entities.vehicle_mut(id).unwrap().order = Order::None,
            // a stray: its building is no trade building any more
            leg::LOADING if !self.is_trade(t.from) => self.trade_go_home(&t),
            leg::UNLOADING if !self.trade_alive(t.to, t.to_uid) => self.trade_go_home(&t),
            _ => {}
        }
    }

    fn is_trade(&self, b: Id) -> bool {
        self.veh.trade.get(&b).is_some_and(|t| self.trade_alive(b, t.uid))
    }

    /// No way: a ship with goods goes back to where it got them. Everything else, and a ship
    /// that cannot get back either, puts its goods down and is free.
    pub(crate) fn vehicle_trade_failed(&mut self, id: Id) {
        let trip = self.trips().into_iter().find(|t| t.id == id);
        if let Some(t) = trip.filter(|t| t.by == Bearer::Ship && t.leg == leg::TO_TARGET && t.from != 0) {
            let sea = |p: Option<Pos>| p.map_or(0, |p| self.sea(p));
            let back = sea(self.dock_of(t.from)) == sea(self.entities.get(id).map(|e| e.pos));
            if back && !self.trade_goods_of(id).is_empty() {
                self.trade_turn_back(&t);
                return;
            }
        }
        self.vehicle_trade_cancel(id);
        self.trade_drop(id);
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
        let Some(v) = self.entities.vehicle(id).filter(|_| !self.town_rests(owner)) else {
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
        let shots = self.numbers().shots_per_good(tribe, v.vtype, max) as i32;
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
        let Some(src) = self.nearest_offered_pile(owner, eco, g, pos, 0) else {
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
                            let tribe = g.entities.get(vehicle).map_or(0, |e| e.tribe);
                            let vtype = g.entities.vehicle(vehicle).map_or(0, |v| v.vtype);
                            let shots = g.numbers().shots_per_good(tribe, vtype, max);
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
                phase,
                home,
                ..
            } => {
                if !uid_ok(self, uid) {
                    self.veh.couriers.remove(&id);
                    return;
                }
                let owner = self.entities.get(id).map_or(0, |e| e.owner);
                let trip = Trip { id, owner, by: Bearer::Donkey, from, to, to_uid, leg: phase };
                let there = match phase {
                    leg::TO_SOURCE | leg::LOADING => self.is_trade(from),
                    leg::TO_TARGET | leg::UNLOADING => self.trade_alive(to, to_uid),
                    _ => true,
                };
                if !there {
                    match phase {
                        leg::TO_TARGET => self.trade_turn_back(&trip),
                        _ => self.trade_go_home(&trip),
                    }
                    self.sched.register(id, 1);
                    return;
                }
                let goal = match phase {
                    leg::TO_SOURCE => self.flag_of(from),
                    leg::TO_TARGET => self.arrival_of(to),
                    leg::HOME => Some(home),
                    _ => {
                        // he stands while the building loads or unloads him
                        self.sched.register(id, PACE);
                        return;
                    }
                };
                let Some(goal) = goal else {
                    self.courier_released(id);
                    return;
                };
                match self.courier_go(id, goal, wflag::CLOSE_ENOUGH) {
                    Ok(Some(t)) => self.sched.register(id, t),
                    Ok(None) if phase == leg::HOME => {
                        self.veh.couriers.remove(&id);
                        self.release_settler(id);
                    }
                    Ok(None) => {
                        if !res.is_empty() {
                            let load = self.take_reserved(&res);
                            if let Some(Courier::Trade { res, .. }) = self.veh.couriers.get_mut(&id) {
                                res.clear();
                            }
                            self.set_trade_goods(id, load);
                        }
                        let leg = if phase == leg::TO_SOURCE { leg::LOADING } else { leg::UNLOADING };
                        self.trade_entry(to);
                        self.start_leg(&Trip { leg, ..trip });
                        if let Some(s) = self.entities.settler_mut(id) {
                            s.anim = 0;
                            s.displacement = 10;
                        }
                        self.sched.register(id, PACE);
                    }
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
