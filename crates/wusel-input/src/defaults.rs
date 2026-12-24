//! The keys and buttons everything has before the player changes them.
//!
//! Tables of `context.action` and its chords. Later tables add to earlier
//! ones, except where `table` says otherwise.

use crate::chord::Chord;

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
}

impl Profile {
    pub fn new(game: Game) -> Profile {
        Profile { game, extras: true, pad: PadStyle::Strategy, keyboard_alone: false }
    }

    /// As close to the original as possible.
    pub fn vanilla(game: Game) -> Profile {
        Profile { game, extras: false, pad: PadStyle::Mouse, keyboard_alone: false }
    }
}

type Table = &'static [(&'static str, &'static str)];

/// Everything outside a match, for all games.
const KEYS: Table = &[
    ("global.fullscreen", "F11"),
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
    ("menu.details", "F1"),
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
    ("takeover.start", "Enter, NumpadEnter"),
    ("takeover.cancel", "Escape, BrowserBack"),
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
    ("editor.drag_map", "DragMiddle"),
    ("editor.zoom_in", "WheelUp"),
    ("editor.zoom_out", "WheelDown"),
    ("editor.zoom_reset", "Ctrl+Digit0"),
    ("editor.paint", "MouseLeft"),
    ("editor.erase", "MouseRight, Ctrl+MouseLeft"),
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

/// Settlers IV: the keys the engine has today.
const KEYS_S4: Table = &[
    ("match.scroll_up", "ArrowUp, KeyW"),
    ("match.scroll_down", "ArrowDown, KeyS"),
    ("match.scroll_left", "ArrowLeft, KeyA"),
    ("match.scroll_right", "ArrowRight, KeyD"),
    ("match.drag_map", "DragRight, DragMiddle"),
    ("match.zoom_in", "WheelUp"),
    ("match.zoom_out", "WheelDown"),
    ("match.select", "MouseLeft"),
    ("match.order", "MouseRight"),
    ("match.order_append", "Shift+MouseRight"),
    ("match.halt", "KeyH"),
    ("match.group_1", "Digit1"),
    ("match.group_2", "Digit2"),
    ("match.group_3", "Digit3"),
    ("match.group_4", "Digit4"),
    ("match.group_5", "Digit5"),
    ("match.group_6", "Digit6"),
    ("match.group_7", "Digit7"),
    ("match.group_8", "Digit8"),
    ("match.group_9", "Digit9"),
    ("match.make_group_1", "Ctrl+Digit1"),
    ("match.make_group_2", "Ctrl+Digit2"),
    ("match.make_group_3", "Ctrl+Digit3"),
    ("match.make_group_4", "Ctrl+Digit4"),
    ("match.make_group_5", "Ctrl+Digit5"),
    ("match.make_group_6", "Ctrl+Digit6"),
    ("match.make_group_7", "Ctrl+Digit7"),
    ("match.make_group_8", "Ctrl+Digit8"),
    ("match.make_group_9", "Ctrl+Digit9"),
    ("match.game_menu", "Escape, BrowserBack"),
    ("match.pause", "KeyP, Pause"),
    ("match.faster", "NumpadAdd, '+'"),
    ("match.slower", "NumpadSubtract, '-'"),
    ("match.chat", "Enter, NumpadEnter"),
    ("match.quick_save", "F5"),
    ("match.quick_load", "F9"),
    ("match.tutorial_next", "Space"),
];

/// To be filled when these games come: their original keys. While a table is
/// empty, the game has those of Settlers IV.
const KEYS_S1: Table = &[];
const KEYS_S2: Table = &[];
const KEYS_S3: Table = &[];

/// For what the originals did not have; none of them may collide with the
/// tables above (tested).
const KEYS_EXTRA: Table = &[
    ("global.screenshot", "F12, PrintScreen"),
    ("match.select_more", "Shift+MouseLeft"),
    ("match.select_soldiers", "Ctrl+KeyA"),
    ("match.next_group", "Tab"),
    ("match.previous_group", "Shift+Tab"),
    ("match.command_wheel", "KeyQ"),
    ("match.build_menu", "F1"),
    ("match.settlers_menu", "F2"),
    ("match.goods_menu", "F3"),
    ("match.military_menu", "F4"),
    ("match.statistics", "F6"),
    ("match.previous_tab", "PageUp"),
    ("match.next_tab", "PageDown"),
    ("match.details", "KeyI"),
    ("match.messages", "KeyJ"),
    ("match.last_message", "Backspace"),
    ("match.go_home", "Home"),
    ("match.minimap_view", "KeyM"),
    ("match.next_of_kind", "KeyN"),
    ("match.previous_of_kind", "Shift+KeyN"),
    ("match.stop_work", "KeyO"),
    ("match.stop_work_of_kind", "Shift+KeyO"),
    ("match.demolish", "Delete"),
    ("match.work_area", "KeyK"),
    ("match.all_work_areas", "Shift+KeyK"),
    ("match.building_sites", "KeyF"),
    ("match.repeat_building", "KeyR"),
    ("match.normal_speed", "NumpadMultiply"),
    ("match.team_chat", "Shift+Enter"),
    ("match.ping", "KeyG"),
    ("match.ping_attack", "Ctrl+KeyG"),
    ("match.ping_defend", "Shift+KeyG"),
    ("match.zoom_reset", "NumpadDivide"),
    // (F7 alone is the clock of Settlers IV)
    ("match.switch_look", "Shift+F7"),
    ("match.chains", "Shift+F1"),
];

/// Instead of the keys above, for a player who has only the keyboard.
const KEYS_ALONE: Table = &[
    ("pointing.pointer_up", "KeyW, ArrowUp"),
    ("pointing.pointer_down", "KeyS, ArrowDown"),
    ("pointing.pointer_left", "KeyA, ArrowLeft"),
    ("pointing.pointer_right", "KeyD, ArrowRight"),
    ("pointing.click", "Space, Enter"),
    ("pointing.right_click", "KeyE"),
    ("match.pointer_up", "KeyW"),
    ("match.pointer_down", "KeyS"),
    ("match.pointer_left", "KeyA"),
    ("match.pointer_right", "KeyD"),
    ("match.scroll_up", "ArrowUp"),
    ("match.scroll_down", "ArrowDown"),
    ("match.scroll_left", "ArrowLeft"),
    ("match.scroll_right", "ArrowRight"),
    ("match.drag_map", ""),
    ("match.zoom_in", "PageUp"),
    ("match.zoom_out", "PageDown"),
    ("match.previous_tab", "Comma"),
    ("match.next_tab", "Period"),
    ("match.select", "Space"),
    ("match.select_more", "Shift+Space"),
    ("match.order", "KeyE"),
    ("match.order_append", "Shift+KeyE"),
    ("match.tutorial_next", ""),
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
    ("takeover.start", "PadSouth"),
    ("takeover.cancel", "PadEast"),
    ("radial.up", "PadLeftStickUp, PadRightStickUp"),
    ("radial.down", "PadLeftStickDown, PadRightStickDown"),
    ("radial.left", "PadLeftStickLeft, PadRightStickLeft"),
    ("radial.right", "PadLeftStickRight, PadRightStickRight"),
    ("radial.choose", "PadSouth"),
    ("radial.cancel", "PadEast"),
    ("radial.previous_page", "PadLeftBumper"),
    ("radial.next_page", "PadRightBumper"),
    ("match.pointer_up", "PadLeftStickUp"),
    ("match.pointer_down", "PadLeftStickDown"),
    ("match.pointer_left", "PadLeftStickLeft"),
    ("match.pointer_right", "PadLeftStickRight"),
    ("match.scroll_up", "PadRightStickUp"),
    ("match.scroll_down", "PadRightStickDown"),
    ("match.scroll_left", "PadRightStickLeft"),
    ("match.scroll_right", "PadRightStickRight"),
    ("match.select", "PadSouth"),
    ("match.game_menu", "PadMenu"),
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

const PAD_STRATEGY: Table = &[
    ("match.zoom_in", "PadLeftTrigger+PadRightStickUp"),
    ("match.zoom_out", "PadLeftTrigger+PadRightStickDown"),
    ("match.zoom_reset", "PadRightStick"),
    ("match.select_more", "PadLeftTrigger+PadSouth"),
    ("match.order", "PadWest"),
    ("match.order_append", "PadLeftTrigger+PadWest"),
    ("match.cancel", "PadEast"),
    ("match.halt", "PadLeftTrigger+PadEast"),
    ("match.command_wheel", "PadRightTrigger"),
    ("match.build_menu", "PadNorth"),
    ("match.details", "PadLeftTrigger+PadNorth"),
    ("match.previous_tab", "PadLeftBumper"),
    ("match.next_tab", "PadRightBumper"),
    ("match.previous_of_kind", "PadLeftTrigger+PadLeftBumper"),
    ("match.next_of_kind", "PadLeftTrigger+PadRightBumper"),
    ("match.previous_group", "PadLeft"),
    ("match.next_group", "PadRight"),
    ("match.last_message", "PadUp"),
    ("match.go_home", "PadDown"),
    ("match.faster", "PadLeftTrigger+PadUp"),
    ("match.slower", "PadLeftTrigger+PadDown"),
    ("match.ping", "PadLeftTrigger+PadRight"),
    ("match.ping_attack", "PadLeftTrigger+PadLeft"),
    ("match.pause", "PadLeftTrigger+PadMenu"),
    ("match.minimap_view", "PadView"),
    ("match.statistics", "PadLeftTrigger+PadView"),
    ("match.building_sites", "PadLeftStick"),
];

/// What the engine's controllers did when they were only a mouse.
const PAD_MOUSE: Table = &[
    ("global.fullscreen", "PadView"),
    ("match.select", "PadRightTrigger"),
    ("match.order", "PadEast, PadLeftTrigger"),
    ("match.scroll_up", "PadUp"),
    ("match.scroll_down", "PadDown"),
    ("match.scroll_left", "PadLeft"),
    ("match.scroll_right", "PadRight"),
    ("match.zoom_in", "PadRightBumper"),
    ("match.zoom_out", "PadLeftBumper"),
];

fn keys_of(game: Game) -> Table {
    let own = match game {
        Game::S1 => KEYS_S1,
        Game::S2 => KEYS_S2,
        Game::S3 => KEYS_S3,
        // (Widelands brings its own, see its table)
        Game::S4 | Game::Wl => KEYS_S4,
    };
    if own.is_empty() { KEYS_S4 } else { own }
}

/// All defaults of a profile. An action may appear more than once.
pub fn table(p: Profile) -> Vec<(&'static str, Vec<Chord>)> {
    let mut rows: Vec<(&str, &str)> = [KEYS, KEYS_EDITOR, keys_of(p.game)].concat();
    if p.extras {
        rows.extend(KEYS_EXTRA);
    }
    if p.keyboard_alone {
        rows.retain(|(id, _)| !KEYS_ALONE.iter().any(|(own, _)| own == id));
        rows.extend(KEYS_ALONE);
    }
    rows.extend(PAD);
    rows.extend(match p.pad {
        PadStyle::Strategy => PAD_STRATEGY,
        PadStyle::Mouse => PAD_MOUSE,
    });
    if p.pad == PadStyle::Mouse {
        // "View" switches to fullscreen everywhere
        rows.retain(|r| *r != ("editor.layers", "PadView"));
    }
    rows.into_iter().map(|(id, chords)| (id, Chord::parse_list(chords).unwrap_or_default())).collect()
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
                        v.push(Profile { game, extras, pad, keyboard_alone });
                    }
                }
            }
        }
        v
    }

    #[test]
    fn tables_name_real_actions_and_chords() {
        let actions = Actions::new();
        let tables = [KEYS, KEYS_EDITOR, KEYS_S1, KEYS_S2, KEYS_S3, KEYS_S4, KEYS_EXTRA, KEYS_ALONE, PAD, PAD_STRATEGY, PAD_MOUSE];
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
