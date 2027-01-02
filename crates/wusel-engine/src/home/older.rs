// SPDX-License-Identifier: GPL-3.0-or-later

//! The first time somebody opens the page with the savegames and there are some of Settlers IV from older versions, they say
//! once what becomes of them (`savegame::older`). They load as they are, so "keep" is the answer of whoever just goes back.

use super::{Home, limits};
use crate::savegame::older::{self, Wish};
use crate::{online, paths, remembered};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_menu::Question;

const ID: &str = "older-savegames";

/// What [`remembered`] calls it: they have answered.
const TOLD: &str = "older_savegames";

/// What the answers do, in their order.
const ANSWERS: [(Option<Wish>, &str); 3] = [(None, "older-keep"), (Some(Wish::Renew), "older-renew"), (Some(Wish::PutAside), "older-aside")];

/// Once in every program.
static LOOKED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub(super) struct Older {
    /// Those that were asked about.
    files: Vec<PathBuf>,
    /// What a thread is doing with them, and with how many it could.
    work: Option<(Wish, Receiver<usize>)>,
}

impl Home {
    /// Every frame.
    pub(super) fn look_older(&mut self) {
        if let Some((wish, done)) = &self.older.work {
            let (wish, done) = (*wish, done.try_recv());
            if !matches!(done, Err(TryRecvError::Empty)) {
                self.older.work = None;
                let all = std::mem::take(&mut self.older.files).len();
                if let Ok(done) = done {
                    self.older_done(wish, done, all);
                }
            }
            return;
        }
        // (not twice in one evening: something else may have been asked about old matches)
        if LOOKED.load(Relaxed) || self.menu.page() != "saves" || self.menu.asking().is_some() || limits::has_asked() {
            return;
        }
        if self.below.is_some() || self.rooms.room.is_some() {
            return;
        }
        LOOKED.store(true, Relaxed);
        // (without the game none of them can be loaded, and none be written anew)
        if remembered::get(TOLD).as_bool() == Some(true) || wusel_formats::install::find().is_none() {
            return;
        }
        let files = older::in_folder(&paths::saves_dir());
        if !files.is_empty() {
            limits::not_now();
            self.menu.ask(&mut self.ui, question(files.len()));
            self.older.files = files;
        }
    }

    /// `false`: that was not the question.
    pub(super) fn older_answered(&mut self, id: &str, answer: usize) -> bool {
        if id != ID {
            return false;
        }
        let Some(wish) = ANSWERS.get(answer).and_then(|a| a.0) else {
            remembered::set(TOLD, true.into());
            return true;
        };
        let ((tell, done), files) = (channel(), self.older.files.clone());
        // (the program may end before it is through: each file is whole at every moment, and the rest is asked about again)
        let work = move || {
            let rules = if wish == Wish::Renew { online::rulebook(false).ok().and_then(|b| b.s4) } else { None };
            _ = tell.send(older::serve(&files, wish, rules.as_ref()));
        };
        match std::thread::Builder::new().name("older savegames".into()).spawn(work) {
            Ok(_) => self.older.work = Some((wish, done)),
            Err(e) => self.error(&e.to_string()),
        }
        true
    }

    fn older_done(&mut self, wish: Wish, done: usize, all: usize) {
        remembered::set(TOLD, true.into());
        self.saves_changed();
        let text = match wish {
            _ if done < all => tr!("older-some", done = done, left = all - done),
            Wish::Renew => tr!("older-renewed", n = done),
            Wish::PutAside => tr!("older-put-aside", n = done),
        };
        self.notify(&text);
    }
}

fn question(n: usize) -> Question {
    let text = tr!("older-text", n = n, folder = older::ASIDE);
    let answers = ANSWERS.iter().map(|a| tr!(a.1)).collect();
    Question { id: ID.into(), title: tr!("older-ask"), text, answers, ..Question::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever goes back or presses the first button changes nothing, and each answer has a name.
    #[test]
    fn to_keep_them_comes_first() {
        assert_eq!(ANSWERS[0].0, None);
        let q = question(12);
        assert!(q.text.contains("12") && q.text.contains(older::ASIDE), "{}", q.text);
        assert!(q.answers.len() == 3 && q.answers.iter().all(|a| !a.starts_with("older-")), "{:?}", q.answers);
    }
}
