// SPDX-License-Identifier: GPL-3.0-or-later

//! Which keys and buttons do what. The keys are those of the original, with
//! some more for what it did not have; controllers have one of two layouts.
//! Whoever wants the same keys in every game gets them from
//! [`wusel_input::alike`].

use crate::options::PadStyle;
use wusel_input::action::{Action, ActionInfo, Actions, Context, Use};
use wusel_input::alike::{self, Layout, REPORT};
use wusel_input::bindings::{Bindings, Slot};
use wusel_input::chord::Chord;
use wusel_input::controls::Controls;
use wusel_input::defaults::{Game, Profile};
use wusel_input::kind::PadKind;

/// Actions only this game has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    LastPlace,
    MainMenu,
    Names,
    Status,
    Levels,
    WareNumbers,
    BuildingNumbers,
    SoldierNumbers,
    Objectives,
    Players,
    Help,
    NewsPlace,
    Quit,
    SkipMinute,
}

const OWN: [(Own, &str, &str); 14] = [
    (Own::LastPlace, "wl_last_place", "Back to the last place"),
    (Own::MainMenu, "wl_main_menu", "Main menu"),
    (Own::Names, "wl_names", "Names of buildings"),
    (Own::Status, "wl_status", "Status of buildings"),
    (Own::Levels, "wl_levels", "Levels of soldiers"),
    (Own::WareNumbers, "wl_wares", "Ware statistics"),
    (Own::BuildingNumbers, "wl_buildings", "Building statistics"),
    (Own::SoldierNumbers, "wl_soldiers", "Soldier statistics"),
    (Own::Objectives, "wl_objectives", "Objectives"),
    (Own::Players, "wl_players", "Players"),
    (Own::Help, "wl_help", "Encyclopedia"),
    (Own::NewsPlace, "wl_news_place", "To the place of a message"),
    (Own::Quit, "wl_quit", "End the game"),
    (Own::SkipMinute, "wl_skip_minute", "One minute ahead"),
];

#[derive(Clone, Copy)]
enum Row {
    A(Action),
    O(Own),
}

/// Only where the land is seen in 3D ([`Keys::solid`]).
const SOLID: [Action; 6] = [Action::TurnMap, Action::TurnLeft, Action::TurnRight, Action::TiltUp, Action::TiltDown, Action::Walk];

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
        (A(ZoomIn), "WheelUp, Ctrl+'+', Ctrl+NumpadAdd", "", None, "PadLeftTrigger+PadRightStickUp", "PadRightBumper"),
        (A(ZoomOut), "WheelDown, Ctrl+'-', Ctrl+NumpadSubtract", "", None, "PadLeftTrigger+PadRightStickDown", "PadLeftBumper"),
        (A(ZoomReset), "Ctrl+'0'", "", None, "PadRightStick", "PadRightStick"),
        (A(TurnMap), "DragMiddle", "", Some(""), "", ""),
        (A(TurnLeft), "Ctrl+ArrowLeft", "", None, "PadLeftTrigger+PadRightStickLeft", ""),
        (A(TurnRight), "Ctrl+ArrowRight", "", None, "PadLeftTrigger+PadRightStickRight", ""),
        (A(TiltUp), "Ctrl+ArrowUp", "", None, "", ""),
        (A(TiltDown), "Ctrl+ArrowDown", "", None, "", ""),
        (A(Walk), "'w'", "", Some("Ctrl+KeyW"), "", ""),
        (A(Select), "MouseLeft", "", Some("KeyF"), "PadSouth, PadRightTrigger", "PadSouth, PadRightTrigger"),
        (A(Order), "MouseRight", "", Some("KeyE"), "PadWest", "PadEast, PadLeftTrigger"),
        (A(Cancel), "Escape", "BrowserBack", None, "PadEast", "PadWest"),
        (A(GameMenu), "", "F10", None, "PadLeftTrigger+PadNorth", "PadMenu"),
        (A(Pause), "Pause", "", None, "PadLeftTrigger+PadMenu", ""),
        (A(Faster), "PageUp", "", None, "PadLeftTrigger+PadUp", ""),
        (A(Slower), "PageDown", "", None, "PadLeftTrigger+PadDown", ""),
        (A(NormalSpeed), "Shift+Pause", "", None, "", ""),
        (A(GoHome), "Home", "", None, "PadDown", ""),
        (A(Messages), "'n'", "", None, "PadUp", ""),
        (A(MinimapView), "'m'", "", None, "PadView", ""),
        (A(Numbers), "", "", None, "", ""),
        (A(LargeMap), "", "", None, "", ""),
        (A(BuildingSites), "Space", "", None, "PadRight", "PadNorth"),
        (A(GoodsMenu), "'i'", "", None, "PadLeftTrigger+PadWest", ""),
        (A(Statistics), "'a'", "", Some("F6"), "PadLeftTrigger+PadView", ""),
        (A(QuickLoad), "Ctrl+'l'", "", None, "", ""),
        (A(QuickSave), "Ctrl+'s'", "", None, "", ""),
        (A(Chat), "Enter, NumpadEnter", "", None, "", ""),
        (A(TeamChat), "", "Shift+Enter", None, "", ""),
        (A(SwitchLook), "", "", None, "PadLeftTrigger+PadRight", ""),
        (A(ChooseSize), "", "", None, "", ""),
        (A(NextSize), "", "", None, "", ""),
        (A(PreviousSize), "", "", None, "", ""),
        (A(RelationColours), "", "Shift+F2", None, "", ""),
        (A(Chains), "", "Shift+F1", None, "", ""),
        (A(Standing), "", "Shift+F8", None, "PadLeftTrigger+PadLeftBumper", ""),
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
        (O(Own::LastPlace), "", "Backspace", None, "PadLeft", ""),
        (O(Own::MainMenu), "", "", None, "PadNorth", ""),
        (O(Own::Names), "'c'", "", None, "PadLeftBumper", ""),
        (O(Own::Status), "'s'", "", Some("'q'"), "PadRightBumper", ""),
        (O(Own::Levels), "'l'", "", None, "", ""),
        (O(Own::WareNumbers), "'p'", "", None, "", ""),
        (O(Own::BuildingNumbers), "'b'", "", None, "", ""),
        (O(Own::SoldierNumbers), "'x'", "", None, "", ""),
        (O(Own::Objectives), "'t'", "", None, "", ""),
        (O(Own::Players), "'d'", "", Some("'o'"), "", ""),
        (O(Own::Help), "F1", "", None, "PadLeftTrigger+PadLeft", ""),
        (O(Own::NewsPlace), "'g'", "", None, "", ""),
        (O(Own::Quit), "Ctrl+'q'", "", None, "", ""),
        (O(Own::SkipMinute), "", "F9, F12", None, "", ""),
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
    /// The land is seen in 3D: its view can be turned, and the middle button of the mouse does that.
    pub solid: bool,
    own: [Action; OWN.len()],
}

impl Default for Keys {
    fn default() -> Self {
        let mut actions = Actions::new();
        let own = OWN.map(|(_, id, label)| actions.add(Context::Match, "wl", id, label, Use::Press));
        Self { actions, changes: Controls::default(), layout: Layout::default(), solid: false, own }
    }
}

/// What the original calls the keys that its tutorials speak of.
const NAMES: [(&str, Row); 26] = {
    use Action::*;
    use Row::{A, O};
    [
        ("buildhelp", A(BuildingSites)),
        ("minimap", A(MinimapView)),
        ("encyclopedia", O(Own::Help)),
        ("fullscreen", A(Fullscreen)),
        ("screenshot", A(Screenshot)),
        ("save", A(QuickSave)),
        ("load", A(QuickLoad)),
        ("exit", O(Own::Quit)),
        ("zoom_reset", A(ZoomReset)),
        ("game_showhide_census", O(Own::Names)),
        ("game_showhide_stats", O(Own::Status)),
        ("game_showhide_soldiers", O(Own::Levels)),
        ("game_stats_general", A(Statistics)),
        ("game_stats_wares", O(Own::WareNumbers)),
        ("game_stats_buildings", O(Own::BuildingNumbers)),
        ("game_stats_stock", A(GoodsMenu)),
        ("game_stats_soldiers", O(Own::SoldierNumbers)),
        ("game_objectives", O(Own::Objectives)),
        ("game_diplomacy", O(Own::Players)),
        ("game_messages", A(Messages)),
        ("game_speed_up", A(Faster)),
        ("game_speed_down", A(Slower)),
        ("game_speed_reset", A(NormalSpeed)),
        ("game_pause", A(Pause)),
        ("game_hq", A(GoHome)),
        ("game_msg_goto", O(Own::NewsPlace)),
    ]
};

impl Keys {
    /// With what somebody has changed.
    pub fn new(layout: Layout, changes: Controls) -> Self {
        Self { layout, changes, ..Self::default() }
    }

    /// The key for something, by the original's name for it, as it is written
    /// on a keyboard.
    pub fn shown(&self, name: &str, bindings: &Bindings) -> String {
        // (all steps of the speed have the same key here)
        let name = name.trim_end_matches("_fast").trim_end_matches("_slow");
        if name == "selectall" {
            return "Ctrl+A".into();
        }
        let Some((_, row)) = NAMES.iter().find(|n| n.0 == name) else { return "?".into() };
        let (context, action) = match *row {
            Row::A(a @ (Action::Fullscreen | Action::Screenshot)) => (Context::Global, a),
            Row::A(a) => (Context::Match, a),
            Row::O(own) => (Context::Match, self.action(own)),
        };
        let chord = bindings.hint(context, action, Slot::KeysAndMouse).or(bindings.hint(context, action, Slot::Pad));
        chord.map_or("–".into(), |c| c.label(&Default::default(), PadKind::Xbox))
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
        (self.solid || !SOLID.contains(&action)) && TABLE.iter().any(|line| match line.0 {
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
        let profile = Profile { game: Game::Wl, extras, pad, keyboard_alone: alone, paints: false };
        let mut bindings = Bindings::new(profile, &self.actions);
        let all: Vec<Action> = self.actions.list().iter().filter(|i| i.context == Context::Match).map(|i| i.action).collect();
        for action in all {
            bindings.set(Context::Match, action, &[]);
        }
        for &(row, keys, more, own, strategy, mouse) in TABLE {
            let action = match row {
                Row::A(action) => action,
                Row::O(own) => self.action(own),
            };
            if !self.has(action) {
                continue;
            }
            let pads = if pad == PadStyle::Strategy { strategy } else { mouse };
            let keys = own.filter(|_| alone).unwrap_or(keys);
            let more = if extras && !(self.solid && action == Action::DragMap) { more } else { "" };
            let chords = [keys, more, pads].into_iter().filter(|list| !list.is_empty());
            let chords: Vec<Chord> = chords.flat_map(|l| Chord::parse_list(l).unwrap_or_default()).collect();
            bindings.set(Context::Match, action, &chords);
        }
        let mut set = |context, action, chords: &str| {
            bindings.set(context, action, &Chord::parse_list(chords).unwrap_or_default());
        };
        set(Context::Global, Action::Screenshot, if extras { "F11, PrintScreen" } else { "F11" });
        set(Context::Global, Action::Report, REPORT);
        set(Context::Global, Action::Fullscreen, if extras { "Ctrl+'f', Alt+Enter" } else { "Ctrl+'f'" });
        set(Context::Menu, Action::Details, "PadNorth");
        set(Context::Menu, Action::Extra, "PadWest");
        // (no page of a match shows random maps, and these keys do something else there)
        set(Context::Menu, Action::NextMap, "");
        set(Context::Menu, Action::PreviousMap, "");
        bindings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::key::{Key, Labels};

    /// With the keys of the original, and with those that every game has.
    fn all() -> impl Iterator<Item = Keys> {
        let layouts = [(false, false), (false, true), (true, false), (true, true)];
        let flat = layouts.map(|(same, wasd)| Keys::new(Layout { same, wasd }, Controls::default()));
        let solid = flat.clone().map(|k| Keys { solid: true, ..k });
        flat.into_iter().chain(solid)
    }

    /// In 3D the middle button turns the view and the right one still drags it; without 3D nothing is there for
    /// turning, and the middle button drags as ever.
    #[test]
    fn the_middle_button_turns_only_in_3d() {
        use wusel_input::device::MouseButton as Button;
        use wusel_input::{chord::Input, key::Mods};
        for keys in all() {
            let bindings = keys.bindings(PadStyle::Strategy, true, false);
            let does = |button| {
                let found = bindings.find(Context::Match, &[Input::Drag(button)], Mods::NONE, &[]);
                found.iter().map(|f| f.0).collect::<Vec<_>>()
            };
            assert_eq!(does(Button::Middle), [if keys.solid { Action::TurnMap } else { Action::DragMap }], "{:?}", keys.layout);
            assert_eq!(does(Button::Right), [Action::DragMap], "{:?} {}", keys.layout, keys.solid);
            for action in SOLID {
                assert_eq!(bindings.chords(Context::Match, action).is_empty(), !keys.solid, "{action:?} {:?}", keys.layout);
            }
        }
    }

    #[test]
    fn no_key_does_two_things() {
        let mut french = Labels::default();
        for (key, ch) in [(Key::KeyQ, 'a'), (Key::KeyA, 'q'), (Key::KeyW, 'z'), (Key::KeyZ, 'w'), (Key::Semicolon, 'm'), (Key::KeyM, ',')] {
            french.learn(key, ch);
        }
        let mut german = Labels::default();
        german.learn(Key::KeyY, 'z');
        german.learn(Key::KeyZ, 'y');
        for keys in all() {
            for pad in [PadStyle::Strategy, PadStyle::Mouse] {
                for extras in [false, true] {
                    for alone in [false, true] {
                        let bindings = keys.bindings(pad, extras, alone);
                        // (what is under the left hand is meant by its place)
                        let known = [Some(Labels::default()), Some(german.clone()), (!keys.layout.wasd && !alone).then(|| french.clone())];
                        let mut clashes: Vec<_> = known.iter().flatten().flat_map(|l| bindings.conflicts(l)).collect();
                        // (menus and the editor are not at this table)
                        let elsewhere = |c: Context| matches!(c, Context::Menu | Context::Editor);
                        clashes.retain(|c| !elsewhere(c.context) && !elsewhere(c.other.0));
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
                let original = Keys { solid: keys.solid, ..Keys::default() };
                let (now, before) = (keys.bindings(pad, true, alone), original.bindings(pad, true, alone));
                for i in keys.actions.list().iter().filter(|i| i.context == Context::Match && !(keys.layout.same && alike::WITHOUT.contains(&&*i.id))) {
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

    /// The original has no key for it.
    #[test]
    fn f12_skips_a_minute() {
        use wusel_input::{chord::Input, key::Mods};
        for keys in all() {
            let minute = keys.action(Own::SkipMinute);
            for (key, action) in [(Key::F9, if keys.layout.same { Action::SwitchLook } else { minute }), (Key::F12, minute)] {
                for (extras, does) in [(true, vec![action]), (false, vec![])] {
                    let found = keys.bindings(PadStyle::Strategy, extras, false).find(Context::Match, &[Input::Key(key)], Mods::NONE, &[]);
                    assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), does, "{key:?} {extras} {:?}", keys.layout);
                }
            }
        }
    }

    #[test]
    fn keys_of_the_tutorials() {
        let keys = Keys::default();
        let bindings = keys.bindings(PadStyle::Mouse, false, false);
        let all = ["buildhelp", "game_showhide_census", "game_speed_up_fast", "game_messages", "encyclopedia", "nothing"];
        assert_eq!(all.map(|n| keys.shown(n, &bindings)), ["Space", "C", "PgUp", "N", "F1", "?"]);
    }

    #[test]
    fn every_chord_can_be_read() {
        for line in TABLE {
            for chords in [line.1, line.2, line.3.unwrap_or(""), line.4, line.5] {
                assert!(chords.is_empty() || Chord::parse_list(chords).is_some_and(|c| !c.is_empty()), "{chords}");
            }
        }
    }
}
