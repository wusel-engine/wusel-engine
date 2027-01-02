// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match in 3D: instead of the ground and what stands on it in the flat picture
//! ([`wusel_view_s3`]) one of [`wusel_view_3d`]. Names, windows and orders stay those of the table, and marks
//! are the same pictures, pinned to the land ([`marks`]).
//!
//! Nothing of it is there before somebody wants it ([`crate::Options::solid`]) and the client has said
//! who finds the models ([`crate::Table::set_solid`]). Then a thread gets everything ready for one
//! pair of eyes after the other, and the flat picture stays until it is.

mod ground;
pub(crate) mod marks;
mod tell;

use crate::shared::Shared;
pub(crate) use ground::Ground;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
pub(crate) use tell::{Scenery, Scope};
use wusel_gpu::Gpu;
use wusel_gpu3d::{Next, Renderer};
use wusel_s3::state::State;
use wusel_view_3d::detail::{self, Level, Made, Refused, allowed};
pub use wusel_view_3d::detail::Detail;
pub(crate) use wusel_view_3d::detail::GOAL;
use wusel_view_3d::fourth::{Choice, Fourth};
use wusel_view_3d::view::{Played, Sources};

/// A match as it is on the card.
pub type Show = Played<Fourth>;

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
    coming: Option<(usize, Receiver<anyhow::Result<Made<(Show, Ground)>>>)>,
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

    /// Another match begins, and its eyes see nothing yet.
    pub fn forget(&mut self) {
        self.coming = None;
    }

    /// Before the next picture; what is shown stays until the other one is ready.
    pub fn set_detail(&mut self, detail: Detail) {
        self.level.set(detail);
    }

    /// What the card has turned out to have time for, if it had to be found out.
    pub fn found(&self, shared: &Shared) -> Option<usize> {
        self.level.found(shared.viewers.iter().filter_map(|v| Some(&v.solid.as_ref()?.played.show.renderer)))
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
    pub fn go_on(&mut self, gpu: &Gpu, shared: &mut Shared, state: &State, used: &[usize], wait: bool) {
        loop {
            if self.coming.is_none() {
                self.begin(gpu, shared, state, used, wait);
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
                Ok(Made::New((played, ground))) => shared.viewers[viewer].solid = Some(Scenery::new(played, ground)),
                Ok(Made::Next(next)) => {
                    if let Some(scenery) = &mut shared.viewers[viewer].solid {
                        scenery.played.show.follow(gpu, *next);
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

    fn begin(&mut self, gpu: &Gpu, shared: &mut Shared, state: &State, used: &[usize], wait: bool) {
        let wanted = self.failed.is_none() && shared.wants_solid();
        let Some(find) = self.find.clone().filter(|_| wanted) else { return };
        // (as soon as everybody has theirs)
        if used.iter().all(|&i| shared.viewers[i].solid.is_some()) {
            self.level.look(gpu, used.iter().filter_map(|&i| Some(&shared.viewers[i].solid.as_ref()?.played.show.renderer)));
        }
        let care = self.level.care(gpu);
        let suits = |solid: &Option<Scenery>| solid.as_ref().is_some_and(|s| !s.played.lacks() && s.played.show.renderer.care == care);
        let Some(&viewer) = used.iter().find(|&&i| !suits(&shared.viewers[i].solid)) else { return };
        // (as large as what it follows)
        let shown = shared.viewers[viewer].solid.as_ref().map(|s| &s.played);
        let before = shown.map(|p| p.show.renderer.pace.part());
        let stays = shown.is_some_and(|p| !p.lacks() && p.show.renderer.covers(&care));
        let scene = &shared.viewers[viewer].eyes.scene;
        let land = (!stays).then(|| (Ground::new(state, scene), tell::players(scene)));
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
                let Some((ground, players)) = &land else {
                    let mut next = Next::new(&gpu, format, care);
                    pace(&mut next.renderer);
                    return Ok(Made::Next(Box::new(next)));
                };
                let mut renderer = Renderer::with(&gpu, format, care);
                pace(&mut renderer);
                let told = tell::nothing(ground, players);
                let choice = Choice { apart: true, ..Choice::default() };
                let played = Show::third(&gpu, renderer, &*find()?, &told, &choice)?;
                Ok(Made::New((played, ground.clone())))
            };
            _ = send.send(allowed(&gpu, new));
        };
        match std::thread::Builder::new().name("3d".into()).spawn(make) {
            Ok(_) => self.coming = Some((viewer, coming)),
            Err(error) => self.failed = Some(error.to_string()),
        }
    }
}
