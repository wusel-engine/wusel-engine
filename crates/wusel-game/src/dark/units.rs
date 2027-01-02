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
use crate::grid::{Pos, Spiral, direction_of};
use crate::walk::wflag;
use crate::world::flag;

/// How far a dark gardener looks for work, and how many cells at a time.
const SEARCH_RADIUS: usize = 34;
const SEARCH_CELLS: usize = 64;
/// Idle dark gardeners / workers look for work again after this many ticks.
const RETRY: u32 = 100;
/// A farmer who cannot get to a door waits this many ticks longer than the
/// way takes; from this many cells away he then goes on all the same.
const PATIENCE: u32 = 140;
const CROWD: i32 = 9;
/// How often a way may fail before somebody gives up; of a tribe somebody
/// plays, whose people stand everywhere, more often.
const FAILS: u8 = 5;
const FAILS_PLAYED: u8 = 60;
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
        let (uid, owner) = (e.uid, e.owner);
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        // a stale record (order by the player, released worker)
        if let Some(r) = self.dark.workers.remove(&id) {
            if r.reserved {
                self.release_cell(r.target);
            }
        }
        match stype {
            // (a computer player tells them where)
            DARK_GARDENER if self.tribe_is_led(owner) => true,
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
            DARK_GARDENER | SLAVE if self.dark.workers[&id].task == Task::Boards => self.update_boarder(id, if stype == SLAVE { "SS_WALK" } else { "DG_WALK" }),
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

    /// Whoever works outside for the Dark Tribe stops where he is; the farmer in his farm stays in.
    pub(crate) fn dark_lays_down(&mut self, id: Id) {
        let works = self.entities.settler(id).is_some_and(|s| super::autonomous(s.stype));
        if works && self.dark.workers.get(&id).is_some_and(|w| w.task != Task::Inside) {
            let carrying = self.entities.settler_mut(id).map_or(0, |s| std::mem::take(&mut s.carrying));
            if carrying != 0 {
                self.drop_goods(self.entity_pos(id), carrying, 1);
            }
            self.dark_give_up(id, 1);
        }
    }

    /// One walk step for a Dark worker; Some(true) arrived, Some(false)
    /// walking (rescheduled), None failed.
    pub(super) fn dark_walk(&mut self, id: Id, to: Pos, flags: u32, anim: &str) -> Option<bool> {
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

    /// Green land a dark gardener can work at or plant his herb on: nothing on it, nobody there.
    fn may_garden(&self, c: Pos) -> bool {
        const TAKEN: u8 =
            flag::BLOCKED | flag::REPELLING | flag::DARK | flag::BUILDING | flag::DIG | flag::WORK;
        self.may_darken(c) && {
            let (w, i) = (&self.world, self.world.idx(c));
            w.flags[i] & TAKEN == 0 && w.map_obj[i] == 0 && w.deco[i] == 0 && w.pile[i] == 0
        }
    }

    /// His next work: he looks around him, some cells further with every try, and takes what is
    /// near to him and above all to the place he was sent to.
    fn gardener_target(&self, id: Id) -> Option<Pos> {
        let (pos, owner) = self.entities.get(id).map(|e| (e.pos, e.owner))?;
        if self.dark_playable(owner) {
            return self.dark_garden(owner, pos, self.dark_circle(id));
        }
        let goal = self.dark.workers.get(&id).map(|w| w.goal).filter(|&g| g != Pos::default()).unwrap_or(pos);
        let sector = self.tiling().sector(&self.world, pos);
        let far = |a: Pos, b: Pos| {
            let (dx, dy) = (a.x - b.x, a.y - b.y);
            dx * dx + dy * dy - dx * dy
        };
        Spiral::get().up_to(SEARCH_RADIUS).chunks(SEARCH_CELLS).find_map(|cells| {
            cells
                .iter()
                .map(|e| pos.offset(e.dx as i32, e.dy as i32))
                .filter(|&c| self.may_garden(c) && self.tiling().sector(&self.world, c) == sector)
                .take(SEARCH_CELLS / 2)
                .min_by_key(|&c| far(c, pos) + 4 * far(c, goal))
        })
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

    /// Where he can plant a shadow herb: next to him.
    fn herb_place(&self, at: Pos) -> Option<Pos> {
        Spiral::get().up_to(1)[1..]
            .iter()
            .map(|e| at.offset(e.dx as i32, e.dy as i32))
            .find(|&c| self.may_garden(c) && self.object_fits(c, crate::ids::object::SHADOW_HERB, 0))
    }

    fn update_gardener(&mut self, id: Id) {
        let tick = self.tick;
        let r = self.dark.workers[&id].clone();
        let Some((owner, tribe, pos)) = self.entities.get(id).map(|e| (e.owner, e.tribe, e.pos)) else {
            return;
        };
        let playable = self.dark_playable(owner);
        match r.task {
            Task::Search => {
                let begins = self.gardener_search_start(id);
                if !begins && r.stay {
                    // (there may be something to do again later, and nobody has sent him away)
                    self.sched.register(id, RETRY);
                } else if !begins {
                    self.dark_give_up(id, RETRY);
                }
            }
            Task::GoPlace => {
                if self.dark_walk(id, r.goal, wflag::CLOSE_ENOUGH, "DG_WALK") != Some(false) {
                    self.dark.workers.get_mut(&id).unwrap().task = Task::Search;
                    self.sched.register(id, 1);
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
                        let herb = if playable { None } else { self.herb_place(pos) };
                        self.face(id, herb.unwrap_or(r.target));
                        let dir = self.entities.settler(id).map_or(0, |s| s.dir);
                        let n = self.node_ticks(tribe, "DG_SEED", dir, 26);
                        self.set_anim(id, "DG_SEED");
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = Task::Convert;
                        w.until = tick + n;
                        self.sched.register(id, n);
                    }
                    None if r.stay => {
                        self.release_cell(r.target);
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        (w.task, w.reserved) = (Task::Search, false);
                        self.sched.register(id, 31);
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
                if playable {
                    self.dark_garden_done(owner, r.target, r.stay);
                } else {
                    if let Some(c) = self.herb_place(pos) {
                        self.plant_herb(c);
                    }
                    self.darken(pos, false);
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

    /// Player/AI order: dark gardeners walk to `at` and work around it;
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
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        let mut w = Worker::new(uid, Task::GoPlace);
        (w.goal, w.stay) = (at, self.dark_full(player));
        self.dark.workers.insert(id, w);
        if let Some(s) = self.entities.settler_mut(id) {
            s.activity = Activity::Dark;
            s.walker.stop();
        }
        self.sched.register(id, 1);
    }

    /// The circle a gardener of `full.rs` has been sent to and stays in; `None`: he looks for work himself.
    pub fn dark_circle(&self, gardener: Id) -> Option<(Pos, i32)> {
        let uid = self.entities.get(gardener)?.uid;
        let w = self.dark.workers.get(&gardener).filter(|w| w.stay && w.uid == uid)?;
        Some((w.goal, self.dark_circle_radius()))
    }

    /// As wide as that of the other tribes' gardeners.
    pub fn dark_circle_radius(&self) -> i32 {
        self.numbers().gardener_radius.clamp(1, 60)
    }

    /// Player/AI order: these gardeners look for work themselves.
    pub(super) fn dark_roam(&mut self, player: u8, ids: &[Id]) {
        for &id in ids.iter().take(self.max_group()) {
            let Some(uid) = self.entities.get(id).filter(|e| e.alive && e.owner == player && self.dark_full(player)).map(|e| e.uid) else {
                continue;
            };
            if !self.entities.settler(id).is_some_and(|s| s.stype == DARK_GARDENER && s.visible) {
                continue;
            }
            if let Some(r) = self.dark.workers.insert(id, Worker::new(uid, Task::Search))
                && r.reserved
            {
                self.release_cell(r.target);
            }
            if let Some(s) = self.entities.settler_mut(id) {
                s.activity = Activity::Dark;
                s.walker.stop();
            }
            self.sched.register(id, 1);
        }
    }

    // ------------------------------------------------------------ farmers

    fn update_farmer(&mut self, id: Id) {
        let tick = self.tick;
        let r = self.dark.workers[&id].clone();
        let farm = r.building;
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        if r.task == Task::GoTemple {
            self.farmer_brings_sphere(id, &r);
            return;
        }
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
            Task::GoPlant => {
                let flags = wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH;
                match self.dark_walk(id, r.target, flags, "MF_WALK_SMALLMUSHROOM") {
                    Some(false) => {}
                    Some(true) => {
                        self.face(id, r.target);
                        let part = "MF_PLANT";
                        let dir = self.entities.settler(id).map_or(0, |s| s.dir);
                        let mut n = self.node_ticks(tribe, part, dir, 0);
                        if n <= 1 {
                            n = 20; // no animation in the data
                        }
                        self.set_anim(id, part);
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.task = Task::Plant;
                        w.until = tick + n;
                        self.sched.register(id, n);
                    }
                    None => self.farmer_home(id),
                }
            }
            Task::Plant => {
                if tick < r.until {
                    self.sched.register(id, r.until - tick);
                    return;
                }
                let i = self.world.idx(r.target);
                if self.world.deco[i] == 0 && self.world.map_obj[i] == 0 && self.is_dark(r.target) {
                    self.plant(r.target, crate::ids::plant::MUSHROOM, crate::military::DARK_TRIBE);
                }
                self.farmer_home(id);
            }
            Task::GoHome => {
                let Some(door) = self.door_of(farm) else {
                    self.dark_give_up(id, 1);
                    return;
                };
                let flags = wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH;
                let there = self.dark_in_crowd(id, door, &r);
                match if there { Some(true) } else { self.dark_walk(id, door, flags, "MF_WALK") } {
                    Some(false) => {}
                    Some(true) => self.farmer_enter(id, farm),
                    None => {
                        let most = self.dark_fails(id);
                        let w = self.dark.workers.get_mut(&id).unwrap();
                        w.fails += 1;
                        if w.fails > most {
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

    /// He walks to the temple with the sphere, and that is the last one sees of him.
    fn farmer_brings_sphere(&mut self, id: Id, r: &Worker) {
        let Some((owner, pos)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else {
            return;
        };
        let stands = |t: Id| t != 0 && self.entities.get(t).is_some_and(|e| e.alive && e.owner == owner);
        let temple = if stands(r.building2) { r.building2 } else { self.nearest_temple(owner, pos).unwrap_or(0) };
        let Some(door) = self.door_of(temple) else {
            self.dark_give_up(id, RETRY);
            return;
        };
        let flags = wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH;
        let there = self.dark_in_crowd(id, door, r);
        match if there { Some(true) } else { self.dark_walk(id, door, flags, "MF_WALK_MANA") } {
            Some(false) => {}
            Some(true) => {
                let mana = if self.dark_playable(owner) { r.mana } else { self.mana_per_sphere(owner) };
                if let Some(p) = self.player_mut(owner) {
                    p.mana += mana;
                    p.mana_total += mana;
                }
                if let Some(p) = self.dark_player(owner) {
                    p.mana_spheres += 1;
                }
                self.dark.events.push(super::DarkEvent::Mana { player: owner, at: door });
                self.dark.workers.remove(&id);
                let i = self.world.idx(pos);
                if self.world.map_obj[i] == id {
                    self.world.map_obj[i] = 0;
                }
                self.kill(id);
            }
            None => {
                let most = self.dark_fails(id);
                let w = self.dark.workers.get_mut(&id).unwrap();
                w.fails += 1;
                if w.fails > most {
                    self.dark_give_up(id, RETRY);
                } else {
                    self.sched.register(id, 31);
                }
            }
        }
    }

    /// A slave of `full.rs` walks to the temple with the mana of his farm, and then back to it.
    fn slave_brings_mana(&mut self, id: Id, r: &Worker, farm_ok: bool) {
        let Some((owner, pos)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else {
            return;
        };
        let stands = |t: Id| t != 0 && self.entities.get(t).is_some_and(|e| e.alive && e.owner == owner);
        let seat = if stands(r.building2) { r.building2 } else { self.nearest_temple(owner, pos).unwrap_or(0) };
        let door = self.door_of(seat);
        let there = door.map(|d| if self.dark_in_crowd(id, d, r) { Some(true) } else { self.dark_walk(id, d, wflag::TARGET_OBJECT | wflag::CLOSE_ENOUGH, "SS_WALK") });
        match there {
            Some(Some(false)) => return,
            Some(None) if r.fails < self.dark_fails(id) => {
                self.dark.workers.get_mut(&id).unwrap().fails += 1;
                self.sched.register(id, 31);
                return;
            }
            Some(Some(true)) => {
                if let Some(p) = self.player_mut(owner) {
                    p.mana += r.mana;
                    p.mana_total += r.mana;
                }
                if let Some(p) = self.dark_player(owner) {
                    p.mana_spheres += 1;
                }
                self.dark.events.push(super::DarkEvent::Mana { player: owner, at: door.unwrap_or(pos) });
            }
            // nobody takes it: it goes back to the farm
            _ if farm_ok => {
                if let Some(f) = self.dark.farms.get_mut(&r.building) {
                    f.mana += r.mana * super::full::PART;
                }
            }
            _ => {}
        }
        let w = self.dark.workers.get_mut(&id).unwrap();
        (w.mana, w.building2, w.fails) = (0, 0, 0);
        if farm_ok {
            self.slave_next_spot(id);
        } else {
            w.task = Task::Search;
            self.sched.register(id, 1);
        }
    }

    /// Until when a worker of a tribe somebody plays tries to get to a place
    /// this many cells away.
    pub(super) fn dark_patience(&self, owner: u8, way: i32) -> Option<u32> {
        self.dark_playable(owner).then(|| self.tick + PATIENCE + way.max(0) as u32 * 10)
    }

    /// A worker of a tribe somebody plays stands in a crowd near the place he
    /// wants to, and there is no way or he has waited long enough: near is
    /// good enough then.
    fn dark_in_crowd(&self, id: Id, to: Pos, r: &Worker) -> bool {
        (self.tick > r.until || r.fails > 1)
            && self.entities.get(id).is_some_and(|e| self.dark_playable(e.owner) && e.pos.dist(to) <= CROWD)
    }

    fn dark_fails(&self, id: Id) -> u8 {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        if self.dark_playable(owner) { FAILS_PLAYED } else { FAILS }
    }

    fn farmer_home(&mut self, id: Id) {
        if let Some(w) = self.dark.workers.get_mut(&id) {
            if w.reserved {
                let t = w.target;
                w.reserved = false;
                self.release_cell(t);
            }
        }
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let until = self.dark_patience(owner, 28);
        if let Some(w) = self.dark.workers.get_mut(&id) {
            w.task = Task::GoHome;
            w.fails = 0;
            w.until = until.unwrap_or(w.until);
        }
        self.sched.register(id, 1);
    }

    // ------------------------------------------------------------ slaves

    /// Slaves work at a farm of their owner: they walk to spots around it
    /// and polish; with them the farm finds its ripe mushrooms sooner.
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
                let there = self.dark_in_crowd(id, r.target, &r);
                match if there { Some(true) } else { self.dark_walk(id, r.target, wflag::CLOSE_ENOUGH, "SS_WALK") } {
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
                    None => {
                        self.slave_next_spot(id);
                        let owner = self.entities.get(id).map_or(0, |e| e.owner);
                        if self.dark_playable(owner) {
                            self.sched.register(id, 31);
                        }
                    }
                }
            }
            Task::GoTemple => self.slave_brings_mana(id, &r, farm_ok),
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
            let to = self.dark_slave_spot(id, farm, at);
            let way = self.entities.get(id).map_or(0, |e| e.pos.dist(at));
            let until = self.dark_patience(owner, way).unwrap_or(0);
            let w = self.dark.workers.get_mut(&id).unwrap();
            w.until = until;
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
                        *w = w.saturating_add(1);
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
