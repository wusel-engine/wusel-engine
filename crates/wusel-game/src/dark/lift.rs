//! The manakopter of a player of the tribe of `full.rs`: it comes to those who
//! are to get in, docks on land only and lets people out where it is sent to.
//! Everybody of the tribe gets in, gardeners and slaves, too.

use super::{DARK_GARDENER, SLAVE, Task, Worker};
use crate::entity::{Activity, Id};
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::orders::mv;
use crate::world::ground;

/// So far around the place it is sent to it looks for land.
const SHORE: usize = 40;
/// Whoever is this near when it docks gets in; who stands a little further away in the crowd is called
/// once more.
const DOOR: i32 = 4;
const CROWD: i32 = 9;
/// It stays where it is docked for those who are so near: they walk.
const NEAR: i32 = 12;
/// Two of them dock at least so far from each other.
const APART: i32 = 3;
/// Ticks between two looks of somebody who waits for it, and how often he looks for a way.
const WAIT: u32 = 30;
const TRIES: u8 = 5;

impl Game {
    /// Land it can dock on: dry all around, with nothing on it, and not beyond the peace axis.
    fn may_dock(&self, player: u8, c: Pos) -> bool {
        let dry = |c: Pos| self.world.inside(c) && !ground::is_water(self.world.ground[self.world.idx(c)]);
        !self.world.blocked(c) && !self.beyond_axis(player, c) && (dry(c) && (0..6).all(|d| dry(c.step(d))))
    }

    /// Where a manakopter docks that is sent to `to`: the nearest land where no other one is or flies to.
    pub fn kopter_lands(&self, kopter: Id, to: Pos) -> Option<Pos> {
        self.kopter_lands_on(kopter, to, None)
    }

    fn kopter_lands_on(&self, kopter: Id, to: Pos, land: Option<u32>) -> Option<Pos> {
        // (an order from somewhere else can name any place)
        let owner = self.entities.get(kopter).filter(|_| self.world.inside(to))?.owner;
        let others: Vec<Pos> = self.dark.kopters.keys().filter(|&&id| id != kopter).filter_map(|&id| self.kopter_place(id)).collect();
        let fits = |c: Pos| self.may_dock(owner, c) && others.iter().all(|o| o.dist(c) >= APART) && land.is_none_or(|l| self.land_of(c) == l);
        let mut around = Spiral::get().up_to(SHORE).iter().map(|e| to.offset(e.dx.into(), e.dy.into()));
        around.find(|&c| fits(c))
    }

    fn land_of(&self, c: Pos) -> u32 {
        self.tiling().sector(&self.world, c)
    }

    /// Somebody at `from` can walk to a manakopter at `at`, or at least to a cell right beside it.
    fn reaches(&self, from: Pos, at: Pos) -> bool {
        let land = self.land_of(from);
        land != 0 && (0..6).map(|d| at.step(d)).chain([at]).any(|c| self.world.inside(c) && self.land_of(c) == land)
    }

    /// Where it is docked or flies to.
    fn kopter_place(&self, kopter: Id) -> Option<Pos> {
        self.kopter_rec(kopter)?.dest.or_else(|| self.entities.get(kopter).map(|e| e.pos))
    }

    /// Somebody of the tribe who can get into a manakopter: whoever walks about here freely.
    pub(super) fn may_ride(&self, id: Id) -> bool {
        let works = || self.entities.settler(id).is_some_and(|s| matches!(s.stype, SLAVE | DARK_GARDENER));
        // (a slave with mana brings it to the temple first)
        self.on_map(id) && (self.unit(id).is_some_and(|u| u.free()) || works() && self.dark.workers.get(&id).is_none_or(|w| w.mana == 0))
    }

    /// One of those it waits for still comes: nobody has sent him somewhere else, and he is not lost.
    pub(super) fn kopter_expects(&self, kopter: Id, id: Id, uid: u32) -> bool {
        let Some(at) = self.kopter_place(kopter).filter(|_| self.target_alive(id, uid) && self.on_map(id)) else { return false };
        if let Some(w) = self.dark.workers.get(&id).filter(|w| w.uid == uid) {
            return w.task == Task::Boards && w.building2 == kopter;
        }
        let way = |to: Option<Pos>| to.map_or(self.entity_pos(id).dist(at) <= CROWD, |to| to.dist(at) <= DOOR);
        self.unit(id).is_some_and(|u| u.free() && way(u.dest))
    }

    /// It is sent somewhere, and maybe lets everybody out there. It does not wait for anybody any more.
    fn kopter_sent(&mut self, kopter: Id, to: Pos, unload: bool) {
        let Some(at) = self.kopter_lands(kopter, to) else { return };
        if let Some(k) = self.dark.kopters.get_mut(&kopter) {
            (k.dest, k.unload) = (Some(at), unload);
            k.boarding.clear();
            self.heed(kopter);
        }
    }

    /// [`Command::DarkFly`]: fly there and dock.
    pub(super) fn kopter_goes(&mut self, kopter: Id, to: Pos) {
        if self.kopter_rec(kopter).is_some() {
            self.kopter_sent(kopter, to, false);
        }
    }

    /// [`Command::UnloadAt`]: fly there, dock and let everybody out.
    pub(crate) fn kopter_unloads_at(&mut self, player: u8, kopter: Id, to: Pos) {
        let own = self.dark_full(player) && self.entities.get(kopter).is_some_and(|e| e.owner == player);
        if own && self.kopter_rec(kopter).is_some_and(|k| !k.passengers.is_empty()) {
            self.kopter_sent(kopter, to, true);
        }
    }

    /// [`Command::DarkLeave`]: one of those aboard gets out where it is docked.
    pub(super) fn kopter_lets_out(&mut self, kopter: Id, id: Id) {
        let docked = self.kopter_rec(kopter).filter(|k| k.landed && k.dest.is_none());
        if !docked.is_some_and(|k| k.passengers.contains(&id)) || !self.entities.get(kopter).is_some_and(|e| self.dark_full(e.owner)) {
            return;
        }
        let keep = self.kopter_set_down(kopter, vec![id]);
        if let Some(k) = self.dark.kopters.get_mut(&kopter).filter(|_| keep.is_empty()) {
            k.passengers.retain(|&p| p != id);
        }
    }

    /// [`Command::DarkBoard`]: as many as there are seats for get in. It flies to them, and they gather
    /// where it docks; only if it is docked near to them it stays there.
    pub(super) fn kopter_fetches(&mut self, player: u8, kopter: Id, ids: &[Id]) {
        let Some(ride) = self.kopter_ride(player, kopter, ids) else { return };
        let Some((k, place)) = self.kopter_rec(kopter).zip(self.kopter_place(kopter)) else { return };
        let docked = k.landed && k.dest.is_none();
        let others = k.boarding.iter().any(|&(b, uid)| !ids.contains(&b) && self.kopter_expects(kopter, b, uid));
        let (here, far): (Vec<Id>, Vec<Id>) = ride.who.into_iter().partition(|&id| docked && self.entity_pos(id).dist(place) <= DOOR);
        for id in here {
            self.kopter_enter(kopter, id);
        }
        let all: Vec<Pos> = far.iter().map(|&id| self.entity_pos(id)).collect();
        let n = all.len().max(1) as i32;
        let middle = Pos::new(all.iter().map(|p| p.x).sum::<i32>() / n, all.iter().map(|p| p.y).sum::<i32>() / n);
        let Some(&near) = all.iter().min_by_key(|p| (p.dist(middle), p.y, p.x)) else { return };
        let stays = others || docked && near.dist(place) <= NEAR && self.land_of(near) == self.land_of(place);
        let meet = if stays { Some(place) } else { self.kopter_lands_on(kopter, near, Some(self.land_of(near))) };
        let Some(meet) = meet else { return };
        if !stays && let Some(k) = self.dark.kopters.get_mut(&kopter) {
            (k.dest, k.unload) = (Some(meet), false);
        }
        for id in far {
            self.kopter_calls(player, kopter, id, meet);
        }
        self.heed(kopter);
    }

    /// Who stands around it where it is docked and could get in, the nearest first; whoever is on his way to it is not
    /// among them.
    pub fn kopter_waiting(&self, kopter: Id) -> Vec<Id> {
        let Some((e, k)) = self.entities.get(kopter).zip(self.kopter_rec(kopter)) else { return Vec::new() };
        let far = |id: Id| Some(self.entities.get(id).filter(|o| o.alive && o.owner == e.owner)?.pos.dist(e.pos)).filter(|d| *d <= NEAR);
        let all = self.mil.units.keys().chain(self.dark.workers.keys()).copied();
        let may = |id: Id| self.may_ride(id) && k.boarding.iter().all(|b| b.0 != id);
        let near: std::collections::BTreeSet<(i32, Id)> = all.filter_map(|id| Some((far(id)?, id))).filter(|n| may(n.1)).collect();
        near.into_iter().map(|n| n.1).collect()
    }

    /// Somebody goes to where it docks.
    fn kopter_calls(&mut self, player: u8, kopter: Id, id: Id, meet: Pos) {
        let Some(uid) = self.entities.get(id).map(|e| e.uid) else { return };
        if self.unit(id).is_some() {
            self.apply_military(&Command::MoveUnits { player, ids: vec![id], to: meet, flags: mv::FORCED });
        } else {
            let mut w = Worker::new(uid, Task::Boards);
            (w.building2, w.goal) = (kopter, meet);
            self.dark_set_task(id, w);
        }
        if let Some(k) = self.dark.kopters.get_mut(&kopter) {
            k.boarding.retain(|b| b.0 != id);
            k.boarding.push((id, uid));
        }
    }

    /// A gardener or slave does this from now on, whatever he was doing.
    fn dark_set_task(&mut self, id: Id, task: Worker) {
        if let Some(r) = self.dark.workers.insert(id, task)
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

    /// A gardener or slave goes on by himself: the gardener works around here, the slave looks for a farm.
    pub(super) fn dark_goes_on(&mut self, id: Id) {
        let Some((uid, owner, at)) = self.entities.get(id).map(|e| (e.uid, e.owner, e.pos)) else { return };
        let mut w = Worker::new(uid, Task::Search);
        if self.entities.settler(id).is_some_and(|s| s.stype == DARK_GARDENER) {
            (w.goal, w.stay) = (at, self.dark_full(owner));
        }
        self.dark_set_task(id, w);
    }

    /// A gardener or slave on his way to a manakopter, or waiting for it ([`Task::Boards`]).
    pub(super) fn update_boarder(&mut self, id: Id, anim: &str) {
        let Some(w) = self.dark.workers.get(&id).cloned() else { return };
        let waits = self.dark.kopters.get(&w.building2).is_some_and(|k| k.boarding.contains(&(id, w.uid)));
        if !waits || w.fails >= TRIES {
            if let Some(k) = self.dark.kopters.get_mut(&w.building2) {
                k.boarding.retain(|b| b.0 != id);
            }
            return self.dark_goes_on(id);
        }
        let near = self.entity_pos(id).dist(w.goal) <= DOOR;
        match if near { Some(true) } else { self.dark_walk(id, w.goal, crate::walk::wflag::CLOSE_ENOUGH, anim) } {
            Some(false) => return,
            Some(true) => {}
            None => self.dark.workers.get_mut(&id).unwrap().fails += 1,
        }
        self.sched.register(id, WAIT);
    }

    /// It is docked: whoever it waits for and is near gets in.
    pub(super) fn kopter_gathers(&mut self, kopter: Id) {
        let Some((player, at)) = self.entities.get(kopter).map(|e| (e.owner, e.pos)) else { return };
        let waiting = self.kopter_rec(kopter).map_or(Vec::new(), |k| k.boarding.clone());
        for (id, uid) in waiting {
            let comes = self.kopter_expects(kopter, id, uid);
            let here = comes && self.entity_pos(id).dist(at) <= DOOR;
            // (who stands beside it, but on the other side of a river, cannot be called once more)
            let stops = comes && !here && self.unit(id).is_some_and(|u| u.dest.is_none());
            let lost = stops && !self.reaches(self.entity_pos(id), at);
            if here {
                self.kopter_enter(kopter, id);
            }
            if here || lost || !comes {
                // (also who finds no seat)
                if let Some(k) = self.dark.kopters.get_mut(&kopter) {
                    k.boarding.retain(|b| b.0 != id);
                }
            } else if stops {
                self.kopter_calls(player, kopter, id, at);
            }
        }
    }

    /// It has reached the place it was sent to; not if something stands there by now.
    pub(super) fn kopter_docks(&mut self, kopter: Id, at: Pos) {
        let Some(owner) = self.entities.get(kopter).map(|e| e.owner) else { return };
        let other = if self.may_dock(owner, at) { None } else { self.kopter_lands(kopter, at) };
        let Some(k) = self.dark.kopters.get_mut(&kopter) else { return };
        k.dest = other;
        k.landed = other.is_none();
        if k.landed && std::mem::take(&mut k.unload) {
            self.kopter_unload(kopter);
        }
        self.sched.register(kopter, 1);
    }

    /// Ground somebody is let out on: dry, and not on the other side of a river.
    pub(super) fn kopter_sets_on(&self, at: Pos, c: Pos) -> bool {
        !ground::is_water(self.world.ground[self.world.idx(c)]) && self.land_of(c) == self.land_of(at)
    }
}
