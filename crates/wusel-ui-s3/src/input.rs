//! Input without devices: the engine translates mouse, touch, keyboard and
//! controller into these events and gives each player's to that player's
//! interface.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The pointer is at this place of the player's view, in screen pixels
    /// from its top left.
    Moved { x: f32, y: f32 },
    Pressed(Button),
    Released(Button),
    /// Which of these keys are held from now on.
    Held(Mods),
    /// Turned away from the player: positive.
    Wheel(i32),
    /// A letter: for a text field, or a key of the original's.
    Letter(char),
    Key(Key),
    /// Arrow keys or a controller's cross: to the next control.
    Focus(Way),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// Keys that change what a click means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// Keys and buttons by what they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Presses the chosen control. Return, which without a choice opens the
    /// line for writing to others and sends it. Controller: lower button.
    Confirm,
    /// Leaves a question, a page or a mode. Escape; with nothing to leave it
    /// asks whether to quit, as in the original. Controller: right button.
    Back,
    /// The next or previous tab or page. Controller: shoulder buttons.
    Next,
    Previous,
    /// To the panel and back to the map. Controller: start.
    Bar,
    /// Removes the last letter in a text field.
    Erase,

    /// F1 to F3: the panel as at 640 x 480, 800 x 600 or 1024 x 768.
    PanelSize(u8),
    /// F5 and F6: write to all players or to allies.
    ChatAll,
    ChatAllies,
    /// F9: a minute later (alone only).
    SkipMinute,
    Louder,
    Quieter,
    Pause,
    /// Tab: only the wounded ones of those who are selected.
    Wounded,
    /// 1 to 9. With Alt held the selected ones become this group.
    Group(u8),
}

/// The four menus of each main tab, by the original's keyboard.
const TABS: [[char; 4]; 3] = [['q', 'w', 'e', 'r'], ['a', 's', 'd', 'f'], ['z', 'x', 'c', 'v']];

/// Main tab and tab for a letter. German keyboards have Y where others have Z.
pub fn tab_for_letter(c: char) -> Option<(usize, usize)> {
    let c = match c.to_ascii_lowercase() {
        'y' => 'z',
        c => c,
    };
    let at = |row: &[char; 4]| row.iter().position(|k| *k == c);
    TABS.iter().enumerate().find_map(|(main, row)| Some((main, at(row)?)))
}

pub fn letter_for_tab(main: usize, tab: usize) -> Option<char> {
    Some(TABS.get(main)?.get(tab)?.to_ascii_uppercase())
}

impl Key {
    pub fn for_letter(c: char) -> Option<Self> {
        Some(match c.to_ascii_lowercase() {
            'p' => Self::Pause,
            '+' => Self::Louder,
            '-' => Self::Quieter,
            '\t' => Self::Wounded,
            c @ '1'..='9' => Self::Group(c as u8 - b'0'),
            _ => return None,
        })
    }

    /// F1-F12.
    pub fn for_function_key(n: u8) -> Option<Self> {
        Some(match n {
            1..=3 => Self::PanelSize(n - 1),
            5 => Self::ChatAll,
            6 => Self::ChatAllies,
            9 => Self::SkipMinute,
            _ => return None,
        })
    }
}
