// SPDX-License-Identifier: GPL-3.0-or-later

//! A match on a map of The Settlers II in 3D: instead of the ground and what stands on it in the flat
//! picture one of [`wusel_view_3d`], with the models that the other match of Settlers II has. Marks, names,
//! windows and orders stay those of the table; the flat eye ([`crate::camera::Eye`]) goes along, so that
//! jumps, sounds and the small map know where somebody looks.
//!
//! Nothing of it is there before somebody wants it ([`crate::Options::solid`]) and the client has said
//! who finds the models ([`crate::Table::set_solid`]). Then a thread gets everything ready for one
//! pair of eyes after the other, and the flat picture stays until it is. Observation windows are
//! always flat.

use crate::dress::Closet;
use crate::out::Out;
use crate::seat::{Around, Place};
use crate::table::Viewer;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_gpu::{Camera, Gpu};
use wusel_gpu3d::{Next, Renderer};
use wusel_input::action::Action as Do;
use wusel_input::mapper::Act as Input;
use wusel_input::touch;
use wusel_s2::geometry::Pt;
use wusel_view_3d::detail::{self, Level, Made, Refused, allowed};
pub use wusel_view_3d::detail::Detail;
pub(crate) use wusel_view_3d::detail::GOAL;
use wusel_view_3d::pick::{Sight, Spot, Walls};
use wusel_view_3d::pose::{Pose, Site};
use wusel_view_3d::view::{Played, Sources};
use wusel_view_s2::look::MarkInfo;
use wusel_view_s2::scene::{Mark, Scene, Way, What, neighbour};
use wusel_view_s2::view::{View, Window};
use wusel_view_wl::Eyes;
use wusel_view_wl::scene::Land;
use wusel_view_wl::second::Stage;
use wusel_wl::State;

/// What there is of the picture in 3D.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Solid {
    /// Nobody wants it, or there is nobody who finds the models.
    Off,
    /// The flat picture is shown until everything is there.
    Coming,
    On,
    /// It cannot be, and why: for people who look into the log.
    Failed(String),
}

/// Finds what the picture in 3D is made of. That can take a moment, so a thread asks, for each pair of
/// eyes: whoever has an answer may keep it.
pub type Find = Arc<dyn Fn() -> anyhow::Result<Arc<Sources>> + Send + Sync>;

/// The land in 3D for somebody's eyes.
pub(crate) struct Scenery {
    /// Tells the match as if it were one of Settlers II.
    stage: Stage,
    pub played: Played,
    /// Only for the marks over it.
    marks: View,
    /// Which looks those have: [`Closet::worn_since`].
    worn: u32,
}

impl Scenery {
    fn new(gpu: &Gpu, closet: &Closet, state: &State, eyes: &Eyes, played: Played) -> anyhow::Result<Scenery> {
        Ok(Scenery { stage: closet.solid_stage(state, eyes), played, marks: closet.marks_view(gpu)?, worn: closet.worn_since() })
    }

    /// The eyes look at something new, such as a planned road.
    pub fn look(&mut self, state: &State, eyes: &Eyes) {
        self.stage.look(state, eyes);
    }

    /// Nobody has looked at it for a while, or other eyes did: it is told everything once more.
    pub fn forget(&mut self) {
        self.stage.forget();
    }

    /// The match is another one.
    pub fn reset(&mut self, closet: &Closet, state: &State, eyes: &Eyes) {
        self.stage = closet.solid_stage(state, eyes);
    }

    /// Gets a seat's picture ready. The answer: where marks are that one gets at through a house.
    pub fn prepare(&mut self, gpu: &Gpu, closet: &Closet, state: &State, eyes: &Eyes, place: &Place, ahead: u32) -> HashSet<(u16, u16)> {
        if self.worn != closet.worn_since() {
            self.worn = closet.worn_since();
            if let Err(error) = closet.wear_marks(gpu, &mut self.marks) {
                log::warn!("other marks: {error:#}");
            }
        }
        let (camera, size) = (place.camera(), place.area.size());
        let view = place.view(&eyes.land, &self.played);
        let seen = Seen::new(place, &eyes.land, &self.played);
        let (marks, clicks, rows) = {
            let shown = eyes.show.places.then(|| seen.nodes(&eyes.land)).into_iter().flatten();
            let (scene, rows): (&Scene, Range<usize>) = self.stage.whole(state, eyes, &seen.sight.parts(), shown, ahead);
            let marks = seen.marks(scene);
            let clicks = |mark: &Mark| matches!(mark.what, MarkInfo::Site(_) | MarkInfo::Military | MarkInfo::Target);
            let clicks = marks.iter().filter(|(mark, ..)| clicks(mark)).map(|(mark, ..)| (mark.x, mark.y)).collect();
            (marks, clicks, rows)
        };
        let scene = self.stage.told();
        self.played.seen_from(&view, [1.0; 2]);
        self.played.tell_on(scene, rows);
        self.played.prepare(gpu, size, &view);
        self.marks.prepare_marks(gpu, size, scene, &camera, marks.iter().map(|(mark, at, zoom)| (mark, *at, *zoom)));
        clicks
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass) {
        self.played.show.paint(pass);
        self.marks.paint_things(pass);
    }
}

/// Gets the picture in 3D ready for those who look at the land.
#[derive(Default)]
pub(crate) struct Builder {
    find: Option<Find>,
    /// For which eyes, and from where it comes.
    coming: Option<(usize, Receiver<anyhow::Result<Made<Played>>>)>,
    failed: Option<String>,
    level: Level,
}

/// What [`Builder::go_on`] works with.
pub(crate) struct Work<'a> {
    pub gpu: &'a Gpu,
    pub viewers: &'a mut [Viewer],
    pub closet: &'a Closet,
    pub state: &'a State,
    /// Somebody wants to see the land like that.
    pub wanted: bool,
    /// Whoever waits until everything is there takes single pictures.
    pub wait: bool,
}

impl Builder {
    pub fn set_find(&mut self, find: Option<Find>) {
        self.find = find;
        if self.failed.take().is_some() {
            self.level.forget();
        }
    }

    /// Before the next picture; what is shown stays until the other one is ready.
    pub fn set_detail(&mut self, detail: Detail) {
        self.level.set(detail);
    }

    /// What the card has turned out to have time for, if it had to be found out.
    pub fn found(&self, viewers: &[Viewer]) -> Option<usize> {
        self.level.found(viewers.iter().filter_map(renderer))
    }

    pub fn state(&self, viewers: &[Viewer], wanted: bool) -> Solid {
        // (finer or coarser ones come unnoticed)
        let is_missing = self.coming.as_ref().is_some_and(|(n, _)| viewers.get(*n).is_some_and(|v| v.solid.is_none()));
        match &self.failed {
            _ if !wanted || self.find.is_none() => Solid::Off,
            Some(why) => Solid::Failed(why.clone()),
            None if is_missing || viewers.iter().all(|v| v.solid.is_none()) => Solid::Coming,
            None => Solid::On,
        }
    }

    /// Some eyes are gone: `stays` tells the new number of each that is still there.
    pub fn renumber(&mut self, stays: impl Fn(usize) -> Option<usize>) {
        self.coming = self.coming.take().and_then(|(viewer, coming)| Some((stays(viewer)?, coming)));
    }

    /// Before every picture.
    pub fn go_on(&mut self, work: &mut Work) {
        loop {
            if self.coming.is_none() {
                self.begin(work);
            }
            let Some((viewer, coming)) = &self.coming else { return };
            let made = match coming.try_recv() {
                Err(TryRecvError::Empty) if work.wait => coming.recv().ok(),
                Err(TryRecvError::Empty) => return,
                other => other.ok(),
            };
            let viewer = *viewer;
            self.coming = None;
            let Some(viewer) = work.viewers.get_mut(viewer) else { continue };
            let made = match made.unwrap_or_else(|| Err(anyhow::anyhow!("the thread has stopped"))) {
                Ok(Made::New(played)) => Scenery::new(work.gpu, work.closet, work.state, &viewer.eyes, played).map(|new| viewer.solid = Some(new)),
                Ok(Made::Next(next)) => {
                    if let Some(solid) = &mut viewer.solid {
                        solid.played.show.follow(work.gpu, *next);
                    }
                    Ok(())
                }
                Err(error) => Err(error),
            };
            match made {
                Ok(()) => {}
                // (the one that was there takes room, too)
                Err(error) if error.is::<Refused>() && viewer.solid.take().is_some() => {}
                Err(error) => match error.is::<Refused>().then(|| self.level.refused()).flatten() {
                    Some(next) => log::warn!("the land in 3D, now with detail {next}: {error:#}"),
                    None => {
                        log::warn!("no picture in 3D: {error:#}");
                        self.failed = Some(format!("{error:#}"));
                    }
                },
            }
        }
    }

    fn begin(&mut self, work: &mut Work) {
        let wanted = self.failed.is_none() && work.wanted;
        let Some(find) = self.find.clone().filter(|_| wanted) else { return };
        // (as soon as everybody has theirs)
        if work.viewers.iter().all(|v| v.solid.is_some()) {
            self.level.look(work.gpu, work.viewers.iter().filter_map(renderer));
        }
        let care = self.level.care(work.gpu);
        let Some(n) = work.viewers.iter().position(|v| renderer(v).is_none_or(|r| r.care != care)) else { return };
        let viewer = &work.viewers[n];
        // (as large as what it follows)
        let shown = renderer(viewer);
        let (before, stays) = (shown.map(|r| r.pace.part()), shown.is_some_and(|r| r.covers(&care)));
        let scene = (!stays).then(|| {
            let mut stage = work.closet.solid_stage(work.state, &viewer.eyes);
            let land = stage.land();
            let all = Window { x: 0, y: 0, columns: land.width.into(), rows: land.height.into() };
            stage.whole(work.state, &viewer.eyes, &[all], std::iter::empty(), 0).0.clone()
        });
        let (gpu, format, wait) = (work.gpu.clone(), work.closet.format(), work.wait);
        let (send, coming) = channel();
        // (nobody waits any more if the match is over)
        let make = move || {
            let new = || {
                // (nobody hurries for single pictures, and they shall always be the same)
                let pace = |renderer: &mut Renderer| {
                    if !wait {
                        renderer.pace = detail::pace(&gpu, &care, before);
                    }
                };
                let Some(scene) = &scene else {
                    let mut next = Next::new(&gpu, format, care);
                    pace(&mut next.renderer);
                    return Ok(Made::Next(Box::new(next)));
                };
                let mut renderer = Renderer::with(&gpu, format, care);
                pace(&mut renderer);
                Ok(Made::New(Played::new(&gpu, renderer, &*find()?, scene, &Default::default())?))
            };
            _ = send.send(allowed(&gpu, new));
        };
        match std::thread::Builder::new().name("3d".into()).spawn(make) {
            Ok(_) => self.coming = Some((n, coming)),
            Err(error) => self.failed = Some(error.to_string()),
        }
    }
}

fn renderer(viewer: &Viewer) -> Option<&Renderer> {
    Some(&viewer.solid.as_ref()?.played.show.renderer)
}

/// Whose eyes are gone hands the picture on to somebody who has none: with a cheat people know the whole map from
/// now on, for example. What they see it in is the same, so nobody waits for all of it once more, and it is on
/// the card only once.
pub(crate) fn hand_on(viewers: &mut [Viewer], used: &[bool]) {
    let mut left: Vec<Scenery> = viewers.iter_mut().zip(used).filter(|(_, used)| !**used).filter_map(|(v, _)| v.solid.take()).collect();
    for viewer in viewers.iter_mut().zip(used).filter(|(_, used)| **used).map(|(v, _)| v) {
        if viewer.solid.is_none()
            && let Some(mut solid) = left.pop()
        {
            // (it is told everything: of what was to be seen before some may be unknown now)
            solid.forget();
            viewer.solid = Some(solid);
        }
    }
}

/// Fields ahead to which whoever walks is shown names, and marks of the building help: beyond that they
/// would lie on top of each other.
const NAMES: f32 = 12.0;
const HELP: f32 = 8.0;
/// Marks lie in front of the feet of whoever walks: they are smaller than from above, and at most so much
/// larger than in the interface.
const LESS: f32 = 0.35;
const MOST: f32 = 1.5;

/// What a seat sees of the land in 3D, and where.
pub(crate) struct Seen<'a> {
    sight: Sight<'a>,
    /// For whoever walks: what they do not see through, and how long a field is
    walls: Option<(Walls, f32)>,
    camera: Camera,
    size: [f32; 2],
    /// How large the interface is
    scale: f32,
}

impl<'a> Seen<'a> {
    pub fn new(place: &Place, land: &Land, played: &'a Played) -> Seen<'a> {
        let (sight, size) = (place.sight(land, played), place.area.size());
        let walks = place.pose.as_ref().is_some_and(Pose::walks);
        let walls = walks.then(|| {
            let field = sight.field();
            (sight.walls(2.0 * NAMES * field), field)
        });
        Seen { sight, walls, camera: place.camera(), size: [size.0 as f32, size.1 as f32], scale: place.near }
    }

    /// The nodes in the view as far as single ones matter, each once.
    pub fn nodes(&self, land: &Land) -> impl Iterator<Item = Pt> {
        let (near, size) = (self.sight.near(), land.size);
        let columns = near.columns.min(size.w.into()) as i32;
        let all = (0..near.rows.min(size.h.into()) as i32).flat_map(move |y| (0..columns).map(move |x| size.wrap(near.x + x, near.y + y)));
        all.filter(|p| self.sight.shows((p.x, p.y)))
    }

    /// Is there a house in front of it for whoever walks, or is it so many fields away from them?
    fn hidden(&self, spot: &Spot, own: (u16, u16), far: f32) -> bool {
        self.walls.as_ref().is_some_and(|(walls, field)| spot.ahead > far * field || walls.hide(spot, own))
    }

    /// Where the names of something are to be written in the view, and pixels there for one of the land.
    pub fn spots(&self, p: Pt) -> impl Iterator<Item = ([f32; 2], f32)> {
        /// What is so much smaller than in the middle is too far away for words.
        const FAR: f32 = 0.35;
        let (own, walks) = ((p.x, p.y), self.walls.is_some());
        let near = self.sight.spots(own).filter(move |s| !s.hidden && (walks || s.zoom > self.camera.zoom * FAR));
        near.filter(move |s| !self.hidden(s, own, NAMES)).map(|s| (s.at, s.zoom))
    }

    /// The marks of a scene and the signs over people and trees, with their places in the view and their
    /// sizes.
    fn marks(&self, scene: &Scene) -> Vec<(Mark, [f32; 2], f32)> {
        let mut all = Vec::with_capacity(scene.marks.len());
        let small = |zoom: f32| if self.walls.is_some() { (zoom * LESS).min(MOST * self.scale) } else { zoom };
        let to = |x: u16, y: u16, way| {
            let (x, y) = neighbour(x.into(), y.into(), way);
            scene.land.wrap(x, y)
        };
        for mark in &scene.marks {
            let own = (mark.x, mark.y);
            let far = if matches!(mark.what, MarkInfo::Site(_) | MarkInfo::Military) { HELP } else { 2.0 * NAMES };
            let mut put = |spot: Spot| {
                let hidden = spot.hidden || self.hidden(&spot, own, far);
                all.extend((!hidden).then(|| (spot.ahead, (*mark, spot.at, small(spot.zoom)))));
            };
            match mark.toward {
                Some(way) => self.sight.halfway(own, to(mark.x, mark.y, way)).for_each(&mut put),
                None => self.sight.spots(own).for_each(&mut put),
            }
        }
        for (thing, other) in scene.things.iter().zip(&scene.others).filter(|(_, other)| !other.over.is_empty()) {
            let own = (thing.x, thing.y);
            let mut put = |spot: Spot, aside: [f32; 2]| {
                if spot.hidden || self.hidden(&spot, own, 2.0 * NAMES) {
                    return;
                }
                let at = [0, 1].map(|i| spot.at[i] + aside[i] * spot.zoom);
                let signs = other.over.iter().map(|part| Mark { other: Some(*part), ..Mark::new(thing.x, thing.y, MarkInfo::Own) });
                all.extend(signs.map(|mark| (spot.ahead, (mark, at, spot.zoom))));
            };
            match thing.what {
                What::Settler(info, Some(Way::ToNext(part))) => {
                    let next = to(thing.x, thing.y, info.direction);
                    self.sight.between(own, next, part, 0.0).for_each(|spot| put(spot, [0.0; 2]));
                }
                What::Settler(_, Some(Way::FromDoor(aside))) => self.sight.spots(own).for_each(|spot| put(spot, aside)),
                _ => self.sight.spots(own).for_each(|spot| put(spot, [0.0; 2])),
            }
        }
        // (the nearest in front of all others, wherever one looks from)
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|(_, mark)| mark).collect()
    }

    /// Where a node is in the view or beside it, if there is such a place at all: it may be behind the
    /// camera. Of several places the one nearest to the middle.
    pub fn spot(&self, p: Pt) -> Option<[f32; 2]> {
        let far = |at: &[f32; 2]| (0..2).map(|i| (at[i] - self.size[i] / 2.0).powi(2)).sum::<f32>();
        self.sight.spots((p.x, p.y)).map(|s| s.at).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

/// So far the view turns to the right and looks up for a pixel of a hand that turns it, and the head of
/// whoever walks for one of a hand that moves the land.
const TURN: [f32; 2] = [0.005, 0.004];
const HEAD: f32 = 0.0025;
/// The same for a second of a held key or stick.
const TURNS: [f32; 2] = [1.8, 1.0];

impl Place {
    /// Does something with the view in 3D, if that is what they see.
    fn posed<R>(&mut self, a: Around, does: impl FnOnce(&mut Pose, &Site) -> R) -> Option<R> {
        let played = a.solid?;
        let (keep, walls) = (|center| crate::camera::kept(a.land, center), |at| played.walls(at));
        let site = played.site(self.camera(), self.area.size(), &keep, &walls);
        Some(does(self.pose.get_or_insert_with(|| Pose::new(&site.flat)), &site))
    }

    /// The camera in 3D.
    pub(crate) fn view(&self, land: &Land, played: &Played) -> wusel_gpu3d::View {
        let (keep, walls) = (|center| crate::camera::kept(land, center), |at| played.walls(at));
        let site = played.site(self.camera(), self.area.size(), &keep, &walls);
        self.pose.as_ref().map_or_else(|| Pose::new(&site.flat).view(&site), |pose| pose.view(&site))
    }

    /// What is where in their view in 3D.
    pub(crate) fn sight<'a>(&self, land: &Land, played: &'a Played) -> Sight<'a> {
        played.sight(&self.view(land, played), self.area.size())
    }

    /// Are they on their feet in the land?
    pub(crate) fn walks(&self, a: Around) -> bool {
        a.solid.is_some() && self.pose.as_ref().is_some_and(Pose::walks)
    }

    /// The node at a point of the view in 3D: none in the sky. That of a house if one points at its roof, but
    /// not for a road, which wants the ground, nor if there is a flag or a mark behind it: as in the flat
    /// picture one gets at them through the house.
    pub(crate) fn node_below(&self, land: &Land, played: &Played, at: [f32; 2]) -> Option<Pt> {
        let sight = self.sight(land, played);
        let under = sight.under(at);
        let wanted = |node: &(u16, u16)| self.road.is_some() || sight.has_flag(*node) || self.near_marks.contains(node);
        let node = under.node.filter(|node| under.close && wanted(node)).or(under.house).or(under.node);
        node.map(|(x, y)| Pt::new(x, y))
    }

    /// Moves the view by pixels of the screen.
    pub(crate) fn move_land(&mut self, a: Around, by: [f32; 2]) {
        match self.posed(a, |pose, site| pose.scroll(site, by)) {
            Some(center) => self.eye.center = center,
            None => self.eye.scroll(a.land, self.near, by),
        }
    }

    /// The pointer has gone on from there while it holds the land, which follows it (`land`), or the view
    /// goes so many `times` as far.
    pub(crate) fn drag_land(&mut self, a: Around, from: (f32, f32), land: bool, times: f32) {
        let to = self.local();
        let from = [from.0 - self.area.x as f32, from.1 - self.area.y as f32];
        let by = [to[0] - from[0], to[1] - from[1]];
        let held = self.posed(a, |pose, site| {
            if pose.walks() {
                let head = if land { -HEAD } else { HEAD };
                pose.look(by[0] * head, -by[1] * head);
                return Some(site.camera.center);
            }
            land.then(|| pose.drag(site, from, to))
        });
        match held.flatten() {
            Some(center) => self.eye.center = center,
            None => self.move_land(a, by.map(|v| if land { -v } else { v * times })),
        }
    }

    /// The pointer has gone on so far while it turns the view.
    pub(crate) fn turn(&mut self, a: Around, [right, down]: [f32; 2]) {
        self.posed(a, |pose, _| pose.look(right * TURN[0], -down * TURN[1]));
    }

    /// Back to how the flat picture shows it.
    pub(crate) fn straighten(&mut self, a: Around) {
        self.posed(a, |pose, site| pose.straight(site));
    }

    /// On their feet or from above: only in 3D.
    pub(crate) fn stand(&mut self, a: Around) {
        if let Some(center) = self.posed(a, |pose, site| pose.stand(site)) {
            self.eye.center = center;
        }
    }

    /// Turns the view by two fingers or a wheel: keys and sticks do it in [`Self::swing`].
    pub(crate) fn turn_step(&mut self, a: Around, input: Input) {
        let amount = input.amount.abs();
        let there = self.local();
        let center = self.posed(a, |pose, site| {
            match input.action {
                Do::TurnLeft => return pose.turn_at(site, -touch::TURN * amount, there),
                Do::TurnRight => return pose.turn_at(site, touch::TURN * amount, there),
                Do::TiltUp => pose.look(0.0, touch::TILT * amount),
                Do::TiltDown => pose.look(0.0, -touch::TILT * amount),
                _ => {}
            }
            site.camera.center
        });
        self.eye.center = center.unwrap_or(self.eye.center);
    }

    /// With every picture: what goes on by itself, and held keys and sticks that turn the view.
    pub(crate) fn swing(&mut self, a: Around, turn: (f32, f32), dt: f32) {
        let center = self.posed(a, |pose, site| {
            pose.tick(dt);
            pose.settle(site, dt);
            if turn != (0.0, 0.0) {
                pose.look(turn.0 * TURNS[0] * dt, turn.1 * TURNS[1] * dt);
            }
            pose.follow(site)
        });
        self.eye.center = center.unwrap_or(self.eye.center);
    }

    /// Held keys and sticks move it: `to` is at most 1 in each direction, `way` so many pixels.
    pub(crate) fn steer(&mut self, a: Around, to: [f32; 2], way: f32, dt: f32) {
        match self.posed(a, |pose, site| pose.steer(site, to, way, dt)) {
            Some(center) => self.eye.center = center,
            None => self.eye.scroll(a.land, self.near, to.map(|v| v * way)),
        }
    }

    /// Shows the land in another size, `by` so much larger than now; `at` (pixels from the middle of the
    /// view) stays where it is.
    pub(crate) fn zoom_land(&mut self, a: Around, zoom: f32, by: f32, at: [f32; 2]) {
        let (near, size) = (self.near, self.area.size());
        let there = [at[0] + size.0 as f32 / 2.0, at[1] + size.1 as f32 / 2.0];
        let solid = self.posed(a, |pose, site| {
            // (whoever walks rises instead)
            let zoom = if pose.walks() { site.camera.zoom * by } else { zoom * near };
            pose.zoom(site, zoom, there)
        });
        match solid {
            Some(camera) => (self.eye.center, self.eye.zoom) = (camera.center, camera.zoom / near),
            None => self.eye.zoom_to(a.land, near, zoom, at),
        }
    }

    /// Something for the others at the place below the pointer.
    pub(crate) fn signal_here(&mut self, a: Around, what: Do) {
        if let Some(at) = self.node(a) {
            self.out.push(Out::Signal { seat: self.number, what, at: (at.x, at.y) });
        }
    }
}
