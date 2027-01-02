// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! From a match to a picture: what one player sees of it, and what they
//! remember of places where nobody of theirs is any more.

use crate::pictures::{Index, NONE, Sign};
use crate::scene::{Bar, LIFT, Land, Node, ROW, Scene, Sprite, WIDTH, Window, road};
use std::collections::HashMap;
use std::sync::Arc;
use wusel_formats_wl::model::{BuildingId, Data, ImmovableId};
use wusel_formats_wl::program::{AnimationId, ImmovableAction};
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::bob::Job;
use wusel_wl::building::{Building, Former, Use};
use wusel_wl::ground::caps;
use wusel_wl::immovable::{Immovable, NO_ANIMATION, animation};
use wusel_wl::soldier::{Side, Soldier};
use wusel_wl::state::What;
use wusel_wl::{Id, State, site};

/// So long the land gets darker after the last look at it.
const FADES: u32 = 20_000;

/// A soldier's badges are so large.
const BADGE: i32 = 10;

/// Where wares lie at a flag.
pub(crate) const PLACES: [[f32; 2]; 8] = [[-5.0, 1.0], [-1.0, 3.0], [3.0, 3.0], [7.0, 1.0], [-6.0, -3.0], [-1.0, -2.0], [3.0, -2.0], [8.0, -3.0]];

/// Which terrains may appear in a match: those of the land, and all that
/// workers can make of them.
pub fn terrains(state: &State) -> Vec<bool> {
    let data = &state.data;
    let mut used = vec![false; data.terrains.len()];
    let mut todo: Vec<u16> = state.ground.size.points().flat_map(|p| state.ground[p].terrains).collect();
    while let Some(t) = todo.pop() {
        if !std::mem::replace(&mut used[usize::from(t)], true) {
            todo.extend(data.terrains[usize::from(t)].enhancement.iter().map(|e| e.1.0));
        }
    }
    used
}

/// What stands at a node, as far as somebody remembers it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stood {
    Flag,
    Immovable(ImmovableId),
    Building(BuildingId),
    Site {
        becomes: BuildingId,
        /// The building before that is enhanced.
        was: Option<BuildingId>,
        /// Of 65,536; how much is gone of one that is taken apart.
        done: u32,
        goes: bool,
    },
}

#[derive(Clone, Debug, Default)]
struct Memory {
    node: Node,
    owner: u8,
    border: bool,
    sprites: Vec<Sprite>,
    stood: Option<(u8, Stood)>,
}

/// What else shall be shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Show {
    /// Where one can build.
    pub places: bool,
    /// Health and levels of soldiers.
    pub soldiers: bool,
}

pub struct Eyes {
    /// `None` sees everything.
    pub player: Option<u8>,
    pub land: Land,
    pub show: Show,
    /// Signs on nodes: a road being planned, an area …
    pub signs: Vec<(Pt, Sign)>,
    /// A road that is not built yet, as [`Node::roads`].
    pub plan: HashMap<Pt, u8>,
    index: Arc<Index>,
    data: Arc<Data>,
    /// Light of the slopes, for the heights in `land`.
    slopes: Vec<u8>,
    seen: Vec<bool>,
    memory: HashMap<Pt, Memory>,
    roads: Vec<u8>,
    bridges: HashMap<Pt, Vec<u32>>,
    time: Option<u32>,
}

/// How bright the node of a slope is: from its height above the neighbours in
/// the west, east, north-west, north-east, south-west and south-east.
pub fn slope_light([w, e, nw, ne, sw, se]: [i32; 6]) -> u8 {
    const THIRD: f32 = 0.57735;
    const COS: f32 = 0.5;
    const SIN: f32 = 0.86603;
    let lift = LIFT as f32;
    let light = |[w, e, nw, ne, sw, se]: [f32; 6]| {
        let x = (e - w) * lift + (ne - nw + se - sw) * lift * COS;
        let y = (sw + se - nw - ne) * lift * SIN;
        let z = WIDTH as f32;
        (x * THIRD - y * THIRD - z * THIRD) / (x * x + y * y + z * z).sqrt() * -75.0
    };
    let mut b = light([w, e, nw, ne, sw, se].map(|h| h as f32)) - light([0.0; 6]);
    if b > 0.0 {
        b *= 1.5;
    }
    let b = 144 + b.clamp(-128.0, 127.0) as i32;
    (b * 255 / 160).min(255) as u8
}

/// What a thing looks like as long as nothing happens.
pub fn main_animation(object: &wusel_formats_wl::model::Object) -> AnimationId {
    let idle = animation(object, "idle");
    if idle == NO_ANIMATION && !object.animations.is_empty() { 0 } else { idle }
}

impl Eyes {
    pub(crate) fn color(&self, player: u8) -> [u8; 3] {
        self.index.color(player)
    }

    pub fn new(state: &State, index: Arc<Index>, player: Option<u8>) -> Eyes {
        let size = state.ground.size;
        let mut eyes = Eyes {
            player,
            land: Land { size, nodes: vec![Node::default(); size.count()] },
            show: Show::default(),
            signs: Vec::new(),
            plan: HashMap::new(),
            index,
            data: state.data.clone(),
            slopes: vec![0; size.count()],
            seen: vec![false; size.count()],
            memory: HashMap::new(),
            roads: vec![0; size.count()],
            bridges: HashMap::new(),
            time: None,
        };
        eyes.slopes = size.points().map(|p| eyes.slope(state, p)).collect();
        eyes.look(state);
        // (what was seen before the match was loaded)
        if let Some(player) = player {
            for (i, p) in size.points().enumerate() {
                if !eyes.seen[i] && state.explored(player, p) {
                    eyes.remember(state, p);
                }
            }
            eyes.time = None;
            eyes.look(state);
        }
        eyes
    }

    fn slope(&self, state: &State, p: Pt) -> u8 {
        let g = &state.ground;
        let h = i32::from(g[p].height);
        slope_light([Dir::W, Dir::E, Dir::NW, Dir::NE, Dir::SW, Dir::SE].map(|d| h - i32::from(g[g.next(p, d)].height)))
    }

    fn visible(&self, i: usize) -> bool {
        self.player.is_none() || self.seen[i]
    }

    /// After each step of the match, or at least before the next picture.
    pub fn look(&mut self, state: &State) {
        if self.time == Some(state.time) {
            return;
        }
        self.time = Some(state.time);
        self.find_roads(state);
        let size = self.land.size;
        if let Some(player) = self.player {
            for (i, p) in size.points().enumerate() {
                let now = state.sees(player, p);
                if self.seen[i] && !now {
                    self.remember(state, p);
                } else if now && !self.seen[i] {
                    self.memory.remove(&p);
                }
                self.seen[i] = now;
            }
        }
        for i in 0..size.count() {
            let p = size.point(i);
            let n = &state.ground[p];
            if self.land.nodes[i].height != n.height {
                self.land.nodes[i].height = n.height;
                for q in state.ground.region(p, 1) {
                    self.slopes[size.index(q)] = self.slope(state, q);
                }
            }
        }
        for i in 0..size.count() {
            let p = size.point(i);
            let mut node = if self.visible(i) {
                self.node(state, p)
            } else if let Some(m) = self.memory.get(&p) {
                let since = self.player.map_or(0, |x| state.time.saturating_sub(state.last_seen(x, p))).min(FADES);
                let light = u32::from(self.slopes[i]) * (2 * FADES - since) / (2 * FADES);
                Node { height: self.land.nodes[i].height, light: light as u8, ..m.node }
            } else {
                Node { light: 0, roads: 0, ..self.node(state, p) }
            };
            if let Some(plan) = self.plan.get(&p) {
                node.roads = with_plan(node.roads, *plan);
                node.tribe = self.player.map_or(node.tribe, |x| state.players[usize::from(x)].tribe as u8);
            }
            self.land.nodes[i] = node;
        }
    }

    /// As it is now.
    fn node(&self, state: &State, p: Pt) -> Node {
        let i = self.land.size.index(p);
        let n = &state.ground[p];
        let mut owner = n.owner;
        if owner == 0 && self.roads[i] != 0 {
            owner = [Dir::E, Dir::SE, Dir::SW].into_iter().map(|d| state.ground[state.ground.next(p, d)].owner).find(|o| *o > 0).unwrap_or(0);
        }
        let tribe = state.players.get(usize::from(owner)).map_or(0, |p| p.tribe as u8);
        Node { height: n.height, light: self.slopes[i], roads: self.roads[i], tribe, terrains: n.terrains.map(u16::to_le_bytes) }
    }

    fn remember(&mut self, state: &State, p: Pt) {
        let mut sprites = Vec::new();
        self.standing(state, p, &mut sprites, true);
        let n = &state.ground[p];
        let m = Memory { node: self.node(state, p), owner: n.owner, border: n.border, sprites, stood: self.stands(state, p) };
        self.memory.insert(p, m);
    }

    fn find_roads(&mut self, state: &State) {
        self.roads.fill(0);
        self.bridges.clear();
        let g = &state.ground;
        for (_, t) in state.things() {
            let What::Road(r) = &t.what else { continue };
            let kind = if r.waterway {
                road::WATER
            } else if r.busy {
                road::BUSY
            } else {
                road::USUAL
            };
            for (d, w) in r.dirs.iter().zip(r.points.windows(2)) {
                let (p, d) = if matches!(d, Dir::E | Dir::SE | Dir::SW) { (w[0], *d) } else { (w[1], d.opposite()) };
                let lower = if d == Dir::E { g.next(p, Dir::NE) } else { p };
                let right = if d == Dir::SW { g.next(p, Dir::W) } else { p };
                if !r.waterway && g.unwalkable(lower, 1) && g.unwalkable(right, 0) {
                    let name = format!("bridge_{}_{}", if r.busy { "busy" } else { "normal" }, match d { Dir::E => "e", Dir::SE => "se", _ => "sw" });
                    let bridge = self.index.tribe(state.players[usize::from(t.owner)].tribe.into(), &name);
                    self.bridges.entry(p).or_default().push(bridge);
                    continue;
                }
                let shift = match d { Dir::E => 0, Dir::SE => 2, _ => 4 };
                self.roads[self.land.size.index(p)] |= kind << shift;
            }
        }
    }

    // ------------------------------------------------------------ things

    fn object(&self, id: Id, p: Pt, player: u8, animation: u32, time: u32) -> Sprite {
        Sprite { animation, time, place: [0.0; 2], player, alpha: 255, part: 100, id: Some(id), node: p }
    }

    fn nature(&self, kind: ImmovableId) -> u32 {
        self.index.immovable(kind, main_animation(&self.data.immovables[kind.index()].object))
    }

    /// How far something is that is made of wares where it lies, a ship: of 65 536. `None`: it
    /// just stands there.
    pub(crate) fn built(&self, state: &State, i: &Immovable) -> Option<u32> {
        let sum = |all: &[(wusel_formats_wl::model::WareId, u32)]| all.iter().map(|w| w.1).sum::<u32>();
        let have = sum(i.delivered.as_ref()?);
        let kind = &self.data.immovables[i.kind.index()];
        let each = kind.programs.iter().flat_map(|p| &p.actions).find_map(|a| match a {
            ImmovableAction::Construct { duration, .. } => Some((*duration).max(1)),
            _ => None,
        })?;
        // the last one is being built in
        let done = have.saturating_sub(1) * each + if have > 0 { state.time.saturating_sub(i.since).min(each) } else { 0 };
        let all = sum(kind.buildcost.as_deref().unwrap_or_default()).max(1) * each;
        Some(((u64::from(done) << 16) / u64::from(all)).min(65_536) as u32)
    }

    /// A building with nobody in it.
    fn empty(&self, kind: BuildingId) -> u32 {
        let o = &self.data.buildings[kind.index()].object;
        let a = animation(o, "unoccupied");
        self.index.building(kind, if a == NO_ANIMATION { main_animation(o) } else { a })
    }

    /// What stands there, at the origin. `old`: as one remembers it.
    fn standing(&self, state: &State, p: Pt, out: &mut Vec<Sprite>, old: bool) {
        let Some(s) = state.ground[p].standing else { return };
        let Some(t) = state.thing(s.id) else { return };
        let since = |t: u32| if old { 0 } else { state.time.saturating_sub(t) };
        match &t.what {
            What::Immovable(i) if i.at == p => {
                let sprite = |time| self.object(s.id, p, t.owner, self.index.immovable(i.kind, i.animation), time);
                match self.built(state, i).filter(|_| sprite(0).animation != NONE) {
                    Some(done) => {
                        let n = sprite(0).animation as usize;
                        let (frame, part) = picture_of(done, self.index.frames[n]);
                        let long = self.index.animations[n].frame_time;
                        out.extend((frame > 0).then(|| sprite((frame - 1) * long)));
                        out.push(Sprite { part, ..sprite(frame * long) });
                    }
                    None => out.push(sprite(since(i.since))),
                }
                if self.player.is_some_and(|x| i.marked.contains(&x)) {
                    out.push(self.object(s.id, p, 0, self.index.sign(Sign::Target), 0));
                }
            }
            What::Flag(f) => {
                let tribe = state.players[usize::from(t.owner)].tribe.into();
                // (each waves for itself)
                let phase = (u32::from(p.x) * 7 + u32::from(p.y) * 13) * 97;
                out.push(self.object(s.id, p, t.owner, self.index.tribe(tribe, "flag"), if old { 0 } else { state.time + phase }));
                if old {
                    return;
                }
                for (i, w) in f.wares.iter().enumerate() {
                    let Some(ware) = state.as_ware(w.ware) else { continue };
                    let place = PLACES.get(i).copied().unwrap_or([0.0, -6.0 - (i as f32 - 8.0) * 3.0]);
                    out.push(Sprite { place, ..self.object(s.id, p, t.owner, self.ware(ware.kind), 0) });
                }
            }
            What::Building(b) if b.at == p => self.building(state, s.id, b, t.owner, out, old),
            _ => {}
        }
    }

    /// The same in words, and whose it is.
    fn stands(&self, state: &State, p: Pt) -> Option<(u8, Stood)> {
        let id = state.ground[p].standing?.id;
        let t = state.thing(id)?;
        let stood = match &t.what {
            What::Immovable(i) if i.at == p => Stood::Immovable(i.kind),
            What::Flag(_) => Stood::Flag,
            What::Building(b) if b.at == p => match b.site() {
                None => Stood::Building(b.kind),
                Some(s) => {
                    let goes = matches!(b.part, Use::Dismantling(_));
                    let done = s.progress(state.time, if goes { site::TAKE_APART } else { site::BUILD });
                    let was = b.former.iter().rev().find_map(|f| if let Former::Building(k) = f { Some(*k) } else { None });
                    Stood::Site { becomes: s.becomes, was: was.filter(|_| !goes && s.stages == 0), done, goes }
                }
            },
            _ => return None,
        };
        Some((t.owner, stood))
    }

    /// What the player knows of a node: owner and thing, and whether it is there now.
    pub(crate) fn known(&self, state: &State, p: Pt) -> Option<(u8, Stood, bool)> {
        if self.visible(self.land.size.index(p)) || self.sees_part(state, p) {
            return self.stands(state, p).map(|(owner, s)| (owner, s, true));
        }
        self.memory.get(&p)?.stood.map(|(owner, s)| (owner, s, false))
    }

    /// Of a large building whose own node nobody sees.
    fn sees_part(&self, state: &State, p: Pt) -> bool {
        let Some(id) = state.ground[p].standing.map(|s| s.id) else { return false };
        state.as_building(id).is_some_and(|b| b.at == p && state.nodes_of(b.at, b.kind).iter().any(|q| self.visible(self.land.size.index(*q))))
    }

    /// The pictures of the thing at a node, from its point.
    pub(crate) fn whole(&self, state: &State, p: Pt, there: bool, out: &mut Vec<Sprite>) {
        match self.memory.get(&p) {
            _ if there => self.standing(state, p, out, false),
            Some(m) => out.extend_from_slice(&m.sprites),
            None => {}
        }
    }

    pub(crate) fn sees(&self, p: Pt) -> bool {
        self.visible(self.land.size.index(p))
    }

    /// Whether anybody has been there.
    pub(crate) fn knows(&self, p: Pt) -> bool {
        self.sees(p) || self.memory.contains_key(&p)
    }

    pub(crate) fn bridges_at(&self, p: Pt) -> &[u32] {
        self.bridges.get(&p).map_or(&[], Vec::as_slice)
    }

    /// Which ways lead over a bridge: 0 for east, 1 for south-east, 2 for south-west; and whether it is one for a busy
    /// road.
    pub(crate) fn bridges_of(&self, p: Pt) -> impl Iterator<Item = (u8, bool)> + use<'_> {
        self.bridges_at(p).iter().map(|n| {
            let name = &self.index.animations[*n as usize].name;
            let way = if name.ends_with("_e") { 0 } else if name.ends_with("_se") { 1 } else { 2 };
            (way, name.contains("bridge_busy"))
        })
    }

    /// Whose land ends there, as far as the player knows.
    pub(crate) fn border(&self, state: &State, p: Pt) -> (u8, bool) {
        match self.memory.get(&p) {
            Some(m) if !self.sees(p) => (m.owner, m.border),
            _ => (state.ground[p].owner, state.ground[p].border),
        }
    }

    pub(crate) fn ware(&self, kind: wusel_formats_wl::model::WareId) -> u32 {
        self.index.ware(kind, main_animation(&self.data.wares[kind.index()].object))
    }

    fn building(&self, state: &State, id: Id, b: &Building, owner: u8, out: &mut Vec<Sprite>, old: bool) {
        let time = if old { 0 } else { state.time.saturating_sub(b.since) };
        let own = self.index.building(b.kind, b.animation);
        let sprite = |animation, time| self.object(id, b.at, owner, animation, time);
        let Some(s) = b.site() else {
            if let Some(over) = b.built_over() {
                out.push(sprite(self.nature(over), time));
            }
            out.push(sprite(if old { self.empty(b.kind) } else { own }, time));
            return;
        };
        out.push(match b.built_over() {
            Some(over) => sprite(self.nature(over), time),
            None => sprite(own, time),
        });
        if matches!(b.part, Use::Dismantling(_)) {
            let gone = s.progress(state.time, site::TAKE_APART) * 100 / 65_536;
            out.push(Sprite { part: 100 - gone.min(100) as u8, ..sprite(self.empty(s.becomes), time) });
            return;
        }
        // all pictures of the work, those of the stages in between first
        let mut stages: Vec<(u32, u32)> = Vec::new();
        let build = |kind: BuildingId| {
            let a = animation(&self.data.buildings[kind.index()].object, "build");
            if a == NO_ANIMATION {
                return (self.empty(kind), 1);
            }
            let n = self.index.building(kind, a);
            (n, self.index.frames[n as usize])
        };
        let before: Vec<BuildingId> = b.former.iter().filter_map(|f| if let Former::Building(k) = f { Some(*k) } else { None }).collect();
        let (was, between) = before.split_at(before.len().saturating_sub(s.stages as usize));
        stages.extend(between.iter().map(|k| build(*k)));
        stages.push(build(s.becomes));
        let total: u32 = stages.iter().map(|s| s.1).sum();
        let done = s.progress(state.time, site::BUILD);
        let (mut frame, part) = picture_of(done, total);
        let mut stage = 0;
        while frame >= stages[stage].1 {
            frame -= stages[stage].1;
            stage += 1;
        }
        let at = |(n, _): (u32, u32), frame: u32| if n == NONE { (NONE, 0) } else { (n, frame * self.index.animations[n as usize].frame_time) };
        let behind = if frame > 0 {
            Some(at(stages[stage], frame - 1))
        } else if stage > 0 {
            Some(at(stages[stage - 1], stages[stage - 1].1 - 1))
        } else {
            was.last().map(|k| at((self.empty(*k), 1), 0))
        };
        if let Some((n, time)) = behind {
            out.push(sprite(n, time));
        }
        let (n, time) = at(stages[stage], frame);
        out.push(Sprite { part, ..sprite(n, time) });
    }

    fn bob(&self, state: &State, id: Id, now: u32, scene: &mut Scene, [x, y]: [f32; 2]) {
        let Some(b) = state.as_bob(id) else { return };
        if b.animation == NO_ANIMATION {
            return;
        }
        let mut place = [x, y];
        if let Some(d) = b.walking {
            let g = &state.ground;
            let from = g.next(b.at, d.opposite());
            let done = (now.saturating_sub(b.walk.0) as f32 / (b.walk.1 - b.walk.0).max(1) as f32).min(1.0);
            let (dx, dy) = match d {
                Dir::NW => (WIDTH / 2, ROW),
                Dir::NE => (-WIDTH / 2, ROW),
                Dir::W => (WIDTH, 0),
                Dir::E => (-WIDTH, 0),
                Dir::SW => (WIDTH / 2, -ROW),
                Dir::SE => (-WIDTH / 2, -ROW),
            };
            let up = (i32::from(g[b.at].height) - i32::from(g[from].height)) * LIFT;
            place[0] += dx as f32 * (1.0 - done);
            place[1] += (dy + up) as f32 * (1.0 - done);
            place[1] -= self.on_bridge(state, from, d, done);
        }
        self.figure(state, id, now, scene, place);
    }

    /// By how much a bridge lifts somebody who has gone so much of the way over it.
    pub(crate) fn on_bridge(&self, state: &State, from: Pt, d: Dir, done: f32) -> f32 {
        let g = &state.ground;
        let to = g.next(from, d);
        let (p, forth) = if matches!(d, Dir::E | Dir::SE | Dir::SW) { (from, d) } else { (to, d.opposite()) };
        let end = match forth { Dir::E => "_e", Dir::SE => "_se", _ => "_sw" };
        if !self.bridges_at(p).iter().any(|n| self.index.animations[*n as usize].name.ends_with(end)) {
            return 0.0;
        }
        let high = state.players.get(usize::from(g[to].owner)).map_or(0, |p| self.data.tribes[usize::from(p.tribe)].bridge_height);
        high as f32 * (1.0 - 4.0 * (done - 0.5).powi(2))
    }

    /// Somebody with all that he has, at a place.
    pub(crate) fn figure(&self, state: &State, id: Id, now: u32, scene: &mut Scene, mut place: [f32; 2]) {
        let (Some(b), owner) = (state.as_bob(id), state.owner(id)) else { return };
        let time = now.saturating_sub(b.since);
        let out = &mut scene.sprites;
        match &b.job {
            Job::Worker(w) => {
                if let Some(s) = &w.soldier {
                    place[0] += aside(s, now);
                }
                out.push(Sprite { place, ..self.object(id, b.at, owner, self.index.worker(w.kind, b.animation), time) });
                if let Some(ware) = w.ware.and_then(|w| state.as_ware(w)) {
                    let spot = self.data.workers[w.kind.index()].ware_hotspot;
                    let place = [place[0] - spot.0 as f32, place[1] - spot.1 as f32];
                    out.push(Sprite { place, ..self.object(id, b.at, owner, self.ware(ware.kind), 0) });
                }
                if self.show.soldiers {
                    self.health(state, id, scene, place);
                }
            }
            Job::Ship(s) => out.push(Sprite { place, ..self.object(id, b.at, owner, self.index.ship(s.kind, b.animation), time) }),
            Job::Critter(c) => out.push(Sprite { place, ..self.object(id, b.at, 0, self.index.critter(c.kind, b.animation), time) }),
        }
    }

    /// Health and badges over a soldier at a place.
    pub(crate) fn health(&self, state: &State, id: Id, scene: &mut Scene, place: [f32; 2]) {
        let Some(b) = state.as_bob(id) else { return };
        let Job::Worker(w) = &b.job else { return };
        let Some(s) = &w.soldier else { return };
        let (owner, out) = (state.owner(id), &mut scene.sprites);
        let most = state.max_health(id).max(1);
        let (left, top, half) = (place[0] - 13.0, place[1] - 40.0, 26.0);
        let color = self.index.color(owner);
        let [red, green, blue] = color;
        let full = s.health.min(most) as f32 / most as f32 * (half - 2.0);
        let rest = if color.iter().map(|c| u32::from(*c)).sum::<u32>() > 384 { 32 } else { 224 };
        let after = out.len();
        let mut bar = |rect, color| scene.bars.push(Bar { after, rect, color });
        bar([left, top, half, 5.0], [red / 2, green / 2, blue / 2, 255]);
        bar([left + 1.0, top + 1.0, half - 2.0, 3.0], [rest, rest, rest, 255]);
        bar([left + 1.0, top + 1.0, full, 3.0], [red, green, blue, 255]);
        let tribe = state.players[usize::from(owner)].tribe.into();
        // attack and defence above health and evading
        for (skill, x, y) in [(1, -1, -2), (2, 0, -2), (0, -1, -1), (3, 0, -1)] {
            let at = [place[0] + (x * BADGE) as f32, top + (y * BADGE) as f32];
            out.push(Sprite { place: at, id: None, ..self.object(id, b.at, 0, self.index.level(tribe, skill, s.levels[skill]), 0) });
        }
    }

    /// What the player knows: whose land it is, and whether it can be seen now.
    pub fn owner(&self, state: &State, p: Pt) -> Option<(u8, bool)> {
        if self.visible(self.land.size.index(p)) {
            return Some((state.ground[p].owner, true));
        }
        self.memory.get(&p).map(|m| (m.owner, false))
    }

    // ------------------------------------------------------------ the picture

    /// Behind a hill that stands in front of it.
    fn hidden(&self, x: i32, y: i32, place: [f32; 2]) -> bool {
        (1..=9).any(|down| {
            let near = if down % 2 == 0 { [x, x] } else { [x + (y & 1) - 1, x + (y & 1)] };
            near.into_iter().all(|nx| self.land.place(nx, y + down)[1] < place[1])
        })
    }

    /// `ahead`: milliseconds since the last step, for even movements.
    pub fn scene(&self, state: &State, window: Window, ahead: u32) -> Scene {
        let mut scene = Scene::default();
        let size = self.land.size;
        let now = state.time + ahead;
        let signs: HashMap<Pt, Vec<Sign>> = self.signs.iter().fold(HashMap::new(), |mut all: HashMap<Pt, Vec<Sign>>, (p, s)| {
            all.entry(*p).or_default().push(*s);
            all
        });
        let mut near = Vec::new();
        for y in window.y..window.y + window.rows as i32 {
            for x in window.x..window.x + window.columns as i32 {
                let p = size.wrap(x, y);
                let i = size.index(p);
                let sees = self.visible(i) || self.sees_part(state, p);
                let memory = self.memory.get(&p);
                if !sees && memory.is_none() {
                    continue;
                }
                let place = self.land.place(x, y);
                if self.hidden(x, y, place) {
                    continue;
                }
                let sign = |animation: u32, player: u8, at: [f32; 2], alpha: u8| Sprite { animation, time: if self.visible(i) { now } else { 0 }, place: at, player, alpha, part: 100, id: None, node: p };
                if sees && let Some(all) = self.bridges.get(&p) {
                    scene.sprites.extend(all.iter().map(|n| sign(*n, state.ground[p].owner, place, 255)));
                }
                let (owner, edge) = self.border(state, p);
                if edge && owner > 0 {
                    let stone = self.index.tribe(state.players[usize::from(owner)].tribe.into(), "frontier");
                    scene.sprites.push(sign(stone, owner, place, 255));
                    let odd = y & 1;
                    for (nx, ny) in [(x + 1, y), (x + odd - 1, y + 1), (x + odd, y + 1)] {
                        let (o, e) = self.border(state, size.wrap(nx, ny));
                        if e && (o == owner || o == 0) {
                            let to = self.land.place(nx, ny);
                            scene.sprites.push(sign(stone, owner, [(place[0] + to[0]) / 2.0, (place[1] + to[1]) / 2.0], 255));
                        }
                    }
                }
                if sees {
                    near.clear();
                    self.standing(state, p, &mut near, false);
                    scene.sprites.extend(near.iter().map(|s| Sprite { place: [place[0] + s.place[0], place[1] + s.place[1]], time: s.time + ahead, ..*s }));
                } else if let Some(m) = memory {
                    scene.sprites.extend(m.sprites.iter().map(|s| Sprite { place: [place[0] + s.place[0], place[1] + s.place[1]], ..*s }));
                }
                if self.visible(i) {
                    for b in &state.ground[p].bobs {
                        self.bob(state, *b, now, &mut scene, place);
                    }
                }
                for s in signs.get(&p).into_iter().flatten() {
                    scene.sprites.push(sign(self.index.sign(*s), 0, place, 255));
                }
                if let (true, Some(player)) = (self.show.places, self.player)
                    && let Some(s) = place_sign(state.ground.caps_for(player, p))
                {
                    scene.sprites.push(sign(self.index.sign(s), 0, place, if self.visible(i) { 255 } else { 77 }));
                }
            }
        }
        scene
    }
}

pub(crate) fn place_sign(c: u8) -> Option<Sign> {
    match c & caps::SIZE {
        _ if c & caps::MINE != 0 => Some(Sign::Mine),
        caps::BIG if c & caps::PORT != 0 => Some(Sign::Port),
        caps::BIG => Some(Sign::Big),
        caps::MEDIUM => Some(Sign::Medium),
        caps::SMALL => Some(Sign::Small),
        _ if c & caps::FLAG != 0 => Some(Sign::Flag),
        _ => None,
    }
}

/// Fighters stand beside the node.
pub(crate) fn aside(s: &Soldier, now: u32) -> f32 {
    let far = WIDTH as f32 / 4.0;
    let done = (now.saturating_sub(s.side_walk.0) as f32 / (s.side_walk.1.saturating_sub(s.side_walk.0)).max(1) as f32).min(1.0);
    match s.side {
        Side::Middle => 0.0,
        Side::ToWest => -far * done,
        Side::ToEast => far * done,
        Side::FromWest => -far * (1.0 - done),
        Side::FromEast => far * (1.0 - done),
        Side::West => -far,
        Side::East => far,
    }
}

/// The picture that is growing when so much of 65 536 is done, and how many percent of it are
/// there. (The one before is behind it.)
fn picture_of(done: u32, pictures: u32) -> (u32, u8) {
    let pictures = pictures.max(1);
    let percent = (u64::from(done) * 100 * u64::from(pictures) >> 16) as u32;
    let picture = (percent / 100).min(pictures - 1);
    (picture, (percent - 100 * picture).min(100) as u8)
}

fn with_plan(roads: u8, plan: u8) -> u8 {
    [0, 2, 4].into_iter().fold(0, |out, s| out | if plan >> s & 3 != 0 { plan & (3 << s) } else { roads & (3 << s) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes() {
        assert_eq!(slope_light([0; 6]), 229);
        // the light comes from the upper left
        let falls_east = slope_light([-2, 2, -1, 1, -1, 1]);
        let falls_west = slope_light([2, -2, 1, -1, 1, -1]);
        assert_ne!(falls_east, falls_west);
        assert!(falls_east.min(falls_west) < 229 && falls_east.max(falls_west) > 229);
    }

    #[test]
    fn pictures_of_the_work() {
        assert_eq!([0, 32_768, 65_536].map(|done| picture_of(done, 7)), [(0, 0), (3, 50), (6, 100)]);
        assert_eq!(picture_of(16_384, 1), (0, 25));
    }

    #[test]
    fn plans() {
        assert_eq!(with_plan(0b01_00_10, 0b00_11_01), 0b01_11_01);
    }
}
