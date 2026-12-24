// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page `setup` asks for: the work runs beside the pages, then the installed program
//! takes over (`setup.rs`).

use super::{Act, Home, folders::Wanted};
use crate::setup;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use wusel_menu::{Question, SetupStep};
use wusel_setup::{Trouble, Wish};

/// The question that says that the program is gone.
pub(super) const GONE: &str = "setup-gone";

/// The work that is being done.
pub(super) struct Work {
    /// Hundredths.
    done: Arc<AtomicU32>,
    /// The program that was installed; `None`: it was removed.
    end: Receiver<Result<Option<PathBuf>, Trouble>>,
}

impl Home {
    pub(super) fn setup_step(&mut self, step: SetupStep) {
        let Some(s) = self.menu.world.installing.as_mut().filter(|_| self.working.is_none()) else { return };
        s.failed = None;
        match step {
            SetupStep::Choose { portable } => self.acts.push(Act::Choose(Wanted::Place { portable })),
            SetupStep::Start => self.leave_setup(None),
            SetupStep::Install { portable } => {
                let folder = PathBuf::from(if portable { &s.portable } else { &s.folder });
                let wish = Wish { folder, portable, in_menu: s.in_menu == Some(true), on_desktop: s.on_desktop == Some(true) };
                self.install_with(move |tell| setup::install(&wish, tell).map(Some));
            }
            SetupStep::Remove { all } => self.install_with(move |_| setup::remove(all).map(|()| None)),
        }
    }

    fn install_with(&mut self, job: impl FnOnce(&dyn Fn(f32)) -> Result<Option<PathBuf>, Trouble> + Send + 'static) {
        let (tx, end) = channel();
        let done = Arc::new(AtomicU32::new(0));
        self.working = Some(Work { done: done.clone(), end });
        self.menu.world.installing.iter_mut().for_each(|s| s.part = Some(0.0));
        self.menu.refresh(&mut self.ui);
        std::thread::spawn(move || {
            _ = tx.send(job(&|part| done.store((part * 100.0) as u32, Ordering::Relaxed)));
        });
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_setup(&mut self) -> bool {
        let Some(w) = &self.working else { return false };
        let part = Some(w.done.load(Ordering::Relaxed) as f32 / 100.0);
        let result = w.end.try_recv();
        let Some(s) = self.menu.world.installing.as_mut() else { return false };
        let Ok(result) = result else { return std::mem::replace(&mut s.part, part) != part };
        s.part = None;
        self.working = None;
        match result {
            Ok(Some(program)) => self.leave_setup(Some(&program)),
            Ok(None) => {
                let q = Question { id: GONE.into(), title: tr!("setup-gone"), text: tr!("setup-gone-text"), answers: vec![tr!("page-ok")], input: None };
                self.menu.ask(&mut self.ui, q);
            }
            Err(e) => {
                log::warn!("setup: {e}");
                s.failed = Some(setup::words(&e));
            }
        }
        true
    }

    fn leave_setup(&mut self, program: Option<&Path>) {
        match setup::start(program) {
            Ok(()) => self.acts.push(Act::Quit),
            Err(e) => {
                log::warn!("starting it: {e}");
                self.menu.world.installing.iter_mut().for_each(|s| s.failed = Some(e.to_string()));
                self.menu.refresh(&mut self.ui);
            }
        }
    }

    /// The folder somebody has chosen for the program.
    pub(super) fn setup_folder(&mut self, folder: &Path, portable: bool) {
        let folder = wusel_setup::in_folder(folder).display().to_string();
        if let Some(s) = &mut self.menu.world.installing {
            *(if portable { &mut s.portable } else { &mut s.folder }) = folder;
        }
        self.menu.refresh(&mut self.ui);
    }
}
