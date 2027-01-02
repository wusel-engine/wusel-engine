// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match in 3D: instead of the ground and what stands on it one of [`wusel_view_3d`]. The interface,
//! windows and orders stay those of the scene, and its flat camera stays the truth about where the player
//! looks: whatever moves that (a click on the small map, a jump to a message) moves this one along.
//!
//! Nothing of it is there before the player wants it. Then a thread gets everything ready, and the flat picture
//! stays until it is.

use super::{Scene, Whose, disguise, guise, pastime, pile_patch, vehicle_progress, work, worker_patch};
use crate::gpu::Gpu;
use crate::mil_view;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use wusel_game::dark::{FarmPhase, MANAKOPTER, SPHERE, set::look};
use wusel_game::entity::{Activity, Building, Entity, Kind, RoleState};
use wusel_game::game::{Game, TICKS_PER_SECOND};
use wusel_game::grid::Pos;
use wusel_game::military::missile;
use wusel_game::vehicle::{TURN_SUB, vt};
use wusel_formats_hd::ground::Look;
use wusel_game::world::{Edge, World, flag};
use wusel_gpu::Camera;
use wusel_gpu3d::camera::Edges;
use wusel_gpu3d::{Care, Next, Renderer, View};
use wusel_land::Shape;
use wusel_threads::pieces::Pieces;
use wusel_view_3d::detail::{self, Level, Made, Refused, allowed};
use wusel_view_3d::fourth::{Angel, Animal, Built, Changed, Craft, Critter, Effect, Fields, Fourth, House, LARGEST, Missile, Person, Pile, Shot, Told, Vehicle, words};
use wusel_view_3d::pick::{Sight, Spot};
use wusel_view_3d::pose::Pose;
use wusel_view_3d::view::Played;
use wusel_view_3d::wild::Soil;

/// The picture of a house that has none: its upper left corner and its size.
const HOUSE: ([i16; 2], [i16; 2]) = ([-60, -100], [120, 130]);
/// From this step of the fog on nobody and nothing that moves is to be seen.
const FOG: u8 = 3;

/// The land at one moment. A copy costs next to nothing.
#[derive(Clone)]
struct Land {
    size: (u16, u16, Option<i32>),
    height: Pieces<u8>,
    ground: Pieces<u8>,
    flags: Pieces<u8>,
    deco: Pieces<u16>,
    stage: Pieces<u8>,
    border: Pieces<bool>,
    owner: Pieces<u8>,
    /// Empty: everything is seen.
    fog: Vec<u8>,
}

impl Land {
    fn of(g: &Game, fog: Option<&wusel_game::fog::Fog>) -> Land {
        let w = &g.world;
        let round = match w.edge {
            Edge::Wrap { shift } => Some(shift),
            _ => None,
        };
        Land {
            size: (w.w as u16, w.h as u16, round),
            height: w.height.clone(),
            ground: w.ground.clone(),
            flags: w.flags.clone(),
            deco: w.deco.clone(),
            stage: w.deco_stage.clone(),
            // (a match that was just loaded finds them in its first tick)
            border: if g.mil.border.is_empty() { Pieces::of(false, w.cells()) } else { g.mil.border.clone() },
            owner: w.owner.clone(),
            fog: fog.map(|f| f.shown.clone()).unwrap_or_default(),
        }
    }

    /// Which nodes are different there.
    fn changed(&self, new: &Land) -> Changed {
        let mut changed = Changed::default();
        changed.heights.extend(self.height.differences(&new.height).map(|d| d.0 as u32));
        changed.grounds.extend(self.ground.differences(&new.ground).map(|d| d.0 as u32));
        let dark = |f: &u8| f & flag::DARK;
        changed.grounds.extend(self.flags.differences(&new.flags).filter(|(_, a, b)| dark(a) != dark(b)).map(|d| d.0 as u32));
        changed.objects.extend(self.deco.differences(&new.deco).map(|d| d.0 as u32));
        changed.objects.extend(self.stage.differences(&new.stage).map(|d| d.0 as u32));
        changed.borders.extend(self.border.differences(&new.border).map(|d| d.0 as u32));
        changed.borders.extend(self.owner.differences(&new.owner).filter(|(i, ..)| new.border[*i]).map(|d| d.0 as u32));
        if self.fog != new.fog {
            for i in 0..self.height.len() {
                let (was, now) = (self.fog(i), new.fog(i));
                if was != now {
                    changed.fog.push(i as u32);
                    if (was < FOG) != (now < FOG) && new.border[i] {
                        changed.borders.push(i as u32);
                    }
                }
            }
        }
        changed
    }
}

impl Fields for Land {
    fn height(&self, node: usize) -> u8 {
        self.height[node]
    }

    fn ground(&self, node: usize) -> (u8, bool) {
        (self.ground[node], self.flags[node] & flag::DARK != 0)
    }

    fn object(&self, node: usize) -> (u16, u8) {
        (self.deco[node], self.stage[node])
    }

    fn fog(&self, node: usize) -> u8 {
        self.fog.get(node).copied().unwrap_or(0)
    }

    fn border(&self, node: usize) -> u8 {
        if self.border[node] && Fields::fog(self, node) < FOG { self.owner[node] } else { 0 }
    }
}

/// The picture in 3D of one scene.
#[derive(Default)]
pub(super) struct Solid {
    coming: Option<Receiver<anyhow::Result<Made<(Played<Fourth>, Land)>>>>,
    /// It cannot be, and why.
    failed: Option<String>,
    /// How much there is to be seen.
    level: Level,
    played: Option<Played<Fourth>>,
    pose: Option<Pose>,
    view: Option<View>,
    /// The land as the picture has it by now.
    land: Option<Land>,
    /// The state of the match and of the fog it was taken from, if it was.
    of: Option<(u64, Option<(u8, u64)>)>,
    /// For whom the match was told last, if there was nothing else in the picture than what is in the match.
    whom: Option<(u8, Option<u8>)>,
    /// So far [`Scene::measure`] knows all houses: the state of the match, and the one that is about to be placed.
    measured: Option<(u64, Option<u16>)>,
    /// Upper left corners and sizes of the pictures of houses, by tribe and type.
    pictures: HashMap<(u8, u16), ([i16; 2], [i16; 2])>,
    /// Colours and sizes of effects, by their numbers.
    flashes: HashMap<u16, ([f32; 3], f32)>,
    /// The next picture is in 3D.
    pub on: bool,
    /// Pixels of the target that it fills.
    pub part: (u32, u32),
    last: Option<Instant>,
    /// See [`Scene::solid_spent`].
    spent: [f32; 6],
}

/// For whoever measures ([`wusel_view_3d::view::Show::watch`]).
fn milliseconds() -> f64 {
    static FROM: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    FROM.elapsed().as_secs_f64() * 1000.0
}

impl Solid {
    /// What is where on the picture, whose size is told in pixels of the interface. `None`: it is flat.
    pub fn sight(&self, size: (u32, u32)) -> Option<Sight<'_, Fourth>> {
        let (played, view) = self.played.as_ref().zip(self.view.as_ref()).filter(|_| self.on)?;
        Some(played.sight(view, size))
    }

    /// Is whoever looks on their feet?
    pub fn walks(&self) -> bool {
        self.pose.as_ref().is_some_and(Pose::walks)
    }

    /// It is wanted, and will be there soon.
    pub fn comes(&self) -> bool {
        self.coming.is_some()
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(played) = &self.played {
            played.show.paint(pass);
        }
    }

    fn shown(&self) -> Option<&Renderer> {
        self.played.as_ref().filter(|_| self.on).map(|p| &p.show.renderer)
    }

    /// For the pass that paints it and all the interface: the time of both counts.
    pub fn watch(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.shown()?.last()
    }

    /// After that pass.
    pub fn done(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.played.iter_mut().filter(|_| self.on).for_each(|p| p.show.renderer.done(encoder));
    }

    /// Before that goes to the card.
    pub fn handed(&mut self) {
        self.played.iter_mut().for_each(|p| p.show.handed());
    }

    /// Does something with the camera, which may move what it looks at. `to` gets where the flat one looks now.
    fn pose<T>(&mut self, camera: Camera, size: (u32, u32), keep: &dyn Fn([f32; 2]) -> [f32; 2], act: impl FnOnce(&mut Pose, &wusel_view_3d::pose::Site) -> T) -> Option<T> {
        let played = self.played.as_ref()?;
        let walls = |at| played.walls(at);
        let site = played.site(camera, size, keep, &walls);
        let pose = self.pose.get_or_insert_with(|| Pose::new(&site.flat));
        Some(act(pose, &site))
    }
}

/// The place closest to the middle of the picture, if something is seen more than once.
pub(super) fn first(spots: impl Iterator<Item = Spot>, size: (u32, u32)) -> Option<Spot> {
    let off = |s: &Spot| (s.at[0] - size.0 as f32 / 2.0).hypot(s.at[1] - size.1 as f32 / 2.0);
    spots.filter(|s| s.ahead > 0.0).min_by(|a, b| off(a).total_cmp(&off(b)))
}

impl Scene {
    /// Is the land seen in 3D now?
    pub fn in_3d(&self) -> bool {
        self.solid.on
    }

    /// The part of the window's size in which it is drawn, each way, and milliseconds of the card for that.
    pub fn solid_size(&self) -> Option<(f32, f32)> {
        self.solid.shown().map(|renderer| (renderer.pace.part(), renderer.pace.last))
    }

    /// So many views of one window share the time of a picture.
    pub fn shares(&mut self, views: usize) {
        if let Some(played) = &mut self.solid.played {
            played.show.renderer.pace.aim(detail::GOAL / views.max(1) as f32);
        }
    }

    /// Before every picture: gets it ready if the player wants it. `wait` until everything is there.
    pub(super) fn go_solid(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) {
        let may = self.guests.is_none() && !self.bare && !self.blind && crate::options::on("view_3d");
        self.solid.on = false;
        if !may || !crate::options::wants_solid() || !crate::solid::suits(&[wusel_match::GameId::S4]) {
            // (switched on again, it is tried again)
            if self.solid.failed.take().is_some() {
                self.solid.level.forget();
            }
            return;
        }
        self.solid.level.set(crate::solid::detail());
        if self.solid.coming.is_none() {
            self.solid.level.look(gpu, self.solid.played.iter().map(|p| &p.show.renderer));
            self.solid.level.found(self.solid.played.iter().map(|p| &p.show.renderer)).into_iter().for_each(crate::solid::found);
        }
        let care = self.solid.level.care(gpu);
        // (the script of a map may bring what was nowhere on it before)
        let suits = |played: &Played<Fourth>| !played.lacks() && played.soil() == self.soil() && played.show.renderer.care == care;
        if !self.solid.played.as_ref().is_some_and(suits) && self.solid.failed.is_none() {
            if self.solid.coming.is_none() {
                self.begin_solid(gpu, format, care);
            }
            let made = self.solid.coming.as_ref().and_then(|coming| match coming.try_recv() {
                Err(TryRecvError::Empty) if crate::solid::waits() => coming.recv().ok(),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("the thread has stopped"))),
                Ok(made) => Some(made),
            });
            if let Some(made) = made {
                self.solid.coming = None;
                match made {
                    Ok(Made::New((played, land))) => {
                        (self.solid.played, self.solid.land, self.solid.of) = (Some(played), Some(land), None);
                    }
                    Ok(Made::Next(next)) => {
                        if let Some(played) = &mut self.solid.played {
                            played.show.follow(gpu, *next);
                        }
                    }
                    // (the one that was there takes room, too)
                    Err(error) if error.is::<Refused>() && self.solid.played.take().is_some() => {}
                    Err(error) => match error.is::<Refused>().then(|| self.solid.level.refused()).flatten() {
                        Some(next) => log::warn!("the land in 3D, now with detail {next}: {error:#}"),
                        None => {
                            log::warn!("no picture in 3D: {error:#}");
                            self.solid.failed = Some(format!("{error:#}"));
                        }
                    },
                }
            }
        }
        self.solid.on = self.solid.played.is_some();
    }

    /// Colour and tribe of everybody.
    fn sides(&self) -> Vec<([u8; 3], u8)> {
        let g = self.session.game();
        (1..=g.players.len()).map(|p| (self.sprites.worn.rgb(p as u8 - 1), g.tribe_of(p as u8))).collect()
    }

    /// The same ground as in the flat picture.
    fn soil(&self) -> Soil {
        match self.land_pipe.shown() {
            Look::Old => Soil::First,
            Look::Lava => Soil::Lava,
            Look::Snow => Soil::Snow,
        }
    }

    fn begin_solid(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, care: Care) {
        let land = Land::of(self.session.game(), self.mil.fog.as_ref());
        let (gpu, wait, players) = (gpu.clone(), crate::solid::waits(), self.sides());
        // (as large as what it follows)
        let before = self.solid.played.as_ref().map(|p| p.show.renderer.pace.part());
        let soil = self.soil();
        let stays = self.solid.played.as_ref().is_some_and(|p| !p.lacks() && p.soil() == soil && p.show.renderer.covers(&care));
        let (send, coming) = channel();
        let make = move || {
            let new = || {
                // (whoever waits takes single pictures, and they shall always be the same)
                let pace = |renderer: &mut Renderer| {
                    if !wait {
                        renderer.pace = detail::pace(&gpu, &care, before);
                    }
                };
                if stays {
                    let mut next = Next::new(&gpu, format, care);
                    pace(&mut next.renderer);
                    return Ok(Made::Next(Box::new(next)));
                }
                let mut renderer = Renderer::with(&gpu, format, care);
                pace(&mut renderer);
                let told = Told {
                    time: 0.0,
                    size: land.size,
                    fields: &land,
                    changed: Changed::default(),
                    players: &players,
                    houses: Vec::new(),
                    people: Vec::new(),
                    guards: Vec::new(),
                    piles: Vec::new(),
                    vehicles: Vec::new(),
                    animals: Vec::new(),
                    shots: Vec::new(),
                    effects: Vec::new(),
                    critters: Vec::new(),
                    angels: Vec::new(),
                    about: ([0.0; 2], 0.0),
                };
                let choice = wusel_view_3d::fourth::Choice { apart: true, soil, ..Default::default() };
                let played = Played::fourth(&gpu, renderer, &*crate::solid::sources()?, &told, &choice)?;
                Ok(Made::New((played, land.clone())))
            };
            _ = send.send(allowed(&gpu, new));
        };
        match std::thread::Builder::new().name("3d".into()).spawn(make) {
            Ok(_) => self.solid.coming = Some(coming),
            Err(error) => self.solid.failed = Some(error.to_string()),
        }
    }

    /// Does something with the camera of the picture in 3D.
    pub(crate) fn with_pose<T>(&mut self, act: impl FnOnce(&mut Pose, &wusel_view_3d::pose::Site) -> T) -> Option<T> {
        let (w, h) = self.view;
        let w4 = &self.session.game().world;
        let (wide, high) = (w4.w as f32, w4.h as f32);
        // (the middle of the picture stays on the map)
        let keep = move |[x, y]: [f32; 2]| {
            let y = y.clamp(0.0, high * crate::landscape::TILE_H);
            let left = -y / crate::landscape::TILE_H * 0.5 * crate::landscape::TILE_W;
            [x.clamp(left, left + wide * crate::landscape::TILE_W), y]
        };
        if !self.solid.on {
            return None;
        }
        self.solid.pose(self.camera, (w, h), &keep, act)
    }

    /// The camera goes where it has to.
    fn advance_pose(&mut self) -> Option<View> {
        let now = Instant::now();
        let last = self.solid.last.replace(now);
        // (pictures taken one by one: the camera is where it wants to be)
        let dt = if crate::solid::waits() { 60.0 } else { last.map_or(0.0, |l| (now - l).as_secs_f32().min(0.1)) };
        let (center, view) = self.with_pose(|pose, site| {
            pose.tick(dt);
            pose.settle(site, dt);
            (pose.follow(site), pose.view(site))
        })?;
        self.camera.center = center;
        Some(view)
    }

    /// Everything of the picture in 3D that needs no render pass.
    pub(super) fn prepare_solid(&mut self, gpu: &Gpu) {
        let Some(view) = self.advance_pose() else { return self.solid.on = false };
        self.solid.view = Some(view);
        let begun = Instant::now();
        if !self.solid_holds(&view) {
            self.tell_solid(gpu, &view);
        }
        let told = begun.elapsed().as_secs_f32() * 1000.0;
        let part = self.solid.part;
        if let Some(played) = &mut self.solid.played {
            if crate::solid::waits() {
                played.show.watch = Some(milliseconds);
            }
            // (then the size of the land goes by all that is drawn, the interface as well)
            (played.show.whole, played.show.days) = (true, crate::options::on("view_3d_days"));
            played.prepare(gpu, part, &view);
            let [land, crowd, hand, card] = played.show.spent;
            self.solid.spent = [told, begun.elapsed().as_secs_f32() * 1000.0 - told, land, crowd, hand, card];
        }
    }

    /// Milliseconds of the processor for the last picture in 3D: looking at the match, all the rest, and of that
    /// the parts of `Show::spent`.
    pub(crate) fn solid_spent(&self) -> Option<[f32; 6]> {
        self.in_3d().then_some(self.solid.spent)
    }

    /// Does this picture need nothing that the last one didn't have? (Those that are taken one by one always tell all.)
    fn solid_holds(&mut self, view: &View) -> bool {
        let whom = self.planned().is_none().then(|| (self.player, self.viewer()));
        let same = std::mem::replace(&mut self.solid.whom, whom) == whom && whom.is_some();
        let time = self.tick_f() / TICKS_PER_SECOND as f32;
        same && !crate::solid::waits() && self.solid.played.as_mut().is_some_and(|played| played.holds(view, time))
    }

    fn tell_solid(&mut self, gpu: &Gpu, view: &View) {
        let players = self.sides();
        let viewer = self.viewer();
        let tick_f = self.tick_f();
        let planned = self.planned();
        self.measure(gpu, self.preview().map(|p| p.btype));
        let planned = planned.map(|p| House { picture: self.solid.pictures.get(&(p.tribe, p.kind)).copied().unwrap_or(HOUSE), ..p });
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        let throws = (0..=u8::MAX).map(|owner| guise::throws_nets(whose.get(owner), missile::DART)).collect::<Vec<_>>();
        let g = self.session.game();
        self.damage.tidy(g);
        let caught: HashMap<_, _> = self.mil.nets.iter().filter(|n| throws[usize::from(n.owner)]).filter_map(|n| Some((n.over, n.since?))).collect();
        // (there are many pictures between two steps of the match)
        let of = Some((self.session.moment(), self.mil.fog.as_ref().map(|f| (f.player, f.version))));
        let (land, changed) = match self.solid.land.take() {
            Some(land) if self.solid.of == of => (land, Changed::default()),
            old => {
                let new = Land::of(g, self.mil.fog.as_ref());
                let changed = old.map(|old| old.changed(&new)).unwrap_or_default();
                (new, changed)
            }
        };
        let about = Played::<Fourth>::about(view);
        let clear = self.solid.played.as_mut().map_or([f32::INFINITY; 2], |played| played.seen_from(view, LARGEST));
        let around = Around::new(&g.world, view, clear, tick_f);
        let mut told = Told {
            time: tick_f / TICKS_PER_SECOND as f32,
            size: land.size,
            fields: &land,
            changed,
            players: &players,
            houses: Vec::new(),
            people: Vec::new(),
            guards: Vec::new(),
            piles: Vec::new(),
            vehicles: Vec::new(),
            animals: Vec::new(),
            shots: Vec::new(),
            effects: Vec::new(),
            critters: Vec::new(),
            angels: Vec::new(),
            about,
        };
        if let Some(planned) = &planned {
            told.houses.push(*planned);
        }
        for e in g.entities.iter().filter(|e| e.alive && g.world.inside(e.pos)) {
            let fog = if e.owner == self.player { 0 } else { self.mil.fog_at(e.pos) };
            match &e.kind {
                Kind::Building(b) => {
                    if fog >= 6 {
                        continue;
                    }
                    let kind = look(e.tribe, b.btype);
                    let picture = self.solid.pictures.get(&(kind.tribe, kind.btype)).copied().unwrap_or(HOUSE);
                    let seen = fog < FOG;
                    let hurt = if seen { self.damage.level(g, e) as u8 } else { 0 };
                    told.houses.push(house(g, e, b, tick_f, (kind.tribe, kind.btype), picture, hurt, seen));
                    if seen && around.makes_out(e.pos, 0) {
                        told.guards.extend(guards(g, e, b, &around));
                    }
                }
                _ if fog >= FOG && !matches!(e.kind, Kind::Pile(_)) => {}
                Kind::Pile(p) => {
                    if p.amount == 0 || fog >= 6 || !around.sees(e.pos) {
                        continue;
                    }
                    let at = |e: &Entity| (e.pos.x as u16, e.pos.y as u16);
                    let aside = pile_patch(g, e.pos, p);
                    // (a house's own piles lie where its picture has them)
                    let (node, aside) = match aside.zip(g.entities.get(p.building)) {
                        Some((aside, house)) => (at(house), [aside.0 as f32, aside.1 as f32]),
                        None => (at(e), [0.0; 2]),
                    };
                    told.piles.push(Pile { node, aside, good: wusel_game::folk::good_like(p.good), amount: p.amount });
                }
                Kind::Settler(s) if s.stype == MANAKOPTER => {
                    if !around.has(e.pos) {
                        continue;
                    }
                    let landed = g.dark.kopters.get(&e.id).is_none_or(|k| k.landed);
                    told.vehicles.push(Vehicle {
                        id: number(e),
                        kind: Craft::Manakopter,
                        tribe: e.tribe,
                        owner: e.owner,
                        at: around.between(s.from, e.pos, s.step_start, s.step_ticks.into()),
                        dir: s.dir.into(),
                        walks: !landed,
                        loaded: false,
                        done: 1.0,
                        fired: None,
                        flies: !landed,
                    });
                }
                Kind::Settler(s) => {
                    if !s.visible || !around.sees(e.pos) {
                        continue;
                    }
                    // (whoever works in their house is told in any case: that says that smoke comes from it)
                    let home = worker_patch(g, e.id, s).map(|id| id as u32);
                    if home.is_none() && !around.makes_out(e.pos, usize::from(words::trade(wusel_game::folk::moves_like(s.stype)).is_none())) {
                        continue;
                    }
                    let role = disguise::role(g, e, s, viewer);
                    let (owner, tribe, kind, good) = role.map_or((e.owner, e.tribe, s.stype, s.carrying), |r| (r.owner, r.tribe, r.stype, r.carrying));
                    let pastime = pastime(g, e, s, tick_f as u32);
                    let (movement, since) = pastime.unwrap_or((role.map_or(s.anim, |r| r.anim), s.anim_start));
                    let step = work::Step::of(g, e.tribe, s);
                    let since = step.map_or(since, |step| step.since);
                    let walks = tick_f - (s.step_start as f32) < f32::from(s.step_ticks);
                    let idle = matches!(s.activity, Activity::Idle | Activity::GoTo { .. });
                    let does = movement > 0 && !work::walks(movement) && step.is_none_or(work::Step::works) && (pastime.is_some() || s.strike || !idle);
                    told.people.push(Person {
                        id: number(e),
                        kind: wusel_game::folk::moves_like(kind),
                        tribe: wusel_game::folk::person(tribe, kind),
                        owner,
                        at: around.between(s.from, s.vpos.unwrap_or(e.pos), s.step_start, s.step_ticks.into()),
                        aside: [0.0; 2],
                        dir: s.dir % 6,
                        movement,
                        walks,
                        works: !walks && (does || role.is_some_and(|r| r.busy)),
                        since: around.since(since),
                        good: if good == 0 { 0 } else { wusel_game::folk::good_like(good) },
                        home,
                        falls: false,
                        caught: caught.get(&e.id).map(|since| around.since(*since)),
                    });
                }
                Kind::Vehicle(v) => {
                    let kind = match v.vtype {
                        vt::WARSHIP => Craft::Warship,
                        vt::FERRY => Craft::Ferry,
                        vt::TRANSPORT => Craft::Transport,
                        vt::WARMACHINE => Craft::Machine,
                        vt::CART => Craft::Cart,
                        _ => continue,
                    };
                    if v.aboard != 0 || !around.has(e.pos) {
                        continue;
                    }
                    told.vehicles.push(Vehicle {
                        id: number(e),
                        kind,
                        tribe: e.tribe,
                        owner: e.owner,
                        at: around.between(v.from, e.pos, v.step_start, v.step_ticks.into()),
                        dir: v.turn_sub_at(tick_f as u32).map_or(f32::from(v.dir % 6), turned),
                        walks: tick_f - (v.step_start as f32) < v.step_ticks as f32,
                        loaded: v.loaded(),
                        done: if v.ready() { 1.0 } else { vehicle_progress(g, e, v) },
                        fired: (v.fired > 0 && v.fired as f32 <= tick_f).then(|| around.since(v.fired)),
                        flies: false,
                    });
                }
                Kind::Deco(_) => {}
            }
        }
        for (id, a) in g.animals.iter() {
            if !g.world.inside(a.pos) || self.mil.fog_at(a.pos) >= FOG || !around.makes_out(a.pos, 1) {
                continue;
            }
            let age = tick_f - a.step_start as f32;
            told.animals.push(Animal {
                id: id as u64,
                kind: a.species.into(),
                at: around.between(a.from, a.pos, a.step_start, a.step_ticks.into()),
                dir: a.dir % 6,
                walks: a.step_ticks > 0 && age >= 0.0 && age < a.step_ticks as f32,
                dead: matches!(a.state, wusel_game::animals::AState::Dead { .. }),
            });
        }
        for f in &self.mil.fallen {
            if !g.world.inside(f.at) || self.mil.fog_at(f.at) >= FOG || !around.has(f.at) {
                continue;
            }
            let tribe = g.tribe_of(f.owner);
            told.people.push(Person {
                id: 1 << 44 | whence(f.start, f.at, Pos::new(f.stype.into(), f.owner.into())) & 0xff_ffff_ffff,
                kind: wusel_game::folk::moves_like(f.stype),
                tribe: wusel_game::folk::person(tribe, f.stype),
                owner: f.owner,
                at: [f.at.x as f32, f.at.y as f32],
                aside: [0.0; 2],
                dir: f.dir % 6,
                movement: 0,
                walks: false,
                works: false,
                since: around.since(f.start),
                good: 0,
                home: None,
                falls: true,
                caught: None,
            });
        }
        self.flying(&around, &throws, &mut told.shots);
        self.beside(&around, &mut told);
        self.happening(&around, &mut told.effects);
        if let Some(played) = &mut self.solid.played {
            played.tell(&told);
        }
        (self.solid.land, self.solid.of) = (Some(land), of);
    }

    /// The house that is about to be placed, where it can stand.
    fn planned(&self) -> Option<House> {
        let at = self.preview().filter(super::preview::Preview::fits)?;
        let tribe = self.session.game().tribe_of(self.player);
        let kind = look(tribe, at.btype);
        let node = (at.at.x as u16, at.at.y as u16);
        // (never the number of one that stands there)
        let id = 1 << 31 | u32::from(node.1) << 15 | u32::from(node.0);
        let house = House {
            id,
            node,
            tribe: kind.tribe,
            kind: kind.btype,
            owner: self.player,
            picture: HOUSE,
            built: Built::Planned,
            work: None,
            stopped: false,
            soldiers: None,
            hurt: 0,
            sphere: None,
            seen: true,
        };
        Some(house)
    }

    /// The pictures of all houses there are say how large they have to be.
    fn measure(&mut self, gpu: &Gpu, planned: Option<u16>) {
        let now = Some((self.session.moment(), planned));
        if std::mem::replace(&mut self.solid.measured, now) == now {
            return;
        }
        let g = self.session.game();
        let tribe = g.tribe_of(self.player);
        let standing = g.entities.iter().filter(|e| e.alive).filter_map(|e| match &e.kind {
            Kind::Building(b) => Some((e.tribe, b.btype)),
            _ => None,
        });
        for (tribe, btype) in standing.chain(planned.map(|b| (tribe, b))) {
            let kind = look(tribe, btype);
            self.solid.pictures.entry((kind.tribe, kind.btype)).or_insert_with(|| {
                let gfx = self.sets.get(10 + u32::from(kind.tribe));
                let of = |gfx: &wusel_formats::gfx::GfxFile| {
                    let layers = gfx.building_layers(kind.btype as usize)?;
                    let info = g.building_info(tribe, btype)?;
                    let body = super::castle::body(info.house_kind, &info.patches, layers.start);
                    let image = body.and_then(|l| gfx.layer_frames(l)).or_else(|| gfx.layer_frames(layers.start + 1))?.0;
                    let s = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0)?;
                    Some((s.offset.map(|v| v as i16), s.size.map(|v| v as i16)))
                };
                gfx.and_then(of).unwrap_or(HOUSE)
            });
        }
    }

    fn flying(&self, around: &Around, throws: &[bool], shots: &mut Vec<Shot>) {
        let place = |p: Pos| [p.x as f32, p.y as f32];
        let seconds = |ticks: u32| ticks as f32 / TICKS_PER_SECOND as f32;
        for m in &self.mil.missiles {
            let age = around.tick - m.start as f32;
            if age < 0.0 || age >= m.ticks as f32 || !around.has(m.to) && !around.has(m.from) {
                continue;
            }
            if self.mil.fog_at(m.from) >= FOG && self.mil.fog_at(m.to) >= FOG {
                continue;
            }
            // (Thor's hammer has nothing that flies)
            if mil_view::missile_look(m.missile).is_none() {
                continue;
            }
            let (kind, size) = match m.missile {
                missile::DART if throws[usize::from(m.owner)] => (Missile::Net, 1.0),
                missile::ARROW | missile::DART => (Missile::Arrow, 1.0),
                missile::SLIME => (Missile::Slime, 1.0),
                missile::SMALL_STONE | missile::BULLET => (Missile::Stone, 0.5),
                missile::BIG_STONE => (Missile::Stone, 1.2),
                _ => (Missile::Stone, 0.9),
            };
            let part = (age / m.ticks.saturating_sub(1).max(1) as f32).min(1.0);
            shots.push(Shot { id: whence(m.start, m.from, m.to), kind, from: place(m.from), to: place(m.to), part, long: seconds(m.ticks), size });
        }
        for &(from, to, start) in &self.mil.strikes {
            let part = (around.tick - start as f32) / mil_view::STRIKE_TICKS as f32;
            if (0.0..1.0).contains(&part) && self.mil.fog_at(to) < FOG && around.has(to) {
                shots.push(Shot { id: whence(start, from, to), kind: Missile::Bolt, from: place(from), to: place(to), part, long: seconds(mil_view::STRIKE_TICKS), size: 1.0 });
            }
        }
        for &(from, to, start, grow, until) in &self.mil.spores {
            let age = around.tick - start as f32;
            if age < 0.0 || self.mil.fog_at(from) >= FOG || !around.has(from) && !around.has(to) {
                continue;
            }
            let part = ((age - grow as f32) / (until - start - grow).max(1) as f32).clamp(0.0, 1.0);
            shots.push(Shot { id: whence(start, from, to), kind: Missile::Spores, from: place(from), to: place(to), part, long: seconds(until - start - grow), size: 1.0 });
        }
    }

    fn happening(&mut self, around: &Around, effects: &mut Vec<Effect>) {
        for ef in &self.mil.effects {
            let age = around.tick - ef.start as f32;
            if age < 0.0 || self.mil.fog_at(ef.at) >= FOG || !around.has(ef.at) {
                continue;
            }
            // (as long as its pictures last)
            let addon = ef.effect >= 100;
            let Some(gfx) = self.sets.effects(addon) else { continue };
            let job = usize::from(ef.effect) - if addon { 100 } else { 0 };
            let Some(dir) = (0..16).find(|d| gfx.first_frame(job, *d).is_some()) else { continue };
            if age < gfx.frame_count(job, dir).max(1) as f32 {
                let id = whence(ef.start, ef.at, Pos::new(ef.effect.into(), 0));
                let (colour, size) = *self.solid.flashes.entry(ef.effect).or_insert_with(|| flash(gfx, job, dir));
                effects.push(Effect { id, kind: ef.effect, at: [ef.at.x as f32, ef.at.y as f32], since: around.since(ef.start), colour, size });
            }
        }
    }

    /// Small animals and angels.
    fn beside(&mut self, around: &Around, told: &mut Told) {
        let place = |p: Pos| [p.x as f32, p.y as f32];
        let seconds = |ticks: f32| ticks.max(0.0) / TICKS_PER_SECOND as f32;
        for f in &self.mil.critters.flyers {
            let Some(beast) = words::flier(f.job) else { continue };
            if self.mil.fog_at(f.from) >= FOG || !around.passes(f.from, f.to, around.clear[1]) {
                continue;
            }
            let age = (around.tick - f.start as f32).max(0.0);
            let id = whence(f.start, f.from, f.to) & 0xff_ffff_ffff;
            told.critters.push(Critter { id, beast, way: [place(f.from), place(f.to)], part: (age / f.ticks.max(1) as f32).min(1.0), since: seconds(age), once: None });
        }
        for s in &self.mil.critters.swimmers {
            let Some(beast) = words::swimmer(s.job) else { continue };
            let age = around.tick - s.start as f32;
            let long = self.sets.get(8).map_or(0, |gfx| gfx.frame_count(usize::from(s.job), s.dir));
            if self.mil.fog_at(s.at) >= FOG || !around.makes_out(s.at, 1) || age >= long as f32 {
                continue;
            }
            let to = s.at.step(s.dir as u8);
            let id = whence(s.start, s.at, to) & 0xff_ffff_ffff;
            told.critters.push(Critter { id, beast, way: [place(s.at), place(to)], part: 0.0, since: seconds(age), once: Some(seconds(long as f32)) });
        }
        // An angel has twelve pictures
        let long = (12 * mil_view::ANGEL_FRAME_TICKS) as f32;
        for a in &self.mil.angels {
            let part = (around.tick - a.start as f32).max(0.0) / long;
            if part < 1.0 && self.mil.fog_at(a.at) < FOG && around.has(a.at) {
                told.angels.push(Angel { id: whence(a.start, a.at, a.at), at: place(a.at), part });
            }
        }
    }
}

/// An entity that is never taken for another one.
fn number(e: &Entity) -> u64 {
    (u64::from(e.uid) << 20 ^ e.id as u64) & 0xff_ffff_ffff
}

/// The same for what only begins and ends.
fn whence(start: u32, from: Pos, to: Pos) -> u64 {
    [from.x, from.y, to.x, to.y].iter().fold(u64::from(start), |n, v| n.wrapping_mul(0x100_0000_01b3) ^ *v as u64) >> 8
}

/// A step of a vehicle's turn as a direction: between two of the six.
fn turned(sub: u8) -> f32 {
    let end = |d: usize| if d < 6 { f32::from(TURN_SUB[d]) } else { 16.0 };
    let dir = (0..6).rev().find(|d| f32::from(TURN_SUB[*d]) <= f32::from(sub)).unwrap_or(0);
    dir as f32 + (f32::from(sub) - end(dir)) / (end(dir + 1) - end(dir))
}

#[allow(clippy::too_many_arguments)]
fn house(g: &Game, e: &Entity, b: &Building, tick_f: f32, (tribe, kind): (u8, u16), picture: ([i16; 2], [i16; 2]), hurt: u8, seen: bool) -> House {
    let built = match &b.site {
        None => Built::Done,
        Some(site) if site.stage < 5 => Built::Levelling,
        Some(site) => {
            let done = site.work_done as f32 / site.work_total.max(1) as f32;
            Built::Rising([(2.0 * done).min(1.0), (2.0 * done - 1.0).max(0.0)])
        }
    };
    let worker = Some(b.worker).filter(|w| *w != 0 && !matches!(b.role, RoleState::NeedWorker | RoleState::WorkerComing));
    let works = worker.and_then(|w| g.entities.get(w)).and_then(|w| {
        let Kind::Settler(s) = &w.kind else { return None };
        let Activity::Job(run) = &s.activity else { return None };
        let at_it = run.building == e.id && run.until > run.started && work::Step::of(g, w.tribe, s).is_some_and(work::Step::works);
        let seconds = |ticks: f32| ticks / TICKS_PER_SECOND as f32;
        at_it.then(|| (seconds(tick_f - run.started as f32).max(0.0), seconds((run.until - run.started) as f32)))
    });
    let soldiers = g.mil.towers.get(&e.id).map(|t| t.slots.iter().filter(|s| **s != 0).count().min(255) as u8);
    House {
        id: e.id as u32,
        node: (e.pos.x as u16, e.pos.y as u16),
        tribe,
        kind,
        owner: e.owner,
        picture,
        built,
        work: works,
        stopped: b.site.is_none() && !b.working,
        soldiers,
        hurt,
        sphere: g.dark.farms.get(&e.id).filter(|f| f.uid == e.uid && b.site.is_none()).map(|f| {
            let flows = f.phase == FarmPhase::Flow;
            let new = if flows { ((tick_f - f.since as f32) / f.until.saturating_sub(f.since).max(1) as f32).clamp(0.0, 1.0) } else { 0.0 };
            (((f32::from(f.sphere) + new) / f32::from(SPHERE)).min(1.0), flows)
        }),
        seen,
    }
}

/// The soldiers in a tower, those on its roof first. (Whoever guards the door is on the map.)
fn guards(g: &Game, e: &Entity, b: &Building, around: &Around) -> Vec<Person> {
    let Some((tower, info)) = g.mil.towers.get(&e.id).zip(g.building_info(e.tribe, b.btype)) else { return Vec::new() };
    let mut there: Vec<_> = tower.slots.iter().zip(&info.soldiers).filter(|(id, _)| **id != 0 && **id != tower.guard).collect();
    there.sort_by_key(|(_, spot)| !spot.top);
    let person = |(id, spot): (&u32, &wusel_formats::gamedata::SoldierSpot)| {
        let who = g.entities.get(*id)?;
        let Kind::Settler(s) = &who.kind else { return None };
        let shoots = s.anim > 0;
        Some(Person {
            id: number(who),
            kind: wusel_game::folk::moves_like(s.stype),
            tribe: wusel_game::folk::person(who.tribe, s.stype),
            owner: e.owner,
            at: [e.pos.x as f32, e.pos.y as f32],
            aside: [0.0; 2],
            dir: if shoots { s.dir % 6 } else { spot.direction.rem_euclid(6) as u8 },
            movement: s.anim,
            walks: false,
            works: shoots,
            since: around.since(s.anim_start),
            good: 0,
            home: Some(e.id as u32),
            falls: false,
            caught: None,
        })
    };
    there.into_iter().filter_map(person).collect()
}

/// How a map goes around the world: columns, rows, and how far a row is shifted beyond the edge.
type Round = Option<[i32; 3]>;

pub(super) fn round(w: &World) -> Round {
    match w.edge {
        Edge::Wrap { shift } => Some([w.w, w.h, shift]),
        _ => None,
    }
}

/// The repetition of a place that is next to another one.
fn closest(round: Round, from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    let Some([w, h, shift]) = round else { return to };
    let rounds = ((from[1] - to[1]) / h as f32).round();
    let row = to[1] + rounds * h as f32;
    let column = to[0] + rounds * shift as f32;
    // (along the row, as it is seen)
    let off = (from[0] - from[1] / 2.0) - (column - row / 2.0);
    [column + (off / w as f32).round() * w as f32, row]
}

/// How much of a step somebody has done, from 0 to 1.
pub(super) fn part(tick: f32, start: u32, ticks: u32) -> f32 {
    if ticks == 0 { 1.0 } else { ((tick - start as f32) / ticks as f32).clamp(0.0, 1.0) }
}

/// Where somebody is who has come that far from one place to the next: column and row.
pub(super) fn wayside(round: Round, from: Pos, to: Pos, part: f32) -> [f32; 2] {
    let (a, b) = ([from.x as f32, from.y as f32], [to.x as f32, to.y as f32]);
    if part >= 1.0 || from == to {
        return b;
    }
    let b = closest(round, a, b);
    [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
}

/// What has to be told for this picture, and at what moment.
struct Around {
    height: Pieces<u8>,
    shape: Shape,
    round: Round,
    middle: [f32; 2],
    far: f32,
    edges: Edges,
    view: View,
    /// How far from the eye people and animals are still large enough to be seen
    clear: [f32; 2],
    /// Units around the picture that are told of as well: see [`Played::holds`]
    room: f32,
    /// How far each repetition of the map is away that is close enough
    moved: Vec<[f32; 2]>,
    tick: f32,
}

impl Around {
    fn new(world: &World, view: &View, clear: [f32; 2], tick: f32) -> Around {
        let field = wusel_view_3d::maps::FOURTH.field;
        let ((at, far), room) = (Played::<Fourth>::about(view), Played::<Fourth>::room(view));
        let row = at[1] / (wusel_land::DEEP * field);
        let round = round(world);
        let shape = Shape { columns: world.w, rows: world.h, field, round: round.map(|r| r[2]) };
        let moved = wusel_gpu3d::land::rounds(&shape, at, far + room).iter().map(|r| r.moved).collect();
        // (a little more, for what is large)
        Around { height: world.height.clone(), shape, round, middle: [at[0] / field + row / 2.0, row], far: (far + room) / field + 4.0, edges: view.edges(), view: *view, clear, room, moved, tick }
    }

    /// Is it close enough to the camera? That is for what is large, and for what goes on while nobody looks: smoke
    /// does not begin again because somebody looks there again.
    fn has(&self, p: Pos) -> bool {
        let [c, r] = self.closest([self.middle[0], self.middle[1]], [p.x as f32, p.y as f32]);
        let (dc, dr) = (c - self.middle[0], r - self.middle[1]);
        (dc - dr / 2.0).hypot(dr * wusel_land::DEEP) < self.far
    }

    /// Could somebody who is there or on the way there be in the picture, or their shadow?
    fn sees(&self, p: Pos) -> bool {
        self.passes(p, p, f32::INFINITY)
    }

    /// And are they large enough there? 0: people, 1: animals.
    fn makes_out(&self, p: Pos, who: usize) -> bool {
        self.passes(p, p, self.clear[who])
    }

    /// The same for somebody between two places who can be made out so far from the eye.
    fn passes(&self, a: Pos, b: Pos, clear: f32) -> bool {
        /// Units around a place: somebody, what they carry, how far they still have to go, and a long shadow
        const ROOM: f32 = 9.0;
        let place = |p: Pos| {
            let Shape { columns, rows, .. } = self.shape;
            let index = p.y.clamp(0, rows - 1) * columns + p.x.clamp(0, columns - 1);
            let [x, z] = self.shape.at(p.x as f32, p.y as f32);
            [x, f32::from(self.height[index as usize]) * wusel_view_3d::maps::FOURTH.rise(), z]
        };
        let (from, to) = (place(a), place(b));
        let way = [0, 1, 2].map(|i| to[i] - from[i]);
        self.moved.iter().any(|[x, z]| {
            let there = [from[0] + x, from[1], from[2] + z];
            self.view.distance(there, ROOM + way[0].hypot(way[2])) <= clear && self.edges.pass(there, ROOM + self.room, way)
        })
    }

    fn closest(&self, from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
        closest(self.round, from, to)
    }

    fn between(&self, from: Pos, to: Pos, start: u32, ticks: u32) -> [f32; 2] {
        wayside(self.round, from, to, part(self.tick, start, ticks))
    }

    fn since(&self, tick: u32) -> f32 {
        (self.tick - tick as f32).max(0.0) / TICKS_PER_SECOND as f32
    }
}


/// The colour of what an effect shows, as bright as can be, and how large it becomes, in units of the world.
fn flash(gfx: &wusel_formats::gfx::GfxFile, job: usize, dir: usize) -> ([f32; 3], f32) {
    let many = gfx.frame_count(job, dir);
    let (mut sum, mut large) = ([0.0f32; 3], 0.0f32);
    for part in 1..8 {
        let Some(Ok(image)) = gfx.frame(job, dir, many * part / 8).map(|i| gfx.image(i)) else { continue };
        let size = if image.half_scale() { 32.0 } else { 16.0 };
        large = large.max(image.width.max(image.height) as f32 / size);
        for dot in image.rgba.chunks_exact(4) {
            let [r, g, b, a] = [dot[0], dot[1], dot[2], dot[3]].map(|v| f32::from(v) / 255.0);
            // (dark edges and grey smoke say little about the colour)
            let bright = r.max(g).max(b);
            let weight = a * bright * (0.1 + bright - r.min(g).min(b));
            sum = [sum[0] + r * weight, sum[1] + g * weight, sum[2] + b * weight];
        }
    }
    let most = sum[0].max(sum[1]).max(sum[2]);
    (if most > 0.0 { sum.map(|v| v / most) } else { [1.0; 3] }, large)
}

#[cfg(test)]
mod tests {
    use crate::objects::{OBJECTS_SET, Sets, object_look};
    use std::collections::HashMap;
    use wusel_view_3d::fourth::objects::{Shown, name, object, turned};
    use wusel_view_3d::maps::Sort;
    use wusel_view_3d::set::Thing;

    /// Left, right, upper and lower end in units of the world, as the flat picture shows them.
    type Ends = [f32; 4];

    fn flat(sets: &mut Sets, number: u16, stage: u8) -> Option<Ends> {
        let gfx = sets.get(OBJECTS_SET)?;
        let (job, dir, _) = object_look(gfx, number, stage, 0, 0)?;
        let image = gfx.image(gfx.frame(job, dir, 0)?).ok()?;
        let mut ends = [i32::MAX, i32::MIN, i32::MAX, i32::MIN];
        for (i, _) in image.rgba.chunks_exact(4).enumerate().filter(|(_, c)| c[3] == 255) {
            let (x, y) = (i as i32 % image.width as i32 - image.left, i as i32 / image.width as i32 - image.top);
            ends = [ends[0].min(x), ends[1].max(x), ends[2].min(y), ends[3].max(y)];
        }
        let size = if image.half_scale() { 32.0 } else { 16.0 };
        (ends[0] <= ends[1]).then(|| ends.map(|e| e as f32 / size))
    }

    /// What stands about on a map is as large in 3D as it is in the flat picture.
    #[test]
    fn everything_is_as_large_as_in_the_flat_picture() {
        let folders = ["WUSEL_DATA", "WUSEL_DATA_S2NG", "WUSEL_DATA_3D"].map(std::env::var_os);
        let [Some(_), Some(tenth), Some(free)] = folders else { return };
        let Some(data) = wusel_formats::install::find() else { return };
        let models = wusel_models_s2ng::Tenth::open(tenth).unwrap();
        let ours = wusel_view_3d::view::Sources::new(vec![Box::new(models)], &data, wusel_view_3d::free::Files::folder(free)).sets;
        let mut sets = Sets::new(&wusel_formats::install::resolve(&data.join("Gfx")));
        let (mut models, mut wrong, mut looked) = (HashMap::new(), Vec::new(), 0);
        let shows = std::env::var_os("WUSEL_SHOW_SIZES").is_some();
        for number in 1..=290 {
            let Shown::Stands(what) = object(number, 3) else { continue };
            let Some(flat) = flat(&mut sets, number, 3) else { continue };
            if matches!(what.sort, Sort::Flag(_)) {
                continue;
            }
            let Some(model) = models.entry(what.file).or_insert_with(|| ours.thing(Thing::Named(what.file)).unwrap().map(|m| m.1)) else { continue };
            let turns = if what.sort == Sort::Made { vec![turned(number)] } else { (0..8).map(|i| i as f32 * 0.785).collect() };
            let mut each = Vec::new();
            let near = model.meshes.iter().filter(|m| !m.name.contains('.') || m.name.ends_with("near")).collect::<Vec<_>>();
            let one = what.left.map(|left| (left * near.len() as f32) as usize);
            for (_, mesh) in near.iter().enumerate().filter(|(i, _)| one.is_none_or(|one| one.min(near.len() - 1) == *i)) {
                let mut mean = [0.0; 4];
                for turn in &turns {
                    let (sin, cos) = turn.sin_cos();
                    let mut ends = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
                    for v in &mesh.vertices {
                        let [x, y, z] = v.place.map(|p| p * what.size);
                        let (x, z) = (x * cos + z * sin, z * cos - x * sin);
                        let down = z * 0.577 - y * 0.816;
                        ends = [ends[0].min(x), ends[1].max(x), ends[2].min(down), ends[3].max(down)];
                    }
                    mean.iter_mut().zip(ends).for_each(|(m, e)| *m += e / turns.len() as f32);
                }
                each.push(mean);
            }
            let size = |e: &Ends| [e[1] - e[0], e[3] - e[2]];
            let ours: Vec<[f32; 2]> = each.iter().map(size).collect();
            let mean = [0, 1].map(|i| ours.iter().map(|s| s[i]).sum::<f32>() / ours.len() as f32);
            // (how much larger it would have to be)
            let times = (size(&flat)[0] * size(&flat)[1] / (mean[0] * mean[1])).sqrt();
            let [name, file] = [name(number), what.file];
            if shows {
                println!("{number} {name} {file} {:.1?} {flat:.1?} | {ours:.1?} | {:.1?}: {times:.2}", size(&flat), each[0]);
            }
            looked += 1;
            // (dry leaves lie around in patches)
            if !(0.7..1.4).contains(&times) && file != wusel_view_3d::fourth::objects::FOLIAGE {
                wrong.push(format!("{number} {name}, shown as {file}: {times:.2}"));
            }
        }
        assert!(looked > 200, "only {looked} of them have a picture and a model");
        assert!(wrong.is_empty(), "should be so many times as large: {wrong:#?}");
    }

    /// All maps of all folders in `WUSEL_DATA` and `MORE_MAPS`.
    fn maps() -> Vec<std::path::PathBuf> {
        let mut folders: Vec<_> = ["WUSEL_DATA", "MORE_MAPS"].iter().filter_map(std::env::var_os).map(std::path::PathBuf::from).collect();
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) {
                    found.push(path);
                }
            }
        }
        found
    }

    /// Whatever a map brings along can be seen in 3D. (That each of them has a model is tested with those.)
    #[test]
    fn everything_on_all_maps_is_known() {
        use wusel_view_3d::{fourth::words, maps::numbered};
        let mut without = std::collections::BTreeMap::<String, usize>::new();
        for path in maps() {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let Ok(map) = wusel_formats::map::MapFile::open(&path) else { continue };
            let Ok(world) = wusel_game::world::World::from_map(&map) else { continue };
            let mut miss = |what: String| *without.entry(format!("{name}: {what}")).or_default() += 1;
            let objects: std::collections::BTreeSet<u16> = world.deco.iter().copied().filter(|number| *number > 0).collect();
            objects.into_iter().filter(|number| object(*number, 3) == Shown::Unknown).for_each(|number| miss(format!("object {number}")));
            let grounds: std::collections::BTreeSet<u8> = world.ground.iter().copied().collect();
            grounds.into_iter().filter(|number| numbered(*number).is_none()).for_each(|number| miss(format!("ground {number}")));
            for house in map.buildings().unwrap_or_default() {
                let kind = u16::from(house.kind);
                if words::house(kind).is_none() && words::monument(0, kind).is_none() {
                    miss(format!("house {kind}"));
                }
            }
            for who in map.settlers().unwrap_or_default().iter().map(|who| u16::from(who.kind)).filter(|kind| *kind < 200) {
                // (the donkey and the manakopter are no people)
                if words::trade(who).is_none() && ![56, 60, 67, 68].contains(&who) {
                    miss(format!("settler {who}"));
                }
            }
            map.piles().unwrap_or_default().iter().filter(|pile| words::ware(pile.good).is_none()).for_each(|pile| miss(format!("goods {}", pile.good)));
        }
        assert!(without.is_empty(), "nobody has said what this looks like: {without:#?}");
    }
}
