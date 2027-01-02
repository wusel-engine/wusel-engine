// SPDX-License-Identifier: GPL-3.0-or-later

//! Which keys and buttons do what. The keys are those of the original, with
//! some more for what it did not have; controllers have one of two layouts.
//! Whoever wants the same keys in every game gets them from
//! [`wusel_input::alike`].

use crate::options::PadStyle;
use wusel_input::action::{Action, ActionInfo, Actions, Context, Use};
use wusel_input::alike::{self, Layout, REPORT_BESIDE};
use wusel_input::bindings::Bindings;
use wusel_input::chord::Chord;
use wusel_input::controls::Controls;
use wusel_input::defaults::{Game, Profile};
use wusel_ui_s3::input::{Key, Mods};
use wusel_ui_s3::kinds::House;

/// Actions only this game has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// Selects all of the same kind near the one that is clicked,
    SelectKind,
    /// or everybody.
    SelectNear,
    /// Go there without fighting on the way.
    Straight,
    /// There and back again; specialists work there.
    Patrol,
    Wounded,
    /// The selected ones become the first group that is free.
    KeepGroup,
    LastPlace,
    NextPlace,
    /// To the panel, and back to the map.
    Bar,
    Louder,
    Quieter,
    /// The next minute at once.
    SkipMinute,
    Settings,
    /// Everything one can look up.
    Help,
    /// The panel as at the original's three sizes of the screen.
    Panel(u8),
    /// A page: main tab and tab.
    Page(u8, u8),
}

const OWN: [(Own, &str, &str, Use); 29] = [
    (Own::SelectKind, "s3_select_kind", "Select all of a kind", Use::Hold),
    (Own::SelectNear, "s3_select_near", "Select everybody nearby", Use::Hold),
    (Own::Straight, "s3_straight", "Go there without fighting", Use::Press),
    (Own::Patrol, "s3_patrol", "Patrol, or work there", Use::Press),
    (Own::Wounded, "s3_wounded", "Only the wounded ones", Use::Press),
    (Own::KeepGroup, "s3_keep_group", "Make a new group", Use::Press),
    (Own::LastPlace, "s3_last_place", "Back to the last place", Use::Press),
    (Own::NextPlace, "s3_next_place", "Forward to the next place", Use::Press),
    (Own::Bar, "s3_bar", "To the panel and back", Use::Press),
    (Own::Louder, "s3_louder", "Louder", Use::Press),
    (Own::Quieter, "s3_quieter", "Quieter", Use::Press),
    (Own::SkipMinute, "s3_skip_minute", "One minute ahead", Use::Press),
    (Own::Settings, "s3_settings", "Settings", Use::Press),
    (Own::Help, "s3_help", "Help", Use::Press),
    (Own::Panel(0), "s3_panel_small", "Small panel", Use::Press),
    (Own::Panel(1), "s3_panel_medium", "Medium panel", Use::Press),
    (Own::Panel(2), "s3_panel_large", "Large panel", Use::Press),
    (Own::Page(0, 0), "s3_build_resources", "Buildings: raw materials", Use::Press),
    (Own::Page(0, 1), "s3_build_food", "Buildings: food", Use::Press),
    (Own::Page(0, 2), "s3_build_military", "Buildings: military", Use::Press),
    (Own::Page(0, 3), "s3_build_others", "Buildings: others", Use::Press),
    (Own::Page(1, 0), "s3_stock", "Goods in stock", Use::Press),
    (Own::Page(1, 1), "s3_tools", "Tools and weapons", Use::Press),
    (Own::Page(1, 2), "s3_shares", "Distribution of goods", Use::Press),
    (Own::Page(1, 3), "s3_transport", "Order of transport", Use::Press),
    (Own::Page(2, 0), "s3_population", "Settlers", Use::Press),
    (Own::Page(2, 1), "s3_professions", "Professions", Use::Press),
    (Own::Page(2, 2), "s3_soldiers", "Soldiers", Use::Press),
    (Own::Page(2, 3), "s3_production", "Production", Use::Press),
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
        // The wheel turns lists of the panel, too.
        (A(ZoomIn), "WheelUp", "", Some("PageUp"), "PadLeftTrigger+PadRightStickUp", "PadRightBumper"),
        (A(ZoomOut), "WheelDown", "", Some("PageDown"), "PadLeftTrigger+PadRightStickDown", "PadLeftBumper"),
        (A(ZoomReset), "", "NumpadDivide", None, "PadRightStick", "PadRightStick"),
        // (in 3D, see `SOLID`)
        (A(TurnMap), "DragMiddle", "", Some(""), "", ""),
        (A(TurnLeft), "Ctrl+ArrowLeft", "", None, "PadLeftTrigger+PadRightStickLeft", ""),
        (A(TurnRight), "Ctrl+ArrowRight", "", None, "PadLeftTrigger+PadRightStickRight", ""),
        (A(TiltUp), "Ctrl+ArrowUp", "", None, "", ""),
        (A(TiltDown), "Ctrl+ArrowDown", "", None, "", ""),
        (A(Walk), "Ctrl+'w'", "", Some("Ctrl+KeyW"), "", ""),
        // (does nothing without its option)
        (A(SwitchLook), "F7", "", None, "PadLeftTrigger+PadRight", ""),
        (A(ChooseSize), "", "", None, "", ""),
        (A(NextSize), "", "", None, "", ""),
        (A(PreviousSize), "", "", None, "", ""),
        (A(RelationColours), "", "Shift+F2", None, "", ""),
        (A(Chains), "Shift+F1", "", None, "", ""),
        (A(Standing), "Shift+F8", "", None, "PadRightTrigger+PadRightStick", ""),
        (A(Select), "MouseLeft", "", Some("Space"), "PadSouth", "PadSouth, PadRightTrigger"),
        (A(SelectMore), "Shift+MouseLeft", "", Some("Shift+Space"), "PadLeftTrigger+PadSouth", ""),
        (O(Own::SelectKind), "Alt+MouseLeft", "", Some("Alt+Space"), "PadRightTrigger+PadSouth", ""),
        (O(Own::SelectNear), "Ctrl+MouseLeft", "", Some("Ctrl+Space"), "PadRightTrigger+PadNorth", ""),
        (A(Order), "MouseRight", "", Some("KeyE"), "PadWest", "PadEast, PadLeftTrigger"),
        (A(OrderAppend), "Shift+MouseRight", "", Some("Shift+KeyE"), "PadLeftTrigger+PadWest", ""),
        (O(Own::Straight), "Ctrl+MouseRight", "", Some("Ctrl+KeyE"), "PadRightTrigger+PadWest", ""),
        (O(Own::Patrol), "Alt+MouseRight", "", Some("Alt+KeyE"), "PadRightTrigger+PadEast", ""),
        (A(Cancel), "Escape", "BrowserBack", None, "PadEast", "PadWest"),
        (A(Halt), "", "'h'", None, "PadLeftTrigger+PadEast", ""),
        (A(SelectSoldiers), "", "Ctrl+'a'", None, "PadLeftBumper", ""),
        (O(Own::Wounded), "Tab", "", None, "PadRightTrigger+PadLeftBumper", ""),
        (A(NextOfKind), "", "'n'", None, "PadRightBumper", ""),
        (A(PreviousOfKind), "", "Shift+'n'", None, "", ""),
        (A(NextGroup), "", "", None, "PadRight", ""),
        (A(PreviousGroup), "", "", None, "PadLeft", ""),
        (O(Own::KeepGroup), "", "'g'", None, "PadRightTrigger+PadRight", ""),
        (A(BuildMenu), "", "", None, "PadNorth", "PadNorth"),
        (O(Own::Bar), "", "F4", None, "PadMenu", "PadMenu"),
        (A(GameMenu), "", "F10", None, "PadLeftTrigger+PadNorth", ""),
        (A(MinimapView), "", "'m'", None, "PadView", "PadView"),
        // (does nothing without its option)
        (A(Statistics), "", "F8", None, "PadLeftTrigger+PadView", ""),
        (A(Numbers), "", "", None, "", ""),
        (A(LargeMap), "", "", None, "", ""),
        (A(LastMessage), "", "Backspace", None, "PadUp", ""),
        // (they do nothing without their option)
        (A(Ping), "", "'j'", None, "PadLeftStick", "PadLeftStick"),
        (A(PingAttack), "", "Ctrl+'j'", None, "PadLeftTrigger+PadLeftStick", ""),
        (A(PingDefend), "", "Shift+'j'", None, "PadLeftTrigger+PadRightStick", ""),
        (A(Draw), "", "Alt+'j'", None, "", ""),
        (A(GoHome), "", "Home", None, "PadDown", ""),
        (O(Own::LastPlace), "", "'b'", None, "PadRightTrigger+PadDown", ""),
        (O(Own::NextPlace), "", "Shift+'b'", None, "", ""),
        (A(WorkArea), "", "'k'", None, "PadRightTrigger+PadUp", ""),
        (A(AllWorkAreas), "", "Shift+'k'", None, "", ""),
        // (as the options for signs and ranges say)
        (A(AllSigns), "", "Ctrl+'k'", None, "", ""),
        (A(StopWork), "", "'o'", None, "", ""),
        (A(StopWorkOfKind), "", "Shift+'o'", None, "", ""),
        (A(RepeatBuilding), "", "'u'", None, "", ""),
        (A(Demolish), "", "Delete", None, "", ""),
        (A(Pause), "'p'", "Pause", None, "PadLeftTrigger+PadMenu", ""),
        (A(Faster), "", "Ctrl+NumpadAdd, Ctrl+'+'", None, "PadLeftTrigger+PadUp", ""),
        (A(Slower), "", "Ctrl+NumpadSubtract, Ctrl+'-'", None, "PadLeftTrigger+PadDown", ""),
        (O(Own::Louder), "'+', NumpadAdd", "", None, "", ""),
        (O(Own::Quieter), "'-', NumpadSubtract", "", None, "", ""),
        (A(Chat), "F5, Enter, NumpadEnter", "", None, "", ""),
        (A(TeamChat), "F6", "Shift+Enter", None, "", ""),
        (A(QuickSave), "", "Ctrl+'s'", None, "", ""),
        (O(Own::SkipMinute), "F9", "F12", None, "PadRightTrigger+PadMenu", ""),
        (O(Own::Settings), "", "", None, "", ""),
        (O(Own::Help), "", "Ctrl+F1", None, "PadRightTrigger+PadLeftStick", ""),
        (O(Own::Panel(0)), "F1", "", None, "", ""),
        (O(Own::Panel(1)), "F2", "", None, "", ""),
        (O(Own::Panel(2)), "F3", "", None, "", ""),
        // Whoever has no mouse needs these letters for the pointer.
        (O(Own::Page(0, 0)), "'q'", "", Some(""), "", ""),
        (O(Own::Page(0, 1)), "'w'", "", Some(""), "", ""),
        (O(Own::Page(0, 2)), "'e'", "", Some(""), "", ""),
        (O(Own::Page(0, 3)), "'r'", "", Some(""), "", ""),
        (O(Own::Page(1, 0)), "'a'", "", Some(""), "", ""),
        (O(Own::Page(1, 1)), "'s'", "", Some(""), "", ""),
        (O(Own::Page(1, 2)), "'d'", "", Some(""), "", ""),
        (O(Own::Page(1, 3)), "'f'", "", Some(""), "", ""),
        (O(Own::Page(2, 0)), "'z', 'y'", "", Some("'z'"), "", ""),
        (O(Own::Page(2, 1)), "'x'", "", None, "", ""),
        (O(Own::Page(2, 2)), "'c'", "", None, "", ""),
        (O(Own::Page(2, 3)), "'v'", "", None, "", ""),
    ]
};

/// What only the land in 3D needs.
const SOLID: [Action; 6] =
    [Action::TurnMap, Action::TurnLeft, Action::TurnRight, Action::TiltUp, Action::TiltDown, Action::Walk];

/// The actions of this game, and the numbers of its own.
#[derive(Clone)]
pub struct Keys {
    pub actions: Actions,
    /// What the player changed.
    pub changes: Controls,
    /// Which keys it begins with.
    pub layout: Layout,
    /// The land is shown in 3D, where one can turn it, too.
    pub solid: bool,
    own: [Action; OWN.len()],
    /// To place a building at once; none has a key of its own.
    houses: Vec<(House, Action)>,
}

/// The name of the action that places a building, after `s3_place_`.
pub fn name_of(house: House) -> String {
    house.0.name().to_lowercase()
}

impl Default for Keys {
    fn default() -> Self {
        let mut actions = Actions::new();
        let own = OWN.map(|(_, id, label, usage)| actions.add(Context::Match, "s3", id, label, usage));
        let place = |house| {
            let name = name_of(house);
            let label = format!("Build: {}", name.replace('_', " "));
            (house, actions.add(Context::Match, "s3-place", &format!("s3_place_{name}"), &label, Use::Press))
        };
        let houses = House::all().chain([House::STONE_MINE]).map(place).collect();
        Self { actions, changes: Controls::default(), layout: Layout::default(), solid: false, own, houses }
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

    /// The building that is placed with this.
    pub fn house(&self, action: Action) -> Option<House> {
        self.houses.iter().find(|h| h.1 == action).map(|h| h.0)
    }

    /// It does something in this game.
    pub fn has(&self, action: Action) -> bool {
        if SOLID.contains(&action) {
            return self.solid;
        }
        matches!(action, Action::Group(1..=9) | Action::MakeGroup(1..=9))
            || self.house(action).is_some()
            || TABLE.iter().any(|line| match line.0 {
                Row::A(a) => a == action,
                Row::O(own) => self.action(own) == action,
            })
    }

    /// `more`: also keys the original does not have. `alone`: for somebody who
    /// has only the keyboard.
    pub fn bindings(&self, pad: PadStyle, more: bool, alone: bool) -> Bindings {
        let off = |i: &ActionInfo| i.context == Context::Match && !self.has(i.action);
        let own = |more| self.originals(pad, more, alone);
        alike::bindings(own, more, &self.actions, self.layout, &self.changes, &off)
    }

    /// The keys of the table above.
    fn originals(&self, pad: PadStyle, more: bool, alone: bool) -> Bindings {
        let profile = Profile { game: Game::S3, extras: more, pad, keyboard_alone: alone, paints: false };
        let mut bindings = Bindings::new(profile, &self.actions);
        let all: Vec<Action> =
            self.actions.list().iter().filter(|i| i.context == Context::Match).map(|i| i.action).collect();
        for action in all {
            bindings.set(Context::Match, action, &[]);
        }
        let read = |list: &str| if list.is_empty() { Vec::new() } else { Chord::parse_list(list).unwrap_or_default() };
        for &(row, keys, extra, own, strategy, mouse) in TABLE {
            let action = match row {
                Row::A(action) => action,
                Row::O(own) => self.action(own),
            };
            if !self.has(action) {
                continue;
            }
            let pads = if pad == PadStyle::Strategy { strategy } else { mouse };
            let keys = own.filter(|_| alone).unwrap_or(keys);
            let extra = if more && !(self.solid && action == Action::DragMap) { extra } else { "" };
            let chords: Vec<Chord> = [keys, extra, pads].into_iter().flat_map(read).collect();
            bindings.set(Context::Match, action, &chords);
        }
        for n in 1..=9 {
            bindings.set(Context::Match, Action::Group(n), &read(&format!("Digit{n}")));
            let more = if more { format!(", Ctrl+Digit{n}") } else { String::new() };
            bindings.set(Context::Match, Action::MakeGroup(n), &read(&format!("Alt+Digit{n}{more}")));
        }
        let mut set = |context, action, chords: &str| bindings.set(context, action, &read(chords));
        set(Context::Global, Action::Screenshot, if more { "PrintScreen" } else { "" });
        set(Context::Global, Action::Report, REPORT_BESIDE);
        set(Context::Global, Action::Fullscreen, if more { "F11, Alt+Enter" } else { "F11" });
        // While a page is open in a small view.
        set(Context::Menu, Action::Details, "PadNorth");
        set(Context::Menu, Action::Extra, "PadWest");
        // (no page of a match shows random maps, and these keys do something else there)
        set(Context::Menu, Action::NextMap, "");
        set(Context::Menu, Action::PreviousMap, "");
        bindings
    }

    /// The key of the interface that does the same.
    pub fn ui_key(&self, action: Action) -> Option<Key> {
        Some(match action {
            Action::Cancel => Key::Back,
            Action::Pause => Key::Pause,
            Action::Chat => Key::ChatAll,
            Action::TeamChat => Key::ChatAllies,
            Action::Group(n) => Key::Group(n),
            other => match self.own(other)? {
                Own::Wounded => Key::Wounded,
                Own::Bar => Key::Bar,
                Own::Louder => Key::Louder,
                Own::SkipMinute => Key::SkipMinute,
                Own::Quieter => Key::Quieter,
                Own::Panel(n) => Key::PanelSize(n),
                _ => return None,
            },
        })
    }

    /// What a click means besides pointing: the button, and the keys that would
    /// be held for it in the original. `true`: the left one.
    pub fn click(&self, action: Action) -> Option<(bool, Mods)> {
        let none = Mods::default();
        let (shift, ctrl, alt) =
            (Mods { shift: true, ..none }, Mods { ctrl: true, ..none }, Mods { alt: true, ..none });
        Some(match action {
            Action::Select | Action::Click => (true, none),
            Action::SelectMore => (true, shift),
            Action::Order | Action::RightClick => (false, none),
            Action::OrderAppend => (false, shift),
            other => match self.own(other)? {
                Own::SelectKind => (true, alt),
                Own::SelectNear => (true, ctrl),
                Own::Straight => (false, ctrl),
                Own::Patrol => (false, alt),
                _ => return None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::key::{self, Labels};
    use wusel_ui_s3::input::tab_for_letter;

    /// With the keys of the original, and with those that every game has.
    fn all() -> impl Iterator<Item = Keys> {
        let layouts = [(false, false), (false, true), (true, false), (true, true)];
        let all = layouts.into_iter().flat_map(|layout| [(layout, false), (layout, true)]);
        all.map(|((same, wasd), solid)| Keys { solid, ..Keys::new(Layout { same, wasd }, Controls::default()) })
    }

    /// In 3D the middle button turns the view, and only there.
    #[test]
    fn the_middle_button_turns_only_in_3d() {
        use wusel_input::{chord::Input, device::MouseButton as Button};
        for keys in all() {
            for more in [false, true] {
                let bindings = keys.bindings(PadStyle::Strategy, more, false);
                let does = |button| {
                    let found = bindings.find(Context::Match, &[Input::Drag(button)], key::Mods::NONE, &[]);
                    found.iter().map(|f| f.0).collect::<Vec<_>>()
                };
                assert_eq!(does(Button::Middle).contains(&Action::TurnMap), keys.solid, "{:?} {more}", keys.layout);
                assert_eq!(does(Button::Middle).contains(&Action::DragMap), !keys.solid && (more || keys.layout.same));
                assert_eq!(does(Button::Right), [Action::DragMap], "{:?} {}", keys.layout, keys.solid);
                for action in SOLID {
                    let none = bindings.chords(Context::Match, action).is_empty();
                    assert_eq!(none, !keys.solid, "{action:?} {:?} {more}", keys.layout);
                }
            }
        }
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
                for more in [false, true] {
                    for alone in [false, true] {
                        let bindings = keys.bindings(pad, more, alone);
                        // (what is under the left hand is meant by its place)
                        let known = [Some(Labels::default()), Some(german.clone()), (!keys.layout.wasd && !alone).then(|| french.clone())];
                        let clashes: Vec<_> = known.iter().flatten().flat_map(|l| bindings.conflicts(l)).collect();
                        assert_eq!(clashes, [], "{:?} {pad:?} {more} {alone}", keys.layout);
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

    #[test]
    fn f12_skips_a_minute() {
        use wusel_input::{chord::Input, key::{Key, Mods}};
        for keys in all() {
            let minute = keys.action(Own::SkipMinute);
            for (key, action) in [(Key::F9, if keys.layout.same { Action::SwitchLook } else { minute }), (Key::F12, minute)] {
                let does = keys.bindings(PadStyle::Strategy, true, false).find(Context::Match, &[Input::Key(key)], Mods::NONE, &[]);
                assert_eq!(does.iter().map(|f| f.0).collect::<Vec<_>>(), [action], "{key:?} {:?}", keys.layout);
            }
        }
    }

    /// As in Settlers IV, where the original has it: to the last message.
    #[test]
    fn space_goes_to_the_last_message() {
        use wusel_input::{chord::Input, key::{Key, Mods}};
        for keys in all().into_iter().filter(|k| k.layout.same) {
            for (alone, action) in [(false, Action::LastMessage), (true, Action::Select)] {
                let does = keys.bindings(PadStyle::Strategy, true, alone).find(Context::Match, &[Input::Key(Key::Space)], Mods::NONE, &[]);
                assert_eq!(does.iter().map(|f| f.0).collect::<Vec<_>>(), [action], "{alone} {:?}", keys.layout);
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

    #[test]
    fn own_actions_have_their_numbers() {
        let keys = Keys::default();
        for (own, ..) in OWN {
            assert_eq!(keys.own(keys.action(own)), Some(own));
        }
    }

    #[test]
    fn each_building_can_have_a_key() {
        let mut keys = Keys::default();
        let mut all: Vec<_> = keys.houses.iter().map(|h| name_of(h.0)).collect();
        let count = all.len();
        all.sort();
        all.dedup();
        assert_eq!((all.len(), count > 40), (count, true));
        let sawmill = keys.houses.iter().find(|h| name_of(h.0) == "sawmill").unwrap().1;
        keys.changes = Controls::parse("s3.keys.match.s3_place_sawmill = Ctrl+'q'");
        let bindings = keys.bindings(PadStyle::Mouse, true, false);
        let chord = Chord::parse("Ctrl+'q'").unwrap();
        assert_eq!(bindings.chords(Context::Match, sawmill), [chord]);
        assert_eq!(keys.house(sawmill).map(name_of).as_deref(), Some("sawmill"));
    }

    /// The original's letters do what the interface says they do.
    #[test]
    fn letters_are_the_originals() {
        let keys = Keys::default();
        let bindings = keys.bindings(PadStyle::Mouse, false, false);
        let action = |text: &str| {
            let chord = Chord::parse_list(text).unwrap()[0];
            bindings.in_context(Context::Match).find(|(_, _, c)| *c == chord).unwrap().0
        };
        for letter in "qwerasdfzyxcv".chars() {
            let (main, tab) = tab_for_letter(letter).unwrap();
            assert_eq!(keys.own(action(&format!("'{letter}'"))), Some(Own::Page(main as u8, tab as u8)), "{letter}");
        }
        for letter in "p+-".chars() {
            assert_eq!(keys.ui_key(action(&format!("'{letter}'"))), Key::for_letter(letter), "{letter}");
        }
        for n in [1u8, 2, 3, 5, 6] {
            assert_eq!(keys.ui_key(action(&format!("F{n}"))), Key::for_function_key(n), "F{n}");
        }
        assert_eq!(keys.ui_key(action("Tab")), Key::for_letter('\t'));
        assert_eq!(keys.ui_key(action("Digit4")), Key::for_letter('4'));
    }
}
