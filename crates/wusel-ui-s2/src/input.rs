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
    /// Turned away from the player: positive.
    Wheel(i32),
    /// A letter for a text field.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// Keys and buttons by what they do. [`Key::for_letter`] has the original's
/// keyboard layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Presses the chosen control. Controller: lower button.
    Confirm,
    /// The first game's special click on the chosen control. Controller:
    /// upper button.
    Special,
    /// Closes the topmost window. Escape; controller: right button.
    Back,
    /// The next or previous page or tab. Controller: shoulder buttons.
    Next,
    Previous,
    /// To the bar at the bottom of the view and back. Controller: start.
    Bar,
    /// Removes the last letter in a text field.
    Erase,
    /// Deletes the open message.
    Delete,

    Map,
    MainMenu,
    Messages,
    Stock,
    Productivity,
    Headquarters,
    /// Where the player was before the last jump.
    LastPlace,
    Aid,
    Names,
    Zoom,
    Pause,
    Speed,
    Load,
    Save,
    Keyboard,
    ReadMe,
    Music,
    GameMenu,
    Quit,
}

impl Key {
    pub fn for_letter(c: char) -> Option<Self> {
        Some(match c.to_ascii_lowercase() {
            'p' => Self::Pause,
            'h' => Self::Headquarters,
            'b' => Self::LastPlace,
            'n' => Self::Messages,
            'l' => Self::Map,
            'm' => Self::MainMenu,
            ' ' => Self::Aid,
            'c' => Self::Names,
            's' => Self::Productivity,
            'z' | 'y' => Self::Zoom,
            'v' => Self::Speed,
            'i' => Self::Stock,
            _ => return None,
        })
    }

    /// F1-F12.
    pub fn for_function_key(n: u8) -> Option<Self> {
        Some(match n {
            1 => Self::Load,
            2 => Self::Save,
            8 => Self::Keyboard,
            10 | 11 => Self::Music,
            12 => Self::GameMenu,
            _ => return None,
        })
    }
}
