//! Vehicles: war machines, carts and ships.
//!
//! A vehicle is an entity of kind `Kind::Vehicle`; everything else (pending
//! hits, workshops, trade, couriers, boarding) lives in `Game::veh`. Ferries
//! are in ferry.rs, workshop production in workshop.rs, trade in trade.rs.

use crate::entity::{Id, Kind};
use crate::ferry::SHORE_DIST;
use crate::game::{Command, Game};
use crate::grid::{DIRS, Pos, Spiral, direction_of, opposite};
use crate::military::{MilEvent, tf};
use crate::happened::Happened;
use crate::notices::Notice;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};
use std::sync::Arc;

/// Vehicle types (`VehicleInfo.xml` ids).
pub mod vt {
    pub const WARSHIP: u8 = 1;
    pub const FERRY: u8 = 2;
    pub const TRANSPORT: u8 = 3;
    pub const WARMACHINE: u8 = 4;
    pub const CART: u8 = 5;
    /// Script alias of the cart (`Vehicles.FOUNDATION_CART`).
    pub const FOUNDATION_CART: i32 = 1030;
    pub const COUNT: usize = 6;
}

pub fn is_ship(t: u8) -> bool {
    matches!(t, vt::WARSHIP | vt::FERRY | vt::TRANSPORT)
}

/// Wheeled vehicles occupy seven cells.
pub fn is_wheeler(t: u8) -> bool {
    matches!(t, vt::WARMACHINE | vt::CART)
}

pub fn is_armed(t: u8) -> bool {
    matches!(t, vt::WARSHIP | vt::WARMACHINE)
}

/// Warrior type of a vehicle: 8 war machine, 9 other vehicle, 10
/// warship, 11 other ship.
pub fn warrior_type(t: u8) -> u8 {
    match t {
        vt::WARMACHINE => 8,
        vt::CART => 9,
        vt::WARSHIP => 10,
        _ => 11,
    }
}

/// Sub-direction (16 steps clockwise from east) of each walk
/// direction.
pub const TURN_SUB: [u8; 6] = [0, 2, 6, 8, 10, 14];

impl Vehicle {
    /// Face direction `n`, turning through the sub-directions;
    /// returns the ticks the turn takes (0 if no turn).
    pub fn turn_to(&mut self, n: u8, tick: u32) -> u32 {
        let o = self.dir % 6;
        let n = n % 6;
        if n == o {
            return 0;
        }
        let d = n as i32 - o as i32;
        let cw = (d > 0 && d <= 3) || d < -3;
        let (so, sn) = (TURN_SUB[o as usize] as i32, TURN_SUB[n as usize] as i32);
        let steps = if cw { sn - so } else { so - sn }.rem_euclid(16);
        self.dir = n;
        self.turn_start = tick;
        self.turn_ccw = !cw;
        self.turn_sub = (so + if cw { 1 } else { -1 }).rem_euclid(16) as u8;
        self.turn_ticks = (steps - 1) as u8;
        self.turn_ticks as u32
    }

    /// Sub-direction shown at tick `t` while turning, `None` when not.
    pub fn turn_sub_at(&self, t: u32) -> Option<u8> {
        let k = t.checked_sub(self.turn_start)?;
        if k >= self.turn_ticks as u32 {
            return None;
        }
        let k = k as i32 * if self.turn_ccw { -1 } else { 1 };
        Some((self.turn_sub as i32 + k).rem_euclid(16) as u8)
    }
}

/// Seats of a ferry a wheeled vehicle takes, a settler takes one (from the
/// shipped scripts' loads).
pub const WHEELER_LOAD: u8 = 5;
/// Boarding distance between a passenger on the shore and the ferry.
pub const BOARD_DIST: i32 = 6;
/// A ship can land passengers when walkable land is within this ring.
pub const LANDING_RING: usize = 5;
/// Ticks the lightning of the Vikings' war machine plays (its pictures).
const HAMMER_TICKS: u32 = 31;
/// Ticks between a vehicle's periodic updates (ammunition, repair).
pub const PERIODIC: u32 = 40;

/// Idle ships nearer than this to another ship drift apart.
const SHIP_ROOM: i32 = 10;
/// Ticks until an idle ship looks around again.
const SHIP_IDLE: u32 = 8;

/// So far a cart or war machine looks for a place away from houses.
const LEAVES: usize = 15;

/// What a vehicle is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Order {
    #[default]
    None,
    /// Drive/sail to a cell.
    Move(Pos),
    /// Forced target of a war machine/warship.
    Attack { target: Id, uid: u32 },
    /// A wheeled vehicle drives to `at` on the shore and boards `ferry`.
    Board { ferry: Id, uid: u32, at: Pos },
    /// Trade run between two trade buildings (trade.rs).
    Trade(crate::trade::Run),
    /// A ferry sails to `at` and lets everybody out there, on the shore nearest to the place `to`.
    Unload { at: Pos, to: Pos },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vehicle {
    pub vtype: u8,
    pub dir: u8,
    /// Previous cell and timing of the current step (rendering).
    pub from: Pos,
    pub step_start: u32,
    pub step_ticks: u8,
    /// Boards and iron bars still missing while under construction
    /// (workshop); `[0, 0]` = ready.
    pub need: [u8; 2],
    /// Workshop building it (0 = none).
    pub workshop: Id,
    /// A cart is built, but has no donkey yet.
    #[serde(default)]
    pub no_donkey: bool,
    /// Shots left (Viking machines use mana instead).
    pub ammo: u16,
    pub auto_ammo: bool,
    /// Ammunition units carriers are bringing.
    pub ammo_coming: u8,
    pub order: Order,
    /// Planned path (directions, last element = next step) and its goal.
    pub path: Vec<u8>,
    pub path_goal: Option<Pos>,
    pub waits: u8,
    /// Held target and its unique id.
    pub target: Id,
    pub target_uid: u32,
    pub reload_until: u32,
    pub next_full: u32,
    pub next_periodic: u32,
    /// Pending missile launch (fire delay after aiming), 0 = none.
    pub fire_at: u32,
    pub fire_target: Id,
    pub fire_uid: u32,
    /// Tick the last shot started (fire animation).
    pub fired: u32,
    /// Turn in progress (rendering): tick it started, the sub-direction
    /// shown at once, its sense and the ticks it lasts.
    pub turn_start: u32,
    pub turn_sub: u8,
    pub turn_ccw: bool,
    pub turn_ticks: u8,
    /// Ferry passengers: settlers and wheeled vehicles (entity id, uid).
    pub passengers: Vec<(Id, u32)>,
    /// Transport ship / cart load: (good, units).
    pub goods: Vec<(u8, u8)>,
    /// Wheeled vehicle aboard this ferry (0 = on the map).
    pub aboard: Id,
    /// Foundation cart: its cargo (good, units); the settlers aboard
    /// are in `passengers`.
    #[serde(default)]
    pub foundation: bool,
    #[serde(default)]
    pub cargo: Vec<(u8, u8)>,
}

impl Vehicle {
    pub fn new(vtype: u8) -> Self {
        Vehicle {
            vtype,
            dir: 2,
            from: Pos::default(),
            step_start: 0,
            step_ticks: 0,
            need: [0, 0],
            workshop: 0,
            no_donkey: false,
            ammo: 0,
            auto_ammo: true,
            ammo_coming: 0,
            order: Order::None,
            path: Vec::new(),
            path_goal: None,
            waits: 0,
            target: 0,
            target_uid: 0,
            reload_until: 0,
            next_full: 0,
            next_periodic: 0,
            fire_at: 0,
            fire_target: 0,
            fire_uid: 0,
            fired: 0,
            turn_start: 0,
            turn_sub: 0,
            turn_ccw: false,
            turn_ticks: 0,
            passengers: Vec::new(),
            goods: Vec::new(),
            aboard: 0,
            foundation: false,
            cargo: Vec::new(),
        }
    }

    /// Finished and not aboard a ferry.
    pub fn ready(&self) -> bool {
        self.need == [0, 0] && !self.no_donkey
    }

    /// The cart carries something: goods in its trade slots, foundation cargo
    /// or settlers aboard (drawn as a loaded cart).
    pub fn loaded(&self) -> bool {
        self.goods.iter().any(|g| g.1 > 0)
            || self.cargo.iter().any(|c| c.1 > 0)
            || !self.passengers.is_empty()
    }
}

/// A missile on its way.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
    pub at: u32,
    pub target: Id,
    pub uid: u32,
    pub damage: i32,
    pub owner: u8,
    pub vtype: u8,
}

/// Per-player vehicle statistics: per vehicle type.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VehStats {
    pub produced: [u32; vt::COUNT],
    pub kills: [u32; vt::COUNT],
    pub losses: [u32; vt::COUNT],
}

/// Cosmetic events for the client (not saved, cleared every tick).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VehEvent {
    /// A vehicle was finished at a workshop.
    Built { id: Id, owner: u8, vtype: u8 },
    /// A vehicle was destroyed (sinking ship, broken war machine).
    Destroyed { at: Pos, owner: u8, vtype: u8 },
    /// A war machine/warship fired (fire animation, sound).
    Fired { id: Id, at: Pos, to: Pos },
    /// Goods arrived by trade.
    TradeArrived { building: Id, owner: u8 },
}

/// Navigability of water cells for ships (derived from the world): 0 =
/// not navigable, 1 = open water, 2 = navigable near the shore (avoided
/// by the path cost).
#[derive(Clone, Default)]
pub struct WaterMap {
    pub nav: Vec<u8>,
    /// Which water a navigable cell belongs to, from 1 on; 0 = not navigable. Ships get from
    /// one cell to another only within the same.
    sea: Vec<u32>,
    /// What `nav` was computed from: [`water_kind`] of every cell.
    wet: Vec<u8>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct VehicleState {
    /// All vehicle entities (id → uid), in id order.
    pub ids: BTreeMap<Id, u32>,
    pub hits: Vec<Hit>,
    pub stats: Vec<VehStats>,
    /// Workshop orders and the vehicle under construction (workshop.rs).
    pub workshops: BTreeMap<Id, crate::workshop::Workshop>,
    /// Market places and ports with orders/destination (trade.rs).
    pub trade: BTreeMap<Id, crate::trade::TradeBuilding>,
    /// Settlers under `Activity::Courier` (trade.rs).
    pub couriers: BTreeMap<Id, crate::trade::Courier>,
    #[serde(skip)]
    pub water: Option<Arc<WaterMap>>,
    #[serde(skip)]
    pub events: Vec<VehEvent>,
}

/// Result of a vehicle walk tick.
pub(crate) enum VWalk {
    Stepped(u32),
    Waiting,
    Arrived,
    Failed,
}

/// Whether a tribe's war machines need no ammunition: each shot costs mana.
pub fn shoots_with_mana(tribe: u8) -> bool {
    tribe == 1 || crate::folk::get(tribe).is_some_and(|f| f.ammo.is_none())
}

/// Water without rocks in it. Weed, reed and wrecks are only to look at.
pub(crate) fn is_water_cell(g: &Game, i: usize) -> bool {
    ground::is_water(g.world.ground[i]) && !crate::shore::is_rock(&g.world, i)
}

/// Bit 0 = water for ships, bit 1 = closed by a reef, a port or a shipyard.
fn water_kind(g: &Game, i: usize) -> u8 {
    u8::from(is_water_cell(g, i)) | u8::from(crate::shore::is_shut(&g.world, i)) << 1
}

impl Game {
    // ------------------------------------------------------------ data

    pub fn vehicle_info(&self, tribe: u8, vtype: u8) -> Option<wusel_formats::gamedata::VehicleInfo> {
        let rules = self.rules.as_ref()?;
        let t = if tribe as usize >= rules.data.vehicles.len() || tribe == 3 {
            0
        } else {
            tribe as usize
        };
        rules.data.vehicles[t]
            .get(&(vtype as i32))
            .or_else(|| rules.data.vehicles[0].get(&(vtype as i32)))
            .cloned()
    }

    /// Full hit points: the file value halved (the loader stores it
    /// doubled).
    pub fn vehicle_max_hp(&self, tribe: u8, vtype: u8) -> i32 {
        self.vehicle_info(tribe, vtype)
            .map_or(75, |i| (i.hitpoints / 4).max(1))
    }

    /// Ammunition good of a tribe's war machines/warships (none: Viking mana).
    pub fn ammo_good(tribe: u8) -> Option<u8> {
        match tribe {
            0 => Some(crate::ids::good::AMMO),
            2 => Some(17), // GOOD_GUNPOWDER
            4 => Some(40), // GOOD_EXPLOSIVEARROW
            _ => crate::folk::get(tribe)?.ammo,
        }
    }

    fn viking_shot_cost(&self) -> u32 {
        self.rules()
            .config
            .int("MAGIC", "VikingWarmachineShotCost", 15)
            .max(1) as u32
    }

    /// Shots a vehicle can fire now (Viking: mana / shot cost).
    pub fn shots_left(&self, id: Id) -> u32 {
        let Some(e) = self.entities.get(id) else {
            return 0;
        };
        let Some(v) = self.entities.vehicle(id) else {
            return 0;
        };
        if shoots_with_mana(e.tribe) {
            let mana = self
                .players
                .get(e.owner.saturating_sub(1) as usize)
                .map_or(0, |p| p.mana);
            mana / self.viking_shot_cost()
        } else {
            v.ammo as u32
        }
    }

    pub fn max_ammo(&self, id: Id) -> u16 {
        let Some(e) = self.entities.get(id) else {
            return 0;
        };
        let Some(v) = self.entities.vehicle(id) else {
            return 0;
        };
        self.vehicle_info(e.tribe, v.vtype)
            .map_or(0, |i| i.max_ammo.clamp(0, 255) as u16)
    }

    fn veh_stats(&mut self, player: u8) -> Option<&mut VehStats> {
        let n = self.players.len();
        if self.veh.stats.len() < n {
            self.veh.stats.resize(n, VehStats::default());
        }
        self.veh.stats.get_mut(player.wrapping_sub(1) as usize)
    }

    /// Live vehicle with this uid.
    pub fn vehicle_alive(&self, id: Id, uid: u32) -> bool {
        self.entities
            .get(id)
            .is_some_and(|e| e.alive && e.uid == uid && matches!(e.kind, Kind::Vehicle(_)))
    }

    /// Vehicles of a player (on the map or aboard), id order.
    pub fn vehicles_of(&self, player: u8) -> Vec<Id> {
        self.veh
            .ids
            .iter()
            .filter(|&(&id, &uid)| {
                self.vehicle_alive(id, uid)
                    && self.entities.get(id).is_some_and(|e| e.owner == player)
            })
            .map(|(&id, _)| id)
            .collect()
    }

    // ------------------------------------------------------------ water

    /// Build the ship navigability map if the ground changed (derived).
    pub fn ensure_water(&mut self) {
        // Ground changes (roads, levelling, footprints) almost never touch
        // water: only a changed cell whose water-ness flipped forces the
        // full-map distance rebuild (1M cells on a 1024² map).
        if let (Some(w), Some(dirty)) = (&self.veh.water, &self.world.ground_dirty) {
            if w.wet.len() == self.world.cells()
                && dirty
                    .iter()
                    .all(|&i| w.wet[i as usize] == water_kind(self, i as usize))
            {
                self.world.ground_dirty.as_mut().unwrap().clear();
                return;
            }
        }
        let cells = self.world.cells();
        // hex BFS distance to the nearest non-water cell, capped at 5
        let mut dist = vec![255u8; cells];
        let mut queue = std::collections::VecDeque::new();
        for i in 0..cells {
            if !is_water_cell(self, i) || self.world.near_edge(self.world.pos(i), 2) {
                dist[i] = 0;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let d = dist[i];
            if d >= 5 {
                continue;
            }
            let p = self.world.pos(i);
            for &(dx, dy) in &DIRS {
                let q = p.offset(dx, dy);
                if self.world.inside(q) {
                    let j = self.world.idx(q);
                    if dist[j] > d + 1 {
                        dist[j] = d + 1;
                        queue.push_back(j);
                    }
                }
            }
        }
        let nav: Vec<u8> = dist
            .iter()
            .enumerate()
            .map(|(i, &d)| match d {
                _ if crate::shore::is_shut(&self.world, i) => 0,
                0..=2 => 0,
                3 | 4 => 2,
                _ => 1,
            })
            .collect();
        let mut sea = vec![0u32; cells];
        let mut seas = 0;
        for i in 0..cells {
            if nav[i] == 0 || sea[i] != 0 {
                continue;
            }
            seas += 1;
            sea[i] = seas;
            queue.push_back(i);
            while let Some(i) = queue.pop_front() {
                let p = self.world.pos(i);
                for q in DIRS.iter().map(|&(dx, dy)| p.offset(dx, dy)).filter(|&q| self.world.inside(q)) {
                    let j = self.world.idx(q);
                    // (the wall of peace parts the water, too)
                    if nav[j] != 0 && sea[j] == 0 && self.world.side.get(i) == self.world.side.get(j) {
                        sea[j] = seas;
                        queue.push_back(j);
                    }
                }
            }
        }
        let wet = (0..cells).map(|i| water_kind(self, i)).collect();
        self.veh.water = Some(Arc::new(WaterMap { nav, sea, wet }));
        self.world.ground_dirty = Some(Vec::new());
    }

    /// Ship navigability of a cell (0 = not navigable).
    pub fn ship_nav(&self, c: Pos) -> u8 {
        if !self.world.inside(c) {
            return 0;
        }
        self.veh
            .water
            .as_ref()
            .and_then(|w| w.nav.get(self.world.idx(c)).copied())
            .unwrap_or(0)
    }

    /// The water a ship on `c` sails: the number of the navigable one there or right beside
    /// it. 0 = none (or not known yet, see [`Game::ensure_water`]).
    pub fn sea(&self, c: Pos) -> u32 {
        let Some(w) = &self.veh.water else {
            return 0;
        };
        (Spiral::get().up_to(3).iter())
            .map(|e| c.offset(e.dx as i32, e.dy as i32))
            .filter(|&c| self.world.inside(c))
            .map(|c| w.sea[self.world.idx(c)])
            .find(|&s| s != 0)
            .unwrap_or(0)
    }

    pub fn is_water(&self, c: Pos) -> bool {
        self.world.inside(c) && is_water_cell(self, self.world.idx(c))
    }

    /// Walkable land within `LANDING_RING` of a ship: it may land passengers.
    pub fn at_landing(&self, p: Pos) -> bool {
        Spiral::get().up_to(LANDING_RING).iter().any(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            self.world.inside(c) && !self.world.blocked(c) && !self.is_water(c)
        })
    }

    // ------------------------------------------------------------ cells

    /// Centre of the wheeled vehicle whose marker is on `c`.
    fn marker_center(&self, c: Pos) -> Option<Pos> {
        let m = self.world.map_obj[self.world.idx(c)];
        (1..=6).contains(&m).then(|| c.step(opposite(m as u8 - 1)))
    }

    /// Cell usable by (a part of) wheeled vehicle `me` standing at `mine`.
    fn wheeler_cell_ok(&self, c: Pos, me: Id, mine: Option<Pos>) -> bool {
        if !self.world.inside(c) || self.world.blocked(c) {
            return false;
        }
        let o = self.world.map_obj[self.world.idx(c)];
        o == 0 || (me != 0 && o == me) || (mine.is_some() && self.marker_center(c) == mine)
    }

    /// The seven cells of a wheeled vehicle centred on `c` are usable.
    pub fn wheeler_fits(&self, c: Pos, me: Id) -> bool {
        let mine = self.entities.get(me).filter(|_| me != 0).map(|e| e.pos);
        self.wheeler_cell_ok(c, me, mine)
            && (0..6).all(|d| self.wheeler_cell_ok(c.step(d), me, mine))
    }

    /// Catapult tiling: no blocked land within hex radius 2.
    pub fn wheeler_passable(&self, c: Pos) -> bool {
        Spiral::get().up_to(2).iter().all(|e| {
            let q = c.offset(e.dx as i32, e.dy as i32);
            self.world.inside(q) && !self.world.blocked(q)
        })
    }

    pub(crate) fn ship_fits(&self, c: Pos, me: Id) -> bool {
        if !self.is_water(c) {
            return false;
        }
        let o = self.world.map_obj[self.world.idx(c)];
        o == 0 || o == me
    }

    /// A cell near `at` where a vehicle of `vtype` can be put (spiral).
    pub fn vehicle_cell_near(&self, vtype: u8, at: Pos, radius: usize) -> Option<Pos> {
        let sp = Spiral::get().up_to(radius);
        let cells = sp.iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        if is_ship(vtype) {
            let mut fallback = None;
            for c in cells {
                if !self.ship_fits(c, 0) {
                    continue;
                }
                if self.ship_nav(c) > 0 {
                    return Some(c);
                }
                if fallback.is_none() && c.dist(at) <= 3 {
                    fallback = Some(c);
                }
            }
            fallback
        } else {
            let all: Vec<Pos> = cells.collect();
            all.iter()
                .copied()
                .find(|&c| self.wheeler_fits(c, 0) && self.wheeler_passable(c))
                .or_else(|| all.iter().copied().find(|&c| self.wheeler_fits(c, 0)))
        }
    }

    /// Put a vehicle's id (and the six markers of a wheeler) on the map.
    pub(crate) fn place_vehicle(&mut self, id: Id, pos: Pos, wheeler: bool) {
        let i = self.world.idx(pos);
        self.world.map_obj[i] = id;
        if wheeler {
            for d in 0..6u8 {
                let c = pos.step(d);
                if self.world.inside(c) {
                    let j = self.world.idx(c);
                    if self.world.map_obj[j] == 0 {
                        self.world.map_obj[j] = Id::from(d) + 1;
                    }
                }
            }
        }
    }

    pub(crate) fn lift_vehicle(&mut self, id: Id, pos: Pos, wheeler: bool) {
        if !self.world.inside(pos) {
            return;
        }
        let i = self.world.idx(pos);
        if self.world.map_obj[i] == id {
            self.world.map_obj[i] = 0;
        }
        if wheeler {
            for d in 0..6u8 {
                let c = pos.step(d);
                if self.world.inside(c) {
                    let j = self.world.idx(c);
                    if self.world.map_obj[j] == Id::from(d) + 1 {
                        self.world.map_obj[j] = 0;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ creation

    /// Create a vehicle entity on `pos` (placed on the map, not scheduled).
    pub(crate) fn create_vehicle(&mut self, player: u8, vtype: u8, pos: Pos) -> Option<Id> {
        if !(1..=5).contains(&vtype) || player == 0 || player as usize > self.players.len() {
            return None;
        }
        let tribe = self.tribe_of(player);
        let mut v = Vehicle::new(vtype);
        v.from = pos;
        v.step_start = self.tick;
        let id = self.entities.create(player, tribe, pos, Kind::Vehicle(v))?;
        let hp = self.vehicle_max_hp(tribe, vtype);
        let e = self.entities.get_mut(id)?;
        e.health = hp;
        let uid = e.uid;
        self.veh.ids.insert(id, uid);
        self.place_vehicle(id, pos, is_wheeler(vtype));
        Some(id)
    }

    /// A vehicle put on the map by a script fits exactly on `at`: a ship
    /// needs open water without a ship on it, a wheeled one free ground
    /// around it.
    pub fn vehicle_fits_at(&mut self, vtype: u8, at: Pos) -> bool {
        if !self.world.inside(at) {
            return false;
        }
        self.ensure_water();
        if is_ship(vtype) {
            self.ship_nav(at) == 1 && self.world.map_obj[self.world.idx(at)] == 0
        } else {
            self.wheeler_fits(at, 0) && self.wheeler_passable(at)
        }
    }

    /// A ready vehicle near `at` (map chunk 7, script `AddVehicle`);
    /// `dir` outside 0..6 (−1) = random.
    pub fn add_vehicle(&mut self, player: u8, vtype: u8, at: Pos, dir: i32) -> Option<Id> {
        if !self.world.inside(at) {
            return None;
        }
        self.ensure_water();
        let pos = self.vehicle_cell_near(vtype, at, 8)?;
        let id = self.create_vehicle(player, vtype, pos)?;
        // −1 (map chunk 7, most scripts): a random facing from the game
        // generator, drawn when the vehicle is created (AddVehicle)
        let dir = if (0..6).contains(&dir) {
            dir as u8
        } else {
            self.rng.modulo(6) as u8
        };
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.dir = dir;
        }
        self.sched.register(id, 1);
        Some(id)
    }

    /// A vehicle under construction became ready (workshop.rs).
    pub(crate) fn vehicle_completed(&mut self, id: Id) {
        let Some((owner, vtype)) = self
            .entities
            .get(id)
            .and_then(|e| Some((e.owner, self.entities.vehicle(id)?.vtype)))
        else {
            return;
        };
        if let Some(s) = self.veh_stats(owner) {
            s.produced[vtype as usize] += 1;
        }
        self.veh.events.push(VehEvent::Built { id, owner, vtype });
        self.happens_to(id, |player, unit, at| Happened::VehicleMade { player, unit, vtype, at });
        if vtype != vt::CART {
            let tribe = self.tribe_of(owner);
            self.notice_for(id, Notice::Vehicle { vtype, tribe });
        }
        self.sched.register(id, 1);
    }

    /// The vehicle is destroyed: passengers drown, statistics.
    pub fn destroy_vehicle(&mut self, id: Id, killer: u8) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        if !e.alive {
            return;
        }
        let (owner, pos) = (e.owner, e.pos);
        let Some(v) = self.entities.vehicle(id).cloned() else {
            return;
        };
        self.happens_to(id, |player, unit, at| Happened::VehicleGone { player, unit, vtype: v.vtype, at, by: killer });
        if v.aboard == 0 {
            self.lift_vehicle(id, pos, is_wheeler(v.vtype));
        }
        if is_ship(v.vtype) {
            self.notice(owner, pos, Notice::ShipSunk);
        }
        if killer != 0 && killer != owner {
            if let Some(s) = self.veh_stats(killer) {
                s.kills[v.vtype as usize] += 1;
            }
            if let Some(s) = self.veh_stats(owner) {
                s.losses[v.vtype as usize] += 1;
            }
            if let Some(p) = self.mil_player(killer) {
                p.kills += 1;
            }
            if let Some(p) = self.mil_player(owner) {
                p.losses += 1;
            }
        }
        // a foundation cart on land lets its settlers out and drops its
        // cargo; aboard a ferry they go down with it
        let v = if v.foundation && v.aboard == 0 {
            self.unload_foundation(id);
            self.entities.vehicle(id).cloned().unwrap_or(v)
        } else {
            v
        };
        // passengers go down with the ship
        for &(p, uid) in &v.passengers {
            if self
                .entities
                .get(p)
                .is_some_and(|e| e.alive && e.uid == uid)
            {
                if matches!(
                    self.entities.get(p).map(|e| &e.kind),
                    Some(Kind::Vehicle(_))
                ) {
                    self.destroy_vehicle(p, 0);
                } else {
                    self.veh.couriers.remove(&p);
                    self.remove_from_map(p);
                }
            }
        }
        // cargo of a cart on land is dropped
        if !is_ship(v.vtype) && v.aboard == 0 {
            for &(g, n) in &v.goods {
                self.drop_goods(pos, g, n);
            }
        }
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
            e.health = 0;
        }
        self.veh.ids.remove(&id);
        self.veh.events.push(VehEvent::Destroyed {
            at: pos,
            owner,
            vtype: v.vtype,
        });
        self.sched.bury(id);
        self.vehicle_gone(id);
    }

    /// Drop references of other records to a vanished vehicle.
    fn vehicle_gone(&mut self, id: Id) {
        for w in self.veh.workshops.values_mut() {
            if w.current == id {
                w.current = 0;
            }
        }
        self.couriers_vehicle_gone(id);
    }

    // ------------------------------------------------------------ pathing

    /// A* over cells for ships (navigable water) and wheeled vehicles
    /// (catapult clearance). Returns the path as a stack of directions
    /// (last = first step); unreachable goals give the path to the nearest
    /// reached cell.
    fn vehicle_path(&self, id: Id, start: Pos, goal: Pos, avoid: bool) -> Option<Vec<u8>> {
        let ship = self.entities.vehicle(id).is_some_and(|v| is_ship(v.vtype));
        self.route(ship, id, start, goal, avoid)
    }

    /// [`Game::vehicle_path`] for a kind of vehicle; `id` may be 0.
    pub(crate) fn route(&self, ship: bool, id: Id, start: Pos, goal: Pos, avoid: bool) -> Option<Vec<u8>> {
        let w = &self.world;
        let n = w.w;
        // (a port was built around it: it may get out of the closed water, but no ship into it)
        let shut = |c: Pos| crate::shore::is_shut(w, w.idx(c));
        let trapped = ship && w.inside(start) && shut(start);
        let crosses = self.may_cross(id);
        let cost = |c: Pos| -> Option<u32> {
            if !w.inside(c) || !crosses && w.walled_off(start, c) {
                return None;
            }
            let near_start = c.dist(start) <= 3;
            if ship {
                let nav = self.ship_nav(c);
                let o = w.map_obj[w.idx(c)];
                if avoid && o != 0 && o != id && c.dist(start) <= 8 {
                    return None;
                }
                match nav {
                    1 => Some(16),
                    2 => Some(40),
                    _ if shut(c) => trapped.then_some(64),
                    _ if near_start && self.is_water(c) => Some(64),
                    _ => None,
                }
            } else {
                if avoid && c.dist(start) <= 8 && !self.wheeler_fits(c, id) {
                    return None;
                }
                if self.wheeler_passable(c) {
                    Some(16)
                } else if near_start && self.wheeler_fits(c, id) {
                    Some(48)
                } else {
                    None
                }
            }
        };
        let idx = |p: Pos| (p.y * n + p.x) as u32;
        let pos_of = |i: u32| Pos::new(i as i32 % n, i as i32 / n);
        let h = |p: Pos| 16 * p.dist(goal) as u32;
        let mut open: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();
        // cell → (g, direction we came in with, 255 = start)
        let mut best: HashMap<u32, (u32, u8)> = HashMap::new();
        let si = idx(start);
        best.insert(si, (0, 255));
        open.push(Reverse((h(start), 0, si)));
        let mut seq = 0u32;
        let mut closest = (h(start), si);
        let mut expanded = 0u32;
        let mut found = None;
        while let Some(Reverse((_, _, ci))) = open.pop() {
            let c = pos_of(ci);
            let (g, _) = best[&ci];
            if c == goal {
                found = Some(ci);
                break;
            }
            expanded += 1;
            if expanded > 60_000 {
                break;
            }
            let hc = h(c);
            if hc < closest.0 {
                closest = (hc, ci);
            }
            for d in 0..6u8 {
                let q = c.step(d);
                let Some(k) = cost(q) else { continue };
                let qi = idx(q);
                let ng = g + k;
                if best.get(&qi).is_none_or(|b| ng < b.0) {
                    best.insert(qi, (ng, d));
                    seq += 1;
                    open.push(Reverse((ng + h(q), seq, qi)));
                }
            }
        }
        let end = found.unwrap_or(closest.1);
        if end == si {
            return if found.is_some() {
                Some(Vec::new())
            } else {
                None
            };
        }
        let mut dirs = Vec::new();
        let mut c = end;
        while c != si {
            let (_, d) = best[&c];
            dirs.push(d);
            c = idx(pos_of(c).step(opposite(d)));
            if dirs.len() > 100_000 {
                return None;
            }
        }
        Some(dirs)
    }

    /// Nearest cell to `to` a vehicle of `vtype` can drive/sail to.
    pub fn vehicle_goal_near(&self, vtype: u8, to: Pos) -> Pos {
        let r = 20;
        let sp = Spiral::get().up_to(r);
        let ok = |c: Pos| {
            if is_ship(vtype) {
                self.ship_nav(c) > 0
            } else {
                self.world.inside(c) && self.wheeler_passable(c)
            }
        };
        sp.iter()
            .map(|e| to.offset(e.dx as i32, e.dy as i32))
            .find(|&c| ok(c) && !(self.world.inside(to) && self.world.walled_off(to, c)))
            .unwrap_or(to)
    }

    /// One step toward `goal` (for vehicles).
    pub(crate) fn vehicle_walk(&mut self, id: Id, goal: Pos) -> VWalk {
        if let Some(left) = self.step_left(id) {
            return VWalk::Stepped(left);
        }
        let Some(pos) = self.entities.get(id).map(|e| e.pos) else {
            return VWalk::Failed;
        };
        let Some(v) = self.entities.vehicle(id).cloned() else {
            return VWalk::Failed;
        };
        if pos == goal {
            let v = self.entities.vehicle_mut(id).unwrap();
            v.path.clear();
            v.path_goal = None;
            v.waits = 0;
            return VWalk::Arrived;
        }
        let wheeler = is_wheeler(v.vtype);
        if v.path.is_empty() || v.path_goal != Some(goal) {
            let avoid = v.waits > 0;
            match self.vehicle_path(id, pos, goal, avoid) {
                Some(p) if !p.is_empty() => {
                    let vm = self.entities.vehicle_mut(id).unwrap();
                    vm.path = p;
                    vm.path_goal = Some(goal);
                }
                _ => {
                    let vm = self.entities.vehicle_mut(id).unwrap();
                    vm.path.clear();
                    vm.path_goal = None;
                    // stuck next to an occupied goal counts as arrived
                    if pos.dist(goal) <= 2 {
                        vm.waits = 0;
                        return VWalk::Arrived;
                    }
                    if vm.waits < 30 && avoid {
                        vm.waits += 1;
                        return VWalk::Waiting;
                    }
                    vm.waits = 0;
                    return VWalk::Failed;
                }
            }
        }
        let d = *self.entities.vehicle(id).unwrap().path.last().unwrap();
        let to = pos.step(d);
        let mut ok = if wheeler {
            self.wheeler_fits(to, id)
        } else {
            self.ship_fits(to, id)
        };
        if !ok && wheeler {
            // idle settlers make room
            for k in 0..7u8 {
                let c = if k == 6 { to } else { to.step(k) };
                if !self.world.inside(c) {
                    continue;
                }
                let o = self.world.map_obj[self.world.idx(c)];
                if o >= 7 && o != id && self.entities.settler(o).is_some() {
                    self.push_aside(o, pos);
                }
            }
            ok = self.wheeler_fits(to, id);
        }
        if !ok {
            let vm = self.entities.vehicle_mut(id).unwrap();
            vm.waits = vm.waits.saturating_add(1);
            if vm.waits % 4 == 0 {
                vm.path.clear(); // re-plan around the obstacle
            }
            if vm.waits > 8 && pos.dist(goal) <= 2 {
                vm.waits = 0;
                vm.path.clear();
                vm.path_goal = None;
                return VWalk::Arrived;
            }
            if vm.waits > 40 {
                vm.waits = 0;
                vm.path.clear();
                vm.path_goal = None;
                return VWalk::Failed;
            }
            return VWalk::Waiting;
        }
        self.lift_vehicle(id, pos, wheeler);
        self.place_vehicle(id, to, wheeler);
        let tick = self.tick;
        let ticks = self.numbers().vehicle_step[v.vtype as usize % 6] as u8;
        let e = self.entities.get_mut(id).unwrap();
        e.pos = to;
        let turn = if let Kind::Vehicle(vm) = &mut e.kind {
            vm.path.pop();
            vm.waits = 0;
            // the turn delays the step
            let turn = vm.turn_to(d, tick);
            vm.from = pos;
            vm.step_start = tick + turn;
            vm.step_ticks = ticks;
            turn
        } else {
            0
        };
        // passengers travel along
        for (p, _) in v.passengers {
            if let Some(e) = self.entities.get_mut(p) {
                e.pos = to;
            }
        }
        VWalk::Stepped(ticks as u32 + turn)
    }

    pub(crate) fn stop_vehicle(&mut self, id: Id) {
        if let Some(v) = self.entities.vehicle_mut(id) {
            v.path.clear();
            v.path_goal = None;
            v.waits = 0;
        }
    }

    // ------------------------------------------------------------ update

    pub fn update_vehicle(&mut self, id: Id) {
        let Some(v) = self.entities.vehicle(id).cloned() else {
            return;
        };
        if v.no_donkey {
            self.call_donkey(id);
            return;
        }
        if !v.ready() || v.aboard != 0 {
            return;
        }
        // a foundation cart that is still loading waits (a move order stays
        // parked) and orders its settlers and goods
        if v.foundation && !self.foundation_loaded(id) {
            self.foundation_orders(id);
            self.sched.register(id, crate::foundation::LOAD_PERIOD);
            return;
        }
        let tick = self.tick;
        let mut wait = 20u32;
        if v.fire_at != 0 {
            if tick >= v.fire_at {
                self.vehicle_launch(id);
            } else {
                wait = wait.min(v.fire_at - tick);
            }
        }
        if tick >= v.next_periodic {
            self.vehicle_periodic(id);
            if let Some(v) = self.entities.vehicle_mut(id) {
                v.next_periodic = tick + PERIODIC;
            }
        }
        if !self.entities.get(id).is_some_and(|e| e.alive) {
            return;
        }
        let mut goal = None;
        if is_armed(v.vtype) {
            let (hold, g, w) = self.vehicle_combat(id);
            wait = wait.min(w);
            // a player's move order is obeyed even with a target in range
            let moving = matches!(
                self.entities.vehicle(id).map(|v| &v.order),
                Some(Order::Move(_) | Order::Board { .. } | Order::Trade(_) | Order::Unload { .. })
            );
            if hold && !moving {
                self.stop_vehicle(id);
                self.sched.register(id, wait.max(1));
                return;
            }
            goal = g;
        }
        let order = self.entities.vehicle(id).map(|v| v.order.clone());
        let goal = goal.or(match &order {
            Some(Order::Move(p)) => Some(*p),
            Some(Order::Board { at, .. } | Order::Unload { at, .. }) => Some(*at),
            Some(Order::Trade(run)) => Some(run.at),
            _ => None,
        });
        if let Some(goal) = goal {
            match self.vehicle_walk(id, goal) {
                VWalk::Stepped(t) => wait = t,
                VWalk::Waiting => wait = 3,
                VWalk::Arrived => {
                    self.vehicle_arrived(id);
                    wait = wait.min(2);
                }
                VWalk::Failed => {
                    self.vehicle_failed(id);
                    wait = wait.min(10);
                }
            }
        } else if matches!(order, Some(Order::None)) {
            let pos = self.entities.get(id).map(|e| e.pos);
            let to = if is_ship(v.vtype) {
                wait = wait.min(SHIP_IDLE);
                pos.and_then(|p| self.ship_drift(id, p))
            } else {
                pos.and_then(|p| self.off_the_yard(p))
            };
            if let Some(to) = to {
                if let VWalk::Stepped(t) = self.vehicle_walk(id, to) {
                    wait = t;
                }
                self.stop_vehicle(id);
            }
        }
        if self.entities.get(id).is_some_and(|e| e.alive)
            && self.entities.vehicle(id).is_some_and(|v| v.aboard == 0)
        {
            self.sched.register(id, wait.max(1));
        }
    }

    /// An idle ship keeps its distance: with another ship nearer than
    /// [`SHIP_ROOM`] it goes one cell to where the others are farthest away.
    /// Where it is in somebody's way (a shipyard's berth) it makes room. `None` = it stays.
    fn ship_drift(&mut self, id: Id, pos: Pos) -> Option<Pos> {
        self.ensure_water();
        self.ship_makes_room(id, pos).or_else(|| if self.ship_in_the_way(pos) { self.out_of_the_way(id, pos) } else { None })
    }

    /// An idle cart or war machine does not stay on the yard of a house or right beside one: the
    /// nearest place it leaves for. `None` = it stays.
    fn off_the_yard(&self, pos: Pos) -> Option<Pos> {
        let w = &self.world;
        let has = |c: Pos, bits: u8| w.inside(c) && w.flags[w.idx(c)] & bits != 0;
        let taken = |c: Pos| has(c, flag::REPELLING | flag::BLOCKED);
        let house = |c: Pos| taken(c) && has(c, flag::BUILDING);
        let around = |c: Pos, rings: usize| Spiral::get().up_to(rings).iter().skip(1).map(move |e| c.offset(e.dx.into(), e.dy.into()));
        if !taken(pos) && !around(pos, 1).any(house) {
            return None;
        }
        let tiling = self.tiling();
        let sector = tiling.sector(w, pos);
        let mut near = Spiral::get().up_to(LEAVES).iter().map(|e| pos.offset(e.dx.into(), e.dy.into()));
        near.find(|&c| {
            let free = w.inside(c) && !taken(c) && self.wheeler_fits(c, 0) && self.wheeler_passable(c);
            free && !around(c, 2).any(house) && tiling.sector(w, c) == sector
        })
    }

    fn ship_makes_room(&mut self, id: Id, pos: Pos) -> Option<Pos> {
        let others: Vec<Pos> = (self.veh.ids.keys())
            .filter(|&&o| o != id)
            .filter(|&&o| self.entities.vehicle(o).is_some_and(|v| is_ship(v.vtype)))
            .filter_map(|&o| self.entities.get(o))
            .filter(|e| e.alive && e.pos.dist(pos) <= SHIP_ROOM)
            .map(|e| e.pos)
            .collect();
        if others.is_empty() {
            return None;
        }
        // how close the nearest ship is (0 = far away); `None` = no way
        let near: Vec<Option<i32>> = (0..6u8)
            .map(|d| {
                let c = pos.step(d);
                let free = self.ship_nav(c) > 0 && self.ship_fits(c, id) && !self.world.walled_off(pos, c);
                let dist = others.iter().map(|o| o.dist(c)).min().unwrap_or(SHIP_ROOM);
                free.then(|| (SHIP_ROOM - dist).max(0))
            })
            .collect();
        let best = near.iter().flatten().copied().min()?;
        if near.iter().flatten().all(|&n| n == best) {
            return None;
        }
        // cells beside another good one, or before a quite empty one, are
        // likelier
        let weights: Vec<u32> = (0..6)
            .map(|d| match near[d] == Some(best) {
                true => {
                    1 + (near[(d + 5) % 6] == Some(best)) as u32
                        + (near[(d + 1) % 6] == Some(0)) as u32
                }
                false => 0,
            })
            .collect();
        let mut n = self.rng.modulo(weights.iter().sum());
        for (d, &w) in weights.iter().enumerate() {
            if n < w {
                return Some(pos.step(d as u8));
            }
            n -= w;
        }
        None
    }

    fn vehicle_arrived(&mut self, id: Id) {
        let Some(order) = self.entities.vehicle(id).map(|v| v.order.clone()) else {
            return;
        };
        match order {
            Order::Move(_) => self.entities.vehicle_mut(id).unwrap().order = Order::None,
            Order::Board { ferry, uid, .. } => {
                self.entities.vehicle_mut(id).unwrap().order = Order::None;
                self.try_board_wheeler(id, ferry, uid);
            }
            Order::Trade(_) => self.vehicle_trade_arrived(id),
            Order::Unload { to, .. } => self.unload_near(id, to),
            Order::Attack { .. } | Order::None => {}
        }
    }

    fn vehicle_failed(&mut self, id: Id) {
        let Some(order) = self.entities.vehicle(id).map(|v| v.order.clone()) else {
            return;
        };
        match order {
            Order::Trade(_) => self.vehicle_trade_failed(id),
            Order::Attack { .. } => {}
            // (close to its place that is near enough; anywhere else, perhaps where it began, everybody stays aboard)
            Order::Unload { at, to } if self.entities.get(id).is_some_and(|e| e.pos.dist(at) <= SHORE_DIST) => self.unload_near(id, to),
            _ => self.entities.vehicle_mut(id).unwrap().order = Order::None,
        }
    }

    /// Ammunition pick-up and repair.
    fn vehicle_periodic(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let v = self.entities.vehicle(id).unwrap().clone();
        // repair near an own vehicle hall / shipyard
        let max = self.vehicle_max_hp(tribe, v.vtype);
        if self.entities.get(id).unwrap().health < max {
            let ship = is_ship(v.vtype);
            let (range, key) = if ship {
                (20, "ShipRepairRate")
            } else {
                (15, "WheelerRepairRate")
            };
            let near = self.entities.of(owner).any(|b| {
                b.alive
                    && b.owner == owner
                    && b.pos.dist(pos) <= range
                    && matches!(&b.kind, Kind::Building(x) if x.site.is_none() && {
                        let t = crate::ids::building::canonical(x.btype);
                        if ship { t == crate::ids::building::SHIPYARDA }
                        else { t == crate::ids::building::VEHICLEHALL }
                    })
            });
            if near {
                let rate = self.rules().config.int("Vehicle", key, 1).max(0);
                let e = self.entities.get_mut(id).unwrap();
                e.health = (e.health + rate).min(max);
            }
        }
        if !is_armed(v.vtype) || !v.auto_ammo {
            return;
        }
        let Some(good) = Self::ammo_good(tribe) else {
            return;
        };
        let max_ammo = self.max_ammo(id);
        let shots = self.numbers().shots_per_good(tribe, v.vtype, max_ammo);
        let mut ammo = v.ammo;
        if ammo + shots > max_ammo {
            return;
        }
        let piles: Vec<Id> = if is_ship(v.vtype) {
            // the ammunition pile of an own shipyard of the same tribe within 20
            self.entities
                .of(owner)
                .filter(|b| {
                    b.alive
                        && b.owner == owner
                        && b.tribe == tribe
                        && b.pos.dist(pos) <= 20
                        && matches!(&b.kind, Kind::Building(x) if x.site.is_none() && crate::workshop::is_shipyard(x.btype))
                })
                .flat_map(|b| self.entities.building(b.id).unwrap().piles.clone())
                .collect()
        } else {
            // any pile of the ammunition good within ring 5 (91 points)
            Spiral::get()
                .up_to(5)
                .iter()
                .map(|e| pos.offset(e.dx as i32, e.dy as i32))
                .filter(|&c| self.world.inside(c))
                .map(|c| self.world.pile[self.world.idx(c)])
                .filter(|&p| p != 0)
                .collect()
        };
        for p in piles {
            let ok = self
                .entities
                .get(p)
                .is_some_and(|e| e.alive && (e.owner == owner || e.owner == 0));
            if !ok {
                continue;
            }
            while ammo + shots <= max_ammo {
                let Some(pl) = self.entities.pile_mut(p) else {
                    break;
                };
                if pl.good != good || pl.available() == 0 {
                    break;
                }
                pl.amount -= 1;
                ammo += shots;
            }
            self.release_slot_if_empty(p);
        }
        self.entities.vehicle_mut(id).unwrap().ammo = ammo;
    }

    // ------------------------------------------------------------ combat

    /// Priority of `t` as a target of vehicle `id` (class V), if valid.
    fn vehicle_target_prio(&self, owner: u8, warship: bool, t: Id) -> Option<u8> {
        let e = self.entities.get(t)?;
        if !self.on_map(t) || !self.at_war(owner, e.owner) || self.arms_wait() || self.stands(owner) {
            return None;
        }
        let (w, f) = self.target_props(t)?;
        if f & tf::INVISIBLE != 0 || f & tf::RANGED == 0 || !(8..=12).contains(&w) {
            return None;
        }
        let machine = [8u8, 8, 6, 2, 3];
        let ship = [6u8, 6, 8, 2, 3];
        Some(if warship { ship } else { machine }[(w - 8) as usize])
    }

    /// The enemy building at `c` that only an order sets machines on: one without soldiers, a site.
    fn order_building(&self, owner: u8, c: Pos) -> Option<Id> {
        if self.numbers().machines_all == 0 || self.arms_wait() {
            return None;
        }
        let of = |b: &crate::entity::Building| b.site.is_none() || self.numbers().sites_attacked != 0;
        self.entities
            .iter()
            .filter(|e| e.alive && e.pos.dist(c) <= 8 && self.at_war(owner, e.owner) && !self.dark_untouchable(e))
            .filter_map(|e| match &e.kind {
                Kind::Building(b) if of(b) => {
                    let info = self.building_info(e.tribe, b.btype)?;
                    crate::build::cells(&info, &info.footprint, e.pos).contains(&c).then_some(e.id)
                }
                _ => None,
            })
            .next()
    }

    /// How far a war machine or a warship hits (20).
    fn vehicle_range(&self, vtype: u8) -> i32 {
        self.numbers().vehicle_range[vtype as usize % 6]
    }

    /// Full target scan within 31 cells: (target, score, distance).
    pub fn vehicle_scan(&self, id: Id) -> Option<(Id, u32, i32)> {
        let e = self.entities.get(id)?;
        let (owner, pos) = (e.owner, e.pos);
        let vtype = self.entities.vehicle(id)?.vtype;
        let warship = vtype == vt::WARSHIP;
        let range = self.vehicle_range(vtype);
        let sp = Spiral::get();
        let mut best: Option<(Id, u32, i32)> = None;
        for se in &sp.entries[sp.first(1)..=sp.last(31)] {
            let c = pos.offset(se.dx as i32, se.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            if o < 7 {
                continue;
            }
            let Some(p) = self.vehicle_target_prio(owner, warship, o) else {
                continue;
            };
            let dist = se.ring as i32;
            let score = p as u32 + if dist <= range { 10 } else { 0 };
            // release quirk: higher score *or* smaller distance replaces
            if best.is_none_or(|b| score > b.1 || dist < b.2) {
                best = Some((o, score, dist));
            }
        }
        // nothing better in range: the nearest enemy tower or castle (buildings
        // are not on the map of units)
        if best.is_none_or(|b| b.1 < 13) {
            let tower = self
                .mil
                .towers
                .iter()
                .filter_map(|(&t, w)| {
                    if !self.target_alive(t, w.uid) {
                        return None;
                    }
                    let dist = self.entities.get(t)?.pos.dist(pos);
                    let prio = self.vehicle_target_prio(owner, warship, t)?;
                    (dist <= 31).then_some((dist, t, prio))
                })
                .min();
            if let Some((dist, t, prio)) = tower {
                let score = prio as u32 + if dist <= range { 10 } else { 0 };
                if best.is_none_or(|b| score > b.1) {
                    best = Some((t, score, dist));
                }
            }
        }
        best
    }

    /// Score of a held target (0 = no longer valid).
    fn held_score(&self, id: Id, t: Id, uid: u32) -> (u32, i32) {
        let Some(e) = self.entities.get(id) else {
            return (0, 0);
        };
        let vtype = self.entities.vehicle(id).map_or(0, |v| v.vtype);
        let (warship, range) = (vtype == vt::WARSHIP, self.vehicle_range(vtype));
        if !self.target_alive(t, uid) {
            return (0, 0);
        }
        let Some(p) = self.vehicle_target_prio(e.owner, warship, t) else {
            return (0, 0);
        };
        let d = self.entities.get(t).unwrap().pos.dist(e.pos);
        (p as u32 + if d <= range { 10 } else { 0 }, d)
    }

    /// Targeting and firing: (hold position, walk goal, wait).
    fn vehicle_combat(&mut self, id: Id) -> (bool, Option<Pos>, u32) {
        let tick = self.tick;
        let v = self.entities.vehicle(id).unwrap().clone();
        let pos = self.entities.get(id).unwrap().pos;
        let has_ammo = self.shots_left(id) > 0;
        let can_fire = tick >= v.reload_until && v.fire_at == 0;
        let reload_wait = v.reload_until.saturating_sub(tick).max(1);
        // forced target (attack order)
        if let Order::Attack { target, uid } = v.order {
            if !self.target_alive(target, uid) || !self.on_map(target) {
                self.entities.vehicle_mut(id).unwrap().order = Order::None;
            } else {
                let tpos = self.entities.get(target).unwrap().pos;
                let d = tpos.dist(pos);
                let wm = self
                    .entities
                    .vehicle(target)
                    .is_some_and(|t| t.vtype == vt::WARMACHINE);
                let range = self.vehicle_range(v.vtype) + wm as i32;
                if (1..=range).contains(&d) {
                    if has_ammo && can_fire {
                        self.vehicle_fire(id, target);
                        return (true, None, reload_wait.max(2));
                    }
                    return (true, None, reload_wait.min(20));
                }
                let goal = self.vehicle_goal_near(v.vtype, tpos);
                return (false, Some(goal), 20);
            }
        }
        if !has_ammo {
            return (false, None, 40);
        }
        let mut target = v.target;
        let mut tuid = v.target_uid;
        let (mut score, mut dist) = self.held_score(id, target, tuid);
        if tick >= v.next_full {
            if let Some((t, s, d)) = self.vehicle_scan(id) {
                let keep = score >= s && dist <= 2 * d && score > 10;
                if s > 10 && !keep {
                    target = t;
                    tuid = self.entities.get(t).map_or(0, |e| e.uid);
                    score = s;
                    dist = d;
                }
            }
            let found = score > 10;
            let vm = self.entities.vehicle_mut(id).unwrap();
            vm.next_full = tick + if found { 20 } else { 40 };
        }
        let _ = dist;
        if score <= 10 {
            let vm = self.entities.vehicle_mut(id).unwrap();
            vm.target = 0;
            vm.target_uid = 0;
            return (false, None, 20);
        }
        {
            let vm = self.entities.vehicle_mut(id).unwrap();
            vm.target = target;
            vm.target_uid = tuid;
        }
        if can_fire {
            self.vehicle_fire(id, target);
            return (true, None, reload_wait.max(2));
        }
        // reloading with a target: stand still
        (true, None, reload_wait.min(20))
    }

    /// Turn, start the reload, spend a shot; the missile leaves after the
    /// fire delay.
    fn vehicle_fire(&mut self, id: Id, target: Id) {
        let tick = self.tick;
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let vtype = self.entities.vehicle(id).unwrap().vtype;
        let Some(tpos) = self.entities.get(target).map(|t| t.pos) else {
            return;
        };
        let Some(info) = self.vehicle_info(tribe, vtype) else {
            return;
        };
        let reload = info.fire_delay.clamp(1, 255) as u32;
        let aim = if vtype == vt::WARSHIP {
            2
        } else {
            match tribe {
                0 | crate::folk::EGYPTIANS | crate::folk::ROMANS_3 => 5,
                1 | crate::folk::AMAZONS => 9,
                _ => 13,
            }
        };
        if shoots_with_mana(tribe) {
            let cost = self.viking_shot_cost();
            if let Some(p) = self.player_mut(owner) {
                p.mana = p.mana.saturating_sub(cost);
            }
        }
        let tuid = self.entities.get(target).map_or(0, |t| t.uid);
        let vm = self.entities.vehicle_mut(id).unwrap();
        if !shoots_with_mana(tribe) {
            vm.ammo = vm.ammo.saturating_sub(1);
        }
        let turn = if tpos != pos {
            vm.turn_to(direction_of(tpos.x - pos.x, tpos.y - pos.y), tick)
        } else {
            0
        };
        // (the turn before the first shot counts as reloading)
        vm.reload_until = tick + reload;
        vm.fire_at = tick + turn + aim;
        vm.fire_target = target;
        vm.fire_uid = tuid;
        vm.fired = tick + turn;
        self.veh.events.push(VehEvent::Fired {
            id,
            at: pos,
            to: tpos,
        });
        self.sched.register(id, aim);
    }

    /// Nothing has left the vehicle: what the shot cost is there again.
    fn take_shot_back(&mut self, id: Id, owner: u8, tribe: u8) {
        if shoots_with_mana(tribe) {
            let cost = self.viking_shot_cost();
            if let Some(p) = self.player_mut(owner) {
                p.mana = p.mana.saturating_add(cost);
            }
        } else if let Some(v) = self.entities.vehicle_mut(id) {
            v.ammo = v.ammo.saturating_add(1);
        }
    }

    /// The missile leaves: damage from the vehicle's own cell strength,
    /// delivered when the missile effect ends.
    fn vehicle_launch(&mut self, id: Id) {
        let tick = self.tick;
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let v = self.entities.vehicle(id).unwrap().clone();
        self.entities.vehicle_mut(id).unwrap().fire_at = 0;
        let (t, uid) = (v.fire_target, v.fire_uid);
        if !self.target_alive(t, uid) || !self.on_map(t) {
            if self.tweaks.small_repairs {
                self.take_shot_back(id, owner, tribe);
            }
            return;
        }
        let Some(info) = self.vehicle_info(tribe, v.vtype) else {
            return;
        };
        let s = if self.numbers().machines_strength != 0 { self.strength_at(owner, pos) } else { 256 };
        let damage = ((s * info.damage + 127) >> 8).max(1);
        let tpos = self.entities.get(t).unwrap().pos;
        let missile = crate::military::missile::of_vehicle(v.vtype == vt::WARSHIP, tribe);
        self.veh.hits.push(Hit {
            at: tick + 1 + self.missile_ticks(missile, pos, tpos) + 1,
            target: t,
            uid,
            damage,
            owner,
            vtype: v.vtype,
        });
        self.mil.events.push(MilEvent::Missile {
            from: pos,
            to: tpos,
            start: tick,
            kind: warrior_type(v.vtype),
            missile,
            lift: (0, 0),
        });
    }

    /// How long a missile from `from` to `to` is seen, in ticks: by the
    /// length of its way on the screen (24 pixels a cell, 12 a row, the
    /// ground's height), without the ends where it is hidden behind the
    /// shooter and in the target.
    pub fn missile_ticks(&self, kind: u8, from: Pos, to: Pos) -> u32 {
        use crate::military::missile as m;
        // pixels hidden at each end, pixels a tick
        let (hidden, pace) = match kind {
            // not flying: the lightning at the target plays once
            m::THORSHAMMER => return HAMMER_TICKS,
            m::STONE_ROMAN | m::STONE_VIKING | m::STONE_MAYA => (90, 25),
            m::DART => (30, 20),
            m::TOWER_STONE => (0, 20),
            _ => (50, 20),
        };
        let raised = |p: Pos| {
            let h = if self.world.inside(p) { self.world.height[self.world.idx(p)] } else { 0 };
            h as i64 * 99 / 80
        };
        let (dx, dy) = ((to.x - from.x) as i64, (to.y - from.y) as i64);
        let (sx, sy) = (24 * dx - 12 * dy, 12 * dy - raised(to) + raised(from));
        let square = (sx * sx + sy * sy) as u64;
        let hidden = 2 * hidden as u64;
        if square <= hidden * hidden {
            return 1;
        }
        ((square.isqrt() - hidden) / pace).max(1) as u32 + 1
    }

    // ------------------------------------------------------------ tick

    /// Per-tick work: missile hits, boarding, trade (run after military).
    pub fn vehicles_tick(&mut self) {
        self.veh.events.clear();
        if self.veh.ids.is_empty()
            && self.veh.hits.is_empty()
            && self.veh.trade.is_empty()
            && self.veh.couriers.is_empty()
        {
            return;
        }
        self.ensure_water();
        let tick = self.tick;
        if self.veh.hits.iter().any(|h| h.at <= tick) {
            let (due, rest): (Vec<Hit>, Vec<Hit>) = std::mem::take(&mut self.veh.hits)
                .into_iter()
                .partition(|h| h.at <= tick);
            self.veh.hits = rest;
            for h in due {
                if self.target_alive(h.target, h.uid) && self.on_map(h.target) {
                    self.decrease(h.target, h.damage, h.owner);
                }
            }
        }
        if tick % 4 == 2 {
            self.boarding_check();
        }
        self.trade_update();
        if tick % 64 == 41 {
            self.vehicle_cleanup();
        }
    }

    /// Influence-gate marks of vehicles on the map: (cell, owner).
    pub fn vehicle_gate_marks(&self) -> Vec<(Pos, u8)> {
        self.veh
            .ids
            .iter()
            .filter_map(|(&id, &uid)| {
                let e = self.entities.get(id)?;
                let v = self.entities.vehicle(id)?;
                (e.alive && e.uid == uid && v.ready() && v.aboard == 0).then_some((e.pos, e.owner))
            })
            .collect()
    }

    /// Target properties of a vehicle.
    pub fn vehicle_target_props(&self, id: Id) -> Option<(u8, u8)> {
        let v = self.entities.vehicle(id)?;
        let w = warrior_type(v.vtype);
        // an ordinary cart is only worth it with goods on it
        let empty = v.vtype == vt::CART && !v.foundation && !self.trade_loaded(id);
        if !v.ready() || v.aboard != 0 || empty {
            return Some((w, 0));
        }
        Some((w, tf::MELEE | tf::RANGED | tf::VISIBLE))
    }

    /// Effective damage to a vehicle.
    pub fn vehicle_damage(&self, id: Id, d: i32) -> i32 {
        let armour = self
            .entities
            .get(id)
            .and_then(|e| self.vehicle_info(e.tribe, self.entities.vehicle(id)?.vtype))
            .map_or(2, |i| i.armor.max(0));
        let e = if d <= armour { 1 } else { d - armour };
        if e <= 1 { 1 } else { e / 2 }
    }

    // ------------------------------------------------------------ commands

    pub(crate) fn apply_vehicle(&mut self, cmd: &Command) {
        self.ensure_water();
        match cmd {
            Command::WorkshopOrder { id, vtype, delta } => self.workshop_order(*id, *vtype, *delta),
            Command::MoveVehicles { player, ids, to } => {
                for &id in ids {
                    if !self.own_ready_vehicle(*player, id) {
                        continue;
                    }
                    let vtype = self.entities.vehicle(id).unwrap().vtype;
                    let goal = self.vehicle_goal_near(vtype, *to);
                    self.cancel_vehicle_order(id);
                    let v = self.entities.vehicle_mut(id).unwrap();
                    v.order = Order::Move(goal);
                    v.target = 0;
                    v.path.clear();
                    v.path_goal = None;
                    self.heed(id);
                }
            }
            Command::VehicleAttack { player, ids, at } => {
                // the first valid target in spiral radius 2 of the cell
                for &id in ids {
                    if !self.own_ready_vehicle(*player, id) {
                        continue;
                    }
                    let v = self.entities.vehicle(id).unwrap();
                    if !is_armed(v.vtype) {
                        continue;
                    }
                    let warship = v.vtype == vt::WARSHIP;
                    let t = Spiral::get()
                        .up_to(2)
                        .iter()
                        .map(|e| at.offset(e.dx as i32, e.dy as i32))
                        .filter(|&c| self.world.inside(c))
                        .map(|c| self.world.map_obj[self.world.idx(c)])
                        .find(|&o| {
                            o >= 7 && self.vehicle_target_prio(*player, warship, o).is_some()
                        });
                    // (a big house reaches farther from its middle than that)
                    let whole = || self.house_at(*at).filter(|&o| self.vehicle_target_prio(*player, warship, o).is_some());
                    let t = t.or_else(|| self.tweaks.small_repairs.then(whole)?);
                    let t = t.or_else(|| self.order_building(*player, *at));
                    let Some(t) = t else { continue };
                    let uid = self.entities.get(t).unwrap().uid;
                    self.cancel_vehicle_order(id);
                    let v = self.entities.vehicle_mut(id).unwrap();
                    v.order = Order::Attack { target: t, uid };
                    v.path.clear();
                    self.heed(id);
                }
            }
            Command::StopVehicles { player, ids } => {
                for &id in ids {
                    if self.own_ready_vehicle(*player, id) {
                        self.cancel_vehicle_order(id);
                        self.entities.vehicle_mut(id).unwrap().order = Order::None;
                        self.stop_vehicle(id);
                    }
                }
            }
            Command::SetVehicleAutoAmmo { id, on } => {
                if let Some(v) = self.entities.vehicle_mut(*id) {
                    v.auto_ammo = *on;
                }
            }
            Command::RequestAmmo { id } => self.request_ammo(*id),
            Command::DestroyVehicle { id } => {
                if self.entities.vehicle(*id).is_some_and(|v| v.aboard == 0) {
                    self.destroy_vehicle(*id, 0);
                }
            }
            Command::BoardFerry { player, ferry, ids } => self.board_ferry(*player, *ferry, ids),
            Command::UnloadFerry { id } => {
                self.unload_ferry(*id);
            }
            Command::UnloadAt { player, ids, to } => {
                let mut taken = Vec::new();
                // (each of them once, however often an order names it)
                let mut seen = BTreeSet::new();
                for &id in ids {
                    if !seen.insert(id) {
                        continue;
                    }
                    if self.dark.kopters.contains_key(&id) {
                        self.kopter_unloads_at(*player, id, *to);
                        continue;
                    }
                    if !self.tweaks.unload_there || !self.own_ready_vehicle(*player, id) || self.ferry_load(id) == 0 {
                        continue;
                    }
                    let Some(at) = self.landing_for(id, *to, &taken) else { continue };
                    taken.push(at);
                    self.cancel_vehicle_order(id);
                    let v = self.entities.vehicle_mut(id).unwrap();
                    v.order = Order::Unload { at, to: *to };
                    v.target = 0;
                    v.path.clear();
                    v.path_goal = None;
                    self.heed(id);
                }
            }
            Command::SetTradeTarget { id, target } => self.set_trade_target(*id, *target),
            Command::SetTradeOrder { id, good, count } => self.set_trade_order(*id, *good, *count),
            Command::CallBack { id } => self.trade_call_back(*id),
            Command::SendOff { id } => self.trade_send_off(*id),
            _ => {}
        }
    }

    fn own_ready_vehicle(&self, player: u8, id: Id) -> bool {
        self.entities
            .get(id)
            .is_some_and(|e| e.alive && e.owner == player)
            && self
                .entities
                .vehicle(id)
                .is_some_and(|v| v.ready() && v.aboard == 0)
    }

    /// A player order replaces a trade run (its load stays aboard) or a
    /// boarding walk.
    fn cancel_vehicle_order(&mut self, id: Id) {
        if let Some(Order::Trade(_)) = self.entities.vehicle(id).map(|v| &v.order) {
            self.vehicle_trade_cancel(id);
        }
    }

    // ------------------------------------------------------------ queries

    /// Number of a player's vehicles of `vtype` (status 0 all, 1 under
    /// construction, 2 ready).
    pub fn vehicle_amount(&self, player: u8, vtype: u8, status: i32) -> usize {
        self.vehicles_of(player)
            .into_iter()
            .filter(|&id| {
                let v = self.entities.vehicle(id).unwrap();
                v.vtype == vtype
                    && match status {
                        1 => !v.ready(),
                        2 => v.ready(),
                        _ => true,
                    }
            })
            .count()
    }

    /// Per-player vehicle statistics.
    pub fn vehicle_stats(&self, player: u8) -> VehStats {
        self.veh
            .stats
            .get(player.wrapping_sub(1) as usize)
            .cloned()
            .unwrap_or_default()
    }
}

impl Game {
    /// Every 64 ticks: drop records of vanished settlers/buildings, remove
    /// half-built vehicles whose workshop is gone.
    pub(crate) fn vehicle_cleanup(&mut self) {
        let dead: Vec<(Id, crate::trade::Courier)> = self
            .veh
            .couriers
            .iter()
            .filter(|&(&id, c)| {
                let uid = match c {
                    crate::trade::Courier::Board { uid, .. }
                    | crate::trade::Courier::Aboard { uid, .. }
                    | crate::trade::Courier::Ammo { uid, .. }
                    | crate::trade::Courier::Harness { uid, .. }
                    | crate::trade::Courier::Trade { uid, .. } => *uid,
                };
                !self
                    .entities
                    .get(id)
                    .is_some_and(|e| e.alive && e.uid == uid)
            })
            .map(|(&id, c)| (id, c.clone()))
            .collect();
        for (id, c) in dead {
            self.veh.couriers.remove(&id);
            match c {
                crate::trade::Courier::Ammo {
                    pile,
                    vehicle,
                    vehicle_uid,
                    phase,
                    ..
                } => {
                    if phase == 0 {
                        if let Some(p) = self.entities.pile_mut(pile) {
                            p.leaving = p.leaving.saturating_sub(1);
                        }
                    }
                    if self.vehicle_alive(vehicle, vehicle_uid) {
                        let v = self.entities.vehicle_mut(vehicle).unwrap();
                        v.ammo_coming = v.ammo_coming.saturating_sub(1);
                    }
                }
                crate::trade::Courier::Trade { res, .. } => {
                    for (p, _, k) in res {
                        if let Some(s) = self.entities.pile_mut(p) {
                            s.leaving = s.leaving.saturating_sub(k);
                        }
                        self.release_slot_if_empty(p);
                    }
                }
                _ => {}
            }
        }
        let gone: Vec<Id> = self
            .veh
            .ids
            .iter()
            .filter(|&(&id, &uid)| !self.vehicle_alive(id, uid))
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.veh.ids.remove(&id);
        }
        let orphans: Vec<Id> = self
            .veh
            .ids
            .keys()
            .copied()
            .filter(|&id| {
                self.entities.vehicle(id).is_some_and(|v| {
                    !v.ready()
                        && !self.veh.workshops.get(&v.workshop).is_some_and(|w| {
                            w.current == id
                                && self
                                    .entities
                                    .get(v.workshop)
                                    .is_some_and(|e| e.alive && e.uid == w.uid)
                        })
                })
            })
            .collect();
        for id in orphans {
            self.destroy_vehicle(id, 0);
        }
        let ents = &self.entities;
        self.veh
            .workshops
            .retain(|&id, w| ents.get(id).is_some_and(|e| e.alive && e.uid == w.uid));
    }
}
