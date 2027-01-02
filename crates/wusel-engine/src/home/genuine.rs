// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of the games are looked at beside the menu (`genuine.rs`), and whoever has changed them hears it once. The same
//! for a copy of ours that is damaged and cannot be made anew (`own.rs`): nobody plays with it until the game is here again.

use super::{Home, gather};
use crate::edition::HD_PLACE;
use crate::{genuine, remembered, report, updater};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, PoisonError};
use wusel_match::{GameId, files};
use wusel_menu::world::{OddFiles, tag};

/// Whoever wants to may play with an installation with changed files as long as this is tried out: in the versions 0.5. With a
/// copy of ours that is damaged nobody can.
const GO_ON: &str = "0.5.";

/// What [`remembered`] calls the state of the files that somebody has heard of; for Settlers IV just this.
const TOLD: &str = "odd_files_told";

/// The work beside the menu, and the folders it is about.
#[derive(Default)]
pub(super) struct Looking {
    folders: Vec<(GameId, PathBuf)>,
    news: Option<Receiver<(GameId, PathBuf, genuine::Odd)>>,
    /// One after the other. The first of them is what the pages tell now, or are about to.
    telling: bool,
    to_tell: Vec<(GameId, OddFiles, genuine::Odd)>,
    /// Copies of ours that were not whole the last time.
    broken: Vec<(GameId, PathBuf)>,
    /// These copies go as soon as they are not looked at any more (`Home::drop_copies`).
    pub(super) to_drop: Option<(Vec<PathBuf>, bool)>,
}

/// Copies of ours that nobody can play with, as they were found the last time. (The pages are made anew after each match.)
static BROKEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub(super) fn is_broken(copy: &Path) -> bool {
    BROKEN.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|b| b == copy)
}

/// What the pages say about this folder of a game if it is such a copy.
pub(super) fn problem(game: GameId, folder: &Path) -> Option<String> {
    is_broken(folder).then(|| tr!("page-broken-ask", game = tr!(&format!("page-game-{}", tag(game))).as_str()))
}

/// The graphics in a copy of Settlers IV.
fn is_hd(folder: &Path) -> bool {
    folder.ends_with(HD_PLACE.iter().collect::<PathBuf>())
}

fn told(game: GameId, files: &OddFiles) -> String {
    let game = if game == GameId::S4 { String::new() } else { format!("_{}", tag(game)) };
    let what = match () {
        _ if files.hd => "_hd",
        _ if files.copy => "_copy",
        _ => "",
    };
    format!("{TOLD}{game}{what}")
}

impl Home {
    /// Every frame. Begins when a game is read from another folder.
    pub(super) fn look_at_files(&mut self) {
        // (our copies are being put right: what is wrong with them now may not be in a moment)
        if self.tends_copies() {
            return;
        }
        let folders: Vec<(GameId, PathBuf)> = [GameId::S4, GameId::S3, GameId::S2, GameId::S1]
            .into_iter()
            .filter_map(|game| Some((game, self.menu.world.games.iter().find(|g| g.tag == tag(game))?.folder.clone()?)))
            .collect();
        let l = &mut self.genuine;
        if l.folders != folders {
            l.to_tell.retain(|t| t.1.copy);
            l.telling = false;
            self.menu.world.odd = None;
            let (tell, news) = channel();
            (l.folders, l.news) = (folders.clone(), Some(news));
            let work = move || {
                for (game, folder) in folders {
                    if let Some(odd) = genuine::look_at(game, &folder) {
                        _ = tell.send((game, folder, odd));
                    }
                }
            };
            _ = std::thread::Builder::new().name("genuine".into()).spawn(work);
        }
        let news: Vec<_> = l.news.iter().flat_map(|n| n.try_iter()).collect();
        for (game, folder, odd) in news {
            // (what is wrong with a damaged copy is told already)
            if !odd.is_none() && !self.genuine.broken.contains(&(game, folder.clone())) {
                self.tell_of(game, folder, odd, false);
            }
        }
        // (the answer to the last one may still be on its way)
        if !self.genuine.telling && let Some(first) = self.genuine.to_tell.first() {
            self.menu.world.odd = Some(first.1.clone());
            self.genuine.telling = true;
        }
    }

    /// The files are looked at once more: somebody has installed the game again.
    pub(super) fn look_at_files_again(&mut self) {
        self.genuine.folders.clear();
        if !self.genuine.broken.is_empty() {
            self.complete_copies();
        }
    }

    /// These copies of ours are damaged, and no game is here to make them anew from.
    pub(super) fn copies_broken(&mut self, all: Vec<(GameId, PathBuf, Vec<PathBuf>)>) {
        self.genuine.to_tell.retain(|t| !t.1.copy);
        self.genuine.telling = false;
        self.genuine.broken = all.iter().map(|b| (b.0, b.1.clone())).collect();
        self.menu.world.odd = None;
        // (Widelands is free, and the graphics of the community are no game: the match is there without them)
        let bad: Vec<PathBuf> = all.iter().filter(|b| b.0 != GameId::Wl && !is_hd(&b.1)).map(|b| b.1.clone()).collect();
        let before = std::mem::replace(&mut *BROKEN.lock().unwrap_or_else(PoisonError::into_inner), bad.clone());
        if before != bad {
            self.menu.world.games = gather::games();
        }
        // (one that is not read holds nobody up)
        let is_read = |game: GameId, place: &Path| files::folder(game).is_some_and(|f| place.starts_with(f));
        for (game, folder, files) in all.into_iter().filter(|b| b.0 != GameId::Wl && is_read(b.0, &b.1)) {
            let (there, missing): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| folder.join(f).is_file());
            let changed = there.iter().map(|f| (wusel_files::carry::slashes(f), String::new())).collect();
            let missing = missing.iter().map(|f| wusel_files::carry::slashes(f)).collect();
            self.tell_of(game, folder, genuine::Odd { changed, missing, ..genuine::Odd::default() }, true);
        }
    }

    fn tell_of(&mut self, game: GameId, folder: PathBuf, odd: genuine::Odd, copy: bool) {
        let changed = odd.changed.iter().map(|c| c.0.clone()).collect();
        let may_go_on = !copy && updater::VERSION.starts_with(GO_ON);
        let files = OddFiles { tag: tag(game).into(), folder: folder.display().to_string(), changed, missing: odd.missing.clone(), lacks: odd.lacks(game), maps: odd.maps.clone(), may_go_on, copy, hd: copy && is_hd(&folder) };
        if remembered::get(&told(game, &files)) == odd.sum().as_str() {
            return;
        }
        self.genuine.to_tell.push((game, files, odd));
    }

    /// They have heard it, and hear it again when the files change. `goes_on`: they play with changed files, and the makers of
    /// the program are told which these are, as the button says.
    pub(super) fn odd_told(&mut self, goes_on: bool) {
        if self.genuine.to_tell.is_empty() {
            return;
        }
        let (game, files, odd) = self.genuine.to_tell.remove(0);
        self.genuine.telling = false;
        remembered::set(&told(game, &files), odd.sum().into());
        if goes_on && !files.copy && report::can_send() {
            let title = game.title().trim_start_matches("The ");
            let words = report::Words { text: format!("Plays {title} with other files\n{}", odd.words()), ..report::Words::default() };
            if let Err(e) = report::queue::hand_in(&report::letter(&words, &[])) {
                log::warn!("the report about the files is not written: {e:#}");
            }
        }
    }
}
