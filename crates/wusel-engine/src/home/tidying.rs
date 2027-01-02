// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages `places` and `cleanup` ask for: where everything of ours lies, and away with what
//! somebody has ticked. The work is `whereabouts.rs`'s, beside the pages; copies of games go as on
//! their own page (`own.rs`), and what the program reads right now goes at its next start.

use super::{Home, folders, own, sources};
use crate::whereabouts::Places;
use crate::{fresh, platform, settings, setup};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use wusel_formats::home;
use wusel_menu::{PlacesStep, world};
use wusel_setup::Trouble;

/// What is not complete yet, in the names of the rows.
const BEGUN: &str = "begun:";

/// What the work beside the pages has found.
pub(super) struct Work {
    news: Receiver<News>,
    /// The program starts again when it is done.
    caches: bool,
}

struct News {
    ours: Vec<world::Lies>,
    spare: Vec<world::Lies>,
    /// Bytes that are free again, and what went wrong.
    freed: u64,
    failed: Option<Trouble>,
}

/// Not on a phone, whose apps have one place for everything, nor while the program looks for its
/// own.
pub(super) fn offered() -> Option<world::Places> {
    let here = !folders::phone() && !setup::wanted();
    here.then(|| world::Places { downloads: sources::downloads().map(|_| false), ..world::Places::default() })
}

/// What whoever comes from an older build has not been told yet.
pub(super) fn one_now() -> Option<world::OneNow> {
    let p = platform::get();
    let one = p.one_now().filter(|_| settings::knows_two())?;
    let second = one.second.or_else(|| second().filter(|_| p.manages_updates()).map(|_| world::Second::Installed));
    Some(world::OneNow { second, ..one })
}

/// An installed program that is not this one.
fn second() -> Option<wusel_setup::Installed> {
    wusel_setup::installed().filter(|i| Some(&i.folder) != home::program_folder().as_ref() && i.program().is_file())
}

impl Home {
    /// `gone`: the second program may go. The page `cleanup` takes it away as if it were ticked there.
    pub(super) fn told_one(&mut self, gone: bool) {
        settings::set_told_one();
        let (Some(i), Some(p)) = (second().filter(|_| gone), self.menu.world.places.as_mut()) else { return };
        p.spare = vec![world::Lies { id: format!("installed:{}", i.folder.display()), folder: i.folder, on: true, ..world::Lies::default() }];
        self.places_step(PlacesStep::Take);
    }

    pub(super) fn places_step(&mut self, step: PlacesStep) {
        let free = self.tidying.is_none() && (step == PlacesStep::Look || self.owning.is_none());
        let Some(p) = self.menu.world.places.as_mut().filter(|_| free) else { return };
        let downloads = p.downloads == Some(true);
        let ticked: Vec<world::Lies> = p.ticked().into_iter().filter(|_| step == PlacesStep::Take).cloned().collect();
        (p.looking, p.busy) = (step == PlacesStep::Look, step == PlacesStep::Take);
        let of = |kind: &str| ticked.iter().filter(|l| l.id.starts_with(kind)).map(|l| l.folder.clone()).collect::<Vec<PathBuf>>();
        let (copies, caches) = (of("copy:"), !of("caches:").is_empty());
        let copied: u64 = ticked.iter().filter(|l| l.id.starts_with("copy:")).map(|l| l.bytes).sum();
        if !copies.is_empty() {
            self.drop_copies(copies.clone(), false);
        }
        let (tell, news) = channel();
        self.tidying = Some(Work { news, caches });
        std::thread::spawn(move || {
            // (they are on their way: `own.rs` moves them out of sight first)
            let since = std::time::Instant::now();
            while copies.iter().any(|c| c.is_dir()) && since.elapsed().as_secs() < 60 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let here = Places::here(downloads);
            let mut done = News { ours: Vec::new(), spare: Vec::new(), freed: copied, failed: None };
            let mut ids: Vec<String> = ticked.iter().filter(|l| !["copy:", "caches:"].iter().any(|k| l.id.starts_with(k))).map(|l| l.id.clone()).collect();
            // (another program may be making a copy right now)
            let only = ids.iter().any(|i| i.starts_with(BEGUN)).then(own::only_one);
            if let Some(None) = only {
                ids.retain(|i| !i.starts_with(BEGUN));
                done.failed = Some(Trouble::Running);
            }
            for (l, end) in here.take(&ids).into_iter().filter(|_| !ids.is_empty()) {
                match end {
                    Ok(()) => {
                        log::info!("{} is gone", l.folder.display());
                        done.freed += l.bytes;
                    }
                    Err(e) => {
                        log::warn!("{} stays: {e}", l.folder.display());
                        done.failed = Some(e);
                    }
                }
            }
            drop(only);
            (done.ours, done.spare) = (here.ours(), here.spare());
            _ = tell.send(done);
        });
        self.menu.refresh(&mut self.ui);
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_places(&mut self) -> bool {
        let Some(news) = self.tidying.as_ref().and_then(|w| w.news.try_recv().ok()) else { return false };
        let caches = self.tidying.take().is_some_and(|w| w.caches);
        let Some(p) = self.menu.world.places.as_mut() else { return false };
        let was = std::mem::replace(p, world::Places { ours: news.ours, spare: news.spare, downloads: p.downloads, ..world::Places::default() });
        for l in &mut p.spare {
            // (what somebody has ticked meanwhile; whatever stayed after all is not ticked again)
            l.on = was.looking && was.spare.iter().any(|w| w.id == l.id && w.on);
        }
        if let Some(why) = &news.failed {
            self.error(&tr!("cleanup-failed", why = setup::words(why).as_str()));
        } else if news.freed > 0 {
            self.ui.notify(&tr!("cleanup-done", size = self.menu.megabytes(news.freed).as_str()), 5.0);
        }
        if caches {
            self.start_anew(fresh::Order::Clear);
        }
        true
    }
}
