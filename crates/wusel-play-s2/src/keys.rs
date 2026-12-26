// SPDX-License-Identifier: GPL-3.0-or-later

//! Which keys and buttons do what. The keys are those of the original, with
//! some more for what it did not have; controllers have one of two layouts.
//! Whoever wants the same keys in every game gets them from
//! [`wusel_input::alike`].

use crate::options::PadStyle;
use wusel_input::action::{Action, ActionInfo, Actions, Context, Use};
use wusel_input::alike::{self, Layout, REPORT};
use wusel_input::bindings::Bindings;
use wusel_input::controls::Controls;
use wusel_input::chord::Chord;
use wusel_input::defaults::{Game, Profile};
use wusel_ui_s2::input::Key;

/// Actions only this game has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    LastPlace,
    MainMenu,
    Names,
    Productivity,
    Speed,
    Keyboard,
    ReadMe,
    Music,
    Quit,
    Bar,
    Settings,
    SkipMinute,
}

const OWN: [(Own, &str, &str); 12] = [
    (Own::LastPlace, "s2_last_place", "Back to the last place"),
    (Own::MainMenu, "s2_main_menu", "Main selection"),
    (Own::Names, "s2_names", "Names of buildings"),
    (Own::Productivity, "s2_productivity", "Productivity"),
    (Own::Speed, "s2_speed", "Fast or normal"),
    (Own::Keyboard, "s2_keyboard", "Help for the keyboard"),
    (Own::ReadMe, "s2_read_me", "The file that came with the game"),
    (Own::Music, "s2_music", "Music"),
    (Own::Quit, "s2_quit", "End the game"),
    (Own::Bar, "s2_bar", "To the buttons below"),
    (Own::Settings, "s2_settings", "Settings"),
    (Own::SkipMinute, "s2_skip_minute", "One minute ahead"),
];

/// What an entry of the table stands for.
#[derive(Clone, Copy)]
enum Row {
    A(Action),
    O(Own),
}

/// Keys of the original; more keys; instead of these for a player with only a
/// keyboard; controller for strategy games; controller as a mouse.
type Line = (Row, &'static str, &'static str, Option<&'static str>, &'static str, &'static str);

#[rustfmt::skip]
const TABLE: &[Line] = {
    use Action::*;
    use Row::{A, O};
    &[
        (A(ScrollUp), "ArrowUp", "", None, "PadRightStickUp", "PadRightStickUp, PadUp"),
        (A(ScrollDown), "ArrowDown", "", None, "PadRightStickDown", "PadRightStickDown, PadDown"),
        (A(ScrollLeft), "ArrowLeft", "", None, "PadRightStickLeft", "PadRightStickLeft, PadLeft"),
        (A(ScrollRight), "ArrowRight", "", None, "PadRightStickRight", "PadRightStickRight, PadRight"),
        (A(PointerUp), "", "", Some("KeyW"), "PadLeftStickUp", "PadLeftStickUp"),
        (A(PointerDown), "", "", Some("KeyS"), "PadLeftStickDown", "PadLeftStickDown"),
        (A(PointerLeft), "", "", Some("KeyA"), "PadLeftStickLeft", "PadLeftStickLeft"),
        (A(PointerRight), "", "", Some("KeyD"), "PadLeftStickRight", "PadLeftStickRight"),
        (A(DragMap), "DragRight", "DragMiddle", Some(""), "", ""),
        (A(ZoomIn), "WheelUp", "", Some("PageUp"), "PadLeftTrigger+PadRightStickUp", "PadRightBumper"),
        (A(ZoomOut), "WheelDown", "", Some("PageDown"), "PadLeftTrigger+PadRightStickDown", "PadLeftBumper"),
        (A(ZoomReset), "'z', 'y'", "", None, "PadRightStick", "PadRightStick"),
        // (does nothing without its option)
        (A(SwitchLook), "F7", "", None, "PadLeftTrigger+PadRight", ""),
        (A(Chains), "Shift+F1", "", None, "", ""),
        (A(Standing), "Shift+F8", "", None, "PadLeftTrigger+PadLeftBumper", ""),
        (A(Select), "MouseLeft", "", Some("Space"), "PadSouth, PadRightTrigger", "PadSouth, PadRightTrigger"),
        (A(Order), "MouseRight", "", Some("KeyE"), "PadWest", "PadEast, PadLeftTrigger"),
        (A(Cancel), "Escape, Alt+'w'", "BrowserBack", None, "PadEast", "PadWest"),
        (A(GameMenu), "F12", "", None, "PadLeftTrigger+PadNorth", "PadMenu"),
        (A(Pause), "'p'", "Pause", None, "PadLeftTrigger+PadMenu", ""),
        (A(Faster), "", "NumpadAdd, '+'", None, "PadLeftTrigger+PadUp", ""),
        (A(Slower), "", "NumpadSubtract, '-'", None, "PadLeftTrigger+PadDown", ""),
        (A(GoHome), "'h'", "Home", None, "PadDown", ""),
        (A(Messages), "'n'", "", None, "PadUp", ""),
        (A(MinimapView), "'l'", "", None, "PadView", ""),
        (A(Numbers), "", "", None, "", ""),
        (A(LargeMap), "", "", None, "", ""),
        (A(BuildingSites), "Space", "", Some("KeyQ"), "PadRight", "PadNorth"),
        (A(GoodsMenu), "'i'", "", None, "PadLeftTrigger+PadWest", ""),
        (A(Statistics), "", "F6", None, "PadLeftTrigger+PadView", ""),
        (A(QuickLoad), "F1", "", None, "", ""),
        (A(QuickSave), "F2", "", None, "", ""),
        (A(Chat), "Enter, NumpadEnter", "", None, "", ""),
        (A(TeamChat), "", "Shift+Enter", None, "", ""),
        (A(LastMessage), "", "'g'", None, "", ""),
        (A(NextOfKind), "", "'k'", None, "", ""),
        (A(PreviousOfKind), "", "Shift+'k'", None, "", ""),
        (A(StopWork), "", "'r'", None, "", ""),
        (A(StopWorkOfKind), "", "Shift+'r'", None, "", ""),
        (A(RepeatBuilding), "", "'u'", None, "", ""),
        // (they do nothing without their option)
        (A(Ping), "", "'j'", None, "PadLeftStick", "PadLeftStick"),
        (A(PingAttack), "", "Ctrl+'j'", None, "PadLeftTrigger+PadLeftStick", ""),
        (A(PingDefend), "", "Shift+'j'", None, "PadLeftTrigger+PadRightStick", ""),
        (A(Draw), "", "Alt+'j'", None, "", ""),
        (O(Own::LastPlace), "'b'", "Backspace", None, "PadLeft", ""),
        (O(Own::MainMenu), "'m'", "", None, "PadNorth", ""),
        (O(Own::Names), "'c'", "", None, "PadLeftBumper", ""),
        (O(Own::Productivity), "'s'", "", Some("'o'"), "PadRightBumper", ""),
        (O(Own::Speed), "'v'", "", None, "", ""),
        (O(Own::Keyboard), "F8", "", None, "PadLeftTrigger+PadLeft", ""),
        (O(Own::ReadMe), "F9", "", None, "", ""),
        (O(Own::Music), "F10", "", None, "", ""),
        (O(Own::Quit), "Alt+'q'", "", None, "", ""),
        (O(Own::Bar), "", "", None, "PadMenu", ""),
        (O(Own::Settings), "", "Shift+F12", None, "", ""),
        // (F9 opens a file in the original, and F12 its menu: with the keys of the original this has
        // another one, with those of all games it is on both)
        (O(Own::SkipMinute), "", "Ctrl+F12", None, "", ""),
    ]
};

/// The actions of this game, and the numbers of its own.
#[derive(Clone)]
pub struct Keys {
    pub actions: Actions,
    /// What the player changed.
    pub changes: Controls,
    /// Which keys it begins with.
    pub layout: Layout,
    own: [Action; OWN.len()],
}

impl Default for Keys {
    fn default() -> Self {
        let mut actions = Actions::new();
        let own = OWN.map(|(_, id, label)| actions.add(Context::Match, "s2", id, label, Use::Press));
        Self { actions, changes: Controls::default(), layout: Layout::default(), own }
    }
}

impl Keys {
    /// With what somebody has changed.
    pub fn new(layout: Layout, changes: Controls) -> Self {
        Self { layout, changes, ..Self::default() }
    }

    pub fn action(&self, own: Own) -> Action {
        let place = OWN.iter().position(|o| o.0 == own).unwrap_or(0);
        self.own[place]
    }

    pub fn own(&self, action: Action) -> Option<Own> {
        self.own.iter().position(|&a| a == action).map(|i| OWN[i].0)
    }

    /// It does something in this game.
    pub fn has(&self, action: Action) -> bool {
        TABLE.iter().any(|line| match line.0 {
            Row::A(a) => a == action,
            Row::O(own) => self.action(own) == action,
        })
    }

    /// `extras`: also keys the original does not have. `alone`: for somebody
    /// who has only the keyboard.
    pub fn bindings(&self, pad: PadStyle, extras: bool, alone: bool) -> Bindings {
        let off = |i: &ActionInfo| i.context == Context::Match && !self.has(i.action);
        let own = |extras| self.originals(pad, extras, alone);
        alike::bindings(own, extras, &self.actions, self.layout, &self.changes, &off)
    }

    /// The keys of the table above.
    fn originals(&self, pad: PadStyle, extras: bool, alone: bool) -> Bindings {
        let profile = Profile { game: Game::S2, extras, pad, keyboard_alone: alone, paints: false };
        let mut bindings = Bindings::new(profile, &self.actions);
        let all: Vec<Action> =
            self.actions.list().iter().filter(|i| i.context == Context::Match).map(|i| i.action).collect();
        for action in all {
            bindings.set(Context::Match, action, &[]);
        }
        for &(row, keys, more, own, strategy, mouse) in TABLE {
            let action = match row {
                Row::A(action) => action,
                Row::O(own) => self.action(own),
            };
            let pads = if pad == PadStyle::Strategy { strategy } else { mouse };
            let keys = own.filter(|_| alone).unwrap_or(keys);
            let more = if extras { more } else { "" };
            let chords = [keys, more, pads].into_iter().filter(|list| !list.is_empty());
            let chords: Vec<Chord> = chords.flat_map(|l| Chord::parse_list(l).unwrap_or_default()).collect();
            bindings.set(Context::Match, action, &chords);
        }
        // F12 is the game's menu here, F1 and F2 load and save.
        let mut set = |context, action, chords: &str| {
            bindings.set(context, action, &Chord::parse_list(chords).unwrap_or_default());
        };
        set(Context::Global, Action::Screenshot, if extras { "PrintScreen" } else { "" });
        set(Context::Global, Action::Report, REPORT);
        set(Context::Global, Action::Fullscreen, if pad == PadStyle::Mouse { "F11, PadView" } else { "F11" });
        set(Context::Menu, Action::Details, "PadNorth");
        set(Context::Menu, Action::Extra, "PadWest");
        bindings
    }

    /// The key of the interface that does the same.
    pub fn ui_key(&self, action: Action) -> Option<Key> {
        Some(match action {
            Action::Cancel => Key::Back,
            Action::GameMenu => Key::GameMenu,
            Action::ZoomReset => Key::Zoom,
            Action::Pause => Key::Pause,
            Action::GoHome => Key::Headquarters,
            Action::Messages => Key::Messages,
            Action::MinimapView => Key::Map,
            Action::BuildingSites => Key::Aid,
            Action::GoodsMenu => Key::Stock,
            Action::QuickLoad => Key::Load,
            Action::QuickSave => Key::Save,
            other => match self.own(other)? {
                Own::LastPlace => Key::LastPlace,
                Own::MainMenu => Key::MainMenu,
                Own::Names => Key::Names,
                Own::Productivity => Key::Productivity,
                Own::Speed => Key::Speed,
                Own::Keyboard => Key::Keyboard,
                Own::ReadMe => Key::ReadMe,
                Own::Music => Key::Music,
                Own::Quit => Key::Quit,
                Own::Bar => Key::Bar,
                Own::Settings | Own::SkipMinute => return None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::key::{self, Labels};

    /// With the keys of the original, and with those that every game has.
    fn all() -> impl Iterator<Item = Keys> {
        let layouts = [(false, false), (false, true), (true, false), (true, true)];
        layouts.into_iter().map(|(same, wasd)| Keys::new(Layout { same, wasd }, Controls::default()))
    }

    #[test]
    fn no_key_does_two_things() {
        let mut french = Labels::default();
        for (key, ch) in [(key::Key::KeyQ, 'a'), (key::Key::KeyA, 'q'), (key::Key::KeyW, 'z'), (key::Key::KeyZ, 'w'), (key::Key::Semicolon, 'm'), (key::Key::KeyM, ',')] {
            french.learn(key, ch);
        }
        let mut german = Labels::default();
        german.learn(key::Key::KeyY, 'z');
        german.learn(key::Key::KeyZ, 'y');
        for keys in all() {
            for pad in [PadStyle::Strategy, PadStyle::Mouse] {
                for extras in [false, true] {
                    for alone in [false, true] {
                        let bindings = keys.bindings(pad, extras, alone);
                        // (what is under the left hand is meant by its place)
                        let known = [Some(Labels::default()), Some(german.clone()), (!keys.layout.wasd && !alone).then(|| french.clone())];
                        let clashes: Vec<_> = known.iter().flatten().flat_map(|l| bindings.conflicts(l)).collect();
                        assert_eq!(clashes, [], "{:?} {pad:?} {extras} {alone}", keys.layout);
                    }
                }
            }
        }
    }

    /// Whatever has a key or a button in the original's layout has one in the others.
    #[test]
    fn everything_keeps_a_key() {
        use wusel_input::bindings::Slot;
        for keys in all() {
            for (pad, alone) in [(PadStyle::Strategy, false), (PadStyle::Strategy, true), (PadStyle::Mouse, false)] {
                let (now, before) = (keys.bindings(pad, true, alone), Keys::default().bindings(pad, true, alone));
                for i in keys.actions.list().iter().filter(|i| i.context == Context::Match) {
                    for slot in [Slot::KeysAndMouse, Slot::Pad] {
                        // (whoever has only the keyboard does without the mouse)
                        let counts = |c: &Chord| Slot::of(c) == slot && !(alone && c.input.is_mouse());
                        let has = |b: &Bindings| b.chords(i.context, i.action).iter().any(counts);
                        assert!(has(&now) || !has(&before), "{} {slot:?} {:?} {pad:?} {alone}", i.id, keys.layout);
                    }
                }
            }
        }
    }

    /// With the keys that every game has F9 and F12 are a minute ahead, or nothing; never the file
    /// or the menu. With those of the original they are what they were.
    #[test]
    fn f9_and_f12_skip_a_minute() {
        use wusel_input::chord::Input;
        for keys in all() {
            let does = |extras: bool, key: key::Key, mods: key::Mods| {
                let found = keys.bindings(PadStyle::Strategy, extras, false).find(Context::Match, &[Input::Key(key)], mods, &[]);
                found.iter().map(|f| f.0).collect::<Vec<_>>()
            };
            let minute = keys.action(Own::SkipMinute);
            for (key, original) in [(key::Key::F9, keys.action(Own::ReadMe)), (key::Key::F12, Action::GameMenu)] {
                for extras in [true, false] {
                    let wanted = match (keys.layout.same, extras) {
                        (false, _) => vec![original],
                        (true, true) => vec![minute],
                        (true, false) => vec![],
                    };
                    assert_eq!(does(extras, key, key::Mods::NONE), wanted, "{key:?} {:?} {extras}", keys.layout);
                }
            }
            if !keys.layout.same {
                assert_eq!(does(true, key::Key::F12, key::Mods::CTRL), [minute], "{:?}", keys.layout);
                // (without it, it is F12 as ever)
                assert_eq!(does(false, key::Key::F12, key::Mods::CTRL), [Action::GameMenu], "{:?}", keys.layout);
            }
        }
    }

    #[test]
    fn every_chord_can_be_read() {
        for line in TABLE {
            for chords in [line.1, line.2, line.3.unwrap_or(""), line.4, line.5] {
                assert!(chords.is_empty() || Chord::parse_list(chords).is_some_and(|c| !c.is_empty()), "{chords}");
            }
        }
    }

    /// The original's letters do what the interface says they do.
    #[test]
    fn letters_are_the_originals() {
        let keys = Keys::default();
        let bindings = keys.bindings(PadStyle::Mouse, false, false);
        for letter in "phbnlmcsyzvi".chars() {
            let chord = Chord::parse_list(&format!("'{letter}'")).unwrap()[0];
            let action = bindings.in_context(Context::Match).find(|(_, _, c)| *c == chord).unwrap().0;
            assert_eq!(keys.ui_key(action), Key::for_letter(letter), "{letter}");
        }
    }
}
