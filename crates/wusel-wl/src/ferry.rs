// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ferries carry wares along waterways.
//!
//! No economy hands them out: all ferries, waterways and ferry yards of a
//! player at the same water belong together. A waterway calls for a ferry; the
//! nearest one without work comes.

use crate::arena::Id;
use crate::bob::{Signal, Task};
use crate::fleet::is_free;
use crate::ground::{Dir, Kind, Pt, Steps, Wish};
use crate::state::{Event, State};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// What a worker needs to know who is a ferry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ferry {
    pub boats: Option<Id>,
    /// The middle of the waterway where it goes.
    goal: Option<Pt>,
    /// Without work since then.
    since: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Boats {
    pub player: u8,
    pub ferries: Vec<Id>,
    /// Ferry yards, and places at the shore where they can build.
    pub yards: Vec<(Id, Pt)>,
    /// Waterways without a ferry, and since when; the oldest one first.
    pub calls: Vec<(u32, Id)>,
    /// So many shall wait for work, and when somebody said so.
    pub target: u32,
    changed: u32,
    due: bool,
}

impl Boats {
    fn empty(&self) -> bool {
        self.ferries.is_empty() && self.yards.is_empty() && self.calls.is_empty()
    }

    fn active(&self) -> bool {
        !self.ferries.is_empty() && !self.calls.is_empty()
    }
}

/// Without work for so many milliseconds it is given up.
const LIFE: u32 = 10 * 60_000;
const LATER: u32 = 5000;

impl State {
    pub fn boats(&self) -> impl Iterator<Item = (Id, &Boats)> {
        self.boats.iter()
    }

    #[track_caller]
    fn bts(&self, id: Id) -> &Boats {
        self.boats.get(id).expect("boats")
    }

    #[track_caller]
    fn bts_mut(&mut self, id: Id) -> &mut Boats {
        self.boats.get_mut(id).expect("boats")
    }

    pub fn as_ferry(&self, id: Id) -> Option<&Ferry> {
        self.as_worker(id)?.ferry.as_ref()
    }

    fn ferry_mut(&mut self, id: Id) -> &mut Ferry {
        self.worker_mut(id).ferry.as_mut().expect("a ferry")
    }

    // ------------------------------------------------------------ who belongs together

    fn new_boats(&mut self, player: u8) -> Id {
        self.boats.add(Boats { player, ferries: Vec::new(), yards: Vec::new(), calls: Vec::new(), target: 0, changed: 0, due: false })
    }

    pub(crate) fn ferry_begins(&mut self, ferry: Id) {
        let b = self.new_boats(self.owner(ferry));
        self.bts_mut(b).ferries.push(ferry);
        self.ferry_mut(ferry).boats = Some(b);
        self.join_boats(b);
    }

    pub(crate) fn ferry_ends(&mut self, ferry: Id) {
        let Some(b) = self.as_ferry(ferry).and_then(|f| f.boats) else { return };
        self.ferry_mut(ferry).boats = None;
        self.bts_mut(b).ferries.retain(|f| *f != ferry);
        if self.worker(ferry).location.is_some() {
            self.boats_changed(b, 0);
        }
        self.drop_empty_boats(b);
    }

    pub(crate) fn open_ferry_yard(&mut self, yard: Id, places: Vec<Pt>) {
        let owner = self.owner(yard);
        for p in places {
            let b = self.new_boats(owner);
            self.bts_mut(b).yards.push((yard, p));
            self.join_boats(b);
        }
    }

    pub(crate) fn close_ferry_yard(&mut self, yard: Id) {
        let all: Vec<Id> = self.boats.iter().filter(|(_, b)| b.yards.iter().any(|y| y.0 == yard)).map(|b| b.0).collect();
        for b in all {
            self.bts_mut(b).yards.retain(|y| y.0 != yard);
            self.drop_empty_boats(b);
        }
    }

    fn drop_empty_boats(&mut self, b: Id) {
        if self.boats.get(b).is_some_and(|b| b.empty()) {
            self.boats.remove(b);
        }
    }

    /// Looks for others of the same player at the same water.
    fn join_boats(&mut self, b: Id) {
        match self.other_boats(b) {
            Some(other) => self.merge_boats(other, b),
            None if self.bts(b).active() => self.boats_changed(b, 0),
            None => {}
        }
    }

    fn other_boats(&self, b: Id) -> Option<Id> {
        let mine = self.bts(b);
        let mut yards: HashMap<Pt, Id> = HashMap::new();
        for (id, other) in self.boats.iter().filter(|(id, o)| *id != b && o.player == mine.player) {
            for y in &other.yards {
                yards.entry(y.1).or_insert(id);
            }
        }
        let ferries = mine.ferries.iter().map(|f| self.bob(*f).at);
        let ways = mine.calls.iter().flat_map(|c| self.road(c.1).points.iter().copied());
        let mut open: VecDeque<Pt> = ferries.chain(mine.yards.iter().map(|y| y.1)).chain(ways).collect();
        let mut seen: HashSet<Pt> = open.iter().copied().collect();
        while let Some(p) = open.pop_front() {
            if let Some((r, Kind::Waterway)) = self.standing(p)
                && self.owner(r) == mine.player
                && let Some(other) = self.road(r).boats.filter(|o| *o != b)
            {
                return Some(other);
            }
            for f in &self.ground[p].bobs {
                if let Some(other) = self.as_ferry(*f).and_then(|f| f.boats).filter(|o| *o != b)
                    && self.owner(*f) == mine.player
                {
                    return Some(other);
                }
            }
            if let Some(other) = yards.get(&p) {
                return Some(*other);
            }
            for d in Dir::ALL {
                let q = self.ground.next(p, d);
                if self.ground.ferry_steps(p, d) && seen.insert(q) {
                    open.push_back(q);
                }
            }
        }
        None
    }

    /// The second ones go to the first ones.
    fn merge_boats(&mut self, a: Id, b: Id) {
        if self.bts(a).ferries.is_empty() && !self.bts(b).ferries.is_empty() {
            return self.merge_boats(b, a);
        }
        let old = self.boats.remove(b).expect("boats");
        for f in &old.ferries {
            self.ferry_mut(*f).boats = Some(a);
        }
        for c in &old.calls {
            self.road_mut(c.1).boats = Some(a);
        }
        let all = self.bts_mut(a);
        if all.changed < old.changed {
            (all.target, all.changed) = (old.target, old.changed);
        }
        all.ferries.extend(old.ferries.into_iter().rev());
        all.yards.extend(old.yards.into_iter().rev());
        all.calls.extend(old.calls);
        all.calls.sort_by_key(|c| c.0);
        // (ways with a ferry know theirs by the ferry)
        self.boats_changed(a, 0);
    }

    // ------------------------------------------------------------ waterways

    /// The ferry that works there.
    pub fn ferry_of(&self, waterway: Id) -> Option<Id> {
        self.as_road(waterway)?.carriers.first()?.carrier.filter(|c| self.things.get(*c).is_some())
    }

    pub(crate) fn call_ferry(&mut self, waterway: Id) {
        let owner = self.owner(waterway);
        let time = self.time;
        if let Some(b) = self.road(waterway).boats.filter(|b| self.boats.get(*b).is_some()) {
            if self.bts(b).calls.iter().any(|c| c.1 == waterway) {
                return;
            }
            self.forget_waterway(b, waterway);
        }
        let b = self.new_boats(owner);
        self.bts_mut(b).calls.push((time, waterway));
        self.road_mut(waterway).boats = Some(b);
        self.join_boats(b);
    }

    fn forget_waterway(&mut self, b: Id, waterway: Id) {
        let on_the_way = self.bts(b).ferries.iter().copied().find(|f| self.ferry_goal(*f) == Some(waterway));
        if let Some(f) = on_the_way {
            self.send_ferry(f, None);
        }
        let all = self.bts_mut(b);
        all.calls.retain(|c| c.1 != waterway);
        if all.empty() {
            self.boats_changed(b, 0);
        }
    }

    /// The waterway goes; its place on the map is still marked.
    pub(crate) fn waterway_ends(&mut self, waterway: Id) {
        if let Some(f) = self.ferry_of(waterway) {
            self.send_ferry(f, None);
        }
        if let Some(b) = self.road(waterway).boats.filter(|b| self.boats.get(*b).is_some()) {
            self.forget_waterway(b, waterway);
        }
    }

    /// A flag has made two of one.
    pub(crate) fn waterway_split(&mut self, first: Id, second: Id) {
        self.call_ferry(second);
        let Some(ferry) = self.ferry_of(first) else {
            // who is on the way there has another middle to find, or finds the
            // second half: then somebody else has to come
            let b = self.road(first).boats.filter(|b| self.boats.get(*b).is_some());
            let coming = b.and_then(|b| self.bts(b).ferries.iter().copied().find(|f| self.ferry_goal(*f) == Some(first)));
            return match coming {
                Some(f) => self.send_ferry(f, Some(first)),
                None => self.call_ferry(first),
            };
        };
        let at = self.bob(ferry).at;
        let points = &self.road(first).points;
        if points[..points.len() - 1].contains(&at) {
            self.send_ferry(ferry, Some(first));
        } else {
            if let Some(b) = self.road(second).boats {
                self.bts_mut(b).calls.retain(|c| c.1 != second);
            }
            self.send_ferry(ferry, Some(second));
            self.call_ferry(first);
        }
    }

    fn ferry_goal(&self, ferry: Id) -> Option<Id> {
        let goal = self.as_ferry(ferry)?.goal?;
        self.standing(goal).filter(|s| s.1 == Kind::Waterway).map(|s| s.0)
    }

    fn send_ferry(&mut self, ferry: Id, waterway: Option<Id>) {
        self.set_location(ferry, None);
        let goal = waterway.map(|w| self.road(w)).map(|r| r.points[r.idle]);
        self.ferry_mut(ferry).goal = goal;
        self.signal(ferry, if goal.is_some() { Signal::Row } else { Signal::Cancel });
    }

    // ------------------------------------------------------------ who goes where

    fn boats_changed(&mut self, b: Id, delay: u32) {
        let Some(boats) = self.boats.get_mut(b) else { return };
        if !std::mem::replace(&mut boats.due, true) {
            self.schedule(delay, Event::Boats(b));
        }
    }

    pub fn idle_ferries(&self, b: Id) -> Vec<Id> {
        let idle = |f: &Id| self.has_task(*f, |t| matches!(t, Task::Adrift)) && self.as_ferry(*f).is_some_and(|f| f.goal.is_none());
        self.bts(b).ferries.iter().copied().filter(idle).collect()
    }

    pub(crate) fn act_boats(&mut self, b: Id) {
        let Some(boats) = self.boats.get_mut(b) else { return };
        boats.due = false;
        if boats.empty() {
            return self.drop_empty_boats(b);
        }
        if !boats.active() {
            return self.boats_changed(b, LATER);
        }
        let mut idle = self.idle_ferries(b);
        while !idle.is_empty() && !self.bts(b).calls.is_empty() {
            let (_, waterway) = self.bts_mut(b).calls.remove(0);
            let to = self.road(waterway).points[0];
            let far = |f: &Id| self.ground.path(self.bob(*f).at, to, Steps::Ferry, Wish::default()).map_or(i32::MAX, |p| p.cost);
            let nearest = (0..idle.len()).min_by_key(|i| far(&idle[*i])).expect("a ferry");
            let ferry = idle.remove(nearest);
            let r = self.road(waterway);
            let goal = r.points[r.idle];
            self.ferry_mut(ferry).goal = Some(goal);
            self.signal(ferry, Signal::Row);
        }
        if !self.bts(b).calls.is_empty() {
            self.boats_changed(b, LATER);
        }
    }

    fn lacks_ferry(&self, b: Id) -> bool {
        let boats = self.bts(b);
        !boats.calls.is_empty() || (self.idle_ferries(b).len() as u32) < boats.target
    }

    pub(crate) fn set_boats_target(&mut self, b: Id, ferries: u32) {
        let time = self.time;
        let boats = self.bts_mut(b);
        (boats.target, boats.changed) = (ferries, time);
    }

    /// Another ferry would be of use to this yard.
    pub(crate) fn ferry_wanted_by(&self, yard: Id) -> bool {
        let endless = self.production(yard).endless;
        let mut all = self.boats.iter().filter_map(|(id, b)| Some((id, b.yards.iter().filter(|y| y.0 == yard))));
        all.any(|(id, mut y)| y.any(|y| is_free(&self.ground, y.1)) && (endless || self.lacks_ferry(id)))
    }

    /// A ferry put into the water here would find work.
    pub(crate) fn ferry_wanted(&self, owner: u8, p: Pt) -> bool {
        self.ground.reach_by_ferry(p) && self.boats.iter().any(|(id, b)| b.player == owner && b.yards.iter().any(|y| y.1 == p) && self.lacks_ferry(id))
    }

    // ------------------------------------------------------------ what it does

    pub(crate) fn start_adrift(&mut self, id: Id) {
        self.set_location(id, None);
        self.heard(id);
        let time = self.time;
        self.ferry_mut(id).since = time;
        self.push(id, Task::Adrift);
    }

    /// Waits for work.
    pub(crate) fn do_adrift(&mut self, id: Id) {
        self.heard(id);
        let f = *self.ferry_mut(id);
        if f.goal.is_some() {
            *self.top(id) = Task::Row;
            return self.bob_acts(id, 10);
        }
        if self.time - f.since > LIFE {
            self.sleep(id);
            self.schedule(1, Event::Destroy(id));
            return;
        }
        let at = self.bob(id).at;
        if self.worker(id).ware.is_some() && self.ferry_puts_down(id, at) {
            return;
        }
        // not at the shore, nor on a waterway, nor where another one is
        let fine = self.ground.swimmable(at) && self.standing(at).is_none() && self.ground[at].bobs.len() < 2;
        if fine {
            return self.wait_idle(id, 500);
        }
        for _ in 0..5 {
            let to = self.random_place(at, 2);
            if self.row_to(id, to) {
                return;
            }
        }
        self.wait_idle(id, 50);
    }

    /// Brings what it still carries to a flag nearby.
    fn ferry_puts_down(&mut self, id: Id, at: Pt) -> bool {
        if let Some((flag, Kind::Flag)) = self.standing(at)
            && self.flag(flag).free()
        {
            if let Some(ware) = self.unload(id) {
                self.flag_add_ware(flag, ware);
            }
            self.wait_idle(id, 50);
            return true;
        }
        let owner = self.owner(id);
        let near = self.ground.visits(at, 4, Steps::Ferry).into_iter().find(|p| {
            let flag = self.standing(*p).filter(|s| s.1 == Kind::Flag);
            flag.is_some_and(|s| self.owner(s.0) == owner && self.flag(s.0).free())
        });
        let Some(p) = near else { return false };
        if !self.row_to(id, p) {
            self.wait_idle(id, 50);
        }
        true
    }

    /// `false`: there is no way, or it is there.
    fn row_to(&mut self, id: Id, to: Pt) -> bool {
        let Some(path) = self.ground.path(self.bob(id).at, to, Steps::Ferry, Wish::default()) else { return false };
        if path.dirs.is_empty() {
            return false;
        }
        self.walk_dirs(id, path.dirs);
        true
    }

    /// To its new waterway.
    pub(crate) fn do_row(&mut self, id: Id) {
        let Some(goal) = self.ferry_mut(id).goal else { return self.done(id) };
        match self.heard(id) {
            Signal::None | Signal::Road | Signal::Fail | Signal::Row | Signal::Wakeup | Signal::Location => {}
            Signal::Blocked => return self.wait_idle(id, 900),
            _ => return self.done(id),
        }
        if self.bob(id).at != goal {
            if !self.row_to(id, goal) {
                self.bob_acts(id, 50);
            }
            return;
        }
        self.ferry_mut(id).goal = None;
        let Some((waterway, Kind::Waterway)) = self.standing(goal) else { return self.done(id) };
        if let Some(other) = self.ferry_of(waterway).filter(|o| *o != id) {
            self.set_location(other, None);
        }
        self.set_location(id, Some(waterway));
        self.road_mut(waterway).carriers[0].carrier = Some(id);
        *self.top(id) = Task::Road { ready: false };
        self.worker_mut(id).promised = None;
        self.bob_acts(id, 10);
    }
}
