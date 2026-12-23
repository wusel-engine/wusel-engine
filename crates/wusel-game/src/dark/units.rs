//! Settlers with `Activity::Dark`: dark gardeners (green → dark), mushroom
//! farmers and slaves. Job lists of SettlerValues.xml / jobInfo.xml:
//! `JOB_DARKGARDENER_WORK` (walk, seed 26, search),
//! `JOB_MUSHROOMFARMER_PLANT/WORK`, `JOB_SLAVEDSETTLER_*`. (The other
//! tribes' gardeners are specialists, specialists.rs.)

use super::{
    DARK_GARDENER, GARDENER, MANAKOPTER, MUSHROOM_FARMER, SHAMAN, SLAVE, Task, Worker, bt,
};
use crate::entity::{Activity, Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral, direction_of};
use crate::walk::wflag;
use crate::world::flag;

/// Search radii of dark gardeners: near first, then wide (our choice).
const SEARCH_NEAR: usize = 8;
const SEARCH_FAR: usize = 24;
/// Idle dark gardeners / workers look for work again after this many ticks.
const RETRY: u32 = 100;
/// A farmer who cannot get to a door waits this many ticks longer than the
/// way takes; from this many cells away he then goes on all the same.
const PATIENCE: u32 = 140;
const CROWD: i32 = 9;
/// Slaves per farm before a slave picks another one.
const SLAVES_PER_FARM: usize = 3;

impl Game {
    pub(crate) fn part(&self, name: &str) -> i32 {
        self.rules().names().g(name)
    }

    /// Duration of a timed job node: whole animation cycles covering
    /// `duration` (0 = one cycle), minus one tick.
    pub(crate) fn node_ticks(&self, tribe: u8, part: &str, dir: u8, duration: i32) -> u32 {
        let f = self
            .rules()
            .frames(tribe, self.part(part), dir as i32)
            .max(1);
        if duration <= 0 {
            return f;
        }
        let k = (duration as u32).div_ceil(f).max(1);
        (k * f).saturating_sub(1).max(1)
    }

    pub(crate) fn set_anim(&mut self, id: Id, part: &str) {
        let p = self.part(part).max(0) as u16;
        let tick = self.tick;
        if let Some(s) = self.entities.settler_mut(id) {
            if s.anim != p {
                s.anim = p;
                s.anim_start = tick;
            }
        }
    }

    fn face(&mut self, id: Id, to: Pos) {
        let Some(pos) = self.entities.get(id).map(|e| e.pos) else {
            return;
        };
        if pos != to {
            let d = direction_of(to.x - pos.x, to.y - pos.y);
            if let Some(s) = self.entities.settler_mut(id) {
                s.dir = d;
            }
        }
    }

    /// Idle hook (job.rs): an idle dark gardener / mushroom farmer / slave
    /// looks for work. Returns true when handled (also when it stays idle and
    /// retries later).
    pub(crate) fn dark_idle(&mut self, id: Id) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        if e.owner == 0 {
            return false;
        }
        let uid = e.uid;
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        // a stale record (order by the player, released worker)
        if let Some(r) = self.dark.workers.remove(&id) {
            if r.reserved {
                self.release_cell(r.target);
            }
        }
        match stype {
            DARK_GARDENER => {
                self.dark.workers.insert(id, Worker::new(uid, Task::Search));
                if self.gardener_search_start(id) {
                    return true;
                }
                self.dark.workers.remove(&id);
                self.sched.register(id, RETRY);
                true
            }
            MUSHROOM_FARMER => {
                if !self.farmer_find_farm(id) {
                    self.sched.register(id, RETRY);
                }
                true
            }
            SLAVE => {
                self.dark.workers.insert(id, Worker::new(uid, Task::Search));
                if let Some(s) = self.entities.settler_mut(id) {
                    s.activity = Activity::Dark;
                }
                self.sched.register(id, 1);
                true
            }
            _ => false,
        }
    }

    /// Scheduler entry for `Activity::Dark` settlers.
    pub fn update_dark_settler(&mut self, id: Id) {
        let Some(stype) = self.entities.settler(id).map(|s| s.stype) else {
            return;
        };
        if stype == MANAKOPTER {
            self.update_kopter(id);
            return;
        }
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        if !self.dark.workers.get(&id).is_some_and(|w| w.uid == uid) {
            self.dark.workers.remove(&id);
            self.release_settler(id);
            return;
        }
        match stype {
            DARK_GARDENER => self.update_gardener(id),
            MUSHROOM_FARMER => self.update_farmer(id),
            SLAVE => self.update_slave(id),
            _ => {
                self.dark.workers.remove(&id);
                self.release_settler(id);
            }
        }
    }

    /// Give up the current task: release the reservation, become idle (the
    /// idle hook retries after `wait` ticks).
    fn dark_give_up(&mut self, id: Id, wait: u32) {
        if let Some(r) = self.dark.workers.remove(&id) {
            if r.reserved {
                self.release_cell(r.target);
            }
        }
        self.release_settler(id);
        self.sched.register(id, wait);
    }

    /// One walk step for a Dark worker; Some(true) arrived, Some(false)
    /// walking (rescheduled), None failed.
    fn dark_walk(&mut self, id: Id, to: Pos, flags: u32, anim: &str) -> Option<bool> {
        self.set_anim(id, anim);
        match self.go(id, to, flags) {
            Ok(Some(t)) => {
                self.sched.register(id, t);
                Some(false)
            }
            Ok(None) => Some(true),
            Err(()) => None,
        }
    }

    // ------------------------------------------------------------ dark gardeners

    /// A cell a (dark) gardener may convert, with the number of
    /// neighbours already of the wanted kind.
    fn convertible(&self, c: Pos, to_dark: bool, sector: u32) -> Option<usize> {
        if !self.is_land_cell(c) {
            return None;
        }
        let i = self.world.idx(c);
        let f = self.world.flags[i];
        if f & (flag::WORK | flag::BUILDING) != 0 || (f & flag::DARK != 0) == to_dark {
            return None;
        }
        if !to_dark && self.mushroom_at(c) {
            return None;
        }
        // reachable: the cell or (objects) a neighbour in our walking sector
        let t = self.tiling();
        let reach = t.sector(&self.world, c) == sector
            || DIRS
                .iter()
                .any(|&(dx, dy)| t.sector(&self.world, c.offset(dx, dy)) == sector);
        if !reach {
            return None;
        }
        Some(
            DIRS.iter()
                .filter(|&&(dx, dy)| {
                    let q = c.offset(dx, dy);
                    self.is_land_cell(q) && self.is_dark(q) == to_dark
                })
                .count(),
        )
    }

    /// Land to convert near `pos`: the first cell in spiral order with more
    /// than 4 neighbours of the wanted kind, else the first with at least
    /// one, else the first convertible one.
    pub fn land_search(&self, pos: Pos, radius: usize, to_dark: bool) -> Option<Pos> {
        let sector = self.tiling().sector(&self.world, pos);
        if sector == 0 {
            return None;
        }
        let (mut some, mut any) = (None, None);
        for e in Spiral::get().up_to(radius) {
            let c = pos.offset(e.dx as i32, e.dy as i32);
            let Some(k) = self.convertible(c, to_dark, sector) else {
                continue;
            };
            if k > 4 {
                return Some(c);
            }
            if k >= 1 && some.is_none() {
                some = Some(c);
            }
            if any.is_none() {
                any = Some(c);
            }
        }
        some.or(any)
    }

    /// Next work of a dark gardener (green land), near first, then wide.
    fn gardener_target(&self, id: Id) -> Option<Pos> {
        let (pos, owner) = self.entities.get(id).map(|e| (e.pos, e.owner))?;
        if self.dark_playable(owner) {
            return self.dark_garden(owner, pos);
        }
        [SEARCH_NEAR, SEARCH_FAR]
            .into_iter()
            .find_map(|r| self.land_search(pos, r, true))
    }

    /// Search and start the next work; false = nothing to do.
    fn gardener_search_start(&mut self, id: Id) -> bool {
        let Some(t) = self.gardener_target(id) else {
            return false;
        };
        let i = self.world.idx(t);
        self.world.flags[i] |= flag::WORK;
        let tick = self.tick;
        if let Some(r) = self.dark.workers.get_mut(&id) {
            r.task = Task::GoConvert;
            r.target = t;
            r.reserved = true;
            r.fails = 0;
            r.until = tick;
        }
        if let Some(s) = self.entities.settler_mut(id) {
            s.activity = Activity::Dark;
            s.walker.stop();
        }
        self.sched.register(id, 1);
        true
    }

    fn update_gardener(&mut self, id: Id) {
        let tick = self.tick;
        let r = self.dark.workers[&id].clone();
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        match r.task {
            Task::Search => {
                if !self.gardener_search_start(id) {
                    self.dark_give_up(id, RETRY);
                }
            }
            Task::GoConvert => {
                match self.dark_walk(
                    id,
                    r.target,
                    wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH,
                    "DG_WALK",
                ) {
                    Some(false) => {}
                    Some(true) => {
                        self.face(id, r.target);
                        let dir = self.entities.settler(id).map_or(0, |s| s.dir);
                        let n = self.node_ticks(tribe, "DG_SEED", dir, 26);
                        self.set_anim(id, "DG_SEED");
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = Task::Convert;
                        w.until = tick + n;
                        self.sched.register(id, n);
                    }
                    None => self.dark_give_up(id, 31),
                }
            }
            Task::Convert => {
                if tick < r.until {
                    self.sched.register(id, r.until - tick);
                    return;
                }
                self.release_cell(r.target);
                let owner = self.entities.get(id).map_or(0, |e| e.owner);
                if self.dark_playable(owner) {
                    self.dark_garden_done(owner, r.target);
                } else {
                    self.convert_patch(r.target, true);
                }
                let w = self.dark.workers.get_mut(&id).unwrap();
                w.task = Task::Search;
                w.reserved = false;
                self.set_anim(id, "DG_WALK");
                self.sched.register(id, 1);
            }
            _ => self.dark_give_up(id, 1),
        }
    }

    /// Player/AI order: dark gardeners walk to `at` and work there (the walk
    /// is a plain `GoTo`; the idle hook starts the search from there);
    /// gardeners get a specialist order, shamans a move order.
    pub fn dark_send_to_work(&mut self, player: u8, id: Id, at: Pos) {
        let Some(e) = self
            .entities
            .get(id)
            .filter(|e| e.alive && e.owner == player)
        else {
            return;
        };
        let _ = e;
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        if stype == SHAMAN {
            self.apply_military(&crate::game::Command::MoveUnits {
                player,
                ids: vec![id],
                to: at,
                flags: 0,
            });
            return;
        }
        if stype == GARDENER {
            self.order_specialists(player, &[id], at);
            return;
        }
        if stype != DARK_GARDENER || !self.world.inside(at) {
            return;
        }
        let visible = self.entities.settler(id).is_some_and(|s| s.visible);
        if !visible {
            return;
        }
        if let Some(r) = self.dark.workers.remove(&id) {
            if r.reserved {
                self.release_cell(r.target);
            }
        }
        if let Some(s) = self.entities.settler_mut(id) {
            s.activity = Activity::GoTo {
                to: at,
                enter: false,
            };
            s.walker.go(at, wflag::CLOSE_ENOUGH);
        }
        self.sched.register(id, 1);
    }

    // ------------------------------------------------------------ farmers

    fn update_farmer(&mut self, id: Id) {
        let tick = self.tick;
        let r = self.dark.workers[&id].clone();
        let farm = r.building;
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        if !self.farmer_of(farm, id) {
            // the farm is gone: free farmer again
            if let Some(s) = self.entities.settler_mut(id) {
                s.home = 0;
                s.visible = true;
            }
            self.dark_give_up(id, 1);
            return;
        }
        match r.task {
            Task::Inside => {}
            Task::GoPlant | Task::GoHarvest => {
                let anim = if r.task == Task::GoPlant {
                    "MF_WALK_SMALLMUSHROOM"
                } else {
                    "MF_WALK"
                };
                match self.dark_walk(
                    id,
                    r.target,
                    wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH,
                    anim,
                ) {
                    Some(false) => {}
                    Some(true) => {
                        self.face(id, r.target);
                        let plant = r.task == Task::GoPlant;
                        let part = if plant { "MF_PLANT" } else { "MF_PICKUP_MANA" };
                        let dir = self.entities.settler(id).map_or(0, |s| s.dir);
                        let mut n = self.node_ticks(tribe, part, dir, 0);
                        if n <= 1 {
                            n = 20; // no animation in the data
                        }
                        self.set_anim(id, part);
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = if plant { Task::Plant } else { Task::Harvest };
                        w.until = tick + n;
                        self.sched.register(id, n);
                    }
                    None => self.farmer_home(id),
                }
            }
            Task::Plant | Task::Harvest => {
                if tick < r.until {
                    self.sched.register(id, r.until - tick);
                    return;
                }
                self.release_cell(r.target);
                if let Some(w) = self.dark.workers.get_mut(&id) {
                    w.reserved = false;
                }
                let i = self.world.idx(r.target);
                if r.task == Task::Plant {
                    if self.world.deco[i] == 0
                        && self.world.map_obj[i] == 0
                        && self.is_dark(r.target)
                    {
                        self.plant(r.target, crate::ids::plant::MUSHROOM);
                    }
                    self.farmer_home(id);
                    return;
                }
                let ripe = crate::crops::is_mushroom(self.world.deco[i])
                    && self.world.deco_stage[i] == crate::crops::STAGE_RIPE;
                if !ripe {
                    self.farmer_home(id);
                    return;
                }
                self.remove_plant(r.target);
                let (owner, pos) = self.entities.get(id).map(|e| (e.owner, e.pos)).unwrap();
                match self.nearest_temple(owner, pos) {
                    Some(t) => {
                        let way = self.entities.get(t).map_or(0, |e| e.pos.dist(pos)) as u32;
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = Task::GoTemple;
                        w.building2 = t;
                        w.fails = 0;
                        w.until = tick + PATIENCE + way * 10;
                        self.sched.register(id, 1);
                    }
                    None => self.farmer_home(id),
                }
            }
            Task::GoTemple => {
                let Some(door) = self
                    .entities
                    .get(r.building2)
                    .filter(|e| e.alive)
                    .and_then(|_| self.door_of(r.building2))
                else {
                    self.farmer_home(id);
                    return;
                };
                let there = self.farmer_in_crowd(id, door, r.until);
                let flags = wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH;
                match if there { Some(true) } else { self.dark_walk(id, door, flags, "MF_WALK_MANA") } {
                    Some(false) => {}
                    Some(true) => {
                        let owner = self.entities.get(id).map_or(0, |e| e.owner);
                        let mana = if self.dark_playable(owner) {
                            self.sphere_mana(farm)
                        } else {
                            self.mana_per_sphere(owner)
                        };
                        if let Some(p) = self.player_mut(owner) {
                            p.mana += mana;
                            p.mana_total += mana;
                        }
                        if let Some(p) = self.dark_player(owner) {
                            p.mana_spheres += 1;
                        }
                        self.dark.events.push(super::DarkEvent::Mana {
                            player: owner,
                            at: door,
                        });
                        self.farmer_home(id);
                    }
                    None => self.farmer_home(id),
                }
            }
            Task::GoHome => {
                let Some(door) = self.door_of(farm) else {
                    self.dark_give_up(id, 1);
                    return;
                };
                let there = self.farmer_in_crowd(id, door, r.until);
                let flags = wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH;
                match if there { Some(true) } else { self.dark_walk(id, door, flags, "MF_WALK") } {
                    Some(false) => {}
                    Some(true) => self.farmer_enter(id, farm),
                    None => {
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.fails += 1;
                        if w.fails > 5 {
                            // cannot reach the farm: give it up
                            if let Some(b) = self.entities.building_mut(farm) {
                                b.worker = 0;
                                b.worker_inside = false;
                                b.role = crate::entity::RoleState::NeedWorker;
                            }
                            if let Some(s) = self.entities.settler_mut(id) {
                                s.home = 0;
                            }
                            self.dark_give_up(id, RETRY);
                        } else {
                            self.sched.register(id, 31);
                        }
                    }
                }
            }
            _ => self.farmer_home(id),
        }
    }

    /// A farmer of a tribe somebody plays stands in a crowd at the door he
    /// wants to and has waited long enough: near is good enough then.
    fn farmer_in_crowd(&self, id: Id, door: Pos, until: u32) -> bool {
        self.tick > until
            && self.entities.get(id).is_some_and(|e| self.dark_playable(e.owner) && e.pos.dist(door) <= CROWD)
    }

    fn farmer_home(&mut self, id: Id) {
        if let Some(w) = self.dark.workers.get_mut(&id) {
            if w.reserved {
                let t = w.target;
                w.reserved = false;
                self.release_cell(t);
            }
        }
        let until = self.tick + 3 * PATIENCE;
        if let Some(w) = self.dark.workers.get_mut(&id) {
            w.task = Task::GoHome;
            w.fails = 0;
            w.until = until;
        }
        self.sched.register(id, 1);
    }

    // ------------------------------------------------------------ slaves

    /// Slaves work at a farm of their owner: they walk to spots around it
    /// and polish (cosmetic, without a production effect).
    fn update_slave(&mut self, id: Id) {
        let tick = self.tick;
        let r = self.dark.workers[&id].clone();
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        let farm_ok = r.building != 0
            && self.entities.get(r.building).is_some_and(|e| {
                e.alive && Some(e.owner) == self.entities.get(id).map(|s| s.owner)
            });
        match r.task {
            Task::Search => {
                let Some(farm) = self.slave_choose_farm(id) else {
                    self.dark_give_up(id, RETRY * 2);
                    return;
                };
                let w = self.dark.workers.get_mut(&id).unwrap();
                w.building = farm;
                self.slave_next_spot(id);
            }
            Task::GoFarm => {
                if !farm_ok {
                    self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
                    self.sched.register(id, 1);
                    return;
                }
                match self.dark_walk(id, r.target, wflag::CLOSE_ENOUGH, "SS_WALK") {
                    Some(false) => {}
                    Some(true) => {
                        let at = self.entities.get(r.building).map_or(r.target, |e| e.pos);
                        self.face(id, at);
                        let dir = self.entities.settler(id).map_or(0, |s| s.dir);
                        let n = 2 * self.node_ticks(tribe, "SS_POLISH", dir, 0).max(8);
                        self.set_anim(id, "SS_POLISH");
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = Task::Polish;
                        w.until = tick + n;
                        self.sched.register(id, n);
                    }
                    None => self.slave_next_spot(id),
                }
            }
            Task::Inside => {} // carried by a manakopter
            Task::Polish => {
                if tick < r.until {
                    self.sched.register(id, r.until - tick);
                    return;
                }
                if !farm_ok {
                    self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
                    self.sched.register(id, 1);
                    return;
                }
                let owner = self.entities.get(id).map_or(0, |e| e.owner);
                if self.dark_playable(owner) && !self.dark_slave_stays(r.building) {
                    if self.dark_sacrifice(id, r.building) {
                        return;
                    }
                    // something new to do?
                    self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
                    self.sched.register(id, 1);
                    return;
                }
                self.slave_next_spot(id);
            }
            _ => {
                self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
                self.sched.register(id, 1);
            }
        }
    }

    /// Nearest own farm with fewer than 3 slaves, else the nearest farm,
    /// else the nearest temple (`JOB_SLAVEDSETTLER_COME_TO_TEMPLE`).
    fn slave_choose_farm(&self, id: Id) -> Option<Id> {
        let (owner, pos) = self.entities.get(id).map(|e| (e.owner, e.pos))?;
        if self.dark_playable(owner) {
            return self.dark_slave_place(id);
        }
        let dist = |b: Id| self.entities.get(b).map_or(i32::MAX, |e| e.pos.dist(pos));
        let farms = self.dark_buildings_of(owner, &[bt::MUSHROOM_FARM]);
        let load = |f: Id| {
            self.dark
                .workers
                .iter()
                .filter(|(w, r)| **w != id && r.building == f)
                .filter(|(w, _)| self.entities.settler(**w).is_some_and(|s| s.stype == SLAVE))
                .count()
        };
        farms
            .iter()
            .copied()
            .filter(|&f| load(f) < SLAVES_PER_FARM)
            .min_by_key(|&f| (dist(f), f))
            .or_else(|| farms.iter().copied().min_by_key(|&f| (dist(f), f)))
            .or_else(|| self.nearest_temple(owner, pos))
    }

    /// Walk to a random free spot 3..4 cells from the slave's farm.
    fn slave_next_spot(&mut self, id: Id) {
        let farm = self.dark.workers[&id].building;
        let Some(at) = self.entities.get(farm).map(|e| e.pos) else {
            self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
            self.sched.register(id, 1);
            return;
        };
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        if self.dark_playable(owner) {
            let to = self.dark_slave_spot(id, at);
            let w = self.dark.workers.get_mut(&id).unwrap();
            let wait = if to.is_some() { 1 } else { RETRY };
            w.task = if to.is_some() { Task::GoFarm } else { Task::Search };
            w.target = to.unwrap_or(at);
            self.sched.register(id, wait);
            return;
        }
        let sp = Spiral::get();
        let (a, b) = (sp.first(3), sp.last(4));
        let n = (b - a + 1) as u32;
        let start = self.rng.modulo(n) as usize;
        let spot = (0..n as usize)
            .map(|k| sp.entries[a + (start + k) % n as usize])
            .map(|e| at.offset(e.dx as i32, e.dy as i32))
            .find(|&c| self.world.inside(c) && self.world.free(c))
            .unwrap_or(at);
        let w = self.dark.workers.get_mut(&id).unwrap();
        w.task = Task::GoFarm;
        w.target = spot;
        self.sched.register(id, 1);
    }

    /// Detach a settler from whatever it is doing (enslaved, boarding):
    /// work reservations, carried goods, pile reservations, building
    /// assignments, site lists, conversions.
    pub(crate) fn detach_settler(&mut self, id: Id) {
        // a carrier on his way to the barracks gives the goods back
        if self.unit(id).is_some_and(|u| u.recruit.is_some()) {
            self.cancel_recruit(id);
        }
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let pos = e.pos;
        let owner = e.owner;
        let Kind::Settler(s) = e.kind.clone() else {
            return;
        };
        match &s.activity {
            Activity::Job(run) => {
                if let (Some(t), true) = (run.target, run.reserved) {
                    self.release_cell(t);
                }
                if run.return_to.is_some() {
                    if s.carrying == 0 {
                        if let Some(p) = self.entities.pile_mut(run.source) {
                            p.leaving = p.leaving.saturating_sub(1);
                        }
                        self.release_slot_if_empty(run.source);
                    }
                    if let Some(p) = self.entities.pile_mut(run.dest) {
                        p.coming = p.coming.saturating_sub(1);
                    }
                    self.release_slot_if_empty(run.dest);
                }
            }
            Activity::Convert {
                profession,
                tool_pile,
                then,
            } => {
                if let Some(p) = self.entities.pile_mut(*tool_pile) {
                    p.leaving = p.leaving.saturating_sub(1);
                }
                self.release_slot_if_empty(*tool_pile);
                if *then == 0 {
                    if let Some(w) = self.want_mut(owner, *profession) {
                        *w += 1;
                    }
                } else if let Some(b) = self.entities.building_mut(*then) {
                    if b.worker == id {
                        b.worker = 0;
                        b.role = crate::entity::RoleState::NeedWorker;
                    }
                }
            }
            Activity::Dig { site, .. } | Activity::Build { site, .. } => {
                if let Some(st) = self
                    .entities
                    .building_mut(*site)
                    .and_then(|b| b.site.as_mut())
                {
                    st.diggers.retain(|&d| d != id);
                    st.builders.retain(|b| b.1 != id);
                }
            }
            Activity::Dark => {
                if let Some(r) = self.dark.workers.remove(&id) {
                    if r.reserved {
                        self.release_cell(r.target);
                    }
                }
            }
            _ => {}
        }
        if s.carrying != 0 {
            self.drop_goods(pos, s.carrying, 1);
        }
        if s.home != 0 {
            let home = s.home;
            if let Some(b) = self.entities.building_mut(home) {
                if b.worker == id {
                    b.worker = 0;
                    b.worker_inside = false;
                    b.role = crate::entity::RoleState::NeedWorker;
                    self.sched.register(home, 31);
                }
            }
        }
        self.mil.fleeing.remove(&id);
        if let Some(st) = self.entities.settler_mut(id) {
            st.carrying = 0;
            st.home = 0;
            st.strike = false;
            st.vpos = None;
            st.walker.stop();
            st.activity = Activity::Idle;
        }
    }
}
