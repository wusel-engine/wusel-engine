// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page `edition` asks for: everything in one folder or file, and back (`edition.rs`).
//! The work runs beside the pages, during a match too.

use super::{Act, Home, folders, folders::Wanted};
use crate::edition::{Goods, is_taken, settled_folder, zip_in};
use crate::{platform, setup};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use wusel_files::carry::{self, Watch};
use wusel_formats::home;
use wusel_menu::EditionStep;
use wusel_menu::world::{Edition, EditionPart};
use wusel_setup::Trouble;

/// The work that is being done.
pub(super) struct Work {
    rows: Receiver<Vec<(&'static str, u64)>>,
    /// Where it is now; `None`: somebody only looked.
    end: Receiver<Result<Option<PathBuf>, Trouble>>,
    watch: Arc<Watch>,
    bytes: u64,
}

/// What the page begins with. Not on a phone, not in a setup, and not where a launcher looks after
/// what is the player's.
pub(super) fn offered() -> Option<Edition> {
    let here = !folders::phone() && !setup::wanted() && platform::get().can_keep_beside();
    here.then(Edition::default)
}

fn back() -> Option<String> {
    let can = home::is_portable() && cfg!(any(windows, target_os = "linux"));
    can.then(|| settled_folder().display().to_string())
}

impl Home {
    pub(super) fn edition_step(&mut self, step: EditionStep) {
        if let Some(w) = &self.wrapping {
            // (stopped by somebody, not by the page that is opened again)
            return w.watch.stop.store(step == EditionStep::Stop || w.watch.stop.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        let Some(e) = self.menu.world.edition.as_mut() else { return };
        (e.failed, e.done) = (None, None);
        let folder = PathBuf::from(&e.folder);
        let wanted: Vec<String> = e.rows.iter().filter(|r| r.on).map(|r| r.tag.clone()).collect();
        let bytes = e.bytes();
        match step {
            EditionStep::Stop => {}
            EditionStep::Choose => self.acts.push(Act::Choose(Wanted::Edition)),
            EditionStep::Look => {
                (e.looking, e.back) = (e.rows.is_empty(), back());
                self.wrap(0, |_, _| Ok(None));
            }
            EditionStep::Make { zip } => {
                let to = if zip { zip_in(&folder) } else { wusel_setup::in_folder(&folder) };
                if is_taken(if zip { &folder } else { &to }) {
                    e.failed = Some(tr!("edition-taken", folder = to.display().to_string().as_str()));
                    return self.menu.refresh(&mut self.ui);
                }
                e.part = Some(0.0);
                self.wrap(bytes, move |goods, watch| {
                    if zip { goods.pack(&wanted, &to, watch)? } else { goods.make(&wanted, &to, watch)? }
                    Ok(Some(to))
                });
            }
            EditionStep::Settle => {
                e.part = Some(0.0);
                self.wrap(bytes, move |goods, watch| goods.settle(&wanted, watch).map(Some));
            }
        }
    }

    fn wrap(&mut self, bytes: u64, job: impl FnOnce(&Goods, &Watch) -> Result<Option<PathBuf>, Trouble> + Send + 'static) {
        let ((tell, rows), (tell_end, end)) = (channel(), channel());
        let watch = Arc::new(Watch::default());
        self.wrapping = Some(Work { rows, end, watch: watch.clone(), bytes: bytes.max(1) });
        self.menu.refresh(&mut self.ui);
        std::thread::spawn(move || {
            let goods = Goods::look();
            _ = tell.send(goods.rows());
            _ = tell_end.send(job(&goods, &watch));
        });
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_edition(&mut self) -> bool {
        let Some(w) = &self.wrapping else { return false };
        let Some(e) = self.menu.world.edition.as_mut() else { return false };
        let mut changed = false;
        if let Ok(rows) = w.rows.try_recv() {
            // (what somebody has switched off stays so)
            let on = |tag: &str| e.rows.iter().find(|r| r.tag == tag).is_none_or(|r| r.on);
            e.rows = rows.into_iter().map(|(tag, bytes)| EditionPart { tag: tag.into(), bytes, on: on(tag) }).collect();
            (e.looking, changed) = (false, true);
        }
        let Ok(end) = w.end.try_recv() else {
            let part = (w.watch.done.load(Ordering::Relaxed) as f64 / w.bytes as f64).min(1.0) as f32;
            let part = e.part.map(|_| (part * 100.0).round() / 100.0);
            return std::mem::replace(&mut e.part, part) != part || changed;
        };
        self.wrapping = None;
        e.part = None;
        match end {
            Ok(place) => {
                place.iter().for_each(|p| log::info!("one's own edition: {}", p.display()));
                e.done = place;
            }
            Err(Trouble::Other(why)) if why.kind() == ErrorKind::Interrupted => {}
            Err(why) => {
                log::warn!("one's own edition: {why}");
                // (a stick as they are sold knows no larger files)
                let large = matches!(&why, Trouble::Other(e) if e.kind() == ErrorKind::FileTooLarge);
                e.failed = Some(if large { tr!("edition-large") } else { setup::words(&why) });
            }
        }
        e.free = free(&e.folder);
        true
    }

    /// Somebody has chosen where it goes.
    pub(super) fn edition_folder(&mut self, folder: &Path) {
        if let Some(e) = self.menu.world.edition.as_mut().filter(|e| e.part.is_none()) {
            e.folder = folder.display().to_string();
            (e.free, e.done, e.failed) = (free(&e.folder), None, None);
        }
        self.menu.refresh(&mut self.ui);
    }
}

fn free(folder: &str) -> Option<u64> {
    (!folder.is_empty()).then(|| carry::room(Path::new(folder)))?
}
