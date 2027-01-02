// SPDX-License-Identifier: GPL-3.0-or-later

//! The cheats of the original: a word that is typed without any line for it, and what can be done
//! then. The match decides whether they are allowed and does what is asked ([`crate::Out::Cheat`]);
//! here is only what the people at this screen press and see.

use wusel_input::device::KEYBOARD;
use wusel_input::key::{Key, Mods};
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
}

impl Typed {
    /// A key goes down. `on`: the cheats of whoever has the keyboard are on.
    fn press(&mut self, key: Key, ch: Option<char>, held: Mods, on: bool) -> Option<Pressed> {
        const NUMBERS: [Key; 6] = [Key::Digit1, Key::Digit2, Key::Digit3, Key::Digit4, Key::Digit5, Key::Digit6];
        if on && held == Mods::NONE && key == Key::F7 {
            return Some(Pressed::WholeMap);
        }
        if on
            && held == Mods::ALT
            && let Some(n) = NUMBERS.iter().position(|k| *k == key)
        {
            return Some(Pressed::Speed(n as f32 + 1.0));
        }
        self.letters.extend(ch?.to_lowercase());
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

/// Whether the cheats have this key while they are on, so that nothing else hears of it.
pub fn takes(key: Key, held: Mods) -> bool {
    Typed::default().press(key, None, held, true).is_some()
}

impl crate::Table {
    /// How it is with every player, in the state's order.
    pub fn set_cheats(&mut self, gpu: &wusel_gpu::Gpu, state: &wusel_s2::State, all: Vec<Cheats>) -> anyhow::Result<()> {
        if self.shared.cheats == all {
            return Ok(());
        }
        self.shared.cheats = all;
        let before: Vec<usize> = self.places.iter().map(|place| place.viewer).collect();
        for i in 0..self.places.len() {
            let player = self.places[i].seat.player;
            let sees = player.filter(|_| !self.shared.cheats_of(player).sight);
            let viewer = self.shared.viewer(gpu, state, sees)?;
            if std::mem::replace(&mut self.places[i].viewer, viewer) != viewer {
                self.shared.viewers[viewer].eyes.look_everywhere(state);
                self.shared.viewers[viewer].minis.forget();
            }
        }
        crate::solid::hand_on(&mut self.shared, &before, &self.places);
        Ok(())
    }

    /// A key of the window goes down, before the devices hear of it; `ch`: what it types.
    /// True: it was for the cheats.
    pub fn cheat_key(&mut self, key: Key, ch: Option<char>) -> bool {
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
        let held = Mods::ALL.iter().filter(|m| self.input.devices.holds(m.0)).fold(Mods::NONE, |all, m| all.with(m.0));
        let Some(pressed) = self.typed.press(key, ch, held, now.on) else { return false };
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

    #[test]
    fn a_word_without_a_line() {
        let mut t = Typed::default();
        let mut say = |text: &str| {
            text.chars().filter_map(|c| t.press(Key::KeyA, Some(c), Mods::NONE, false)).collect::<Vec<_>>()
        };
        assert_eq!(say("WINTE"), []);
        assert_eq!(say("R"), [Pressed::Word]);
        assert_eq!(say("er"), []);
        assert_eq!(say("wwinter"), [Pressed::Word]);
        assert_eq!(say("winer"), []);
        let mut t = Typed::default();
        assert_eq!(t.press(Key::F7, None, Mods::NONE, false), None);
        assert_eq!(t.press(Key::F7, None, Mods::NONE, true), Some(Pressed::WholeMap));
        assert_eq!(t.press(Key::F7, None, Mods::SHIFT, true), None);
        assert_eq!(t.press(Key::Digit3, Some('3'), Mods::ALT, true), Some(Pressed::Speed(3.0)));
    }
}
