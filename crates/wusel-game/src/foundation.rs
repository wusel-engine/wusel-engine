//! Foundation cart, "village founding": a cart carrying pioneers and
//! building goods that takes a small piece of land anywhere and unloads
//! there. Script-created carts are born loaded; a player's ordinary cart is
//! turned into one by the morph and then loads: pioneers and carriers walk
//! to it and board (`Courier::Board`), carriers bring the goods
//! (`Courier::Ammo`).

use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::trade::Courier;
use crate::vehicle::vt;

/// Land test: free own/unowned cells needed within radius 3.
pub const MIN_CELLS: usize = 28;
const SETTLER_PIONEER: u16 = 47;
/// Loading carts order settlers and goods every 16 ticks.
pub const LOAD_PERIOD: u32 = 16;

impl Game {
    pub fn is_foundation_cart(&self, id: Id) -> bool {
        self.entities
            .vehicle(id)
            .is_some_and(|v| v.vtype == vt::CART && v.foundation)
    }

    /// People a founding cart takes along (10).
    pub fn founding_people(&self) -> u16 {
        (self.numbers().founding_pioneers + self.numbers().founding_carriers) as u16
    }

    /// Script creation: fully loaded, 10 pioneers aboard.
    pub(crate) fn make_foundation_cart(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, tribe, pos, cart_uid) = (e.owner, e.tribe, e.pos, e.uid);
        let mut aboard = Vec::new();
        for _ in 0..self.founding_people() {
            let mut s = crate::entity::Settler::new(SETTLER_PIONEER);
            s.from = pos;
            s.visible = false;
            s.activity = crate::entity::Activity::Courier;
            let Some(p) = self.entities.create(owner, tribe, pos, Kind::Settler(s)) else {
                break;
            };
            let uid = self.entities.get(p).unwrap().uid;
            self.veh.couriers.insert(
                p,
                Courier::Aboard {
                    uid,
                    ferry: id,
                    ferry_uid: cart_uid,
                },
            );
            aboard.push((p, uid));
        }
        let cargo = self.numbers().founding_goods();
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.foundation = true;
            v.cargo = cargo.to_vec();
            v.passengers = aboard;
        }
    }

    /// Living settlers aboard of `stype`.
    fn aboard_of(&self, id: Id, stype: u16) -> u16 {
        self.entities.vehicle(id).map_or(0, |v| {
            v.passengers
                .iter()
                .filter(|&&(p, uid)| {
                    self.entities
                        .get(p)
                        .is_some_and(|e| e.alive && e.uid == uid)
                        && self.entities.settler(p).is_some_and(|s| s.stype == stype)
                })
                .count() as u16
        })
    }

    /// May walk: the pioneers (8) and all goods (14) are aboard.
    pub fn foundation_loaded(&self, id: Id) -> bool {
        let Some(v) = self.entities.vehicle(id) else {
            return false;
        };
        let goods: u32 = v.cargo.iter().map(|c| c.1 as u32).sum();
        let needed: u32 = self.numbers().founding_goods().iter().map(|c| c.1 as u32).sum();
        v.foundation && goods >= needed && self.aboard_of(id, SETTLER_PIONEER) >= self.numbers().founding_pioneers as u16
    }

    /// A living foundation cart that still loads (boarding target).
    pub(crate) fn foundation_loading(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| e.alive)
            && self
                .entities
                .vehicle(id)
                .is_some_and(|v| v.vtype == vt::CART && v.foundation && v.aboard == 0)
            && !self.foundation_loaded(id)
    }

    /// Morph test: `Err(None)` = not possible here (no own eco-sector, not
    /// an ordinary ready cart), `Err(Some(good))` = the eco-sector lacks
    /// that good (boards, stones, hammers in this order).
    pub fn foundation_morph_check(&self, id: Id) -> Result<u32, Option<u8>> {
        let e = self.entities.get(id).filter(|e| e.alive).ok_or(None)?;
        let v = self.entities.vehicle(id).ok_or(None)?;
        if v.vtype != vt::CART || v.foundation || !v.ready() || v.aboard != 0 {
            return Err(None);
        }
        if !self.world.inside(e.pos) || self.world.owner_at(e.pos) != e.owner {
            return Err(None);
        }
        let eco = self.eco_of(e.pos);
        if eco == 0 {
            return Err(None);
        }
        for (good, n) in self.numbers().founding_goods() {
            if self.eco_goods(eco, good) < n as u32 {
                return Err(Some(good));
            }
        }
        Ok(eco)
    }

    /// Goods offered in an eco-sector: available units of its
    /// offered piles.
    pub fn eco_goods(&self, eco: u32, good: u8) -> u32 {
        self.entities
            .iter()
            .filter(|e| e.alive)
            .filter_map(|e| match &e.kind {
                Kind::Pile(p) if p.good == good && self.pile_offered(e.id) => Some((e.pos, p)),
                _ => None,
            })
            .filter(|(pos, _)| self.eco_of(*pos) == eco)
            .map(|(_, p)| p.available() as u32)
            .sum()
    }

    /// `Command::MorphFoundationCart`.
    pub(crate) fn morph_foundation_cart(&mut self, id: Id) {
        match self.foundation_morph_check(id) {
            Ok(_) => {}
            Err(Some(good)) => {
                let e = self.entities.get(id).unwrap();
                let (owner, at) = (e.owner, e.pos);
                self.notice(owner, at, crate::notices::Notice::CartLacks(good));
                return;
            }
            Err(None) => return,
        }
        if matches!(
            self.entities.vehicle(id).map(|v| &v.order),
            Some(crate::vehicle::Order::Trade(_))
        ) {
            self.vehicle_trade_cancel(id);
        }
        self.stop_vehicle(id);
        let cargo = self.numbers().founding_goods();
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.order = crate::vehicle::Order::None;
            v.path.clear();
            v.path_goal = None;
            v.foundation = true;
            v.passengers.clear();
            v.cargo = cargo.map(|(g, _)| (g, 0)).to_vec();
        }
        self.sched.register(id, LOAD_PERIOD);
        if self.script.setup.tutorial {
            self.script_event(crate::script::event::CREATE_FOUNDATION_CART, &[]);
        }
    }

    /// Settlers walking to cart `id` to board, of `stype`.
    fn boarding_to(&self, id: Id, stype: u16) -> u16 {
        self.veh
            .couriers
            .iter()
            .filter(|(p, c)| {
                matches!(c, Courier::Board { ferry, .. } if *ferry == id)
                    && self.entities.settler(**p).is_some_and(|s| s.stype == stype)
            })
            .count() as u16
    }

    /// Units of `good` carriers are bringing to vehicle `id`.
    fn goods_coming(&self, id: Id, good: u8) -> u32 {
        self.veh
            .couriers
            .values()
            .filter(|c| matches!(c, Courier::Ammo { vehicle, good: g, .. } if *vehicle == id && *g == good))
            .count() as u32
    }

    /// A carrier delivered one unit of cargo.
    pub(crate) fn foundation_good_arrived(&mut self, id: Id, good: u8) {
        if let Some(v) = self.entities.vehicle_mut(id) {
            match v.cargo.iter_mut().find(|c| c.0 == good) {
                Some(c) => c.1 = c.1.saturating_add(1),
                None => v.cargo.push((good, 1)),
            }
        }
    }

    /// Every 16 ticks while loading: order the missing pioneers (nearest
    /// free ones of the owner in the cart's walking sector, any
    /// distance), carriers (nearest free of the eco-sector) and goods.
    /// Cancelled orders are simply re-issued: the counts are recomputed.
    pub(crate) fn foundation_orders(&mut self, id: Id) {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else {
            return;
        };
        let (owner, pos, uid) = (e.owner, e.pos, e.uid);
        let tick = self.tick;
        let sector = self.tiling().sector(&self.world, pos);
        let board = |g: &mut Game, s: Id| {
            let suid = g.entities.get(s).unwrap().uid;
            let d = g.entities.get(s).unwrap().pos.dist(pos).max(0) as u32;
            g.mil.units.remove(&s);
            g.veh.couriers.insert(
                s,
                Courier::Board {
                    uid: suid,
                    ferry: id,
                    ferry_uid: uid,
                    at: pos,
                    until: tick + crate::ferry::BOARD_TIMEOUT + 40 * d,
                },
            );
            g.start_activity(s, crate::entity::Activity::Courier);
        };
        let missing = (self.numbers().founding_pioneers as u16)
            .saturating_sub(self.aboard_of(id, SETTLER_PIONEER) + self.boarding_to(id, SETTLER_PIONEER));
        if missing > 0 {
            let mut free: Vec<(i32, Id)> = self
                .entities
                .of(owner)
                .filter(|p| p.alive && p.owner == owner)
                .filter(|p| self.entities.settler(p.id).is_some_and(|s| s.stype == SETTLER_PIONEER))
                .filter(|p| !self.veh.couriers.contains_key(&p.id) && self.may_board(p.id))
                .filter(|p| self.tiling().sector(&self.world, p.pos) == sector)
                .map(|p| (p.pos.dist(pos), p.id))
                .collect();
            free.sort();
            for &(_, s) in free.iter().take(missing as usize) {
                board(self, s);
            }
        }
        let eco = self.eco_of(pos);
        if eco == 0 {
            return;
        }
        let missing = (self.numbers().founding_carriers as u16).saturating_sub(
            self.aboard_of(id, crate::ids::settler::CARRIER) + self.boarding_to(id, crate::ids::settler::CARRIER),
        );
        for _ in 0..missing {
            let Some(c) = self.nearest_free(owner, eco, crate::ids::settler::CARRIER, pos) else {
                break;
            };
            board(self, c);
        }
        for (good, need) in self.numbers().founding_goods() {
            let have = self
                .entities
                .vehicle(id)
                .and_then(|v| v.cargo.iter().find(|c| c.0 == good))
                .map_or(0, |c| c.1 as u32);
            let missing = (need as u32).saturating_sub(have + self.goods_coming(id, good));
            for _ in 0..missing {
                if !self.send_good_to_vehicle(id, owner, eco, good) {
                    break;
                }
            }
        }
    }

    /// Cells of the radius-3 area in the cart's walking sector.
    fn foundation_area(&self, id: Id) -> Option<(u8, Vec<Pos>)> {
        let e = self.entities.get(id).filter(|e| e.alive)?;
        let v = self.entities.vehicle(id)?;
        if !v.foundation || v.aboard != 0 {
            return None;
        }
        let sector = |p: Pos| self.tiling().sector(&self.world, p);
        let s0 = sector(e.pos);
        let cells = Spiral::get()
            .up_to(3)
            .iter()
            .map(|s| e.pos.offset(s.dx as i32, s.dy as i32))
            .filter(|&c| self.world.inside(c) && sector(c) == s0)
            .collect();
        Some((e.owner, cells))
    }

    /// Land test: ≥ 28 own or unowned cells free for a settler.
    pub fn can_found(&self, id: Id) -> bool {
        let Some((owner, cells)) = self.foundation_area(id) else {
            return false;
        };
        cells
            .iter()
            .filter(|&&c| {
                let o = self.world.owner[self.world.idx(c)];
                (o == 0 || o == owner) && self.world.free(c)
            })
            .count()
            >= MIN_CELLS
    }

    /// Found the settlement: take the land, let the settlers out, drop the
    /// cargo and the recycled boards, remove the cart.
    pub(crate) fn found_settlement(&mut self, player: u8, id: Id) {
        if !self.can_found(id) || self.entities.get(id).is_none_or(|e| e.owner != player) {
            return;
        }
        let Some((owner, cells)) = self.foundation_area(id) else {
            return;
        };
        let mut changed = Vec::new();
        for c in cells {
            let i = self.world.idx(c);
            if self.world.owner[i] == 0 {
                self.world.owner[i] = owner;
                changed.push(c);
            }
        }
        self.apply_owner_changes(&changed, &[]);
        self.unload_foundation(id);
        let pos = self.entities.get(id).unwrap().pos;
        self.destroy_vehicle(id, 0);
        self.drop_goods(pos, 7, self.numbers().founding_recycled as u8);
    }

    /// Settlers out two cells behind the cart, cargo as piles (steps
    /// 4–5; also when the cart is destroyed on land).
    pub(crate) fn unload_foundation(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let pos = e.pos;
        let Some(v) = self.entities.vehicle_mut(id) else {
            return;
        };
        let dir = v.dir as usize;
        let passengers = std::mem::take(&mut v.passengers);
        let cargo = std::mem::take(&mut v.cargo);
        let sp = Spiral::get();
        let behind = sp.entries[8 + (dir + 3) % 6];
        let start = pos.offset(behind.dx as i32, behind.dy as i32);
        for (p, uid) in passengers {
            if !self.entities.get(p).is_some_and(|e| e.alive && e.uid == uid) {
                continue;
            }
            let cell = sp
                .up_to(8)
                .iter()
                .map(|s| start.offset(s.dx as i32, s.dy as i32))
                .find(|&c| self.world.inside(c) && self.world.free(c) && !self.is_water(c));
            match cell {
                Some(c) => {
                    self.put_ashore(p, c);
                }
                None => {
                    self.veh.couriers.remove(&p);
                    self.remove_from_map(p);
                }
            }
        }
        for (good, n) in cargo {
            self.drop_goods(pos, good, n);
        }
    }
}
