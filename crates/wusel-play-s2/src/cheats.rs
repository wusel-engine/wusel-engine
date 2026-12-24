// SPDX-License-Identifier: GPL-3.0-or-later

//! The cheats of the original: a word that is typed without any line for it, and what can be done
//! then. The match decides whether they are allowed and does what is asked ([`crate::Out::Cheat`]);
//! here is only what the people at this screen press and see.

use wusel_input::device::KEYBOARD;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};
use wusel_ui_s2::game::Point;

/// How it is with one player: [`crate::Table::set_cheats`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cheats {
    pub allowed: bool,
    pub on: bool,
    /// They see the whole map.
    pub sight: bool,
    /// A headquarters can be put in nobody's land.
    pub headquarters: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cheat {
    Switch(bool),
    Sight(bool),
    Headquarters(Point),
}

/// The word of the last version, and that of the versions before it.
const WORDS: [&str; 2] = ["winter", "thunder"];

/// What a key means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pressed {
    /// The word is complete.
    Word,
    WholeMap,
    /// Times normal.
    Speed(f32),
}

/// The last letters.
#[derive(Default)]
pub(crate) struct Typed {
    letters: String,
    pub mods: ModifiersState,
}

impl Typed {
    /// `on`: the cheats of whoever has the keyboard are on.
    pub fn key(&mut self, event: &KeyEvent, on: bool) -> Option<Pressed> {
        if event.state != ElementState::Pressed || event.repeat {
            return None;
        }
        let PhysicalKey::Code(code) = event.physical_key else { return None };
        self.press(code, &event.logical_key, on)
    }

    fn press(&mut self, code: KeyCode, key: &Key, on: bool) -> Option<Pressed> {
        const NUMBERS: [KeyCode; 6] =
            [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        if on && self.mods.is_empty() && code == KeyCode::F7 {
            return Some(Pressed::WholeMap);
        }
        if on
            && self.mods == ModifiersState::ALT
            && let Some(n) = NUMBERS.iter().position(|k| *k == code)
        {
            return Some(Pressed::Speed(n as f32 + 1.0));
        }
        let Key::Character(text) = key else { return None };
        self.letters.push_str(&text.to_lowercase());
        let longest = WORDS.iter().map(|w| w.len()).max().unwrap_or(0);
        while self.letters.chars().count() > longest {
            self.letters.remove(0);
        }
        let done = WORDS.iter().any(|w| self.letters.ends_with(w));
        done.then(|| {
            self.letters.clear();
            Pressed::Word
        })
    }

    pub fn forget(&mut self) {
        self.letters.clear();
    }
}

impl crate::Table {
    /// How it is with every player, in the state's order.
    pub fn set_cheats(&mut self, gpu: &wusel_gpu::Gpu, state: &wusel_s2::State, all: Vec<Cheats>) -> anyhow::Result<()> {
        if self.shared.cheats == all {
            return Ok(());
        }
        self.shared.cheats = all;
        for i in 0..self.places.len() {
            let player = self.places[i].seat.player;
            let sees = player.filter(|_| !self.shared.cheats_of(player).sight);
            let viewer = self.shared.viewer(gpu, state, sees)?;
            if std::mem::replace(&mut self.places[i].viewer, viewer) != viewer {
                self.shared.viewers[viewer].eyes.look_everywhere(state);
                self.shared.viewers[viewer].minis.forget();
            }
        }
        Ok(())
    }

    /// A key of the window. True: it was for the cheats.
    pub(crate) fn cheat_key(&mut self, event: &KeyEvent) -> bool {
        if self.is_typing() {
            self.typed.forget();
            return false;
        }
        let has_keyboard = |i: &usize| self.input.seats.devices(*i).contains(&KEYBOARD);
        let i = (0..self.places.len()).find(has_keyboard).unwrap_or(0);
        let Some(player) = self.places.get(i).and_then(|p| p.seat.player) else { return false };
        let now = self.shared.cheats_of(Some(player));
        if !now.allowed {
            return false;
        }
        let Some(pressed) = self.typed.key(event, now.on) else { return false };
        self.out.push(match pressed {
            Pressed::Word => crate::Out::Cheat { player, cheat: Cheat::Switch(!now.on) },
            Pressed::WholeMap => crate::Out::Cheat { player, cheat: Cheat::Sight(!now.sight) },
            Pressed::Speed(speed) => crate::Out::Speed(speed),
        });
        // (the last letter is still a key)
        pressed != Pressed::Word
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(c: char) -> KeyCode {
        use KeyCode::*;
        match c.to_ascii_lowercase() {
            'w' => KeyW,
            'i' => KeyI,
            'n' => KeyN,
            't' => KeyT,
            'e' => KeyE,
            _ => KeyR,
        }
    }

    #[test]
    fn a_word_without_a_line() {
        let mut t = Typed::default();
        let mut say = |text: &str| {
            text.chars().filter_map(|c| t.press(code(c), &Key::Character(c.to_string().into()), false)).collect::<Vec<_>>()
        };
        assert_eq!(say("WINTE"), []);
        assert_eq!(say("R"), [Pressed::Word]);
        assert_eq!(say("er"), []);
        assert_eq!(say("wwinter"), [Pressed::Word]);
        assert_eq!(say("winer"), []);
        let mut t = Typed::default();
        let f7 = Key::Named(winit::keyboard::NamedKey::F7);
        assert_eq!(t.press(KeyCode::F7, &f7, false), None);
        assert_eq!(t.press(KeyCode::F7, &f7, true), Some(Pressed::WholeMap));
        t.mods = ModifiersState::ALT;
        assert_eq!(t.press(KeyCode::Digit3, &Key::Character("3".into()), true), Some(Pressed::Speed(3.0)));
    }
}
