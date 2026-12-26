//! Workshops: vehicle hall and shipyard build vehicles from boards and iron
//! bars by player order.

use crate::entity::{Activity, Building, Id, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{building, good, settler, task};
use crate::notices::Notice;
use crate::production::Next;
use crate::trade::{ALWAYS, Courier};
use crate::vehicle::{is_ship, vt};
use wusel_formats::gamedata::BuildingInfo;
use serde::{Deserialize, Serialize};

/// Orders and the vehicle under construction of one workshop.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Workshop {
    pub uid: u32,
    /// Order count per vehicle type: 0..99, [`ALWAYS`].
    pub orders: [u8; vt::COUNT],
    /// Vehicle under construction (0 = none) and its uid.
    pub current: Id,
    pub current_uid: u32,
    /// Last vehicle type started (round robin over the orders).
    pub last: u8,
}

pub fn is_shipyard(btype: u16) -> bool {
    building::canonical(btype) == building::SHIPYARDA
}

pub fn is_vehicle_hall(btype: u16) -> bool {
    btype == building::VEHICLEHALL
}

/// Vehicle types a workshop builds.
pub fn products(btype: u16) -> &'static [u8] {
    if is_shipyard(btype) {
        &[vt::WARSHIP, vt::FERRY, vt::TRANSPORT]
    } else if is_vehicle_hall(btype) {
        &[vt::WARMACHINE, vt::CART]
    } else {
        &[]
    }
}

/// How many are ordered after a change by `delta`: 0..99, or [`ALWAYS`] if it is that much at once.
pub fn ordered(now: u8, delta: i16) -> u8 {
    if delta >= i16::from(ALWAYS) || (now >= ALWAYS && delta >= 0) {
        return ALWAYS;
    }
    i16::from(now).saturating_add(delta).clamp(0, 99) as u8
}

impl Game {
    fn workshop_entry(&mut self, id: Id) -> Option<&mut Workshop> {
        let uid = self.entities.get(id).filter(|e| e.alive)?.uid;
        let w = self.veh.workshops.entry(id).or_default();
        if w.uid != uid {
            *w = Workshop {
                uid,
                ..Default::default()
            };
        }
        Some(w)
    }

    /// Orders of a workshop (UI).
    pub fn workshop(&self, id: Id) -> Option<&Workshop> {
        let w = self.veh.workshops.get(&id)?;
        self.entities
            .get(id)
            .is_some_and(|e| e.alive && e.uid == w.uid)
            .then_some(w)
    }

    /// `Command::WorkshopOrder`.
    pub(crate) fn workshop_order(&mut self, id: Id, vtype: u8, delta: i16) {
        let Some(b) = self.entities.building(id) else {
            return;
        };
        if (b.site.is_some() && !self.tweaks.site_settings) || !products(b.btype).contains(&vtype) {
            return;
        }
        if delta > 0 && self.entities.get(id).is_some_and(|e| self.is_forbidden_vehicle(e.owner, vtype)) {
            return;
        }
        let Some(w) = self.workshop_entry(id) else {
            return;
        };
        let o = &mut w.orders[vtype as usize];
        *o = ordered(*o, delta);
    }

    /// Position of the PRODUCE_VIRTUAL node of the board job (where the
    /// worker builds), absolute.
    fn produce_pos(&self, at: Pos, info: &BuildingInfo, tribe: u8) -> Pos {
        let rules = self.rules();
        info.anim_lists
            .first()
            .and_then(|&l| rules.data.job(tribe as usize, l))
            .and_then(|nodes| nodes.iter().find(|n| n.task == task::PRODUCE_VIRTUAL))
            .map_or(at, |n| at.offset(n.x, n.y))
    }

    /// Where the next vehicle of `vtype` is built: next to the worker's
    /// building spot (land) or at the shipyard's berth.
    fn workshop_spot(&self, id: Id, vtype: u8) -> Option<Pos> {
        let e = self.entities.get(id)?;
        let b = self.entities.building(id)?;
        let info = self.building_info(e.tribe, b.btype)?;
        let p = self.produce_pos(e.pos, &info, e.tribe);
        let sp = Spiral::get();
        if is_ship(vtype) {
            // its berth, once the last one has left
            let berth = self.berth_of(id)?;
            if self.ship_nav(berth) == 1 {
                return (self.world.map_obj[self.world.idx(berth)] == 0).then_some(berth);
            }
            // (one of an old savegame that stands too far from deep water)
            let cells = sp
                .up_to(14)
                .iter()
                .map(|s| p.offset(s.dx as i32, s.dy as i32));
            let mut fallback = None;
            for c in cells {
                if !self.is_water(c) || self.world.map_obj[self.world.idx(c)] != 0 {
                    continue;
                }
                if self.ship_nav(c) > 0 {
                    return Some(c);
                }
                if fallback.is_none() && c.dist(p) <= 4 {
                    fallback = Some(c);
                }
            }
            fallback
        } else {
            let cells: Vec<Pos> = sp
                .up_to(5)
                .iter()
                .map(|s| p.offset(s.dx as i32, s.dy as i32))
                .filter(|&c| c != p && self.wheeler_fits(c, 0))
                .collect();
            let off_house = |c: &Pos| {
                (0..7u8).all(|k| {
                    let q = if k == 6 { *c } else { c.step(k) };
                    self.world.flags[self.world.idx(q)] & crate::world::flag::BUILDING == 0
                })
            };
            cells
                .iter()
                .copied()
                .find(off_house)
                .or(cells.first().copied())
        }
    }

    /// WORK_CHECK of a workshop: start a vehicle when an order exists and
    /// its spot is free, then one material job per cycle.
    pub(crate) fn workshop_next(&mut self, id: Id, b: &Building, info: &BuildingInfo) -> Next {
        self.ensure_water();
        let Some((owner, _tribe)) = self.entities.get(id).map(|e| (e.owner, e.tribe)) else {
            return Next::Wait(31);
        };
        let Some(w) = self.workshop_entry(id).cloned() else {
            return Next::Wait(31);
        };
        let mut current = w.current;
        let cur_ok = current != 0
            && self
                .entities
                .get(current)
                .is_some_and(|e| e.alive && e.uid == w.current_uid)
            && self.entities.vehicle(current).is_some_and(|v| !v.ready());
        if !cur_ok {
            current = 0;
            // next ordered type, round robin after the last one started
            let prods = products(b.btype);
            let start = prods.iter().position(|&t| t == w.last).map_or(0, |i| i + 1);
            let pick = (0..prods.len())
                .map(|k| prods[(start + k) % prods.len()])
                .find(|&t| w.orders[t as usize] > 0 && !self.is_forbidden_vehicle(owner, t));
            if let Some(vtype) = pick {
                if let Some(spot) = self.workshop_spot(id, vtype) {
                    if let Some(vid) = self.create_vehicle(owner, vtype, spot) {
                        if is_ship(vtype) {
                            let lies = crate::shore::ship_lies(b.btype).unwrap_or_else(|| self.rng.modulo(6) as u8);
                            if let Some(v) = self.entities.vehicle_mut(vid) {
                                v.dir = lies;
                            }
                        }
                        let tribe = self.tribe_of(owner);
                        let need = self.vehicle_info(tribe, vtype).map_or([1, 1], |i| {
                            [i.boards.clamp(0, 255) as u8, i.iron.clamp(0, 255) as u8]
                        });
                        let uid = self.entities.get(vid).unwrap().uid;
                        if let Some(v) = self.entities.vehicle_mut(vid) {
                            v.need = if need == [0, 0] { [1, 0] } else { need };
                            v.workshop = id;
                        }
                        let ws = self.workshop_entry(id).unwrap();
                        let left = &mut ws.orders[vtype as usize];
                        *left -= u8::from(*left != ALWAYS);
                        ws.current = vid;
                        ws.current_uid = uid;
                        ws.last = vtype;
                        current = vid;
                    }
                }
            }
            if current == 0 {
                if let Some(ws) = self.workshop_entry(id) {
                    ws.current = 0;
                }
                return Next::Wait(31);
            }
        }
        let need = self.entities.vehicle(current).unwrap().need;
        for (k, g) in [(0usize, good::BOARD), (1, good::IRONBAR)] {
            if need[k] == 0 {
                continue;
            }
            let has = b.piles.iter().any(|&p| {
                self.entities.pile(p).is_some_and(|x| {
                    x.role == PileRole::Deliver && x.good == g && x.available() > 0
                })
            });
            if has {
                if let Some(&list) = info.anim_lists.get(k) {
                    return Next::Job(list, None);
                }
            }
        }
        Next::Wait(31)
    }

    /// PRODUCE_VIRTUAL of a workshop worker: the carried unit is built into
    /// the vehicle under construction.
    pub(crate) fn workshop_produce(&mut self, building: Id, carried: u8) {
        let Some(w) = self.veh.workshops.get(&building).cloned() else {
            return;
        };
        let alive = self
            .entities
            .get(w.current)
            .is_some_and(|e| e.alive && e.uid == w.current_uid);
        if !alive {
            return;
        }
        let Some(v) = self.entities.vehicle_mut(w.current) else {
            return;
        };
        match carried {
            good::BOARD => v.need[0] = v.need[0].saturating_sub(1),
            good::IRONBAR => v.need[1] = v.need[1].saturating_sub(1),
            _ => return,
        }
        if v.need == [0, 0] && v.vtype == vt::CART {
            // the workshop stays busy with it until a donkey stands before it
            v.no_donkey = true;
            self.sched.register(w.current, 1);
        } else if v.ready() {
            v.workshop = 0;
            v.next_periodic = 0;
            let vid = w.current;
            if let Some(ws) = self.veh.workshops.get_mut(&building) {
                ws.current = 0;
            }
            self.vehicle_completed(vid);
        }
    }

    /// A built cart looks every 16 ticks for the nearest free donkey that can walk to it.
    pub(crate) fn call_donkey(&mut self, cart: Id) {
        self.sched.register(cart, 16);
        let Some((owner, at, uid)) = self.entities.get(cart).map(|e| (e.owner, e.pos, e.uid)) else {
            return;
        };
        if self.veh.couriers.values().any(|c| matches!(c, Courier::Harness { cart: c, .. } if *c == cart)) {
            return;
        }
        let sector = self.tiling().sector(&self.world, at);
        let donkey = self
            .entities
            .of(owner)
            .filter(|e| e.alive && e.owner == owner)
            .filter(|e| {
                self.entities.settler(e.id).is_some_and(|s| {
                    s.stype == settler::DONKEY && s.is_idle() && s.home == 0 && s.carrying == 0 && !s.strike
                })
            })
            .filter(|e| self.tiling().sector(&self.world, e.pos) == sector)
            .min_by_key(|e| (e.pos.dist(at), e.id))
            .map(|e| (e.id, e.uid));
        let Some((donkey, donkey_uid)) = donkey else {
            self.notice(owner, at, Notice::NoDonkey);
            return;
        };
        self.veh.couriers.insert(donkey, Courier::Harness { uid: donkey_uid, cart, cart_uid: uid });
        self.start_activity(donkey, Activity::Courier);
        let tribe = self.tribe_of(owner);
        self.notice(owner, at, Notice::Vehicle { vtype: vt::CART, tribe });
    }

    /// The donkey stands before the cart and is part of it from now on.
    pub(crate) fn harness(&mut self, donkey: Id, cart: Id) {
        self.veh.couriers.remove(&donkey);
        self.remove_from_map(donkey);
        let Some(v) = self.entities.vehicle_mut(cart) else {
            return;
        };
        v.no_donkey = false;
        v.next_periodic = 0;
        let hall = std::mem::take(&mut v.workshop);
        if let Some(ws) = self.veh.workshops.get_mut(&hall).filter(|w| w.current == cart) {
            ws.current = 0;
        }
        self.vehicle_completed(cart);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_end_unless_wanted_always() {
        assert_eq!([ordered(0, 5), ordered(97, 5), ordered(3, -5)], [5, 99, 0]);
        // (two clicks at once are not more than 99)
        assert_eq!(ordered(ordered(95, 4), 4), 99);
        assert_eq!([ordered(7, 100), ordered(ALWAYS, 1), ordered(ALWAYS, -100)], [ALWAYS, ALWAYS, 0]);
        assert_eq!(ordered(ALWAYS, -1), 99);
    }
}
