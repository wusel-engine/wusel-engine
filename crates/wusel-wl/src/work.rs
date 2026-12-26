// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What workers do outside: their programs, the geologist's tour and the
//! scout's.

use crate::arena::Id;
use crate::bob::{Force, ScoutGoal, Signal, Task};
use crate::ground::{Dir, Kind, Pt, Steps, caps};
use crate::immovable::growth;
use crate::player::News;
use crate::scripted::Deed;
use crate::state::{Note, State, What};
use wusel_formats_wl::growth::PRECISION;
use wusel_formats_wl::model::{BuildingKind, ImmovableId, ResourceId, TerrainKind};
use wusel_formats_wl::program::{Bob, Direction, FindBy, FindKind, SpaceSize, WalkTo, WorkerAction};

/// Milliseconds after most commands.
const NEXT: u32 = 10;

/// The files begin with north-east, the engine with west.
pub fn dir_of(d: Direction) -> Dir {
    Dir::from_index((d as u32 + 2) % 6)
}

enum Next {
    /// The next command comes at once.
    Now,
    /// … in ten milliseconds.
    Soon,
    /// Something else goes on.
    Busy,
    Fail,
}

impl State {
    pub(crate) fn start_program(&mut self, id: Id, name: &str) -> bool {
        let kind = self.worker(id).kind;
        let Some(program) = self.data.workers[kind.index()].programs.iter().position(|p| p.name == name) else { return false };
        self.push(id, Task::Program { program: program as u16, line: 0, object: None, place: None });
        true
    }

    /// Nobody else shall go there.
    fn take_object(&mut self, id: Id, new: Option<Id>) {
        let Task::Program { object, .. } = self.top(id) else { return };
        let old = std::mem::replace(object, new);
        for (o, on) in [(old, false), (new, true)] {
            if let Some(t) = o.and_then(|o| self.things.get_mut(o)) {
                t.reserved = on;
            }
        }
    }

    pub(crate) fn do_program(&mut self, id: Id) {
        if self.bob(id).signal != Signal::None {
            return self.done(id);
        }
        let data = self.data.clone();
        loop {
            let kind = self.worker(id).kind;
            let Some(&Task::Program { program, line, object, place }) = self.bob(id).tasks.last() else { return };
            let lines = data.workers[kind.index()].programs.get(usize::from(program));
            let Some(action) = lines.and_then(|p| p.actions.get(usize::from(line))) else { return self.done(id) };
            let object = object.filter(|o| self.things.get(*o).is_some());
            match self.command(id, action, object, place) {
                Next::Now => self.next_line(id),
                Next::Soon => {
                    self.next_line(id);
                    return self.bob_acts(id, NEXT);
                }
                Next::Busy => return,
                Next::Fail => return self.fail(id),
            }
        }
    }

    fn next_line(&mut self, id: Id) {
        if let Task::Program { line, .. } = self.top(id) {
            *line += 1;
        }
    }

    fn command(&mut self, id: Id, action: &WorkerAction, object: Option<Id>, place: Option<Pt>) -> Next {
        let at = self.bob(id).at;
        let owner = self.owner(id);
        match action {
            WorkerAction::Mine { resource, radius } => self.dig(at, *resource, *radius, false),
            WorkerAction::Breed { resource, radius } => self.dig(at, *resource, *radius, true),
            WorkerAction::CreateWare(kind) => {
                let ware = self.create_ware(*kind);
                self.carry(id, ware);
                self.produced(owner, *kind);
                Next::Soon
            }
            WorkerAction::FindObject { radius, kind, by, notify } => self.find_object(id, radius.unwrap_or(0), kind, by, *notify),
            WorkerAction::FindSpace { notify, sapling_searches, .. } => self.find_space(id, action, *notify, *sapling_searches),
            WorkerAction::Walk(to) => self.walk(id, *to, object, place),
            WorkerAction::Animate { animation, duration } => {
                self.show(id, *animation);
                self.next_line(id);
                self.bob_acts(id, *duration);
                Next::Busy
            }
            WorkerAction::Return => {
                self.next_line(id);
                self.push(id, Task::Return { drop: true });
                Next::Busy
            }
            WorkerAction::CallObject(name) => {
                let Some(o) = object else { return Next::Fail };
                match self.things.get(o).map(|t| &t.what) {
                    Some(What::Immovable(_)) => self.switch_program(o, name),
                    Some(What::Bob(_)) => {
                        self.reset_tasks(o);
                        if self.as_critter(o).is_some() {
                            // (all that animals can do on command)
                            self.destroy_soon(o);
                        } else {
                            self.start_program(o, name);
                        }
                    }
                    _ => return Next::Fail,
                }
                Next::Soon
            }
            WorkerAction::Plant { attributes, unless_object } => {
                if *unless_object && object.is_some() {
                    return Next::Soon;
                }
                if self.ground[at].standing.is_some_and(|s| s.size > 0) {
                    return Next::Fail;
                }
                let data = self.data.clone();
                // the six that grow best here
                let mut best: Vec<(u32, ImmovableId)> = Vec::new();
                for (i, d) in data.immovables.iter().enumerate() {
                    if attributes.iter().any(|a| d.object.attributes.binary_search(a).is_ok()) {
                        let chance = d.terrain_affinity.as_ref().map_or(PRECISION, |a| growth(self, a, at));
                        best.push((chance, ImmovableId(i as u16)));
                    }
                }
                best.sort_unstable();
                best.drain(..best.len().saturating_sub(6));
                let Some(last) = best.last() else { return Next::Fail };
                let mut kind = last.1;
                let mut choice = self.rand(best.iter().map(|b| b.0).sum::<u32>().max(1));
                for (weight, k) in best {
                    if choice < weight {
                        kind = k;
                        break;
                    }
                    choice -= weight;
                }
                let new = self.create_immovable(at, kind, owner);
                if *unless_object {
                    self.take_object(id, Some(new));
                }
                Next::Soon
            }
            WorkerAction::CreateBob(kinds) => {
                match kinds[self.rand(kinds.len() as u32) as usize] {
                    Bob::Critter(kind) => self.create_critter(at, kind),
                    Bob::Worker(kind) => self.create_worker(owner, kind, at, None),
                    Bob::Ship(kind) => self.create_ship(owner, kind, at),
                };
                Next::Soon
            }
            WorkerAction::RemoveObject => {
                if let Some(o) = object {
                    self.take_object(id, None);
                    self.remove(o);
                }
                Next::Soon
            }
            WorkerAction::RepeatSearch { program, repetitions, radius } => {
                let kind = self.worker(id).kind;
                let Some(p) = self.data.workers[kind.index()].programs.iter().position(|p| p.name == *program) else { return Next::Fail };
                self.next_line(id);
                self.push(id, Task::Geologist { attempts: *repetitions, radius: *radius, program: p as u16 });
                Next::Busy
            }
            WorkerAction::FindResources => {
                self.put_sign(id, at);
                Next::Now
            }
            WorkerAction::Scout { radius, duration } => {
                self.site_found(id);
                self.next_line(id);
                self.start_scout(id, *radius, *duration);
                Next::Busy
            }
            WorkerAction::PlaySound(sound) => {
                self.note(Note::Sound { at, sound: sound.clone() });
                Next::Soon
            }
            WorkerAction::Construct => {
                let Some(o) = object.filter(|o| self.as_immovable(*o).is_some()) else { return Next::Fail };
                self.things.get_mut(o).expect("it is there").reserved = false;
                let Some(ware) = self.worker(id).ware else { return Next::Fail };
                let kind = self.ware(ware).kind;
                if !self.construct_with(o, kind) {
                    return Next::Fail;
                }
                self.consumed(owner, kind);
                self.unload(id);
                self.remove(ware);
                Next::Soon
            }
            WorkerAction::Terraform(category) => self.terraform(at, category),
            WorkerAction::Script(_) => Next::Soon,
        }
    }

    /// Takes one from a node, or adds one, more likely where there is much
    /// to do.
    fn dig(&mut self, center: Pt, resource: ResourceId, radius: u32, breed: bool) -> Next {
        let nodes: Vec<(Pt, u32)> = self
            .ground
            .region(center, radius)
            .map(|p| {
                let n = &self.ground[p];
                let amount = if breed { n.at_first.saturating_sub(n.amount) } else { n.amount };
                (p, if n.resource == Some(resource) { u32::from(amount) } else { 0 })
            })
            .collect();
        let all: u32 = nodes.iter().map(|n| n.1).sum();
        if all == 0 {
            return Next::Fail;
        }
        // almost empty places make it harder
        let chances = nodes.iter().map(|n| {
            8 * n.1
                + match n.1 {
                    0 => u32::from(breed),
                    1..=2 => 6,
                    3..=4 => 4,
                    5..=6 => 2,
                    _ => 0,
                }
        });
        let mut pick = self.rng.rand(chances.sum());
        for (p, amount) in nodes {
            if pick < 8 * amount {
                let n = &mut self.ground[p];
                n.amount = if breed { n.amount + 1 } else { n.amount - 1 };
                return Next::Soon;
            }
            pick -= 8 * amount;
        }
        Next::Fail
    }

    fn matches(&self, id: Id, by: &FindBy) -> bool {
        match by {
            FindBy::Anything => true,
            FindBy::Attribute(a) => self.has_attribute(id, *a),
            FindBy::Name(n) => self.name_of(id) == n,
        }
    }

    fn find_object(&mut self, id: Id, radius: u32, kind: &FindKind, by: &FindBy, notify: bool) -> Next {
        let at = self.bob(id).at;
        let owner = self.owner(id);
        let steps = Steps::Onto { caps: self.moves_on(id), last: false };
        let nodes = self.ground.visits(at, radius, steps);
        if *kind == FindKind::Immovable {
            let things = |s: &State, p: &Pt| {
                let there = s.ground[*p].standing.filter(|t| t.kind == Kind::Nature && s.matches(t.id, by))?;
                Some(there.id)
            };
            let marked: Vec<Id> = nodes
                .iter()
                .filter_map(|p| things(self, p))
                .filter(|i| !self.things.get(*i).is_some_and(|t| t.reserved) && self.immovable(*i).marked.contains(&owner))
                .collect();
            if !marked.is_empty() {
                let pick = marked[self.rand(marked.len() as u32) as usize];
                self.take_object(id, Some(pick));
                return Next::Soon;
            }
        }
        // the nearest ones
        let mut reserved = false;
        for r in 0..=radius {
            let near = if r == radius { nodes.clone() } else { self.ground.visits(at, r, steps) };
            let mut list: Vec<Id> = Vec::new();
            for p in near {
                match kind {
                    FindKind::Immovable => {
                        if self.ground[p].standing.is_some_and(|t| t.kind == Kind::Nature && self.matches(t.id, by)) && self.explored(owner, p) {
                            list.push(self.ground[p].standing.expect("it is there").id);
                        }
                    }
                    // (nobody twice, unlike things that stand)
                    _ => {
                        for b in &self.ground[p].bobs {
                            if !list.contains(b) && self.matches(*b, by) {
                                list.push(*b);
                            }
                        }
                    }
                }
            }
            let before = list.len();
            list.retain(|i| self.things.get(*i).is_some_and(|t| !t.reserved));
            reserved |= list.len() < before;
            if !list.is_empty() {
                let pick = list[self.rand(list.len() as u32) as usize];
                self.take_object(id, Some(pick));
                self.site_found(id);
                return Next::Soon;
            }
        }
        if reserved {
            self.site_found(id);
        } else if notify {
            self.site_misses(id, false);
        }
        Next::Fail
    }

    fn breedable(&self, p: Pt, resource: ResourceId, full: bool) -> bool {
        self.ground.region(p, 1).any(|q| {
            let n = &self.ground[q];
            n.resource == Some(resource) && if full { n.amount == n.at_first } else { n.amount < n.at_first }
        })
    }

    fn best_sapling(&self, p: Pt) -> u32 {
        let Some(sapling) = self.known.sapling else { return 0 };
        let trees = self.data.immovables.iter().filter(|i| i.object.attributes.binary_search(&sapling).is_ok());
        trees.filter_map(|i| i.terrain_affinity.as_ref()).map(|a| growth(self, a, p)).max().unwrap_or(0)
    }

    fn find_space(&mut self, id: Id, action: &WorkerAction, notify: bool, searches: u32) -> Next {
        let WorkerAction::FindSpace { radius, size, resource, breed, space, terraform, ferry, avoid, .. } = action else { return Next::Fail };
        let owner = self.owner(id);
        let nodes = self.ground.visits(self.bob(id).at, *radius, Steps::Usual(self.moves_on(id)));
        let find = |s: &State, full: bool| -> Vec<Pt> {
            let fits = |p: &Pt| {
                let p = *p;
                let n = &s.ground[p];
                if n.standing.is_some_and(|t| t.size > 0) || avoid.is_some_and(|a| n.standing.is_some_and(|t| s.has_attribute(t.id, a))) {
                    return false;
                }
                let house = n.caps & caps::SIZE;
                (match size {
                    SpaceSize::Any => true,
                    SpaceSize::Build => n.caps & (caps::SIZE | caps::FLAG | caps::MINE) != 0,
                    SpaceSize::Small => house >= caps::SMALL,
                    SpaceSize::Medium => house >= caps::MEDIUM,
                    SpaceSize::Big => house >= caps::BIG,
                    SpaceSize::Mine => n.caps & caps::MINE != 0,
                    SpaceSize::Port => n.caps & caps::PORT != 0,
                    SpaceSize::Swim => s.ground.beside_water(p),
                }) && resource.is_none_or(|r| {
                    if *breed {
                        n.resource == Some(r) && s.breedable(p, r, full)
                    } else {
                        n.resource == Some(r) && n.amount > 0
                    }
                }) && (!space || s.ground.has_space(p, *size != SpaceSize::Swim))
                    && (!ferry || s.ferry_wanted(owner, p))
                    && (full || terraform.iter().all(|c| s.ground.terrains_around(p).iter().any(|t| s.data.terrains[t.index()].enhancement.iter().any(|e| e.0 == *c))))
            };
            nodes.iter().copied().filter(fits).collect()
        };
        let list = find(self, false);
        if list.is_empty() {
            if notify {
                let full = resource.is_some() && *breed && !find(self, true).is_empty();
                self.site_misses(id, full);
            }
            return Next::Fail;
        }
        self.site_found(id);
        let mut best = list[self.rand(list.len() as u32) as usize];
        if searches > 1 {
            let mut good = self.best_sapling(best);
            for _ in 1..searches {
                let other = list[self.rand(list.len() as u32) as usize];
                let g = self.best_sapling(other);
                if g > good {
                    (good, best) = (g, other);
                }
            }
        }
        if let Task::Program { place, .. } = self.top(id) {
            *place = Some(best);
        }
        Next::Soon
    }

    fn walk(&mut self, id: Id, to: WalkTo, object: Option<Id>, place: Option<Pt>) -> Next {
        let at = self.bob(id).at;
        if let (Some(l), Some((there, _))) = (self.worker(id).location, self.standing(at))
            && l == there
            && self.as_building(l).is_some()
        {
            self.start_leave(id, false);
            return Next::Busy;
        }
        if let WalkTo::Direction(d) = to {
            self.next_line(id);
            self.start_move(id, dir_of(d), false);
            // (the signal of a step that is not possible comes back soon)
            return Next::Busy;
        }
        let mut goal = None;
        let mut onto = false;
        if let (WalkTo::Object | WalkTo::ObjectOrCoords, Some(o)) = (to, object) {
            goal = match self.things.get(o).map(|t| &t.what) {
                Some(What::Bob(b)) => Some(b.at),
                Some(What::Immovable(i)) => Some(i.at),
                _ => None,
            };
            onto = goal.is_some();
        }
        if goal.is_none() && matches!(to, WalkTo::Coords | WalkTo::ObjectOrCoords) {
            goal = place;
        }
        let Some(goal) = goal else { return Next::Fail };
        if goal == at {
            return Next::Now;
        }
        let (force, most) = if onto { (Force::Last, Some(1)) } else { (Force::No, None) };
        if self.walk_to(id, goal, 10, force, most) { Next::Busy } else { Next::Fail }
    }

    // ------------------------------------------------------------ land

    fn terraform(&mut self, at: Pt, category: &str) -> Next {
        let can: Vec<((Pt, usize), u16)> = self
            .ground
            .triangles(at)
            .into_iter()
            .filter_map(|(p, t)| {
                let terrain = self.data.terrains.get(usize::from(self.ground[p].terrains[t]))?;
                let into = terrain.enhancement.iter().find(|e| e.0 == category)?.1;
                Some(((p, t), into.0))
            })
            .collect();
        if can.is_empty() {
            return Next::Fail;
        }
        let ((p, t), into) = can[self.rand(can.len() as u32) as usize];
        let corners = [p, self.ground.next(p, if t == 0 { Dir::E } else { Dir::SW }), self.ground.next(p, Dir::SE)];
        if corners.iter().any(|c| self.water_needed(*c)) {
            return Next::Fail;
        }
        self.change_terrain(p, t, into);
        Next::Soon
    }

    /// A port has its dock there, or will have.
    fn water_needed(&self, p: Pt) -> bool {
        if self.ground.walkable(p) {
            return false;
        }
        match self.ground[p].standing {
            Some(s) => s.kind == Kind::Dock,
            None => self.ground.port_spaces.iter().any(|q| {
                self.ground.docks(*q, false).contains(&p)
                    && self.standing(*q).and_then(|s| self.as_building(s.0)).and_then(|b| b.construction()).is_some_and(|c| self.port(c.becomes))
            }),
        }
    }

    pub(crate) fn change_terrain(&mut self, p: Pt, triangle: usize, terrain: u16) {
        self.ground[p].terrains[triangle] = terrain;
        self.forget_parts();
        for c in [p, self.ground.next(p, if triangle == 0 { Dir::E } else { Dir::SW }), self.ground.next(p, Dir::SE)] {
            let Some(r) = self.ground[c].resource else { continue };
            let valid = self.ground.terrains_around(c).iter().filter(|t| self.data.terrains[t.index()].valid_resources.contains(&r)).count();
            if valid < 2 {
                let n = &mut self.ground[c];
                (n.resource, n.amount, n.at_first) = (None, 0, 0);
            }
        }
        self.ground.recalc(p, 3);
        self.note(Note::Land { at: p, radius: 1 });
        self.update_yards(p);
        self.recalc_seafaring();
    }

    /// The geologist shows what is there.
    fn put_sign(&mut self, id: Id, at: Pt) {
        if self.ground[at].standing.is_some_and(|s| s.size > 0) {
            return;
        }
        let owner = self.owner(id);
        let data = self.data.clone();
        let signs = &self.tribe(owner).resource_indicators;
        let of = |r: Option<ResourceId>| signs.iter().find(|s| s.0 == r).map(|s| &s.1).filter(|s| !s.is_empty());
        let n = &self.ground[at];
        let found = n.resource.filter(|r| data.resources[r.index()].detectable && n.amount > 0 && of(Some(*r)).is_some());
        let amount = u32::from(n.amount);
        let sign = match found.and_then(|r| of(Some(r))) {
            Some(list) => list.iter().filter(|s| s.0 >= amount).min_by_key(|s| s.0).or(list.last()).map(|s| s.1),
            None => of(None).map(|l| l[0].1),
        };
        let Some(sign) = sign else { return };
        self.create_immovable(at, sign, owner);
        if let Some(r) = found {
            let d = &data.resources[r.index()];
            if self.tell_once(owner, News::Resource(r, sign), at, d.timeout_ms, d.timeout_radius) {
                self.note_deed(Deed::Found { player: owner, at, what: r });
            }
        }
    }

    fn mountain(&self, p: Pt) -> bool {
        self.ground.terrains_around(p).iter().any(|t| self.data.terrains[t.index()].kind == TerrainKind::Mineable)
    }

    pub(crate) fn do_geologist(&mut self, id: Id, attempts: u32, radius: u32, program: u16) {
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Fail => {
                self.heard(id);
            }
            _ => return self.done(id),
        }
        let Some(home) = self.worker(id).location.and_then(|l| self.as_flag(l)).map(|f| f.at) else { return self.done(id) };
        let at = self.bob(id).at;
        if attempts > 0 {
            let sign = |s: &State, p: Pt| s.ground[p].standing.is_some_and(|t| s.known.sign.is_some_and(|a| s.has_attribute(t.id, a)));
            let free = |s: &State, p: Pt| s.ground[p].standing.is_none_or(|t| t.size == 0) && !sign(s, p);
            if free(self, at) {
                *self.top(id) = Task::Geologist { attempts: attempts - 1, radius, program };
                return self.push(id, Task::Program { program, line: 0, object: None, place: None });
            }
            let mut list = self.ground.visits(home, radius, Steps::Usual(self.moves_on(id)));
            list.retain(|p| free(self, *p));
            // look at mountains when the flag is at one, else at meadows
            let wanted = self.mountain(home);
            let mut goal = None;
            for _ in 1..list.len() {
                let p = list[self.rand(list.len() as u32) as usize];
                if self.mountain(p) == wanted {
                    goal = Some(p);
                    break;
                }
            }
            if let Some(p) = goal {
                if !self.walk_to(id, p, 0, Force::No, None) {
                    self.fail(id);
                }
                return;
            }
            *self.top(id) = Task::Geologist { attempts: 0, radius, program };
        }
        if at == home {
            return self.done(id);
        }
        if !self.walk_to(id, home, 0, Force::No, None) {
            self.fail(id);
        }
    }

    // ------------------------------------------------------------ scouts

    fn start_scout(&mut self, id: Id, radius: u32, duration: u32) {
        let until = self.time + duration;
        self.push(id, Task::Scout { radius, until });
        let at = self.bob(id).at;
        let owner = self.owner(id);
        let home = self.standing(at).and_then(|s| self.as_building(s.0)).map_or(at, |b| b.at);
        let mut goals = std::mem::take(&mut self.worker_mut(id).goals);
        if goals.first().is_some_and(|g| *g != ScoutGoal::There(home)) {
            goals.clear();
        }
        if goals.is_empty() {
            goals.push(ScoutGoal::There(home));
        } else if goals.len() > 1 {
            goals.pop();
        }
        // places seen by now
        while let [_, .., ScoutGoal::There(p)] = goals[..]
            && self.sees(owner, p)
        {
            goals.pop();
        }
        if goals.len() < 2 {
            // foreign military buildings, with some walks in between
            const WALK_AFTER: u32 = 3;
            let mut walk = WALK_AFTER;
            for p in self.ground.visits(at, radius, Steps::Onto { caps: caps::WALK, last: true }) {
                let Some(building) = self.ground.flag(p).and_then(|f| self.flag(f).building) else { continue };
                let b = self.building(building);
                if !matches!(self.data.buildings[b.kind.index()].kind, BuildingKind::MilitarySite(_)) || !self.hostile(owner, self.owner(building)) {
                    continue;
                }
                let goal = ScoutGoal::There(b.at);
                if self.sees(owner, b.at) || goals[1..].contains(&goal) {
                    continue;
                }
                walk -= 1;
                if walk == 0 {
                    walk = WALK_AFTER;
                    goals.push(ScoutGoal::Anywhere);
                }
                goals.push(goal);
            }
            goals.truncate(254);
            goals.push(ScoutGoal::Anywhere);
        }
        self.worker_mut(id).goals = goals;
        self.start_leave(id, false);
    }

    pub(crate) fn do_scout(&mut self, id: Id, radius: u32, until: u32) {
        if self.bob(id).signal != Signal::None {
            return self.done(id);
        }
        if until > self.time {
            let walks = match self.worker(id).goals.last().copied() {
                Some(ScoutGoal::There(p)) => self.lurk(id, p),
                _ => self.explore(id, radius),
            };
            if walks {
                return;
            }
        }
        self.done(id);
    }

    fn open_places(&self, id: Id, center: Pt, radius: u32) -> Vec<Pt> {
        let mut list = self.ground.visits(center, radius, Steps::Usual(self.moves_on(id)));
        list.retain(|p| self.ground[*p].standing.is_none_or(|s| s.size == 0));
        list
    }

    /// Somewhere unknown, or far away and not seen for long.
    fn explore(&mut self, id: Id, radius: u32) -> bool {
        let at = self.bob(id).at;
        let owner = self.owner(id);
        let mut list = self.open_places(id, at, radius);
        let mut best = (0, u32::MAX, at);
        for _ in 0..list.len() % 51 {
            let p = list.swap_remove(self.rng.rand(list.len() as u32) as usize);
            if !self.explored(owner, p) {
                return self.walk_to(id, p, 0, Force::No, None);
            }
            let far = self.ground.distance(p, at);
            let time = if self.sees(owner, p) { self.time } else { self.last_seen(owner, p) };
            if far > best.0 || (far == best.0 && time < best.1) {
                best = (far, time, p);
            }
        }
        best.2 != at && self.walk_to(id, best.2, 0, Force::No, None)
    }

    fn lurk(&mut self, id: Id, goal: Pt) -> bool {
        let at = self.bob(id).at;
        for near in 1..4 {
            let mut list = self.open_places(id, goal, near);
            for _ in 0..list.len().min(3 + near as usize) {
                let p = list.swap_remove(self.rng.rand(list.len() as u32) as usize);
                if p != at {
                    return self.walk_to(id, p, 0, Force::No, None);
                }
            }
        }
        false
    }
}
