//! Keys by their place on the keyboard, named as in the web's
//! `KeyboardEvent.code` (and winit's `KeyCode`), and what the player's own
//! keyboard prints on them.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR,
    KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6,
    Digit7, Digit8, Digit9, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18,
    F19, F20, F21, F22, F23, F24, Escape, Enter, Space, Tab, Backspace, Insert, Delete, Home, End, PageUp,
    PageDown, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, ShiftLeft, ShiftRight, ControlLeft, ControlRight,
    AltLeft, AltRight, SuperLeft, SuperRight, CapsLock, NumLock, ScrollLock, PrintScreen, Pause, ContextMenu,
    Backquote, Minus, Equal, BracketLeft, BracketRight, Backslash, Semicolon, Quote, Comma, Period, Slash,
    IntlBackslash, IntlRo, IntlYen, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
    Numpad8, Numpad9, NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide, NumpadDecimal, NumpadEnter,
    NumpadEqual, NumpadComma, BrowserBack,
}

/// Every key with its name in the settings file and the label of a US keyboard.
pub const KEYS: [(Key, &str, &str); 122] = [
    (Key::KeyA, "KeyA", "A"),
    (Key::KeyB, "KeyB", "B"),
    (Key::KeyC, "KeyC", "C"),
    (Key::KeyD, "KeyD", "D"),
    (Key::KeyE, "KeyE", "E"),
    (Key::KeyF, "KeyF", "F"),
    (Key::KeyG, "KeyG", "G"),
    (Key::KeyH, "KeyH", "H"),
    (Key::KeyI, "KeyI", "I"),
    (Key::KeyJ, "KeyJ", "J"),
    (Key::KeyK, "KeyK", "K"),
    (Key::KeyL, "KeyL", "L"),
    (Key::KeyM, "KeyM", "M"),
    (Key::KeyN, "KeyN", "N"),
    (Key::KeyO, "KeyO", "O"),
    (Key::KeyP, "KeyP", "P"),
    (Key::KeyQ, "KeyQ", "Q"),
    (Key::KeyR, "KeyR", "R"),
    (Key::KeyS, "KeyS", "S"),
    (Key::KeyT, "KeyT", "T"),
    (Key::KeyU, "KeyU", "U"),
    (Key::KeyV, "KeyV", "V"),
    (Key::KeyW, "KeyW", "W"),
    (Key::KeyX, "KeyX", "X"),
    (Key::KeyY, "KeyY", "Y"),
    (Key::KeyZ, "KeyZ", "Z"),
    (Key::Digit0, "Digit0", "0"),
    (Key::Digit1, "Digit1", "1"),
    (Key::Digit2, "Digit2", "2"),
    (Key::Digit3, "Digit3", "3"),
    (Key::Digit4, "Digit4", "4"),
    (Key::Digit5, "Digit5", "5"),
    (Key::Digit6, "Digit6", "6"),
    (Key::Digit7, "Digit7", "7"),
    (Key::Digit8, "Digit8", "8"),
    (Key::Digit9, "Digit9", "9"),
    (Key::F1, "F1", "F1"),
    (Key::F2, "F2", "F2"),
    (Key::F3, "F3", "F3"),
    (Key::F4, "F4", "F4"),
    (Key::F5, "F5", "F5"),
    (Key::F6, "F6", "F6"),
    (Key::F7, "F7", "F7"),
    (Key::F8, "F8", "F8"),
    (Key::F9, "F9", "F9"),
    (Key::F10, "F10", "F10"),
    (Key::F11, "F11", "F11"),
    (Key::F12, "F12", "F12"),
    (Key::F13, "F13", "F13"),
    (Key::F14, "F14", "F14"),
    (Key::F15, "F15", "F15"),
    (Key::F16, "F16", "F16"),
    (Key::F17, "F17", "F17"),
    (Key::F18, "F18", "F18"),
    (Key::F19, "F19", "F19"),
    (Key::F20, "F20", "F20"),
    (Key::F21, "F21", "F21"),
    (Key::F22, "F22", "F22"),
    (Key::F23, "F23", "F23"),
    (Key::F24, "F24", "F24"),
    (Key::Escape, "Escape", "Esc"),
    (Key::Enter, "Enter", "Enter"),
    (Key::Space, "Space", "Space"),
    (Key::Tab, "Tab", "Tab"),
    (Key::Backspace, "Backspace", "Back"),
    (Key::Insert, "Insert", "Ins"),
    (Key::Delete, "Delete", "Del"),
    (Key::Home, "Home", "Home"),
    (Key::End, "End", "End"),
    (Key::PageUp, "PageUp", "PgUp"),
    (Key::PageDown, "PageDown", "PgDn"),
    (Key::ArrowUp, "ArrowUp", "Up"),
    (Key::ArrowDown, "ArrowDown", "Down"),
    (Key::ArrowLeft, "ArrowLeft", "Left"),
    (Key::ArrowRight, "ArrowRight", "Right"),
    (Key::ShiftLeft, "ShiftLeft", "Shift"),
    (Key::ShiftRight, "ShiftRight", "Right Shift"),
    (Key::ControlLeft, "ControlLeft", "Ctrl"),
    (Key::ControlRight, "ControlRight", "Right Ctrl"),
    (Key::AltLeft, "AltLeft", "Alt"),
    (Key::AltRight, "AltRight", "Right Alt"),
    (Key::SuperLeft, "SuperLeft", "Super"),
    (Key::SuperRight, "SuperRight", "Right Super"),
    (Key::CapsLock, "CapsLock", "Caps"),
    (Key::NumLock, "NumLock", "Num"),
    (Key::ScrollLock, "ScrollLock", "ScrLk"),
    (Key::PrintScreen, "PrintScreen", "PrtSc"),
    (Key::Pause, "Pause", "Pause"),
    (Key::ContextMenu, "ContextMenu", "Menu"),
    (Key::Backquote, "Backquote", "`"),
    (Key::Minus, "Minus", "-"),
    (Key::Equal, "Equal", "="),
    (Key::BracketLeft, "BracketLeft", "["),
    (Key::BracketRight, "BracketRight", "]"),
    (Key::Backslash, "Backslash", "\\"),
    (Key::Semicolon, "Semicolon", ";"),
    (Key::Quote, "Quote", "'"),
    (Key::Comma, "Comma", ","),
    (Key::Period, "Period", "."),
    (Key::Slash, "Slash", "/"),
    (Key::IntlBackslash, "IntlBackslash", "<"),
    (Key::IntlRo, "IntlRo", "Ro"),
    (Key::IntlYen, "IntlYen", "Yen"),
    (Key::Numpad0, "Numpad0", "Num 0"),
    (Key::Numpad1, "Numpad1", "Num 1"),
    (Key::Numpad2, "Numpad2", "Num 2"),
    (Key::Numpad3, "Numpad3", "Num 3"),
    (Key::Numpad4, "Numpad4", "Num 4"),
    (Key::Numpad5, "Numpad5", "Num 5"),
    (Key::Numpad6, "Numpad6", "Num 6"),
    (Key::Numpad7, "Numpad7", "Num 7"),
    (Key::Numpad8, "Numpad8", "Num 8"),
    (Key::Numpad9, "Numpad9", "Num 9"),
    (Key::NumpadAdd, "NumpadAdd", "Num +"),
    (Key::NumpadSubtract, "NumpadSubtract", "Num -"),
    (Key::NumpadMultiply, "NumpadMultiply", "Num *"),
    (Key::NumpadDivide, "NumpadDivide", "Num /"),
    (Key::NumpadDecimal, "NumpadDecimal", "Num ."),
    (Key::NumpadEnter, "NumpadEnter", "Num Enter"),
    (Key::NumpadEqual, "NumpadEqual", "Num ="),
    (Key::NumpadComma, "NumpadComma", "Num ,"),
    (Key::BrowserBack, "BrowserBack", "Back"),
];

impl Key {
    pub fn name(self) -> &'static str {
        KEYS[self as usize].1
    }

    pub fn from_name(name: &str) -> Option<Key> {
        KEYS.iter().find(|k| k.1 == name).map(|k| k.0)
    }

    /// The label on a US keyboard.
    pub fn us_label(self) -> &'static str {
        KEYS[self as usize].2
    }

    /// The character of the key on a US keyboard, if it types one.
    pub fn us_char(self) -> Option<char> {
        let mut c = self.us_label().chars();
        match (c.next(), c.next()) {
            (Some(ch), None) => Some(ch.to_ascii_lowercase()),
            _ => None,
        }
    }

    pub fn is_modifier(self) -> bool {
        Mods::of(self) != Mods::NONE
    }
}

/// Shift, Ctrl, Alt and Super; left and right count the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mods(pub u8);

impl Mods {
    pub const NONE: Mods = Mods(0);
    pub const CTRL: Mods = Mods(1);
    pub const SHIFT: Mods = Mods(2);
    pub const ALT: Mods = Mods(4);
    pub const SUPER: Mods = Mods(8);
    /// In the order they are written.
    pub const ALL: [(Mods, &'static str); 4] =
        [(Mods::CTRL, "Ctrl"), (Mods::SHIFT, "Shift"), (Mods::ALT, "Alt"), (Mods::SUPER, "Super")];

    /// The modifier a key is, or none.
    pub fn of(key: Key) -> Mods {
        match key {
            Key::ControlLeft | Key::ControlRight => Mods::CTRL,
            Key::ShiftLeft | Key::ShiftRight => Mods::SHIFT,
            Key::AltLeft | Key::AltRight => Mods::ALT,
            Key::SuperLeft | Key::SuperRight => Mods::SUPER,
            _ => Mods::NONE,
        }
    }

    pub fn has(self, other: Mods) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn with(self, other: Mods) -> Mods {
        Mods(self.0 | other.0)
    }

    pub fn count(self) -> u32 {
        self.0.count_ones()
    }
}

/// What the player's keyboard prints on its keys. The systems do not tell
/// this in advance, so it is learned from the keys as they are pressed;
/// until then the US labels are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Labels(BTreeMap<Key, char>);

impl Labels {
    /// A key was pressed without modifiers and gave this character.
    pub fn learn(&mut self, key: Key, ch: char) {
        // the number block and named keys keep their own labels
        if key.us_char().is_some() && !ch.is_control() && !ch.is_whitespace() {
            self.0.insert(key, ch);
        }
    }

    /// The character a key gives without modifiers.
    pub fn char_of(&self, key: Key) -> Option<char> {
        self.0.get(&key).copied().or_else(|| key.us_char())
    }

    pub fn label(&self, key: Key) -> String {
        match self.0.get(&key) {
            // "ß" has no single capital letter
            Some(c) if c.to_uppercase().count() == 1 => c.to_uppercase().collect(),
            Some(c) => c.to_string(),
            None => key.us_label().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_in_order_and_names_are_unique() {
        for (i, (k, name, _)) in KEYS.iter().enumerate() {
            assert_eq!(*k as usize, i, "{name}");
            assert_eq!(Key::from_name(name), Some(*k));
            assert_eq!(format!("{k:?}"), *name);
        }
    }

    #[test]
    fn labels_follow_the_layout() {
        let mut l = Labels::default();
        assert_eq!(l.label(Key::KeyZ), "Z");
        // a German keyboard
        l.learn(Key::KeyZ, 'y');
        l.learn(Key::Minus, 'ß');
        l.learn(Key::Numpad1, '1');
        assert_eq!(l.label(Key::KeyZ), "Y");
        assert_eq!(l.label(Key::Minus), "ß");
        assert_eq!(l.label(Key::Numpad1), "Num 1");
    }
}
