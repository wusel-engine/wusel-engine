// SPDX-License-Identifier: GPL-3.0-or-later

//! A newer version of the program, as the menu shows it: before the start page (`update`) until it
//! is here, or beside whatever somebody does. The work is the updater's.

use super::Home;
use crate::{
    releases::{self, Errand},
    updater::{self, Status},
};
use std::time::{Duration, Instant};

/// Without another percent for so long, the menu opens; it goes on loading.
const STUCK: Duration = Duration::from_secs(12);
/// Whoever has waited for so long is offered to go on without it.
const LONG: Duration = Duration::from_secs(10);
/// So long the full bar is seen, and that it starts now.
const DONE: Duration = Duration::from_millis(1200);

/// What [`crate::remembered`] calls the version whose news have opened by themselves.
pub(super) const NEWS_TOLD: &str = "news-told";

/// What is new may open by itself: not twice for a version, and not for whoever wants the original
/// as it is.
pub(super) fn news_open() -> bool {
    crate::options::effective().id != wusel_options::BUILTIN[wusel_options::VANILLA] && crate::remembered::get(NEWS_TOLD).as_str() != Some(updater::VERSION)
}

/// What the page `update` waits for.
pub(super) struct Waiting {
    percent: Option<u8>,
    since: Instant,
    /// What the new version does first, as arguments: a match that needs it.
    next: Vec<String>,
    /// It is over, and the page stays only until the menu behind it has its look.
    over: bool,
    /// The page is open since then.
    opened: Option<Instant>,
}

impl Default for Waiting {
    fn default() -> Self {
        Self { percent: None, since: Instant::now(), next: Vec::new(), over: false, opened: None }
    }
}

impl Home {
    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_update(&mut self) -> bool {
        self.look_at_files();
        // (somebody may have left that page in another way: whoever comes back waits for the version again)
        self.waits.over &= self.menu.page() == "update";
        if self.waits.over {
            // (as it is: there is nothing to say about that version any more)
            if self.changing.is_none() {
                self.leave_update();
            }
            return false;
        }
        updater::look_again(self.menu.page() == "news");
        let update = super::gather::update();
        let mut changed = update != self.menu.world.update;
        let waits = self.menu.page() == "update" && self.waits.opened.get_or_insert_with(Instant::now).elapsed() >= LONG;
        if self.menu.page() != "update" {
            self.waits.opened = None;
        }
        let w = &mut self.menu.world;
        changed |= std::mem::replace(&mut w.update_waits, waits) != waits;
        if update != w.update {
            if update.version() != w.update.version() {
                w.news = super::gather::news(&update);
            }
            (w.update, w.update_came) = (update, updater::is_told());
        }
        if self.menu.page() == "update" {
            self.wait_for_update();
        } else if self.at_beginning() && self.clock - self.touched > 1.0 {
            // (not under the hand of somebody who is about to press something)
            // (first of all, and as long as nobody has agreed nothing else)
            self.menu.ask_start_over(&mut self.ui);
            self.menu.tell_moved(&mut self.ui);
            self.menu.tell_odd(&mut self.ui);
            self.menu.tell_anew(&mut self.ui);
            self.menu.tell_one(&mut self.ui);
            self.menu.ask_desktop(&mut self.ui);
            self.menu.tell_unread(&mut self.ui);
            self.menu.tell_update(&mut self.ui);
        } else if self.menu.page() == "bought" {
            // (changed files would be copied with the rest)
            self.menu.tell_odd(&mut self.ui);
        }
        changed
    }

    fn wait_for_update(&mut self) {
        let status = updater::status();
        let w = &mut self.waits;
        let percent = match &status {
            Status::Loading(_, percent) => Some(*percent),
            Status::Ready(_) => Some(100),
            _ => None,
        };
        if percent != w.percent || w.percent.is_none() {
            (w.percent, w.since) = (percent, Instant::now());
        }
        let so_long = w.since.elapsed();
        match status {
            Status::Loading(..) if so_long < STUCK => {}
            Status::Ready(_) if so_long < DONE => {}
            Status::Ready(_) => self.restart_now(),
            Status::Loading(..) => {
                self.past_update();
                self.ui.notify(&tr!("update-slow"), 6.0);
            }
            Status::Failed(why) => {
                self.past_update();
                self.ui.notify(&tr!("update-failed", why = why.as_str()), 8.0);
            }
            _ => self.past_update(),
        }
    }

    /// Ends the program, unless the new version cannot take its place.
    pub(super) fn restart_now(&mut self) {
        let why = updater::restart_now(&self.waits.next);
        self.menu.put_off_update();
        self.past_update();
        if let Some(why) = why {
            self.ui.notify(&tr!("update-failed", why = why.as_str()), 8.0);
        }
    }

    /// The version that is there or loading, to stay, and then this. The page `update` says how far it is.
    pub(super) fn update_for(&mut self, errand: &Errand) {
        updater::load_now();
        self.waits = Waiting { next: releases::arguments(errand), ..Waiting::default() };
        (self.menu.world.update, self.menu.world.update_came) = (super::gather::update(), true);
        self.open("update");
    }

    /// From the page `update` to the one that would have been the first.
    /// At the start that has another look than the menu, which is drawn beside it: on a slow device this takes a moment,
    /// and until then the page stays and nothing stands still.
    pub(super) fn past_update(&mut self) {
        if self.menu.page() != "update" || self.waits.over {
            return;
        }
        self.waits = Waiting { over: self.look_of_the_menu(), ..Waiting::default() };
        if !self.waits.over {
            self.leave_update();
        }
    }

    fn leave_update(&mut self) {
        self.waits = Waiting::default();
        self.open_first();
    }
}
