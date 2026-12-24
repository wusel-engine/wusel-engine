//! One way to trigger an action: a key with modifiers, a mouse button, the
//! wheel, a controller button alone or with others held.
//!
//! As text: `KeyP`, `Ctrl+Digit1`, `Ctrl+'z'` (the key that types a z on the
//! player's keyboard), `MouseLeft`, `DragRight`, `Shift+WheelUp`, `PadSouth`,
//! `PadLeftTrigger+PadRightStickUp`.

use crate::{
    device::{MouseButton, PadButton},
    key::{Key, Labels, Mods},
    kind::PadKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

pub const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stick {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    /// A key by its place: right for WASD.
    Key(Key),
    /// The key that types this character, lower case: right for Ctrl+Z.
    Char(char),
    Mouse(MouseButton),
    /// Moving the mouse with the button held; together with `Mouse` on the
    /// same button, that one means a click without moving.
    Drag(MouseButton),
    Wheel(Dir),
    Pad(PadButton),
    Stick(Stick, Dir),
}

impl Input {
    pub fn is_pad(self) -> bool {
        matches!(self, Input::Pad(_) | Input::Stick(..))
    }

    pub fn is_mouse(self) -> bool {
        matches!(self, Input::Mouse(_) | Input::Drag(_) | Input::Wheel(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub mods: Mods,
    /// Controller buttons held as modifiers, in ascending order.
    pub hold: [Option<PadButton>; 2],
    pub input: Input,
}

const BUTTONS: [(PadButton, &str); 17] = [
    (PadButton::South, "South"),
    (PadButton::East, "East"),
    (PadButton::West, "West"),
    (PadButton::North, "North"),
    (PadButton::LeftBumper, "LeftBumper"),
    (PadButton::RightBumper, "RightBumper"),
    (PadButton::LeftTrigger, "LeftTrigger"),
    (PadButton::RightTrigger, "RightTrigger"),
    (PadButton::LeftStick, "LeftStick"),
    (PadButton::RightStick, "RightStick"),
    (PadButton::View, "View"),
    (PadButton::Menu, "Menu"),
    (PadButton::Guide, "Guide"),
    (PadButton::Up, "Up"),
    (PadButton::Down, "Down"),
    (PadButton::Left, "Left"),
    (PadButton::Right, "Right"),
];

fn dir_name(d: Dir) -> &'static str {
    match d {
        Dir::Up => "Up",
        Dir::Down => "Down",
        Dir::Left => "Left",
        Dir::Right => "Right",
    }
}

fn dir_from(s: &str) -> Option<Dir> {
    DIRS.into_iter().find(|d| dir_name(*d) == s)
}

fn mouse_name(b: MouseButton) -> String {
    match b {
        MouseButton::Left => "Left".into(),
        MouseButton::Right => "Right".into(),
        MouseButton::Middle => "Middle".into(),
        MouseButton::Back => "Back".into(),
        MouseButton::Forward => "Forward".into(),
        MouseButton::Other(n) => n.to_string(),
    }
}

fn mouse_from(s: &str) -> Option<MouseButton> {
    Some(match s {
        "Left" => MouseButton::Left,
        "Right" => MouseButton::Right,
        "Middle" => MouseButton::Middle,
        "Back" => MouseButton::Back,
        "Forward" => MouseButton::Forward,
        n => MouseButton::Other(n.parse().ok().filter(|n| (6..=32).contains(n))?),
    })
}

fn input_name(i: Input) -> String {
    match i {
        Input::Key(k) => k.name().into(),
        Input::Char(c) => format!("'{c}'"),
        Input::Mouse(b) => format!("Mouse{}", mouse_name(b)),
        Input::Drag(b) => format!("Drag{}", mouse_name(b)),
        Input::Wheel(d) => format!("Wheel{}", dir_name(d)),
        Input::Pad(b) => format!("Pad{}", BUTTONS[b as usize].1),
        Input::Stick(Stick::Left, d) => format!("PadLeftStick{}", dir_name(d)),
        Input::Stick(Stick::Right, d) => format!("PadRightStick{}", dir_name(d)),
    }
}

fn input_from(s: &str) -> Option<Input> {
    if let Some(p) = s.strip_prefix("Pad") {
        if let Some(b) = BUTTONS.iter().find(|b| b.1 == p) {
            return Some(Input::Pad(b.0));
        }
        let left = p.strip_prefix("LeftStick").and_then(dir_from).map(|d| Input::Stick(Stick::Left, d));
        return left.or_else(|| p.strip_prefix("RightStick").and_then(dir_from).map(|d| Input::Stick(Stick::Right, d)));
    }
    if let Some(b) = s.strip_prefix("Mouse").and_then(mouse_from) {
        return Some(Input::Mouse(b));
    }
    if let Some(b) = s.strip_prefix("Drag").and_then(mouse_from) {
        return Some(Input::Drag(b));
    }
    if let Some(d) = s.strip_prefix("Wheel").and_then(dir_from) {
        return Some(Input::Wheel(d));
    }
    Key::from_name(s).map(Input::Key)
}

/// Split at `sep`, but not inside `'…'`.
fn split(s: &str, sep: char) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\'' {
            // the character itself, which may be a quote, and the closing one
            chars.next();
            chars.next();
        } else if c == sep {
            parts.push(&s[start..i]);
            start = i + c.len_utf8();
        }
    }
    parts.push(&s[start..]);
    parts
}

impl Chord {
    pub fn new(input: Input) -> Chord {
        Chord { mods: Mods::NONE, hold: [None; 2], input }
    }

    pub fn with(mut self, mods: Mods) -> Chord {
        self.mods = self.mods.with(mods);
        self
    }

    /// Up to two buttons; more are left out.
    pub fn holding(mut self, buttons: &[PadButton]) -> Chord {
        let mut b = buttons.to_vec();
        b.sort();
        b.dedup();
        self.hold = [b.first().copied(), b.get(1).copied()];
        self
    }

    pub fn holds(&self) -> impl Iterator<Item = PadButton> {
        self.hold.into_iter().flatten()
    }

    /// Of two chords that fit, the one that asks for more wins.
    pub fn weight(&self) -> u32 {
        self.mods.count() + self.holds().count() as u32
    }

    pub fn parse(s: &str) -> Option<Chord> {
        let mut chord: Option<Chord> = None;
        let mut mods = Mods::NONE;
        let mut hold = Vec::new();
        let parts = split(s, '+');
        let last = parts.len() - 1;
        for (i, p) in parts.into_iter().enumerate() {
            let p = p.trim();
            if i < last {
                if let Some(m) = Mods::ALL.iter().find(|m| m.1 == p) {
                    mods = mods.with(m.0);
                } else if let Some(Input::Pad(b)) = input_from(p) {
                    hold.push(b);
                } else {
                    return None;
                }
                continue;
            }
            let mut c = p.strip_prefix('\'').and_then(|p| p.strip_suffix('\'')).unwrap_or_default().chars();
            chord = match (c.next(), c.next()) {
                (Some(ch), None) if !ch.is_control() => Some(Chord::new(Input::Char(ch.to_lowercase().next()?))),
                _ => input_from(p).map(Chord::new),
            };
        }
        if hold.len() > 2 {
            return None;
        }
        chord.map(|c| c.with(mods).holding(&hold))
    }

    /// Several, separated by commas; an empty text is none. `None` if any
    /// part is not understood.
    pub fn parse_list(s: &str) -> Option<Vec<Chord>> {
        if s.trim().is_empty() {
            return Some(Vec::new());
        }
        split(s, ',').into_iter().map(|p| Chord::parse(p.trim())).collect()
    }

    pub fn list_text(chords: &[Chord]) -> String {
        chords.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", ")
    }

    /// For people: with the labels of their own keyboard and controller.
    pub fn label(&self, labels: &Labels, pad: PadKind) -> String {
        self.words(labels, pad, &|_| None)
    }

    /// The same in their language. `say`: what is called differently there, by the name it has
    /// in the player's file (`Space`, `Shift`, `MouseLeft`).
    pub fn words(&self, labels: &Labels, pad: PadKind, say: &dyn Fn(&str) -> Option<String>) -> String {
        let mut parts: Vec<String> =
            Mods::ALL.iter().filter(|m| self.mods.has(m.0)).map(|m| say(m.1).unwrap_or(m.1.into())).collect();
        parts.extend(self.holds().map(|b| pad.label(b).to_string()));
        let known = match self.input {
            // (what is written on a key that types something is the same in every language)
            Input::Key(k) if labels.char_of(k).is_some() => None,
            Input::Char(_) => None,
            input => say(&input_name(input)),
        };
        parts.push(known.unwrap_or_else(|| match self.input {
            Input::Key(k) => labels.label(k),
            Input::Char(c) => c.to_uppercase().collect(),
            Input::Mouse(MouseButton::Left) => "Left click".into(),
            Input::Mouse(MouseButton::Right) => "Right click".into(),
            Input::Mouse(MouseButton::Middle) => "Middle click".into(),
            Input::Mouse(b) => format!("Mouse {}", mouse_name(b).to_lowercase()),
            Input::Drag(b) => format!("Drag {}", mouse_name(b).to_lowercase()),
            Input::Wheel(d) => format!("Wheel {}", dir_name(d).to_lowercase()),
            Input::Pad(b) => pad.label(b).into(),
            Input::Stick(Stick::Left, d) => format!("Left stick {}", dir_name(d).to_lowercase()),
            Input::Stick(Stick::Right, d) => format!("Right stick {}", dir_name(d).to_lowercase()),
        }));
        parts.join(" + ")
    }
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (m, name) in Mods::ALL {
            if self.mods.has(m) {
                write!(f, "{name}+")?;
            }
        }
        for b in self.holds() {
            write!(f, "{}+", input_name(Input::Pad(b)))?;
        }
        f.write_str(&input_name(self.input))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{device::PAD_BUTTONS, key::KEYS};

    #[test]
    fn every_chord_round_trips() {
        let mut inputs: Vec<Input> = KEYS.iter().map(|k| Input::Key(k.0)).collect();
        inputs.extend(PAD_BUTTONS.map(Input::Pad));
        for d in DIRS {
            inputs.extend([Input::Wheel(d), Input::Stick(Stick::Left, d), Input::Stick(Stick::Right, d)]);
        }
        let buttons = [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back];
        for b in buttons.into_iter().chain([MouseButton::Forward, MouseButton::Other(7)]) {
            inputs.extend([Input::Mouse(b), Input::Drag(b)]);
        }
        inputs.extend([',', '+', '\'', 'ö', '-', 'z'].map(Input::Char));
        let mut all = Vec::new();
        for i in inputs {
            for c in [
                Chord::new(i),
                Chord::new(i).with(Mods::CTRL.with(Mods::SHIFT)),
                Chord::new(i).with(Mods::ALT.with(Mods::SUPER)),
                Chord::new(i).holding(&[PadButton::RightTrigger, PadButton::LeftTrigger]),
            ] {
                assert_eq!(Chord::parse(&c.to_string()), Some(c), "{c}");
                all.push(c);
            }
        }
        assert_eq!(Chord::parse_list(&Chord::list_text(&all)), Some(all));
    }

    #[test]
    fn keys_in_words() {
        let german = |name: &str| match name {
            "Shift" => Some("Umschalt".to_string()),
            "Space" => Some("Leertaste".into()),
            "MouseLeft" => Some("Linksklick".into()),
            "KeyA" => Some("never asked".into()),
            _ => None,
        };
        let mut labels = Labels::default();
        labels.learn(crate::key::Key::KeyA, 'q');
        let of = |c: &str| Chord::parse(c).unwrap().words(&labels, PadKind::Xbox, &german);
        assert_eq!(["Shift+Space", "MouseLeft", "KeyA", "'q'", "Ctrl+F5"].map(of), ["Umschalt + Leertaste", "Linksklick", "Q", "Q", "Ctrl + F5"]);
        assert_eq!(Chord::parse("Shift+Space").unwrap().label(&labels, PadKind::Xbox), "Shift + Space");
    }

    #[test]
    fn nonsense_is_refused() {
        for s in ["", "+", "Ctrl+", "Foo", "Ctrl", "KeyA+KeyB", "''", "'ab'", "Mouse3", "MouseX", "PadFoo", "KeyA,"] {
            assert_eq!(Chord::parse(s), None, "{s}");
        }
        assert_eq!(Chord::parse_list(""), Some(vec![]));
        assert_eq!(Chord::parse_list("KeyA, Foo"), None);
        assert_eq!(Chord::parse("PadSouth+PadEast+PadWest+PadNorth"), None);
    }
}
