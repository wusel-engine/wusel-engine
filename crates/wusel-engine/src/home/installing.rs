// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page `setup` asks for: the work runs beside the pages, and when the player has seen
//! that it is done, the installed program takes over (`setup.rs`).

use super::{Act, Home, along, folders::Wanted};
use crate::setup;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use wusel_menu::{SetupStep, world::Settled};
use wusel_setup::{Trouble, Wish};

/// Seconds it takes at least: a page that only flashes by leaves people wondering what it did.
const LEAST: f32 = 2.6;

/// The work that is being done.
pub(super) struct Work {
    since: Instant,
    /// Hundredths.
    done: Arc<AtomicU32>,
    end: Receiver<Result<Done, Trouble>>,
    /// It has come, but the page is not through yet.
    result: Option<Result<Done, Trouble>>,
    /// The games that come along.
    carried: along::Carried,
}

/// What has come of it.
enum Done {
    /// This program was installed, in this version.
    There(PathBuf, String, along::Came),
    Gone,
    /// It is to be started without being installed; `None`: the one that runs now.
    Try(Option<PathBuf>),
}

impl Work {
    /// How much of it the page shows.
    fn part(&self) -> f32 {
        (self.done.load(Ordering::Relaxed) as f32 / 100.0).min(self.since.elapsed().as_secs_f32() / LEAST).min(1.0)
    }
}

impl Home {
    pub(super) fn setup_step(&mut self, step: SetupStep) {
        if let (SetupStep::Skip, Some(w)) = (&step, &self.working) {
            return w.carried.watch.stop.store(true, Ordering::Relaxed);
        }
        let Some(s) = self.menu.world.installing.as_mut().filter(|_| self.working.is_none()) else { return };
        s.failed = None;
        match step {
            SetupStep::Skip => {}
            SetupStep::Choose { portable } => self.acts.push(Act::Choose(Wanted::Place { portable })),
            // (a file that has been lying around for months tries nothing new)
            SetupStep::Start if s.takes().is_some() => self.install_with(Default::default(), |tell| {
                let program = setup::newer().and_then(|n| setup::load_to_try(&n, tell).inspect_err(|e| log::warn!("{e:#}")).ok());
                Ok(Done::Try(program))
            }),
            SetupStep::Start => self.leave_setup(None, true),
            SetupStep::Open => {
                let program = wusel_setup::installed().map(|i| i.program());
                self.leave_setup(program.as_deref(), program.is_none());
            }
            SetupStep::Install { portable } => {
                let folder = PathBuf::from(if portable { &s.portable } else { &s.folder });
                let wish = Wish { folder, portable, in_menu: s.in_menu == Some(true), on_desktop: s.on_desktop == Some(true) };
                let (own, afresh) = (s.keeps_own, s.afresh && s.older(portable).is_some());
                let hands = along::Hands::new(setup::data_of(&wish), afresh);
                self.hands = Some(hands.clone());
                let carried = along::Carried { tags: s.games.wanted().map(|r| r.tag.clone()).collect(), ..Default::default() };
                self.install_with(carried.clone(), move |tell| {
                    if afresh {
                        along::free(&hands.data)?;
                    }
                    let newer = if own { None } else { setup::newer() };
                    let (program, version) = setup::install(&wish, newer.as_deref(), tell)?;
                    Ok(Done::There(program, version, along::bring(&wish, !afresh, &carried, &hands)?))
                });
            }
            SetupStep::Remove { all } => self.install_with(Default::default(), move |tell| {
                // (nobody can say how far that is)
                tell(1.0);
                setup::remove(all).map(|()| Done::Gone)
            }),
            SetupStep::Play => {
                let program = self.installed.clone();
                self.hand_on();
                self.leave_setup(program.as_deref(), false);
            }
            SetupStep::Close => {
                self.hand_on();
                self.acts.push(Act::Quit);
            }
        }
    }

    fn install_with(&mut self, carried: along::Carried, job: impl FnOnce(&dyn Fn(f32)) -> Result<Done, Trouble> + Send + 'static) {
        let (tx, end) = channel();
        let done = Arc::new(AtomicU32::new(0));
        self.working = Some(Work { since: Instant::now(), done: done.clone(), end, result: None, carried });
        self.menu.world.installing.iter_mut().for_each(|s| s.part = Some(0.0));
        self.menu.refresh(&mut self.ui);
        std::thread::spawn(move || {
            _ = tx.send(job(&|part| done.store((part * 100.0) as u32, Ordering::Relaxed)));
        });
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_setup(&mut self) -> bool {
        let found = self.along.as_ref().and_then(|a| a.try_iter().last());
        let found = found.zip(self.menu.world.installing.as_mut()).map(|(f, s)| f.show(s)).is_some();
        let Some(w) = &mut self.working else {
            // (the answer about the newest version comes while people read)
            let Some(s) = self.menu.world.installing.as_mut().filter(|s| s.newest.is_none() && s.done.is_none()) else { return found };
            s.newest = setup::newest();
            return found || s.newest.is_some();
        };
        w.result = w.result.take().or_else(|| w.end.try_recv().ok());
        let (part, carrying) = (Some(w.part()), w.carried.now());
        // (what has gone wrong is said at once)
        let through = matches!(w.result, Some(Err(_))) || w.since.elapsed().as_secs_f32() >= LEAST;
        let result = w.result.take_if(|_| through);
        let Some(s) = self.menu.world.installing.as_mut() else { return false };
        let Some(result) = result else {
            return found | (std::mem::replace(&mut s.part, part) != part) | (std::mem::replace(&mut s.games.now, carrying.clone()) != carrying);
        };
        (s.part, s.games.now) = (None, None);
        self.working = None;
        match result {
            Ok(Done::There(program, version, came)) => {
                s.games.rows.iter_mut().for_each(|r| r.done = came.games.contains(&r.tag));
                (s.aside, s.games.failed) = (came.aside, came.failed);
                (s.done, s.got) = (Some(Settled::There), Some(version).filter(|v| s.takes().is_some_and(|new| new != v)));
                self.installed = Some(program);
            }
            Ok(Done::Gone) => (s.done, self.installed) = (Some(Settled::Gone), None),
            Ok(Done::Try(program)) => self.leave_setup(program.as_deref(), true),
            Err(e) => {
                log::warn!("setup: {e}");
                s.failed = Some(setup::words(&e));
            }
        }
        true
    }

    /// The games that somebody has shown on the last page.
    fn hand_on(&self) {
        if let Some(hands) = &self.hands {
            hands.on();
        }
    }

    fn leave_setup(&mut self, program: Option<&Path>, tried: bool) {
        match setup::start(program, tried) {
            Ok(()) => self.acts.push(Act::Quit),
            Err(e) => {
                log::warn!("starting it: {e}");
                self.menu.world.installing.iter_mut().for_each(|s| s.failed = Some(e.to_string()));
                self.menu.refresh(&mut self.ui);
            }
        }
    }

    /// What could come along, beside the pages: at the start, and when a folder is another one.
    pub(super) fn look_along(&mut self) {
        let Some(s) = self.menu.world.installing.as_mut().filter(|s| s.part.is_none() && s.done.is_none() && !s.removing) else { return };
        s.games.looking = true;
        let folders = [&s.folder, &s.portable].map(PathBuf::from);
        let (tell, found) = channel();
        self.along = Some(found);
        std::thread::spawn(move || along::look(folders, &tell));
    }

    /// The folder somebody has chosen for the program.
    pub(super) fn setup_folder(&mut self, folder: &Path, portable: bool) {
        let folder = wusel_setup::in_folder(folder).display().to_string();
        if let Some(s) = &mut self.menu.world.installing {
            *(if portable { &mut s.portable } else { &mut s.folder }) = folder;
        }
        self.look_along();
        self.menu.refresh(&mut self.ui);
    }
}
