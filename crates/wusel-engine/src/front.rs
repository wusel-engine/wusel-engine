// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu that is open outside a match, whichever it is: the pages for all
//! games, or the original main menu of Settlers IV. A platform layer that
//! brings people together, asks about savegames or keeps some of them
//! elsewhere need not know which one.

use crate::Running;
use crate::home::Home;
use crate::menu::{Menu, MenuAction, Question};
use crate::online::Target;
use crate::platform::RemoteSave;
use crate::rooms::Rooms;
use crate::session::Session;
use crate::spmenu::Sp;

pub enum Front<'a> {
    Original(&'a mut Menu),
    Pages(&'a mut Home),
}

impl Running {
    /// None while a match runs (or a notice is shown).
    pub fn front(&mut self) -> Option<Front<'_>> {
        Front::of(&mut self.home, &mut self.menu)
    }
}

impl<'a> Front<'a> {
    /// Like [`Running::front`], when something else of `Running` is in use.
    pub fn of(home: &'a mut Option<Home>, menu: &'a mut Option<Menu>) -> Option<Self> {
        match (home, menu) {
            (Some(h), _) => Some(Front::Pages(h)),
            (None, Some(m)) => Some(Front::Original(m)),
            _ => None,
        }
    }

    /// Rooms of other people and the one this machine is in.
    pub fn rooms(&mut self) -> &mut Rooms {
        match self {
            Front::Original(m) => &mut m.rooms,
            Front::Pages(h) => &mut h.rooms,
        }
    }

    /// Join a room, in the background.
    pub fn join(&mut self, target: Target) {
        match self {
            Front::Original(m) => m.join_room(target),
            Front::Pages(h) => h.join(target),
        }
    }

    /// Why hosting or joining did not work.
    pub fn failure(&self) -> Option<String> {
        match self {
            Front::Original(m) => m.connect_failed().then(|| m.status.clone()),
            Front::Pages(h) => h.failure(),
        }
    }

    /// Start the room that was hosted again (`Rooms::auto_wait`). The pages
    /// begin the match by themselves.
    pub fn start_now(&mut self) -> Option<(Session, u32)> {
        match self {
            Front::Original(m) => match m.auto_start_now() {
                Some(MenuAction::Started(session, texture_set)) => Some((session, texture_set)),
                _ => None,
            },
            Front::Pages(h) => {
                h.start_now();
                None
            }
        }
    }

    /// The window is to be seen after it was hidden: with sound and
    /// controllers from now on.
    pub fn wake(&mut self) {
        match self {
            Front::Original(m) => m.start_audio(),
            Front::Pages(h) => h.wake(),
        }
    }

    /// The question that is open, of this program or of the platform.
    pub fn question(&self) -> Option<&Question> {
        match self {
            Front::Original(m) => m.question.as_ref(),
            Front::Pages(h) => h.question(),
        }
    }

    /// Ask something, or take the question back.
    pub fn ask(&mut self, question: Option<Question>) {
        match self {
            Front::Original(m) => m.set_question(question),
            Front::Pages(h) => h.ask(question),
        }
    }

    /// The answer to the question `id`, once it was given.
    pub fn take_answer(&mut self, id: &str) -> Option<u8> {
        match self {
            Front::Original(m) => m.take_answer(id),
            Front::Pages(h) => h.take_answer(id),
        }
    }

    /// The player's savegames that are not on this machine.
    pub fn set_remote_saves(&mut self, saves: Vec<RemoteSave>) {
        match self {
            Front::Original(m) => m.sp.cloud_saves = saves,
            Front::Pages(h) => h.set_remote_saves(saves),
        }
    }

    /// Where one arranges a match.
    pub fn arrange(&mut self) {
        match self {
            Front::Original(m) => m.open_single(Sp::LocalType),
            Front::Pages(h) => h.open("free"),
        }
    }
}
