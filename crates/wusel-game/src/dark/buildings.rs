//! Dark Tribe buildings: the dark temple / fortress (unit production for
//! mana, the temple's strike), the mushroom farm (its farmer's work
//! cycle) and the manakopter hall.

use super::{
    DarkEvent, ENDLESS, MANAKOPTER, MUSHROOM_FARMER, ORDER_SLOTS, Task, bt, is_dark_building,
};
use crate::entity::{Activity, Id, Kind, RoleState};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::magic::{Future, FutureKind};
use crate::military::{DOOR_TYPE, warrior_type};
use crate::world::flag;

/// Update period of Dark Tribe buildings (the temple: every 31 ticks).
const UPDATE: u32 = 31;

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
        let m = self.mushroom_farms(owner);
        if m > 0 {
            self.temple_strike(id, owner, at, m as i32);
        }
        self.temple_produce(id, owner);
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
            .iter()
            .filter(|e| {
                e.alive
                    && e.owner == owner
                    && matches!(&e.kind, Kind::Settler(s) if s.stype == MUSHROOM_FARMER && s.home == 0)
            })
            .count();
        farms.saturating_sub(free)
    }

    /// One ordered unit per update in round robin over the six slots, while
    /// the player has ≥ 10 mana and the unit's cost. Farms without a farmer
    /// order mushroom farmers implicitly.
    fn temple_produce(&mut self, id: Id, owner: u8) {
        let Some(mana) = self.players.get(owner as usize - 1).map(|p| p.mana) else {
            return;
        };
        if mana < self.numbers().temple_min_mana as u32 {
            return;
        }
        let need_farmers = self.farmers_needed(owner);
        let Some(p) = self.dark_player(owner).cloned() else {
            return;
        };
        for k in 0..6 {
            let slot = (p.next_slot as usize + k) % 6;
            let stype = ORDER_SLOTS[slot];
            if stype == 0 {
                continue;
            }
            let ordered = p.orders[slot] > 0 || (stype == MUSHROOM_FARMER && need_farmers > 0);
            let cost = self.dark_unit_cost(stype);
            if !ordered || mana < cost {
                continue;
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

    /// The temple's strike: with m mushroom farms, enemy fighters on green
    /// land of the temple's sector within radius `24 − 2·(4 − m)` are struck
    /// with chance `25·m %`, at most `16·m²` units (m ≥ 4: radius 24,
    /// always, unlimited). Beyond radius 16 at most `clamp(4 + 4m, 8, 15)`
    /// units and the chance falls linearly with the distance (the original is
    /// only known to hit 8..15, falling). A struck unit takes 255 damage 6..21 ticks
    /// later.
    fn temple_strike(&mut self, id: Id, owner: u8, at: Pos, m: i32) {
        let (r, chance, cap) = if m >= 4 {
            (24, 100, u32::MAX)
        } else {
            (24 - 2 * (4 - m), 25 * m, (16 * m * m) as u32)
        };
        let far_cap = (4 + 4 * m).clamp(8, 15) as u32;
        let Some(door) = self.exit_cell(id) else {
            return;
        };
        let sector = self.tiling().sector(&self.world, door);
        if sector == 0 {
            return;
        }
        // candidates: settlers in spiral order, then war machines / carts
        // (vehicles with a warrior type) in id order
        let mut cands: Vec<(Id, u32, Pos, i32)> = Vec::new();
        for e in Spiral::get().up_to(r as usize) {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let o = self.world.map_obj[i];
            if o < 7 || self.world.flags[i] & flag::DARK != 0 {
                continue;
            }
            let Some(t) = self.entities.get(o) else {
                continue;
            };
            let Kind::Settler(s) = &t.kind else {
                continue;
            };
            if s.stype == DOOR_TYPE
                || warrior_type(s.stype) == 0
                || !t.alive
                || !self.enemies(owner, t.owner)
                || !self.on_map(o)
                || self.tiling().sector(&self.world, c) != sector
            {
                continue;
            }
            cands.push((o, t.uid, c, e.ring as i32));
        }
        for q in 1..=self.players.len() as u8 {
            if !self.enemies(owner, q) {
                continue;
            }
            for v in self.vehicles_of(q) {
                let Some(e) = self.entities.get(v).filter(|e| e.alive) else {
                    continue;
                };
                let c = e.pos;
                let d = c.dist(at);
                if d > r
                    || !self.world.inside(c)
                    || self.is_dark(c)
                    || self.tiling().sector(&self.world, c) != sector
                {
                    continue;
                }
                cands.push((v, e.uid, c, d));
            }
        }
        let (mut struck, mut far) = (0u32, 0u32);
        let tick = self.tick;
        for (o, uid, c, d) in cands {
            let mut ch = chance;
            if d > 16 {
                if far >= far_cap {
                    continue;
                }
                ch = chance * (r - d + 1) / (r - 16 + 1);
            }
            if !self.rng.percent(ch.max(0) as u32) {
                continue;
            }
            if d > 16 {
                far += 1;
            }
            struck += 1;
            let delay = 6 + (self.rng.next() & 15);
            self.mil.future.push(Future {
                at: tick + delay,
                kind: FutureKind::Damage {
                    id: o,
                    uid,
                    amount: self.numbers().strike_damage,
                    by: owner,
                },
            });
            self.dark.events.push(DarkEvent::Strike { from: at, to: c });
            if struck >= cap {
                break;
            }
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

    fn update_farm(&mut self, id: Id) {
        self.sched.register(id, UPDATE);
        let tick = self.tick;
        let Some(b) = self.entities.building(id).cloned() else {
            return;
        };
        let w = b.worker;
        if w != 0 && !self.farmer_of(id, w) {
            let bm = self.entities.building_mut(id).unwrap();
            bm.worker = 0;
            bm.worker_inside = false;
            bm.role = RoleState::NeedWorker;
            return;
        }
        if w == 0 || !b.worker_inside || !b.working {
            return;
        }
        let Some(rec) = self.dark.workers.get(&w) else {
            return;
        };
        if rec.task != Task::Inside {
            return;
        }
        if tick < rec.until {
            self.sched.register(id, rec.until - tick);
            return;
        }
        let Some((center, radius)) = self.work_area(id) else {
            return;
        };
        let job = if let Some(t) = self.farm_search(center, radius, true) {
            Some((Task::GoHarvest, t))
        } else {
            self.farm_search(center, radius, false)
                .map(|t| (Task::GoPlant, t))
        };
        match job {
            Some((task, t)) => self.farmer_go_out(id, w, task, t),
            None => {
                if let Some(r) = self.dark.workers.get_mut(&w) {
                    r.until = tick + 62;
                }
            }
        }
    }

    /// Working-area centre and radius of a building.
    fn work_area(&self, id: Id) -> Option<(Pos, usize)> {
        let e = self.entities.get(id)?;
        let b = self.entities.building(id)?;
        let info = self.building_info(e.tribe, b.btype)?;
        Some((
            e.pos.offset(b.work_center.0, b.work_center.1),
            info.working_area_radius.clamp(1, 30) as usize,
        ))
    }

    /// Mushroom farm searches: a ripe mushroom, or a seed position (dark
    /// land; own cell and ring 1 free of flags 0x7B, like a hive's).
    pub fn farm_search(&self, center: Pos, radius: usize, ripe: bool) -> Option<Pos> {
        let w = &self.world;
        Spiral::get().up_to(radius).iter().find_map(|e| {
            let c = center.offset(e.dx as i32, e.dy as i32);
            if !w.inside(c) {
                return None;
            }
            let i = w.idx(c);
            let ok = if ripe {
                crate::crops::is_mushroom(w.deco[i])
                    && w.deco_stage[i] == crate::crops::STAGE_RIPE
                    && w.flags[i] & flag::WORK == 0
            } else {
                w.deco[i] == 0
                    && w.map_obj[i] == 0
                    && w.pile[i] == 0
                    && w.flags[i] & flag::DARK != 0
                    && self.is_land_cell(c)
                    && std::iter::once((0, 0))
                        .chain(crate::grid::DIRS)
                        .all(|(dx, dy)| {
                            let q = c.offset(dx, dy);
                            w.inside(q) && w.flags[w.idx(q)] & 0x7B == 0
                        })
            };
            ok.then_some(c)
        })
    }

    /// The farmer leaves his farm for a job at `target`.
    fn farmer_go_out(&mut self, farm: Id, w: Id, task: Task, target: Pos) {
        let Some(spot) = self.exit_cell(farm) else {
            return;
        };
        let i = self.world.idx(spot);
        self.world.map_obj[i] = w;
        let ti = self.world.idx(target);
        self.world.flags[ti] |= flag::WORK;
        if let Some(e) = self.entities.get_mut(w) {
            e.pos = spot;
            if let Kind::Settler(s) = &mut e.kind {
                s.visible = true;
                s.vpos = None;
                s.from = spot;
                s.walker.stop();
            }
        }
        if let Some(r) = self.dark.workers.get_mut(&w) {
            r.task = task;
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
        let Some(farm) = farm else {
            return false;
        };
        let uid = self.entities.get(w).map_or(0, |e| e.uid);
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
        self.dark.workers.insert(w, r);
        self.sched.register(w, 1);
        true
    }

    /// The farmer reached his farm's door: he goes inside.
    pub(crate) fn farmer_enter(&mut self, w: Id, farm: Id) {
        let tick = self.tick;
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
            r.until = tick + 28;
        }
        if let Some(b) = self.entities.building_mut(farm) {
            b.worker = w;
            b.worker_inside = true;
            b.role = RoleState::Rest { counter: 0 };
        }
        self.sched.unregister(w);
        self.sched.register(farm, 28);
    }

    // ------------------------------------------------------------ hall

    /// Stock a hall needs for a manakopter: (boards, iron bars, mana).
    pub fn kopter_requirements(&self, owner: u8) -> (u8, u8, u32) {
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
    /// the player has the mana (one per hall; the AI's delays are its own).
    fn update_hall(&mut self, id: Id) {
        self.sched.register(id, UPDATE);
        let Some((owner, uid)) = self.entities.get(id).map(|e| (e.owner, e.uid)) else {
            return;
        };
        let h = self.dark.halls.entry(id).or_insert(super::Hall {
            uid,
            boards: 0,
            iron: 0,
            kopter: 0,
            kopter_uid: 0,
        });
        let (kid, kuid) = (h.kopter, h.kopter_uid);
        if kid != 0
            && self
                .entities
                .get(kid)
                .is_some_and(|e| e.alive && e.uid == kuid)
        {
            return;
        }
        let (rb, ri, rm) = self.kopter_requirements(owner);
        let h = &self.dark.halls[&id];
        let mana = self.players.get(owner as usize - 1).map_or(0, |p| p.mana);
        if h.boards < rb || h.iron < ri || mana < rm {
            return;
        }
        let Some(at) = self.exit_cell(id) else {
            return;
        };
        let Some(k) = self.create_kopter(owner, at, id) else {
            return;
        };
        let kuid = self.entities.get(k).map_or(0, |e| e.uid);
        if let Some(p) = self.player_mut(owner) {
            p.mana -= rm;
        }
        let h = self.dark.halls.get_mut(&id).unwrap();
        h.boards -= rb;
        h.iron -= ri;
        h.kopter = k;
        h.kopter_uid = kuid;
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
