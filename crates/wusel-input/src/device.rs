//! What a device is and what it reports.

use crate::{entry::Entry, key::Key, kind::PadKind};

/// A device for the length of the program: it keeps its number when it is
/// unplugged and comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(pub u32);

/// The keyboard (all keyboards are one).
pub const KEYBOARD: DeviceId = DeviceId(0);
/// The system's pointer, moved by all mice and touchpads together.
pub const MOUSE: DeviceId = DeviceId(1);
/// The touch screen.
pub const TOUCH: DeviceId = DeviceId(2);
/// The first number for controllers and single mice.
pub(crate) const FIRST_FREE: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Touch,
    Pad,
}

/// What is known about a device.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub kind: DeviceKind,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    /// The controller's kind, a player's own choice included.
    pub pad: PadKind,
    /// The same text for the same device in every run, for the settings
    /// file. It holds no serial number, only a hash of it.
    pub key: String,
    pub connected: bool,
    pub rumble: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    /// Further buttons, counted from 6.
    Other(u8),
}

/// A controller's button by its place, the same on every controller. What is
/// printed on it depends on the `PadKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    LeftStick,
    RightStick,
    /// Left of the middle (View, Share, −).
    View,
    /// Right of the middle (Menu, Options, +).
    Menu,
    Guide,
    Up,
    Down,
    Left,
    Right,
}

pub const PAD_BUTTONS: [PadButton; 17] = [
    PadButton::South,
    PadButton::East,
    PadButton::West,
    PadButton::North,
    PadButton::LeftBumper,
    PadButton::RightBumper,
    PadButton::LeftTrigger,
    PadButton::RightTrigger,
    PadButton::LeftStick,
    PadButton::RightStick,
    PadButton::View,
    PadButton::Menu,
    PadButton::Guide,
    PadButton::Up,
    PadButton::Down,
    PadButton::Left,
    PadButton::Right,
];

/// Sticks: −1 left/up to 1 right/down, as on the screen. Triggers: 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

pub const PAD_AXES: [PadAxis; 6] = [
    PadAxis::LeftX,
    PadAxis::LeftY,
    PadAxis::RightX,
    PadAxis::RightY,
    PadAxis::LeftTrigger,
    PadAxis::RightTrigger,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    /// The system took the finger away (a system gesture, a call).
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    Connected,
    Disconnected,
    /// A key by its place, with the character the player's layout gives it.
    Key { key: Key, ch: Option<char>, down: bool, repeat: bool },
    /// Typed text, for text fields.
    Text(String),
    /// What the keyboard on the screen of a phone says besides.
    Entry(Entry),
    Button { button: MouseButton, down: bool },
    /// A mouse moved by its own counts (several mice).
    Motion { dx: f32, dy: f32 },
    /// The system's pointer is at this place of the window, in pixels, and
    /// has moved this far.
    Cursor { x: f32, y: f32, dx: f32, dy: f32 },
    /// Steps of the wheel, up and right positive; touchpads send parts.
    Wheel { dx: f32, dy: f32 },
    Pad { button: PadButton, down: bool },
    Axis { axis: PadAxis, value: f32 },
    Touch { finger: u64, phase: TouchPhase, x: f32, y: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub device: DeviceId,
    pub kind: EventKind,
}
