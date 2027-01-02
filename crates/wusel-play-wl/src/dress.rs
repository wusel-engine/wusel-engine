// SPDX-License-Identifier: GPL-3.0-or-later

//! The same match with the pictures of other games. Settlers II's view draws it then
//! ([`wusel_view_wl::second`]); on Widelands' own ground if that is wanted.
//!
//! Nothing of it is there until somebody wants it. Files are opened in a thread, pictures are
//! made ready behind those that are shown, and all views change with the same picture.

use crate::options::Options;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::Files;
use wusel_gpu::fine::Maker;
use wusel_gpu::{Camera, Gpu};
use wusel_looks::wardrobe::{Choice, Fetched, Folders, Own, Wardrobe};
use wusel_view_s2::look::{Folk, Looks};
use wusel_view_s2::view::View;
use wusel_view_wl::Eyes;
use wusel_view_wl::pictures::Index;
use wusel_view_wl::second::stage::FIRST_TRIBE;
use wusel_view_wl::second::{MapLook, OwnLook, Stage, Tables};
use wusel_wl::State;

/// The number of Widelands' own look among those of a match.
const OWN: usize = 0;

/// What one player sees, in other pictures.
pub(crate) struct Dressed {
    stage: Stage,
    view: View,
}

impl Dressed {
    /// The land is not that of Widelands.
    pub fn has_ground(&self) -> bool {
        self.view.ground_of() != OWN
    }

    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), state: &State, eyes: &Eyes, camera: &Camera, ahead: u32) {
        let scene = self.stage.scene(state, eyes, camera, size, ahead);
        self.view.prepare(gpu, size, scene, camera);
    }

    /// While Widelands' own view shows the same.
    pub fn prepare_behind(&mut self, gpu: &Gpu, size: (u32, u32), state: &State, eyes: &Eyes, camera: &Camera, ahead: u32) {
        let scene = self.stage.scene(state, eyes, camera, size, ahead);
        self.view.prepare_behind(gpu, size, scene, camera);
    }

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        self.view.is_loading()
    }

    /// With [`Self::has_ground`] all of the picture, otherwise what stands on the land.
    pub fn paint(&self, pass: &mut wgpu::RenderPass) {
        match self.has_ground() {
            true => self.view.paint(pass),
            false => self.view.paint_things(pass),
        }
    }

    /// The player's eyes look at something new, such as a planned road.
    pub fn look(&mut self, state: &State, eyes: &Eyes) {
        self.stage.look(state, eyes);
    }

    /// The colour of each terrain on the small map; `None`: Widelands' own.
    pub fn colors(&self) -> Option<Vec<[u8; 3]>> {
        self.has_ground().then(|| self.stage.colors(self.view.ground()))
    }
}

/// What is to be shown next, and is being made ready.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    /// It stays as it is.
    Same,
    /// Widelands' own view.
    Plain,
    Other,
}

/// The looks of a match, for all its viewers.
pub(crate) struct Closet {
    wardrobe: Wardrobe,
    tables: Arc<Tables>,
    own: Arc<OwnLook>,
    landscape: Landscape,
    format: wgpu::TextureFormat,
    /// `None`: Widelands as it is, in its own view.
    worn: Option<Looks>,
    /// How often that has changed.
    changes: u32,
    coming: Option<Receiver<Fetched>>,
    next: Next,
    /// Views of players who are no longer seen.
    spare: Vec<View>,
    smooth: bool,
    soft_fog: bool,
    /// Finer pictures for the looks of all views.
    finer: Option<Maker>,
}

impl Closet {
    pub fn new(format: wgpu::TextureFormat, files: Arc<Files>, index: Arc<Index>, folders: Folders, map: Option<MapLook>, state: &State) -> Self {
        let mut tables = Tables::new(&state.data);
        if let Some(map) = map.filter(|m| m.triangles.len() == state.ground.size.count()) {
            tables = tables.on_map(map, &state.data);
        }
        let tables = Arc::new(tables);
        let landscape = tables.landscape(state);
        let own = Arc::new(OwnLook::new(files, index));
        // (player 1 is the first one)
        let people = state.players.iter().skip(1).filter_map(|p| {
            let nation = tables.nations().get(usize::from(p.tribe))?;
            Some((Folk(FIRST_TRIBE + p.tribe as u8), *nation))
        });
        let wardrobe = Wardrobe::new(folders, landscape, people.collect(), Own::Widelands(own.clone()));
        Self {
            wardrobe,
            tables,
            own,
            landscape,
            format,
            worn: None,
            changes: 0,
            coming: None,
            next: Next::Same,
            spare: Vec::new(),
            smooth: true,
            soft_fog: true,
            finer: None,
        }
    }

    /// See [`crate::Table::set_finer`].
    pub fn set_finer(&mut self, maker: Option<Maker>, all: &mut [&mut Dressed]) {
        let views = all.iter_mut().map(|d| &mut d.view).chain(&mut self.spare);
        views.for_each(|v| v.set_finer(maker.clone()));
        self.finer = maker;
    }

    /// Whose pictures the options want.
    fn choice(state: &State, options: &Options) -> Choice {
        let folk = |tribe: &str| {
            let n = state.data.tribes.iter().position(|t| t.name == tribe)?;
            Some(Folk(FIRST_TRIBE + n as u8))
        };
        let guises = options.guises.iter().filter_map(|(tribe, guise)| Some((folk(tribe)?, *guise)));
        Choice { styles: options.styles, guises: guises.collect() }
    }

    /// `None`: nothing but Widelands' own pictures.
    fn wanted(&self, choice: &Choice) -> Option<Looks> {
        let looks = self.wardrobe.looks(choice);
        (!looks.is_like(&self.wardrobe.looks(&Choice::default()))).then_some(looks)
    }

    /// For a match that begins: at once.
    pub fn open(&mut self, state: &State, options: &Options) {
        (self.smooth, self.soft_fog) = (options.smooth, options.soft_fog);
        let choice = Self::choice(state, options);
        self.wardrobe.open(&choice);
        self.worn = self.wanted(&choice);
    }

    pub fn is_plain(&self) -> bool {
        self.worn.is_none()
    }

    /// Something else than Widelands' own view is asked for, now or soon.
    pub fn is_needed(&self) -> bool {
        self.worn.is_some() || self.next == Next::Other
    }

    /// Widelands' own pictures shall come next.
    pub fn becomes_plain(&self) -> bool {
        self.next == Next::Plain
    }

    pub fn is_changing(&self) -> bool {
        self.coming.is_some() || self.next != Next::Same
    }

    /// The other pictures for somebody's eyes.
    pub fn dress(&mut self, gpu: &Gpu, state: &State, eyes: &Eyes) -> anyhow::Result<Dressed> {
        let looks = self.now();
        let mut view = match self.spare.pop() {
            Some(mut view) => {
                view.change_looks(gpu, looks)?;
                view
            }
            None => View::new(gpu, self.format, looks)?,
        };
        view.set_finer(self.finer.clone());
        (view.smooth, view.soft_fog) = (self.smooth, self.soft_fog);
        let stage = Stage::new(state, eyes, self.own.clone(), self.tables.clone(), self.landscape);
        Ok(Dressed { stage, view })
    }

    /// What is told to the picture in 3D for somebody's eyes ([`crate::solid`]).
    pub fn solid_stage(&self, state: &State, eyes: &Eyes) -> Stage {
        Stage::solid(state, eyes, self.own.clone(), self.tables.clone(), self.landscape)
    }

    /// A view for the marks that lie over that picture.
    pub fn marks_view(&self, gpu: &Gpu) -> anyhow::Result<View> {
        View::new(gpu, self.format, self.now())
    }

    /// They look like those of the flat picture again, see [`Self::worn_since`].
    pub fn wear_marks(&self, gpu: &Gpu, view: &mut View) -> anyhow::Result<()> {
        view.change_looks(gpu, self.now())
    }

    /// Another number whenever other pictures are shown.
    pub fn worn_since(&self) -> u32 {
        self.changes
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    fn now(&self) -> Looks {
        self.worn.clone().unwrap_or_else(|| self.wardrobe.looks(&Choice::default()))
    }

    /// The same eyes in another state.
    pub fn reset(&self, dressed: &mut Dressed, state: &State, eyes: &Eyes) {
        dressed.stage = Stage::new(state, eyes, self.own.clone(), self.tables.clone(), self.landscape);
    }

    pub fn put_back(&mut self, dressed: Dressed) {
        let mut view = dressed.view;
        view.stop_rehearsal();
        self.spare.push(view);
    }

    /// Other options. The pictures stay until those for the next picture are ready, or
    /// [`Self::finish`].
    pub fn change(&mut self, gpu: &Gpu, state: &State, options: &Options, all: &mut [&mut Dressed]) {
        (self.smooth, self.soft_fog) = (options.smooth, options.soft_fog);
        for d in all.iter_mut() {
            (d.view.smooth, d.view.soft_fog) = (self.smooth, self.soft_fog);
        }
        let choice = Self::choice(state, options);
        self.fetch(&choice);
        self.rehearse(gpu, &choice, all);
    }

    /// Looks that nobody has seen in this match, in a thread.
    fn fetch(&mut self, choice: &Choice) {
        // (one after the other: what is missing then is asked for again)
        let Some(fetch) = self.wardrobe.fetch(choice).filter(|_| self.coming.is_none()) else { return };
        let (send, coming) = channel();
        // (nobody waits any more if the match is over)
        let open = move || _ = send.send(fetch());
        match std::thread::Builder::new().name("looks".into()).spawn(open) {
            Ok(_) => self.coming = Some(coming),
            Err(error) => log::warn!("no other graphics: {error}"),
        }
    }

    /// What a thread has opened since the last picture. True: [`Self::rehearse`] has begun anew.
    pub fn take(&mut self, gpu: &Gpu, state: &State, options: &Options, all: &mut [&mut Dressed], wait: bool) {
        while let Some(coming) = &self.coming {
            let fetched = match coming.try_recv() {
                Err(TryRecvError::Empty) if wait => coming.recv().ok(),
                Err(TryRecvError::Empty) => return,
                other => other.ok(),
            };
            self.coming = None;
            let choice = Self::choice(state, options);
            if let Some(fetched) = fetched {
                self.wardrobe.add(fetched);
                self.fetch(&choice);
            }
            self.rehearse(gpu, &choice, all);
        }
    }

    /// Makes the other pictures ready behind those that are shown.
    fn rehearse(&mut self, gpu: &Gpu, choice: &Choice, all: &mut [&mut Dressed]) {
        let wanted = self.wanted(choice);
        self.next = match (&self.worn, &wanted) {
            // (until its files are there everything stays as it is)
            _ if self.coming.is_some() => Next::Same,
            (None, None) => Next::Same,
            (Some(worn), Some(wanted)) if worn.is_like(wanted) => Next::Same,
            (_, None) => Next::Plain,
            _ => Next::Other,
        };
        for d in all {
            match (&wanted, self.next) {
                (Some(looks), Next::Other) => d.view.rehearse(gpu, looks.clone()),
                _ => d.view.stop_rehearsal(),
            }
        }
    }

    /// Somebody's view was made since then.
    pub fn join(&self, gpu: &Gpu, state: &State, options: &Options, dressed: &mut Dressed) {
        if let (Next::Other, Some(looks)) = (self.next, self.wanted(&Self::choice(state, options))) {
            dressed.view.rehearse(gpu, looks);
        }
    }

    /// Once after every picture. True: the other pictures are shown from now on. `plain`:
    /// Widelands' own view has everything it needs.
    pub fn go_on(&mut self, gpu: &Gpu, state: &State, options: &Options, all: &mut [&mut Dressed], plain: bool) -> bool {
        let ready = match self.next {
            Next::Same => false,
            Next::Plain => plain,
            // (each of them counts its pictures)
            Next::Other => all.iter_mut().fold(true, |ready, d| d.view.is_rehearsed() && ready),
        };
        if ready {
            self.wear(gpu, state, options, all);
        }
        ready
    }

    fn wear(&mut self, gpu: &Gpu, state: &State, options: &Options, all: &mut [&mut Dressed]) {
        self.next = Next::Same;
        self.changes += 1;
        self.worn = self.wanted(&Self::choice(state, options));
        let Some(looks) = &self.worn else { return };
        for d in all {
            if let Err(error) = d.view.change_looks(gpu, looks.clone()) {
                log::warn!("other pictures: {error:#}");
            }
        }
    }

    /// Waits until the pictures of [`Self::change`] are there: for pictures and tests.
    pub fn finish(&mut self, gpu: &Gpu, state: &State, options: &Options, all: &mut [&mut Dressed]) {
        self.take(gpu, state, options, all, true);
        if self.next != Next::Same {
            self.wear(gpu, state, options, all);
        }
    }
}
