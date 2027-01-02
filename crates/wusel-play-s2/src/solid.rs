// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match in 3D: instead of the ground and what stands on it in the flat picture
//! ([`wusel_view_s2`]) one of [`wusel_view_3d`]. Marks, names, windows and orders stay those of the table.
//!
//! Nothing of it is there before somebody wants it ([`crate::Options::solid`]) and the client has said
//! who finds the models ([`crate::Table::set_solid`]). Then a thread gets everything ready for one
//! pair of eyes after the other, and the flat picture stays until it is.

use crate::doing::Now;
use crate::eyes;
use crate::seat::Place;
use crate::shared::Shared;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_gpu::{Camera, Gpu};
use wusel_gpu3d::{Next, Renderer};
use wusel_s2::State;
use wusel_s2::geometry::Pt;
use wusel_view_3d::detail::{self, Level, Made, Refused, allowed};
pub use wusel_view_3d::detail::Detail;
pub(crate) use wusel_view_3d::detail::GOAL;
use wusel_view_3d::pick::{Sight, Spot, Walls};
use wusel_view_3d::view::{Played, Sources};
use wusel_view_s2::look::MarkInfo;
use wusel_view_s2::scene::{Land, Mark, neighbour};
use wusel_view_s2::view::{self, Window};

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

/// Gets the picture in 3D ready for those who look at the land.
#[derive(Default)]
pub(crate) struct Builder {
    find: Option<Find>,
    /// For which eyes, and from where it comes.
    coming: Option<(usize, Receiver<anyhow::Result<Made<Played>>>)>,
    failed: Option<String>,
    level: Level,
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
    pub fn found(&self, shared: &Shared) -> Option<usize> {
        self.level.found(shared.viewers.iter().filter_map(|v| Some(&v.solid.as_ref()?.show.renderer)))
    }

    pub fn state(&self, shared: &Shared) -> Solid {
        match &self.failed {
            _ if !shared.wants_solid() || self.find.is_none() => Solid::Off,
            Some(why) => Solid::Failed(why.clone()),
            None if self.is_missing(shared) || shared.viewers.iter().all(|v| v.solid.is_none()) => Solid::Coming,
            None => Solid::On,
        }
    }

    /// Something is being made for eyes that see nothing yet: finer or coarser ones come unnoticed.
    fn is_missing(&self, shared: &Shared) -> bool {
        self.coming.as_ref().is_some_and(|(viewer, _)| shared.viewers[*viewer].solid.is_none())
    }

    /// Before every picture. `used`: whose eyes somebody looks through; `wait` until everything is there.
    pub fn go_on(&mut self, gpu: &Gpu, shared: &mut Shared, state: &State, now: Now, used: &[usize], wait: bool) {
        loop {
            if self.coming.is_none() {
                self.begin(gpu, shared, state, now, used, wait);
            }
            let Some((viewer, coming)) = &self.coming else { return };
            let made = match coming.try_recv() {
                Err(TryRecvError::Empty) if wait => coming.recv().ok(),
                Err(TryRecvError::Empty) => return,
                other => other.ok(),
            };
            let viewer = *viewer;
            self.coming = None;
            match made.unwrap_or_else(|| Err(anyhow::anyhow!("the thread has stopped"))) {
                Ok(Made::New(played)) => shared.viewers[viewer].solid = Some(played),
                Ok(Made::Next(next)) => {
                    if let Some(played) = &mut shared.viewers[viewer].solid {
                        played.show.follow(gpu, *next);
                    }
                }
                // (the one that was there takes room, too)
                Err(error) if error.is::<Refused>() && shared.viewers[viewer].solid.take().is_some() => {}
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

    fn begin(&mut self, gpu: &Gpu, shared: &mut Shared, state: &State, now: Now, used: &[usize], wait: bool) {
        let wanted = self.failed.is_none() && shared.wants_solid();
        let Some(find) = self.find.clone().filter(|_| wanted) else { return };
        // (as soon as everybody has theirs)
        if used.iter().all(|&i| shared.viewers[i].solid.is_some()) {
            self.level.look(gpu, used.iter().filter_map(|&i| Some(&shared.viewers[i].solid.as_ref()?.show.renderer)));
        }
        let care = self.level.care(gpu);
        let suits = |solid: &Option<Played>| solid.as_ref().is_some_and(|s| s.show.renderer.care == care);
        let Some(&viewer) = used.iter().find(|&&i| !suits(&shared.viewers[i].solid)) else { return };
        // (as large as what it follows)
        let shown = shared.viewers[viewer].solid.as_ref().map(|s| &s.show.renderer);
        let (before, stays) = (shown.map(|r| r.pace.part()), shown.is_some_and(|r| r.covers(&care)));
        let eyes = &mut shared.viewers[viewer].eyes;
        let scene = (!stays).then(|| {
            eyes.show(state, now, &all(&eyes.scene.land));
            eyes.scene.clone()
        });
        let (gpu, format) = (gpu.clone(), shared.format);
        let (send, coming) = channel();
        // (nobody waits any more if the match is over)
        let make = move || {
            let new = || {
                // (whoever waits takes single pictures: nobody hurries, and they shall always be the same)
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
            Ok(_) => self.coming = Some((viewer, coming)),
            Err(error) => self.failed = Some(error.to_string()),
        }
    }
}

/// Somebody may see with other eyes from now on than `before`: with a cheat they know the whole map, for example. What
/// they see it in is the same, so nobody waits for all of it once more, and it is on the card only once.
pub(crate) fn hand_on(shared: &mut Shared, before: &[usize], places: &[Place]) {
    for (&from, to) in before.iter().zip(places.iter().map(|place| place.viewer)) {
        let left = places.iter().all(|place| place.viewer != from);
        if left && shared.viewers[to].solid.is_none() {
            shared.viewers[to].solid = shared.viewers[from].solid.take();
            // (it is told everything: of what was to be seen before some may be unknown now)
            shared.viewers[to].eyes.forget();
        }
    }
}

/// The whole map, each node once.
pub(crate) fn all(land: &Land) -> Window {
    Window { x: 0, y: 0, columns: land.width.into(), rows: land.height.into() }
}

/// Fields ahead to which whoever walks is shown names, and marks of the building help: beyond that they
/// would lie on top of each other.
const NAMES: f32 = 12.0;
const HELP: f32 = 8.0;
/// Marks lie in front of the feet of whoever walks: they are smaller than from above, and at most so much
/// larger than in the interface.
const LESS: f32 = 0.35;
const MOST: f32 = 1.5;

/// What part of the land a seat sees, and where.
pub(crate) struct Seen<'a> {
    land: &'a Land,
    camera: Camera,
    size: [f32; 2],
    /// Everything of which single nodes matter.
    pub window: Window,
    sight: Option<Sight<'a>>,
    /// For whoever walks: what they do not see through, and how long a field is
    walls: Option<(Walls, f32)>,
    /// How large the interface is
    scale: f32,
}

/// A node somebody sees. In a flat picture one for each time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Here {
    pub node: (u16, u16),
    /// Beyond the edges, too: only for a flat picture.
    at: (i32, i32),
}

impl<'a> Seen<'a> {
    pub fn new(place: &Place, shared: &'a Shared) -> Seen<'a> {
        let (land, camera, size) = (place.land(shared), place.camera(), place.area.size());
        let sight = place.sight(shared);
        let window = sight.as_ref().map_or_else(|| view::window(land, &camera, size), Sight::near);
        let walls = sight.as_ref().filter(|_| place.walks(shared)).map(|sight| {
            let field = sight.field();
            (sight.walls(2.0 * NAMES * field), field)
        });
        Seen { land, camera, size: [size.0 as f32, size.1 as f32], window, sight, walls, scale: place.near as f32 }
    }

    /// The nodes that are in the view, and in a flat picture some around it.
    pub fn nodes(&self) -> impl Iterator<Item = Pt> {
        eyes::nodes(self.land, &self.window).filter(|p| self.sight.as_ref().is_none_or(|sight| sight.shows((p.x, p.y))))
    }

    /// In 3D the parts of the map where anything that moves could be seen.
    pub fn parts(&self) -> Vec<Window> {
        self.sight.as_ref().map_or(Vec::new(), Sight::parts)
    }

    /// Is there a house in front of it for whoever walks, or is it so many fields away from them?
    fn hidden(&self, spot: &Spot, own: (u16, u16), far: f32) -> bool {
        self.walls.as_ref().is_some_and(|(walls, field)| spot.ahead > far * field || walls.hide(spot, own))
    }

    pub fn all(&self) -> impl Iterator<Item = Here> + use<'a> {
        let (land, window) = (self.land, self.window);
        let solid = self.sight.is_some().then(|| eyes::nodes(land, &window));
        let flat = self.sight.is_none().then(|| {
            let rows = window.y..window.y + window.rows as i32;
            rows.flat_map(move |y| (window.x..window.x + window.columns as i32).map(move |x| (x, y)))
        });
        let solid = solid.into_iter().flatten().map(|p| Here { node: (p.x, p.y), at: (0, 0) });
        solid.chain(flat.into_iter().flatten().map(|at| Here { node: land.wrap(at.0, at.1), at }))
    }

    /// Where that is in the view, and pixels there for one of the land.
    pub fn spots(&self, here: Here) -> impl Iterator<Item = ([f32; 2], f32)> {
        /// What is so much smaller than in the middle is too far away for words.
        const FAR: f32 = 0.35;
        let solid = self.sight.as_ref().map(|sight| sight.spots(here.node));
        let walks = self.walls.is_some();
        let near = solid.into_iter().flatten().filter(move |s| !s.hidden && (walks || s.zoom > self.camera.zoom * FAR));
        let near = near.filter(move |s| !self.hidden(s, here.node, NAMES));
        let flat = self.sight.is_none().then(|| {
            let at = self.land.place(here.at.0, here.at.1);
            ([0, 1].map(|i| (at[i] - self.camera.center[i]) * self.camera.zoom + self.size[i] / 2.0), self.camera.zoom)
        });
        near.map(|s| (s.at, s.zoom)).chain(flat)
    }

    /// The marks with their places in the view and their sizes, as [`Self::spots`]: only in 3D.
    pub fn marks(&self, marks: Vec<Mark>) -> Vec<(Mark, [f32; 2], f32)> {
        let Some(sight) = &self.sight else { return Vec::new() };
        let mut all = Vec::with_capacity(marks.len());
        for mark in marks {
            let far = if matches!(mark.what, MarkInfo::Site(_) | MarkInfo::Military) { HELP } else { 2.0 * NAMES };
            let mut put = |spot: Spot| {
                let hidden = spot.hidden || self.hidden(&spot, (mark.x, mark.y), far);
                let zoom = if self.walls.is_some() { (spot.zoom * LESS).min(MOST * self.scale) } else { spot.zoom };
                all.extend((!hidden).then_some((spot.ahead, (mark, spot.at, zoom))));
            };
            match mark.toward {
                Some(way) => {
                    let (x, y) = neighbour(mark.x.into(), mark.y.into(), way);
                    sight.halfway((mark.x, mark.y), self.land.wrap(x, y)).for_each(&mut put);
                }
                None => sight.spots((mark.x, mark.y)).for_each(&mut put),
            }
        }
        // (the nearest in front of all others, wherever one looks from)
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|(_, mark)| mark).collect()
    }

    /// Where a node is in the view or beside it, if there is such a place at all: in 3D it may be behind
    /// the camera. Of several places the one nearest to the middle.
    pub fn spot(&self, node: (u16, u16)) -> Option<[f32; 2]> {
        let Some(sight) = &self.sight else { return Some(self.screen(node)) };
        let far = |at: &[f32; 2]| (0..2).map(|i| (at[i] - self.size[i] / 2.0).powi(2)).sum::<f32>();
        sight.spots(node).map(|s| s.at).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The same; in 3D where the flat picture has it if there is none.
    pub fn screen(&self, node: (u16, u16)) -> [f32; 2] {
        if let Some(at) = self.sight.as_ref().and_then(|_| self.spot(node)) {
            return at;
        }
        let at = self.land.place(node.0.into(), node.1.into());
        let whole = self.land.size();
        [0, 1].map(|i| {
            let away = (at[i] - self.camera.center[i] + whole[i] / 2.0).rem_euclid(whole[i]) - whole[i] / 2.0;
            away * self.camera.zoom + self.size[i] / 2.0
        })
    }
}
