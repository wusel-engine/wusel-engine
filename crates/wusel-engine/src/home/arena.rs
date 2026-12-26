// SPDX-License-Identifier: GPL-3.0-or-later

//! Two armies fight beside the page `duel`, by the rules that count for the next match.

use super::Home;
use crate::{online, options};
use wusel_match::GameId;
use wusel_match::duel::{Army, Duel, Place, Runs};
use wusel_menu::world::Fights;

/// Seconds between two looks at how it stands.
const LOOK: f64 = 0.25;

#[derive(Default)]
pub(super) struct Arena {
    runs: Option<Runs>,
    /// When (as the clock of the pages) it is looked at the next time.
    next: f64,
}

impl Arena {
    /// When the page has to be looked at again.
    pub(super) fn due(&self) -> f64 {
        if self.runs.is_some() { self.next } else { f64::INFINITY }
    }
}

impl Home {
    pub(super) fn fight(&mut self, armies: [Army; 2], place: Place, runs: u32) {
        let mut games: Vec<GameId> = armies.iter().map(|a| a.tribe.game).collect();
        games.dedup();
        let has_widelands = games.contains(&GameId::Wl);
        let book = move || {
            let mut book = online::rulebook(true).map_err(|e| format!("{e:#}"))?;
            if has_widelands {
                book.wl = Some(wusel_match::files::widelands()?.data.clone());
            }
            Ok(book)
        };
        let changes = games.iter().map(|g| (*g, options::numbers(*g))).collect();
        let duel = Duel { armies, place, options: options::rules(&games), changes };
        self.arena = Arena { runs: Some(Runs::start(duel, book, runs)), next: self.clock + LOOK };
        self.menu.world.duel = Some(Fights { all: runs, ..Fights::default() });
        self.menu.refresh(&mut self.ui);
    }

    /// What was found out so far stays on the page.
    pub(super) fn stop_fighting(&mut self) {
        if self.arena.runs.take().is_some() && let Some(d) = &mut self.menu.world.duel {
            d.over = true;
            self.menu.refresh(&mut self.ui);
        }
    }

    /// Every frame. True: there is something new.
    pub(super) fn look_arena(&mut self) -> bool {
        let Some(runs) = self.arena.runs.as_ref().filter(|_| self.clock >= self.arena.next) else { return false };
        self.arena.next = self.clock + LOOK;
        let now = Fights { over: runs.is_over(), tally: runs.tally(), all: runs.all };
        if now.over {
            self.arena.runs = None;
        }
        let new = Some(now);
        let changed = self.menu.world.duel != new;
        self.menu.world.duel = new;
        changed
    }
}
