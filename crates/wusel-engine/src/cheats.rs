// SPDX-License-Identifier: GPL-3.0-or-later

//! The cheats of Settlers IV at this screen: their keys, and what is to be seen of them. What
//! they do is the match's ([`wusel_match::cheats`]).

use crate::scene::Scene;
use crate::scene::hand::Mods;
use crate::session::Session;
use winit::keyboard::KeyCode;
use wusel_match::cheats::Trick;
use wusel_match::{GameId, Order};

/// What the screen knows of them.
#[derive(Default)]
pub struct Seen {
    pub on: bool,
    pub sight: bool,
    /// They go on as this player as soon as they can cheat there, too.
    next: Option<u8>,
}

const NUMBERS: [KeyCode; 9] = [
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
];

impl Scene {
    pub fn cheats_on(&self) -> bool {
        !self.session.is_replay() && self.session.running().cheats().on(self.own_player())
    }

    /// For achievements: a match that is played from its beginning, without cheats and without a script
    /// that could give anything to anybody.
    pub fn counts(&self) -> bool {
        let m = self.session.running();
        let counts = !self.session.is_replay() && !self.session.is_back() && !self.session.is_again();
        counts && self.looked.is_none() && !m.cheats().used() && m.scripts().is_none()
    }

    /// The keys that the original has while its cheats are on. True: it was one.
    pub fn cheat_key(&mut self, code: KeyCode, mods: Mods, repeat: bool) -> bool {
        if repeat || !self.cheats_on() {
            return false;
        }
        let ctrl = mods == Mods::new(false, true, false);
        let plain = mods == Mods::new(false, false, false);
        let alone = matches!(self.session, Session::Local { .. });
        // (also while they look at another one)
        let own = self.own_player();
        let number = NUMBERS.iter().position(|k| *k == code).map(|i| i as u8 + 1);
        match (code, number) {
            (KeyCode::F8, _) if ctrl => {
                let sight = !self.session.running().cheats().sees_all(own);
                self.session.command(own, Order::Cheat(Trick::Sight(sight)));
            }
            (_, Some(player)) if ctrl && alone => self.play_as(player),
            (_, Some(n)) if plain && alone => self.speed = if n == 9 { 20.0 } else { n.into() },
            (KeyCode::NumpadDecimal | KeyCode::NumpadComma, _) if plain && alone => self.speed = 99.0,
            _ => return false,
        }
        true
    }

    /// Whoever plays alone goes on as this player, with the cheats on.
    pub fn play_as(&mut self, player: u8) {
        let m = self.session.running();
        let alone = matches!(self.session, Session::Local { .. });
        if alone && player != self.own_player() && m.plays(player) && m.game_of(player) == GameId::S4 {
            self.flow.cheats.next = Some(player);
            self.session.command(player, Order::Cheat(Trick::Switch(true)));
        }
    }

    /// Shows what the last ticks have changed.
    pub(crate) fn follow_cheats(&mut self) {
        let m = self.session.running();
        if let Some(player) = self.flow.cheats.next.filter(|p| m.cheats().on(*p)) {
            self.flow.cheats.next = None;
            self.session.play_as(player);
            self.set_view(player);
            self.clear_selection();
            self.flow.cheats.sight = false;
        }
        let cheats = self.session.running().cheats();
        let own = self.own_player();
        let (on, sight) = (cheats.on(own), cheats.sees_all(own));
        if on != std::mem::replace(&mut self.flow.cheats.on, on) {
            self.ui.push_state(if on { tr!("cheats-on") } else { tr!("cheats-off") });
        }
        if sight != self.flow.cheats.sight
            && let Some(fog) = &mut self.mil.fog
        {
            fog.set_reveal(sight);
            self.flow.cheats.sight = sight;
        }
    }
}
