// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu that is open outside a match, for a platform layer that brings people together, asks
//! about savegames or keeps some of them elsewhere.

use crate::Running;
use crate::home::Home;
use crate::menu::Question;
use crate::online::Target;
use crate::platform::RemoteSave;
use crate::rooms::Rooms;

pub struct Front<'a>(&'a mut Home);

impl Running {
    /// None while a match runs (or a notice is shown).
    pub fn front(&mut self) -> Option<Front<'_>> {
        Front::of(&mut self.home)
    }
}

impl<'a> Front<'a> {
    /// Like [`Running::front`], when something else of `Running` is in use.
    pub fn of(home: &'a mut Option<Home>) -> Option<Self> {
        home.as_mut().map(Front)
    }

    /// Rooms of other people and the one this machine is in.
    pub fn rooms(&mut self) -> &mut Rooms {
        &mut self.0.rooms
    }

    /// Join a room, in the background.
    pub fn join(&mut self, target: Target) {
        self.0.join(target);
    }

    /// Why hosting or joining did not work.
    pub fn failure(&self) -> Option<String> {
        self.0.failure()
    }

    /// Start the room that was hosted again (`Rooms::auto_wait`): the match begins by itself.
    pub fn start_now(&mut self) {
        self.0.start_now();
    }

    /// The window is to be seen after it was hidden: with sound and
    /// controllers from now on.
    pub fn wake(&mut self) {
        self.0.wake();
    }

    /// The question that is open, of this program or of the platform.
    pub fn question(&self) -> Option<&Question> {
        self.0.question()
    }

    /// Ask something, or take the question back.
    pub fn ask(&mut self, question: Option<Question>) {
        self.0.ask(question);
    }

    /// The answer to the question `id`, once it was given.
    pub fn take_answer(&mut self, id: &str) -> Option<u8> {
        self.0.take_answer(id)
    }

    /// The player's savegames that are not on this machine.
    pub fn set_remote_saves(&mut self, saves: Vec<RemoteSave>) {
        self.0.set_remote_saves(saves);
    }

    /// Where one arranges a match.
    pub fn arrange(&mut self) {
        self.0.open("free");
    }
}
