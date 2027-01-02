//! Dark Tribe buildings: the dark temple / fortress (unit production for
//! mana, the temple's strike), the mushroom farm (its farmer's work
//! cycle) and the manakopter hall.

use super::{
    DarkEvent, ENDLESS, Farm, FarmPhase, MANAKOPTER, MUSHROOM_FARMER, ORDER_SLOTS, SPHERE, TEMPLE_SEEN, Task, bt, is_dark_building,
};
use crate::entity::{Activity, Id, Kind, RoleState};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::good;
use crate::magic::{Future, FutureKind};
use crate::military::{DOOR_TYPE, warrior_type};
use crate::scripted::Revealed;
use crate::world::flag;

/// Update period of Dark Tribe buildings (the temple: every 31 ticks).
const UPDATE: u32 = 31;
/// A computer player's hall puts a piece into the manakopter every so many ticks.
const PIECE: u32 = 26;

/// How far the strike of a temple at `at` reaches with so many farms, and around which cell.
pub(super) fn strike_radius(farms: i32) -> i32 {
    24 - 2 * (4 - farms).max(0)
}

pub(super) fn struck_around(at: Pos) -> Pos {
    at.offset(1, 2)
}

impl Game {
    /// Scheduler entry for Dark Tribe buildings; false = not one of them.
    pub fn update_dark_building(&mut self, id: Id) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        let tribe = e.tribe;
        let Some(btype) = self.entities.building(id).map(|b| b.btype) else {
            return false;
        };
        if !is_dark_building(tribe, btype) {
            return false;
        }
        if !self.dark.buildings.contains_key(&id) {
            self.register_dark_building(id);
        }
        match btype {
            _ if self.rests(id) => self.sched.register(id, UPDATE),
            bt::DARK_TEMPLE | bt::FORTRESS => self.update_temple(id),
            bt::MUSHROOM_FARM => self.update_farm(id),
            _ => self.update_hall(id),
        }
        true
    }

    /// Door cell of a building (Dark Tribe buildings have no door offset:
    /// the hotspot).
    pub(crate) fn door_of(&self, id: Id) -> Option<Pos> {
        let e = self.entities.get(id)?;
        let b = self.entities.building(id)?;
        let info = self.building_info(e.tribe, b.btype)?;
        Some(e.pos.offset(info.door.0, info.door.1))
    }

    /// A free cell next to a building's door (where units appear and
    /// workers step out).
    pub(crate) fn exit_cell(&self, id: Id) -> Option<Pos> {
        self.free_cell_near(self.door_of(id)?)
    }

    // ------------------------------------------------------------ temple

    fn update_temple(&mut self, id: Id) {
        self.sched.register(id, UPDATE);
        let Some((owner, at)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else {
            return;
        };
        let full = self.dark_full(owner);
        // (people who play the tribe need a farm near the house itself, and train in `full.rs`)
        let m = if full { self.dark_farms_near(owner, at) } else { self.mushroom_farms(owner) };
        if m > 0 {
            self.temple_strike(id, owner, at, m as i32);
        }
        if !full {
            self.temple_produce(id, owner);
        }
    }

    /// Farms of `owner` without a farmer, minus free farmers (they are on
    /// their way or will be assigned).
    pub fn farmers_needed(&self, owner: u8) -> usize {
        let farms = self
            .dark_buildings_of(owner, &[bt::MUSHROOM_FARM])
            .into_iter()
            .filter(|&f| self.entities.building(f).is_some_and(|b| b.worker == 0))
            .count();
        let free = self
            .entities
            .of(owner)
            .filter(|e| {
                e.alive
                    && e.owner == owner
                    && matches!(&e.kind, Kind::Settler(s) if s.stype == MUSHROOM_FARMER && s.home == 0)
                    // (those with a sphere do not come back)
                    && self.dark.workers.get(&e.id).is_none_or(|r| r.task != Task::GoTemple)
            })
            .count();
        farms.saturating_sub(free)
    }

    /// One ordered unit per update in round robin over the six slots, while
    /// the player has ≥ 10 mana. The temple saves for the unit whose turn it
    /// is, also when it could pay for another one.
    fn temple_produce(&mut self, id: Id, owner: u8) {
        let Some(mana) = self.players.get(owner as usize - 1).map(|p| p.mana) else {
            return;
        };
        if mana < self.numbers().temple_min_mana as u32 {
            return;
        }
        let Some(p) = self.dark_player(owner).cloned() else {
            return;
        };
        for k in 0..6 {
            let slot = (p.next_slot as usize + k) % 6;
            let stype = ORDER_SLOTS[slot];
            if stype == 0 {
                continue;
            }
            if p.orders[slot] == 0 || self.is_forbidden_unit(owner, stype) {
                continue;
            }
            let cost = self.dark_unit_cost(stype);
            if mana < cost {
                self.dark_player(owner).unwrap().next_slot = slot as u8;
                return;
            }
            let Some(at) = self.exit_cell(id) else {
                return;
            };
            let Some(u) = self.spawn_settler(owner, stype, at) else {
                return;
            };
            if crate::military::is_unit(stype) {
                self.make_unit(u);
                if let Some(mp) = self.mil_player(owner) {
                    mp.soldiers_produced += 1;
                }
            }
            self.tally_settler(owner, stype);
            self.unit_made(u);
            if let Some(ps) = self.player_mut(owner) {
                ps.mana -= cost;
            }
            let dp = self.dark_player(owner).unwrap();
            if dp.orders[slot] > 0 && dp.orders[slot] != ENDLESS {
                dp.orders[slot] -= 1;
            }
            dp.next_slot = ((slot + 1) % 6) as u8;
            dp.produced += 1;
            self.dark.events.push(DarkEvent::Produced {
                player: owner,
                stype,
                at,
            });
            return;
        }
    }

    /// A farm without a farmer has the temple of its land send one, at once
    /// and without mana (unless its door has turned green).
    fn order_farmer(&mut self, farm: Id) {
        let Some(owner) = self.entities.get(farm).map(|e| e.owner) else {
            return;
        };
        let Some(door) = self.exit_cell(farm).filter(|&c| self.is_dark(c)) else {
            return;
        };
        if self.farmers_needed(owner) == 0 {
            return; // a free one is on his way
        }
        let sector = self.tiling().sector(&self.world, door);
        let Some(at) = self.nearest_temple(owner, door).and_then(|t| self.exit_cell(t)) else {
            return;
        };
        if self.tiling().sector(&self.world, at) != sector {
            return;
        }
        if let Some(w) = self.spawn_settler(owner, MUSHROOM_FARMER, at) {
            self.farmer_take_farm(w, farm);
            self.dark.events.push(DarkEvent::Produced { player: owner, stype: MUSHROOM_FARMER, at });
        }
    }

    /// The temple's strike: with m mushroom farms, enemy fighters on dark land in the temple's sector
    /// within radius `24 − 2·(4 − m)` around the cell below it are struck with chance `25·m %`,
    /// until `16·m²` of them have been looked at (m ≥ 4: radius 24, always, all). Of those beyond
    /// ring 16 it looks at 8..15 at most, and at nobody after them. A struck unit takes the damage
    /// 6..21 ticks later, and its player sees the temple for a moment. Whoever stands on green land
    /// is safe: gardeners make the way. Those who have come to beat a player of this tribe
    /// (`full.rs`) are not struck themselves, or no farm near his temple would ever fall.
    fn temple_strike(&mut self, id: Id, owner: u8, at: Pos, m: i32) {
        const NEAR: i32 = 16;
        let (r, (chance, cap)) = (strike_radius(m), if m >= 4 { (100, 0x4000) } else { (25 * m as u32, 16 * m * m) });
        let spares = self.dark_full(owner);
        let far_cap = (self.rng.next() % 8 + 8) as i32;
        let Some(door) = self.exit_cell(id) else {
            return;
        };
        let sector = self.tiling().sector(&self.world, door);
        if sector == 0 {
            return;
        }
        let middle = struck_around(at);
        let within = |g: &Game, c: Pos| {
            g.world.inside(c)
                && g.world.flags[g.world.idx(c)] & (flag::DARK | flag::BLOCKED) == flag::DARK
                && g.tiling().sector(&g.world, c) == sector
        };
        // settlers ring by ring, in each ring before the war machines and carts with a warrior type
        let mut cands: Vec<(Id, u32, Pos, i32)> = Vec::new();
        for e in Spiral::get().up_to(r as usize) {
            let c = middle.offset(e.dx as i32, e.dy as i32);
            if !within(self, c) {
                continue;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            let Some(t) = self.entities.get(o).filter(|t| o >= 7 && t.alive) else {
                continue;
            };
            let spared = |stype: u16| spares && matches!(stype, super::GARDENER | super::DARK_GARDENER);
            let fights = matches!(&t.kind, Kind::Settler(s) if s.stype != DOOR_TYPE && warrior_type(s.stype) != 0 && !spared(s.stype));
            if fights && self.at_war(owner, t.owner) && self.on_map(o) {
                cands.push((o, t.uid, c, e.ring as i32));
            }
        }
        for q in (1..=self.players.len() as u8).filter(|&q| self.at_war(owner, q)) {
            for v in self.vehicles_of(q) {
                let Some(e) = self.entities.get(v).filter(|e| e.alive) else {
                    continue;
                };
                let d = e.pos.dist(middle);
                if d <= r && within(self, e.pos) {
                    cands.push((v, e.uid, e.pos, d));
                }
            }
        }
        cands.sort_by_key(|c| c.3);
        let (mut seen, mut far) = (0, 0);
        for (o, uid, c, d) in cands {
            if d > NEAR {
                far += 1;
                if far > far_cap {
                    break;
                }
            }
            if self.rng.percent(chance) {
                let delay = 6 + (self.rng.next() & 15);
                let kind = FutureKind::Damage { id: o, uid, amount: self.numbers().strike_damage, by: owner };
                self.mil.future.push(Future { at: self.tick + delay, kind });
                self.dark.events.push(DarkEvent::Strike { from: at, to: c });
                if let Some(player) = self.entities.get(o).map(|e| e.owner) {
                    self.show_temple(player, at);
                }
            }
            seen += 1;
            if seen >= cap {
                break;
            }
        }
    }

    /// Whoever is struck sees where it comes from until the temple has been updated twice more.
    pub(super) fn show_temple(&mut self, player: u8, at: Pos) {
        let (tick, until) = (self.tick, self.tick + 2 * UPDATE);
        self.revealed.retain(|r| r.until > tick);
        match self.revealed.iter_mut().find(|r| (r.player, r.at, r.radius) == (player, at, TEMPLE_SEEN)) {
            Some(r) => r.until = r.until.max(until),
            None => self.revealed.push(Revealed { player, at, radius: TEMPLE_SEEN, until }),
        }
    }

    /// Nearest own temple or fortress of `owner` (to deliver mana spheres).
    pub fn nearest_temple(&self, owner: u8, from: Pos) -> Option<Id> {
        if self.dark_playable(owner) {
            return self.dark_seat_near(owner, from);
        }
        self.dark_buildings_of(owner, &[bt::DARK_TEMPLE, bt::FORTRESS])
            .into_iter()
            .min_by_key(|&t| {
                (
                    self.entities.get(t).map_or(i32::MAX, |e| e.pos.dist(from)),
                    t,
                )
            })
    }

    // ------------------------------------------------------------ farm

    /// `w` is the farmer working for `farm`.
    pub(crate) fn farmer_of(&self, farm: Id, w: Id) -> bool {
        self.entities.get(w).is_some_and(|e| e.alive)
            && self.entities.settler(w).is_some_and(|s| {
                s.stype == MUSHROOM_FARMER && s.home == farm && s.activity == Activity::Dark
            })
            && self
                .dark
                .workers
                .get(&w)
                .is_some_and(|r| r.building == farm)
    }

    /// Its farmer plants mushrooms, one after the other. The farm itself takes the ripe ones, one
    /// every 20 seconds at most: their spores fly to it and make a sphere of mana grow. With a
    /// full one the farmer goes to the temple and does not come back; the farm orders another.
    fn update_farm(&mut self, id: Id) {
        const PAUSE: u32 = 280;
        const OPENING: u32 = 20;
        const FLOWING: u32 = 31;
        let tick = self.tick;
        if self.entities.get(id).is_some_and(|e| self.dark_full(e.owner)) {
            return self.dark_farm(id);
        }
        let Some(b) = self.entities.building(id).cloned() else {
            return;
        };
        let mut w = b.worker;
        if w != 0 && !self.farmer_of(id, w) {
            self.farm_without_farmer(id);
            w = 0;
        }
        if w == 0 {
            self.order_farmer(id);
            let ordered = self.entities.building(id).is_some_and(|b| b.worker != 0);
            self.sched.register(id, if ordered { 1 } else { UPDATE });
            return;
        }
        self.sched.register(id, if b.working { 1 } else { UPDATE });
        let (Some((center, radius)), Some(uid)) = (self.work_area(id), self.entities.get(id).map(|e| e.uid)) else {
            return;
        };
        if !b.working {
            return;
        }
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        // (its middle may be the farm itself)
        let from = if self.dark_playable(owner) { self.exit_cell(id).unwrap_or(center) } else { center };
        let area = (center, radius, from);
        let new = Farm { uid, ..Farm::default() };
        let mut f = self.dark.farms.remove(&id).filter(|f| f.uid == uid).unwrap_or(new);
        let mut inside = b.worker_inside && self.dark.workers.get(&w).is_some_and(|r| r.task == Task::Inside);
        if inside && f.sphere < SPHERE {
            match self.farm_look(area, false, &mut f.seed, 10) {
                Some(t) => self.farmer_go_out(id, w, t),
                None if f.phase == FarmPhase::Rest && self.is_barren(id) => self.farmer_to_temple(id, w, f.sphere),
                None => {}
            }
            inside = false;
        }
        match f.phase {
            FarmPhase::Rest if f.sphere >= SPHERE => {
                if inside {
                    self.farmer_to_temple(id, w, std::mem::take(&mut f.sphere));
                }
            }
            // (slaves at the farm help to find them)
            FarmPhase::Rest if tick > f.last + PAUSE => {
                let slaves = self.dark.workers.iter().filter(|(s, r)| r.building == id && **s != w).count();
                if let Some(t) = self.farm_look(area, true, &mut f.ripe, 1 + slaves) {
                    self.remove_plant(t);
                    let there = tick + self.spores(t, id);
                    f.last = tick;
                    f.phase = FarmPhase::Open;
                    f.since = tick;
                    f.until = tick + (there - tick).next_multiple_of(OPENING);
                }
            }
            FarmPhase::Open if tick >= f.until => {
                f.phase = FarmPhase::Flow;
                f.since = tick;
                f.until = tick + FLOWING;
            }
            FarmPhase::Flow if tick >= f.until => {
                f.phase = FarmPhase::Rest;
                f.sphere += 1;
            }
            _ => {}
        }
        self.dark.farms.insert(id, f);
    }

    /// The spores of a mushroom fly to a farm: how long that takes.
    pub(super) fn spores(&mut self, from: Pos, farm: Id) -> u32 {
        const GROW: u32 = 16;
        /// Pixels per tick, and where at the farm they arrive.
        const SPEED: u32 = 5;
        const AT: (i32, i32) = (-48, -72);
        let Some(to) = self.entities.get(farm).map(|e| e.pos) else {
            return GROW;
        };
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let up = |c: Pos| i32::from(self.world.height[self.world.idx(c)]) * 99 / 80;
        let (px, py) = (24 * dx - 12 * dy + AT.0, 12 * dy + AT.1 - up(to) + up(from));
        let ticks = GROW + ((px * px + py * py).unsigned_abs().isqrt() / SPEED).max(1);
        self.dark.events.push(DarkEvent::Spores { from, to, grow: GROW, until: self.tick + ticks });
        ticks
    }

    /// Nothing but green land at the farm's door.
    fn is_barren(&self, farm: Id) -> bool {
        self.exit_cell(farm).is_some_and(|c| {
            !self.is_dark(c) && crate::grid::DIRS.iter().all(|&(dx, dy)| !self.is_dark(c.offset(dx, dy)))
        })
    }

    fn farm_without_farmer(&mut self, farm: Id) {
        if let Some(b) = self.entities.building_mut(farm) {
            b.worker = 0;
            b.worker_inside = false;
            b.role = RoleState::NeedWorker;
        }
    }

    /// The farmer leaves the farm for good, with the sphere (of so many mushrooms).
    fn farmer_to_temple(&mut self, farm: Id, w: Id, sphere: u8) {
        let Some((owner, at)) = self.entities.get(farm).map(|e| e.owner).zip(self.exit_cell(farm)) else {
            return;
        };
        let temple = self.nearest_temple(owner, at);
        let way = temple.and_then(|t| self.entities.get(t)).map_or(0, |e| e.pos.dist(at));
        let until = self.dark_patience(owner, way);
        let mana = self.sphere_mana(farm) * u32::from(sphere) / u32::from(SPHERE);
        self.farm_without_farmer(farm);
        self.farmer_appears(w, at);
        if let Some(s) = self.entities.settler_mut(w) {
            s.home = 0;
        }
        if let Some(r) = self.dark.workers.get_mut(&w) {
            r.task = Task::GoTemple;
            r.building = 0;
            r.building2 = temple.unwrap_or(0);
            r.fails = 0;
            if let Some(until) = until {
                (r.until, r.mana) = (until, mana);
            }
        }
        self.sched.register(w, 1);
        self.sched.register(farm, 1);
    }

    fn farmer_appears(&mut self, w: Id, at: Pos) {
        let i = self.world.idx(at);
        self.world.map_obj[i] = w;
        if let Some(e) = self.entities.get_mut(w) {
            e.pos = at;
            if let Kind::Settler(s) = &mut e.kind {
                s.visible = true;
                s.vpos = None;
                s.from = at;
                s.walker.stop();
            }
        }
    }

    /// Goes on with the search at `next`, for `cells` more: a ripe mushroom, or a place for one
    /// with a way from `from`.
    pub(super) fn farm_look(&self, (center, radius, from): (Pos, usize, Pos), ripe: bool, next: &mut u16, cells: usize) -> Option<Pos> {
        let area = Spiral::get().up_to(radius);
        let sector = self.tiling().sector(&self.world, from);
        for _ in 0..cells {
            let e = &area[usize::from(*next) % area.len()];
            *next = ((usize::from(*next) + 1) % area.len()) as u16;
            let c = center.offset(e.dx as i32, e.dy as i32);
            let ok = match ripe {
                true => self.is_ripe_mushroom(c),
                false => self.is_mushroom_place(c) && self.tiling().sector(&self.world, c) == sector,
            };
            if ok {
                return Some(c);
            }
        }
        None
    }

    /// Working-area centre and radius of a building.
    pub(super) fn work_area(&self, id: Id) -> Option<(Pos, usize)> {
        let e = self.entities.get(id)?;
        let b = self.entities.building(id)?;
        let info = self.building_info(e.tribe, b.btype)?;
        Some((
            e.pos.offset(b.work_center.0, b.work_center.1),
            info.working_area_radius.clamp(1, 30) as usize,
        ))
    }

    fn is_ripe_mushroom(&self, c: Pos) -> bool {
        let w = &self.world;
        w.inside(c) && {
            let i = w.idx(c);
            crate::crops::is_mushroom(w.deco[i]) && w.deco_stage[i] == crate::crops::STAGE_RIPE && w.flags[i] & flag::WORK == 0
        }
    }

    /// Dark land; own cell and ring 1 free of flags 0x7B, like a hive's.
    fn is_mushroom_place(&self, c: Pos) -> bool {
        let w = &self.world;
        let is_free = |(dx, dy): (i32, i32)| {
            let q = c.offset(dx, dy);
            w.inside(q) && w.flags[w.idx(q)] & 0x7B == 0
        };
        w.inside(c) && {
            let i = w.idx(c);
            w.deco[i] == 0
                && w.map_obj[i] == 0
                && w.pile[i] == 0
                && w.flags[i] & flag::DARK != 0
                && self.is_land_cell(c)
                && std::iter::once((0, 0)).chain(crate::grid::DIRS).all(is_free)
        }
    }

    /// The farmer leaves his farm to plant a mushroom at `target`.
    fn farmer_go_out(&mut self, farm: Id, w: Id, target: Pos) {
        let Some(spot) = self.exit_cell(farm) else {
            return;
        };
        self.farmer_appears(w, spot);
        let ti = self.world.idx(target);
        self.world.flags[ti] |= flag::WORK;
        if let Some(r) = self.dark.workers.get_mut(&w) {
            r.task = Task::GoPlant;
            r.target = target;
            r.reserved = true;
            r.fails = 0;
        }
        if let Some(b) = self.entities.building_mut(farm) {
            b.worker_inside = false;
            b.role = RoleState::Working;
        }
        self.sched.register(w, 1);
    }

    /// A free mushroom farmer takes the nearest farm without farmer in his
    /// sector.
    pub(crate) fn farmer_find_farm(&mut self, w: Id) -> bool {
        let Some((owner, pos)) = self.entities.get(w).map(|e| (e.owner, e.pos)) else {
            return false;
        };
        let sector = self.tiling().sector(&self.world, pos);
        let farm = self
            .dark_buildings_of(owner, &[bt::MUSHROOM_FARM])
            .into_iter()
            .filter(|&f| self.entities.building(f).is_some_and(|b| b.worker == 0))
            .filter(|&f| {
                self.exit_cell(f)
                    .is_some_and(|c| self.tiling().sector(&self.world, c) == sector)
            })
            .min_by_key(|&f| {
                (
                    self.entities.get(f).map_or(i32::MAX, |e| e.pos.dist(pos)),
                    f,
                )
            });
        if let Some(farm) = farm {
            self.farmer_take_farm(w, farm);
        }
        farm.is_some()
    }

    fn farmer_take_farm(&mut self, w: Id, farm: Id) {
        let (uid, owner, pos) = self.entities.get(w).map_or((0, 0, Pos::default()), |e| (e.uid, e.owner, e.pos));
        let way = self.entities.get(farm).map_or(0, |e| e.pos.dist(pos));
        if let Some(b) = self.entities.building_mut(farm) {
            b.worker = w;
            b.worker_inside = false;
            b.role = RoleState::WorkerComing;
        }
        if let Some(s) = self.entities.settler_mut(w) {
            s.home = farm;
            s.activity = Activity::Dark;
            s.walker.stop();
        }
        let mut r = super::Worker::new(uid, Task::GoHome);
        r.building = farm;
        r.until = self.dark_patience(owner, way).unwrap_or(0);
        self.dark.workers.insert(w, r);
        self.sched.register(w, 1);
    }

    /// The farmer reached his farm's door: he goes inside.
    pub(crate) fn farmer_enter(&mut self, w: Id, farm: Id) {
        if let Some(e) = self.entities.get(w) {
            let i = self.world.idx(e.pos);
            if self.world.map_obj[i] == w {
                self.world.map_obj[i] = 0;
            }
        }
        if let Some(s) = self.entities.settler_mut(w) {
            s.visible = false;
            s.walker.stop();
            s.anim = 0;
        }
        if let Some(r) = self.dark.workers.get_mut(&w) {
            r.task = Task::Inside;
        }
        if let Some(b) = self.entities.building_mut(farm) {
            b.worker = w;
            b.worker_inside = true;
            b.role = RoleState::Rest { counter: 0 };
        }
        self.sched.unregister(w);
        self.sched.register(farm, 1);
    }

    // ------------------------------------------------------------ hall

    /// Stock a hall needs for a manakopter: (boards, iron bars, mana).
    pub fn kopter_requirements(&self, owner: u8) -> (u8, u8, u32) {
        if self.dark_full(owner) {
            return (0, 0, self.numbers().dark.kopter.max(0) as u32);
        }
        if self.dark_playable(owner) {
            return (0, 0, super::play::KOPTER_MANA);
        }
        (
            self.ai_cfg("DTManakopterRequiredBoards", 5).clamp(0, 255) as u8,
            self.ai_cfg("DTManakopterRequiredIron", 5).clamp(0, 255) as u8,
            self.ai_cfg("DTManakopterRequiredMana", 4).max(0) as u32,
        )
    }

    /// A hall builds a manakopter when it has none, its stock suffices and
    /// the player has the mana (one per hall). A computer player's hall
    /// waits to be told (`hall_makes_kopter`).
    fn update_hall(&mut self, id: Id) {
        self.sched.register(id, UPDATE);
        let Some((owner, uid)) = self.entities.get(id).map(|e| (e.owner, e.uid)) else {
            return;
        };
        self.dark.halls.entry(id).or_insert(super::Hall { uid, ..Default::default() });
        if self.tribe_is_led(owner) {
            return self.update_led_hall(id, owner);
        }
        if self.hall_has_kopter(id) {
            return;
        }
        let (rb, ri, rm) = self.kopter_requirements(owner);
        let h = &self.dark.halls[&id];
        let mana = self.players.get(owner as usize - 1).map_or(0, |p| p.mana);
        if h.boards < rb || h.iron < ri || mana < rm {
            return;
        }
        if !self.finish_kopter(id, owner) {
            return;
        }
        if let Some(p) = self.player_mut(owner) {
            p.mana -= rm;
        }
        let h = self.dark.halls.get_mut(&id).unwrap();
        h.boards -= rb;
        h.iron -= ri;
    }

    fn hall_has_kopter(&self, hall: Id) -> bool {
        let h = self.dark.halls.get(&hall);
        h.is_some_and(|h| {
            h.kopter != 0 && self.entities.get(h.kopter).is_some_and(|e| e.alive && e.uid == h.kopter_uid)
        })
    }

    fn finish_kopter(&mut self, hall: Id, owner: u8) -> bool {
        let Some(k) = self.exit_cell(hall).and_then(|at| self.create_kopter(owner, at, hall)) else {
            return false;
        };
        let uid = self.entities.get(k).map_or(0, |e| e.uid);
        if let Some(h) = self.dark.halls.get_mut(&hall) {
            (h.kopter, h.kopter_uid) = (k, uid);
        }
        true
    }

    /// A computer player's hall gathers mana as far as it has goods for it, and puts one piece
    /// after the other into the manakopter it makes. It begins with all it needs.
    fn update_led_hall(&mut self, id: Id, owner: u8) {
        let (rb, ri, rm) = self.kopter_requirements(owner);
        let tick = self.tick;
        let h = self.dark.halls.get_mut(&id).unwrap();
        if !h.begun {
            h.begun = true;
            (h.boards, h.iron, h.mana) = (h.boards.max(rb), h.iron.max(ri), h.mana.max(rm));
        }
        if h.making == 0 {
            if h.mana < rm && h.mana < u32::from(h.boards.min(h.iron)) {
                h.mana += 1;
            }
            return;
        }
        if tick >= h.next && h.making > 1 {
            h.making -= 1;
            h.next = tick + PIECE;
        } else if tick >= h.next && self.finish_kopter(id, owner) {
            self.dark.halls.get_mut(&id).unwrap().making = 0;
        }
        let wait = self.dark.halls[&id].next.saturating_sub(tick).clamp(1, UPDATE);
        self.sched.register(id, wait);
    }

    /// Told to make a manakopter; whether it can.
    pub(crate) fn hall_makes_kopter(&mut self, hall: Id) -> bool {
        let owner = self.entities.get(hall).map_or(0, |e| e.owner);
        let (rb, ri, rm) = self.kopter_requirements(owner);
        let tick = self.tick;
        let has = self.hall_has_kopter(hall);
        let Some(h) = self.dark.halls.get_mut(&hall) else {
            return false;
        };
        if has || h.making > 0 || !h.begun || h.boards < rb || h.iron < ri || h.mana < rm {
            return false;
        }
        h.boards -= rb;
        h.iron -= ri;
        h.mana -= rm;
        h.making = u32::from(rb) + u32::from(ri) + rm;
        h.next = tick + PIECE;
        self.sched.register(hall, PIECE);
        true
    }

    /// The good (boards or iron bars) a player's hall lacks most.
    pub(crate) fn hall_wants(&self, player: u8) -> Option<u8> {
        let (rb, ri, _) = self.kopter_requirements(player);
        let hall = self.dark_buildings_of(player, &[bt::KOPTER_HALL]).into_iter().next()?;
        let h = self.dark.halls.get(&hall).filter(|h| h.begun)?;
        let (boards, iron) = (rb.saturating_sub(h.boards), ri.saturating_sub(h.iron));
        match (boards, iron) {
            (0, 0) => None,
            _ if boards > iron => Some(good::BOARD),
            _ => Some(good::IRONBAR),
        }
    }

    /// AI cheat: the hall's stock is filled for free.
    pub fn dark_fill_hall(&mut self, hall: Id) {
        let owner = self.entities.get(hall).map_or(0, |e| e.owner);
        let (rb, ri, _) = self.kopter_requirements(owner);
        if let Some(h) = self.dark.halls.get_mut(&hall) {
            h.boards = h.boards.max(rb);
            h.iron = h.iron.max(ri);
        }
    }

    /// First hall of `owner` lacking boards (good 7) or iron bars (good 20).
    pub fn hall_needing(&self, owner: u8) -> Option<(Id, bool, bool)> {
        let (rb, ri, _) = self.kopter_requirements(owner);
        self.dark_buildings_of(owner, &[bt::KOPTER_HALL])
            .into_iter()
            .find_map(|id| {
                let h = self.dark.halls.get(&id)?;
                (h.boards < rb || h.iron < ri).then_some((id, h.boards < rb, h.iron < ri))
            })
    }

    /// Manakopters of a player (alive), id order.
    pub fn kopters_of(&self, owner: u8) -> Vec<Id> {
        self.dark
            .kopters
            .iter()
            .filter(|(id, k)| {
                self.entities
                    .get(**id)
                    .is_some_and(|e| e.alive && e.uid == k.uid && e.owner == owner)
            })
            .map(|(&id, _)| id)
            .filter(|&id| {
                self.entities
                    .settler(id)
                    .is_some_and(|s| s.stype == MANAKOPTER)
            })
            .collect()
    }
}
