// SPDX-License-Identifier: GPL-3.0-or-later

//! The page with the best lists of Settlers IV, and how a match for one of them begins.

use super::{Home, Read};
use crate::online::{self, HostMap};
use crate::{platform, season};
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use wusel_match::season::{Contest, Entry, List, MAPS, SEASON};
use wusel_menu::SeasonStep;
use wusel_menu::world::{Board, Lists, Net, Season};

/// What this machine knows about a list.
fn known(board: Board) -> Season {
    let lists = match platform::get().best_lists() {
        None => Lists::Here,
        Some(l) if l.opened() => Lists::Open,
        Some(_) => Lists::Closed,
    };
    let b = season::book();
    let mut tries = b.tries(SEASON, &board.map, board.list);
    tries.retain(|e| board.tribe.is_none_or(|t| t == e.tribe));
    let state = if lists == Lists::Open { Net::Busy } else { Net::Ready };
    Season {
        rows: b.best(SEASON, &board.map, board.list, board.tribe),
        tries,
        enter: b.enter,
        lists,
        state,
        board,
    }
}

/// Before anybody has opened the page.
pub(super) fn first() -> Season {
    Season { state: Net::Ready, ..known(Board { map: MAPS[0].into(), ..Board::default() }) }
}

impl Home {
    pub(super) fn season(&mut self, step: SeasonStep) {
        match step {
            SeasonStep::Look(board) => self.look_at_list(board),
            SeasonStep::Play { map, list, tribe } => self.play_season(list, &map, tribe),
            SeasonStep::Enter(on) => season::set_enter(on),
            SeasonStep::Watch(e) => self.watch_entry(*e),
        }
    }

    fn look_at_list(&mut self, board: Board) {
        // (what could not be sent after a match)
        season::send();
        self.menu.world.season = Some(known(board.clone()));
        self.menu.refresh(&mut self.ui);
        let Some(lists) = season::service() else { return };
        self.behind("best list", move || {
            let rows = lists.best(SEASON, &board.map, board.list, board.tribe).map_err(|e| format!("{e:#}"));
            Read::List(board, rows)
        });
    }

    /// The list of everybody has come. True: somebody still looks at it.
    pub(super) fn list_read(&mut self, board: &Board, rows: Result<Vec<Entry>, String>) -> bool {
        let Some(s) = self.menu.world.season.as_mut().filter(|s| s.board == *board) else { return false };
        match rows {
            Ok(rows) => (s.rows, s.state) = (rows, Net::Ready),
            // (those of this machine are still there)
            Err(e) => {
                log::warn!("best list: {e}");
                s.state = Net::Failed(tr!("season-list-away"));
            }
        }
        true
    }

    fn watch_entry(&mut self, e: Entry) {
        if season::book().played.iter().any(|p| p.recording.as_ref().is_some_and(|f| f.to_string_lossy() == e.recording)) {
            return self.show_replay(e.recording.into());
        }
        let Some(lists) = season::service() else { return };
        self.behind("recording", move || Read::Recording(lists.recording(&e).map_err(|e| format!("{e:#}"))));
    }

    pub(super) fn recording_read(&mut self, file: Result<PathBuf, String>) {
        match file {
            Ok(file) => self.show_replay(file),
            Err(e) => {
                log::warn!("recording: {e}");
                self.error(&tr!("season-film-away"));
            }
        }
    }

    /// Something that takes a while; what comes of it is taken like everything that was read.
    fn behind(&mut self, name: &str, work: impl FnOnce() -> Read + Send + 'static) {
        let (tx, rx) = channel();
        self.reading.push(rx);
        if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(move || _ = tx.send(work())) {
            log::warn!("no thread for the best lists: {e}");
        }
    }

    /// A match for a list: nothing of it is asked but the list and the tribe.
    pub(super) fn play_season(&mut self, list: List, map: &str, tribe: u8) {
        let contest = Contest::new(list, map, tribe, online::seed());
        let arranged = HostMap::open(&contest.file()).and_then(|mut map| {
            map.title = tr!("page-seasons-map");
            let setup = contest.setup(&map.data, &map.title, &platform::own_name()).context("this version does not know this list")?;
            Ok((map, setup))
        });
        match arranged {
            Ok((map, mut setup)) => {
                setup.language = crate::tr::language();
                (self.menu.world.setup, self.menu.world.machine) = (None, 0);
                (self.map, self.mission) = (Some(map), None);
                self.start(setup);
                // (`start` is for every match)
                self.contest = Some(contest);
            }
            Err(e) => self.error(&format!("{e:#}")),
        }
    }
}
