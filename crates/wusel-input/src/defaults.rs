//! The keys and buttons everything has before the player changes them.
//!
//! Tables of `context.action` and its chords. Later tables add to earlier
//! ones, except where `table` says otherwise. What is done in a match is in
//! [`crate::alike`], and each game has a table of its own original.

use crate::{
    alike::{Function, TABLE},
    chord::Chord,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Game {
    S1,
    S2,
    S3,
    S4,
    /// Widelands.
    Wl,
}

pub const GAMES: [Game; 5] = [Game::S1, Game::S2, Game::S3, Game::S4, Game::Wl];

impl Game {
    pub fn id(self) -> &'static str {
        match self {
            Game::S1 => "s1",
            Game::S2 => "s2",
            Game::S3 => "s3",
            Game::S4 => "s4",
            Game::Wl => "wl",
        }
    }

    pub fn from_id(id: &str) -> Option<Game> {
        GAMES.into_iter().find(|g| g.id() == id)
    }
}

/// How a controller works in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadStyle {
    /// Buttons for everything a strategy game needs; the left trigger gives
    /// the other buttons a second meaning.
    Strategy,
    /// The controller is a mouse: A left button, B right button, bumpers
    /// zoom, right stick and D-pad move the map.
    Mouse,
}

/// Which defaults a player has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Profile {
    pub game: Game,
    /// Keys for what the original did not have.
    pub extras: bool,
    pub pad: PadStyle,
    /// The player has the keyboard, but no mouse: keys move the pointer.
    pub keyboard_alone: bool,
    /// Map editor: there is always a tool in the hand, the left button puts down and the right
    /// one takes away. Else the left one selects until a tool is chosen, and the right one moves
    /// the map and puts the tool away.
    pub paints: bool,
}

impl Profile {
    pub fn new(game: Game) -> Profile {
        Profile { game, extras: true, pad: PadStyle::Strategy, keyboard_alone: false, paints: false }
    }

    /// As close to the original as possible.
    pub fn vanilla(game: Game) -> Profile {
        Profile { game, extras: false, pad: PadStyle::Mouse, keyboard_alone: false, paints: true }
    }
}

type Table = &'static [(&'static str, &'static str)];

/// Everything outside a match, for all games. (Matches, and what counts everywhere: `alike`,
/// or the tables of the games.)
const KEYS: Table = &[
    ("menu.up", "ArrowUp"),
    ("menu.down", "ArrowDown"),
    ("menu.left", "ArrowLeft"),
    ("menu.right", "ArrowRight"),
    ("menu.confirm", "Enter, NumpadEnter"),
    ("menu.back", "Escape, BrowserBack, MouseBack"),
    ("menu.previous_tab", "Shift+Tab"),
    ("menu.next_tab", "Tab"),
    ("menu.page_up", "PageUp"),
    ("menu.page_down", "PageDown"),
    ("menu.first", "Home"),
    ("menu.last", "End"),
    // (F1 is the help everywhere)
    ("menu.details", "ContextMenu, Shift+F10"),
    ("menu.help", "F1"),
    ("menu.extra", "F2"),
    ("menu.search", "Ctrl+'f', F3"),
    ("menu.list_up", "WheelUp"),
    ("menu.list_down", "WheelDown"),
    ("menu.click", "MouseLeft"),
    ("menu.right_click", "MouseRight"),
    ("pointing.click", "MouseLeft"),
    ("pointing.right_click", "MouseRight"),
    ("pointing.back", "Escape, BrowserBack"),
    ("pointing.list_up", "WheelUp"),
    ("pointing.list_down", "WheelDown"),
    ("text.done", "Enter, NumpadEnter"),
    ("text.cancel", "Escape, BrowserBack"),
    ("text.delete", "Backspace"),
    ("replay.pause", "Space, KeyP, Pause"),
    ("replay.faster", "Equal, NumpadAdd, BracketRight"),
    ("replay.slower", "Minus, NumpadSubtract, BracketLeft"),
    ("replay.back", "Comma, PageUp"),
    ("replay.forward", "Period, PageDown"),
    ("replay.view", "KeyV, Tab"),
    ("replay.bar", "KeyO"),
    ("takeover.start", "Enter, NumpadEnter"),
    ("takeover.cancel", "Escape, BrowserBack"),
    // (as in many programs that play films)
    ("past.ten_back", "Alt+ArrowLeft"),
    ("past.ten_forward", "Alt+ArrowRight"),
    ("past.minute_back", "Alt+PageUp"),
    ("past.minute_forward", "Alt+PageDown"),
    ("past.second_back", "Shift+Alt+ArrowLeft"),
    ("past.second_forward", "Shift+Alt+ArrowRight"),
    ("past.step_back", "Alt+Comma"),
    ("past.step_forward", "Alt+Period"),
    ("past.present", "Alt+End"),
    ("past.bar", "Alt+KeyB"),
    ("past.lab", "Alt+KeyN"),
    ("lab.put", "Enter"),
    ("lab.away", "Escape"),
    ("radial.up", "ArrowUp"),
    ("radial.down", "ArrowDown"),
    ("radial.left", "ArrowLeft"),
    ("radial.right", "ArrowRight"),
    ("radial.choose", "MouseLeft, Enter"),
    ("radial.cancel", "MouseRight, Escape, BrowserBack"),
    ("radial.previous_page", "WheelUp, PageUp"),
    ("radial.next_page", "WheelDown, PageDown"),
];

const KEYS_EDITOR: Table = &[
    ("editor.scroll_up", "ArrowUp"),
    ("editor.scroll_down", "ArrowDown"),
    ("editor.scroll_left", "ArrowLeft"),
    ("editor.scroll_right", "ArrowRight"),
    ("editor.drag_map", "DragRight, DragMiddle"),
    ("editor.zoom_in", "WheelUp"),
    ("editor.zoom_out", "WheelDown"),
    ("editor.zoom_reset", "Ctrl+Digit0"),
    ("editor.paint", "MouseLeft"),
    ("editor.erase", "Ctrl+MouseLeft"),
    ("editor.drop_tool", "MouseRight"),
    ("editor.paint_line", "Shift+MouseLeft"),
    ("editor.pick", "'i', MouseMiddle"),
    ("editor.brush_bigger", "Shift+WheelUp, '+', NumpadAdd"),
    ("editor.brush_smaller", "Shift+WheelDown, '-', NumpadSubtract"),
    ("editor.stronger", "Ctrl+WheelUp"),
    ("editor.weaker", "Ctrl+WheelDown"),
    ("editor.tool_wheel", "KeyQ"),
    ("editor.terrain_wheel", "KeyE"),
    ("editor.next_tool", "Tab"),
    ("editor.previous_tool", "Shift+Tab"),
    ("editor.search", "Ctrl+'f', F3"),
    ("editor.undo", "Ctrl+'z'"),
    ("editor.redo", "Ctrl+'y', Ctrl+Shift+'z'"),
    ("editor.copy", "Ctrl+'c'"),
    ("editor.cut", "Ctrl+'x'"),
    ("editor.paste", "Ctrl+'v'"),
    ("editor.delete_selected", "Delete"),
    ("editor.select_all", "Ctrl+'a'"),
    ("editor.layers", "'l'"),
    ("editor.check_map", "F4"),
    ("editor.try_map", "F5"),
    ("editor.save_map", "Ctrl+'s'"),
    ("editor.open_map", "Ctrl+'o'"),
    ("editor.cancel", "Escape, BrowserBack"),
    ("editor.menu", "F10"),
    ("editor.tool_1", "Digit1"),
    ("editor.tool_2", "Digit2"),
    ("editor.tool_3", "Digit3"),
    ("editor.tool_4", "Digit4"),
    ("editor.tool_5", "Digit5"),
    ("editor.tool_6", "Digit6"),
    ("editor.tool_7", "Digit7"),
    ("editor.tool_8", "Digit8"),
    ("editor.tool_9", "Digit9"),
];

/// Instead of these for whoever wants the mouse to work as in the editors of the originals.
const EDITOR_PAINTS: Table = &[
    ("editor.drag_map", "DragMiddle"),
    ("editor.erase", "MouseRight, Ctrl+MouseLeft"),
    ("editor.drop_tool", ""),
];

/// Instead of the keys above, for a player who has only the keyboard.
const KEYS_ALONE: Table = &[
    ("pointing.pointer_up", "KeyW, ArrowUp"),
    ("pointing.pointer_down", "KeyS, ArrowDown"),
    ("pointing.pointer_left", "KeyA, ArrowLeft"),
    ("pointing.pointer_right", "KeyD, ArrowRight"),
    ("pointing.click", "Space, Enter"),
    ("pointing.right_click", "KeyE"),
    ("editor.pointer_up", "KeyW"),
    ("editor.pointer_down", "KeyS"),
    ("editor.pointer_left", "KeyA"),
    ("editor.pointer_right", "KeyD"),
    ("editor.drag_map", ""),
    ("editor.zoom_in", "PageUp"),
    ("editor.zoom_out", "PageDown"),
    ("editor.paint", "Space"),
    ("editor.erase", "KeyX"),
    ("editor.paint_line", "Shift+Space"),
    ("editor.brush_bigger", "'+', NumpadAdd"),
    ("editor.brush_smaller", "'-', NumpadSubtract"),
    ("editor.stronger", "Period"),
    ("editor.weaker", "Comma"),
    ("editor.pick", "'i'"),
];

/// Controller, outside a match and in the editor.
const PAD: Table = &[
    ("menu.up", "PadUp, PadLeftStickUp"),
    ("menu.down", "PadDown, PadLeftStickDown"),
    ("menu.left", "PadLeft, PadLeftStickLeft"),
    ("menu.right", "PadRight, PadLeftStickRight"),
    ("menu.confirm", "PadSouth"),
    ("menu.back", "PadEast"),
    ("menu.previous_tab", "PadLeftBumper"),
    ("menu.next_tab", "PadRightBumper"),
    ("menu.page_up", "PadLeftTrigger"),
    ("menu.page_down", "PadRightTrigger"),
    ("menu.details", "PadNorth"),
    ("menu.extra", "PadWest"),
    ("menu.search", "PadLeftStick"),
    ("menu.list_up", "PadRightStickUp"),
    ("menu.list_down", "PadRightStickDown"),
    ("pointing.pointer_up", "PadLeftStickUp"),
    ("pointing.pointer_down", "PadLeftStickDown"),
    ("pointing.pointer_left", "PadLeftStickLeft"),
    ("pointing.pointer_right", "PadLeftStickRight"),
    ("pointing.click", "PadSouth, PadRightTrigger"),
    ("pointing.right_click", "PadEast, PadLeftTrigger"),
    ("pointing.back", "PadMenu"),
    ("pointing.list_up", "PadRightStickUp, PadUp"),
    ("pointing.list_down", "PadRightStickDown, PadDown"),
    ("text.done", "PadMenu"),
    ("text.cancel", "PadEast"),
    ("text.delete", "PadWest"),
    ("replay.pause", "PadSouth"),
    ("replay.faster", "PadRightBumper"),
    ("replay.slower", "PadLeftBumper"),
    ("replay.back", "PadLeft"),
    ("replay.forward", "PadRight"),
    ("replay.view", "PadNorth"),
    ("replay.bar", "PadUp"),
    ("takeover.start", "PadSouth"),
    ("takeover.cancel", "PadEast"),
    ("past.bar", "PadRightTrigger+PadRightStick"),
    ("lab.put", "PadSouth"),
    ("lab.away", "PadEast"),
    ("radial.up", "PadLeftStickUp, PadRightStickUp"),
    ("radial.down", "PadLeftStickDown, PadRightStickDown"),
    ("radial.left", "PadLeftStickLeft, PadRightStickLeft"),
    ("radial.right", "PadLeftStickRight, PadRightStickRight"),
    ("radial.choose", "PadSouth"),
    ("radial.cancel", "PadEast"),
    ("radial.previous_page", "PadLeftBumper"),
    ("radial.next_page", "PadRightBumper"),
    ("editor.pointer_up", "PadLeftStickUp"),
    ("editor.pointer_down", "PadLeftStickDown"),
    ("editor.pointer_left", "PadLeftStickLeft"),
    ("editor.pointer_right", "PadLeftStickRight"),
    ("editor.scroll_up", "PadRightStickUp"),
    ("editor.scroll_down", "PadRightStickDown"),
    ("editor.scroll_left", "PadRightStickLeft"),
    ("editor.scroll_right", "PadRightStickRight"),
    ("editor.zoom_in", "PadLeftTrigger+PadRightStickUp"),
    ("editor.zoom_out", "PadLeftTrigger+PadRightStickDown"),
    ("editor.zoom_reset", "PadRightStick"),
    ("editor.paint", "PadSouth"),
    ("editor.erase", "PadWest"),
    ("editor.paint_line", "PadLeftTrigger+PadSouth"),
    ("editor.pick", "PadNorth"),
    ("editor.brush_bigger", "PadRightBumper"),
    ("editor.brush_smaller", "PadLeftBumper"),
    ("editor.stronger", "PadLeftTrigger+PadRightBumper"),
    ("editor.weaker", "PadLeftTrigger+PadLeftBumper"),
    ("editor.tool_wheel", "PadRightTrigger"),
    ("editor.terrain_wheel", "PadLeftTrigger+PadRightTrigger"),
    ("editor.next_tool", "PadDown"),
    ("editor.previous_tool", "PadUp"),
    ("editor.undo", "PadLeft"),
    ("editor.redo", "PadRight"),
    ("editor.layers", "PadView"),
    ("editor.cancel", "PadEast"),
    ("editor.menu", "PadMenu"),
];

/// Settlers III and IV have armies to lead, the others have not: these share buttons of
/// a controller.
const LEADS: &[&str] = &["match.next_group", "match.previous_group", "match.build_menu"];
const LEADS_NOT: &[&str] = &["match.building_sites", "match.messages"];

/// All defaults of a profile. An action may appear more than once.
pub fn table(p: Profile) -> Vec<(&'static str, Vec<Chord>)> {
    let mut rows: Vec<(&str, &str)> = [KEYS, KEYS_EDITOR].concat();
    for (_, instead) in [(p.paints, EDITOR_PAINTS), (p.keyboard_alone, KEYS_ALONE)].into_iter().filter(|i| i.0) {
        rows.retain(|(id, _)| !instead.iter().any(|(own, _)| own == id));
        rows.extend(instead);
    }
    rows.extend(PAD);
    if p.pad == PadStyle::Mouse {
        // "View" switches to fullscreen everywhere
        rows.retain(|r| *r != ("editor.layers", "PadView"));
    }
    let rows = rows.into_iter().map(|(id, chords)| (id, Chord::parse_list(chords).unwrap_or_default()));
    let not_here = if matches!(p.game, Game::S3 | Game::S4) { LEADS_NOT } else { LEADS };
    let chords = move |f: &Function| f.chords(p).into_iter().filter(|c| !(c.input.is_pad() && not_here.contains(&f.id))).collect();
    rows.chain(TABLE.iter().flat_map(|f| f.names().iter().map(move |n| (*n, chords(f))))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{action::Actions, bindings::Bindings, key::Labels};

    fn profiles() -> Vec<Profile> {
        let mut v = Vec::new();
        for game in GAMES {
            for extras in [false, true] {
                for pad in [PadStyle::Strategy, PadStyle::Mouse] {
                    for keyboard_alone in [false, true] {
                        v.push(Profile { game, extras, pad, keyboard_alone, paints: !extras });
                    }
                }
            }
        }
        v
    }

    #[test]
    fn tables_name_real_actions_and_chords() {
        let actions = Actions::new();
        let tables = [KEYS, KEYS_EDITOR, KEYS_ALONE, PAD];
        for (id, chords) in tables.concat() {
            assert!(actions.by_id(id).is_some(), "{id}");
            assert!(Chord::parse_list(chords).is_some(), "{id}: {chords}");
        }
    }

    #[test]
    fn defaults_have_no_conflicts() {
        let actions = Actions::new();
        for p in profiles() {
            let b = Bindings::new(p, &actions);
            assert_eq!(b.conflicts(&Labels::default()), [], "{p:?}");
        }
    }

    /// Whoever has only a controller, or only a keyboard, can do the basics.
    #[test]
    fn basics_are_bound() {
        use crate::{action::Action as A, action::Context as C, bindings::Slot};
        let actions = Actions::new();
        for p in profiles() {
            let b = Bindings::new(p, &actions);
            let need = [
                (C::Menu, A::Up),
                (C::Menu, A::Confirm),
                (C::Menu, A::Back),
                (C::Pointing, A::Click),
                (C::Text, A::Confirm),
                (C::Match, A::Select),
                (C::Match, A::Order),
                (C::Match, A::ScrollUp),
                (C::Match, A::ZoomIn),
                (C::Match, A::GameMenu),
                (C::Editor, A::Paint),
                (C::Editor, A::Erase),
                (C::Editor, A::GameMenu),
            ];
            for (c, a) in need {
                for slot in [Slot::KeysAndMouse, Slot::Pad] {
                    assert!(b.hint(c, a, slot).is_some(), "{p:?} {c:?} {a:?} {slot:?}");
                }
            }
            if p.keyboard_alone {
                let mouse: Vec<_> = b.in_context(C::Match).filter(|(_, _, c)| c.input.is_mouse()).collect();
                assert_eq!(mouse, [], "{p:?}");
            }
        }
    }
}
