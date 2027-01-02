//! Which input the player uses right now (keyboard and mouse, a
//! controller or touch), so screens can show matching button hints and
//! mouse-only features (border scrolling) stay out of a controller's way.

/// The kind of controller, for the shapes and labels of its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadFamily {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
    SteamDeck,
}

/// For the pictures of its buttons that the other games show, too.
impl From<PadFamily> for wusel_input::kind::PadKind {
    fn from(family: PadFamily) -> Self {
        match family {
            PadFamily::Xbox => Self::Xbox,
            PadFamily::PlayStation => Self::PlayStation5,
            PadFamily::Nintendo => Self::SwitchPro,
            PadFamily::SteamDeck => Self::SteamDeck,
        }
    }
}

impl PadFamily {
    /// From a controller's USB vendor (and product) id, when known.
    pub fn from_ids(vendor: u16, _product: u16) -> Option<PadFamily> {
        Some(match vendor {
            0x054c => PadFamily::PlayStation,
            0x057e => PadFamily::Nintendo,
            0x28de => PadFamily::SteamDeck,
            0x045e => PadFamily::Xbox,
            _ => return None,
        })
    }

    /// From a controller's name as the system reports it.
    pub fn from_name(name: &str) -> PadFamily {
        let n = name.to_ascii_lowercase();
        if n.contains("steam deck") || n.contains("valve") {
            PadFamily::SteamDeck
        } else if n.contains("playstation") || n.contains("dualshock") || n.contains("dualsense") || n.contains("sony") {
            PadFamily::PlayStation
        } else if n.contains("nintendo") || n.contains("switch") || n.contains("joy-con") {
            PadFamily::Nintendo
        } else {
            PadFamily::Xbox
        }
    }
}

/// A controller button by its position (the same on every family).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    View,
    Menu,
    Guide,
}

/// A controller's button or d-pad step for a menu that binds them itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadNav {
    Button(PadButton, bool),
    /// D-pad up (−1) or down (1).
    Nav(i32),
    /// D-pad left (−1) or right (1).
    NavX(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    KeyboardMouse,
    Controller,
    Touch,
}

/// Which button hints to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hints {
    /// Controller buttons of this family.
    Pad(PadFamily),
    /// Keys (the player uses the keyboard).
    Keys,
    /// Nothing: mouse and touch point at things.
    None,
}

/// Mouse travel in pixels that counts as using the mouse (less is a
/// bumped desk and does not switch away from the controller).
const MOUSE_SWITCH: f32 = 6.0;

/// Follows the input events and keeps the current mode.
#[derive(Clone, Debug)]
pub struct Tracker {
    mode: InputMode,
    family: PadFamily,
    pads: u32,
    last_was_key: bool,
    travel: f32,
}

impl Tracker {
    /// `touch_device`: a phone or tablet, which starts in touch mode.
    pub fn new(touch_device: bool) -> Tracker {
        Tracker {
            mode: if touch_device { InputMode::Touch } else { InputMode::KeyboardMouse },
            family: PadFamily::default(),
            pads: 0,
            last_was_key: false,
            travel: 0.0,
        }
    }

    pub fn mode(&self) -> InputMode {
        self.mode
    }

    pub fn family(&self) -> PadFamily {
        self.family
    }

    pub fn hints(&self) -> Hints {
        match self.mode {
            InputMode::Controller => Hints::Pad(self.family),
            InputMode::KeyboardMouse if self.last_was_key => Hints::Keys,
            _ => Hints::None,
        }
    }

    pub fn pad_connected(&mut self, family: PadFamily) {
        self.pads += 1;
        self.family = family;
    }

    pub fn pad_disconnected(&mut self) {
        self.pads = self.pads.saturating_sub(1);
    }

    pub fn pad_input(&mut self, family: PadFamily) {
        self.mode = InputMode::Controller;
        self.family = family;
        self.travel = 0.0;
    }

    pub fn key_input(&mut self) {
        self.mode = InputMode::KeyboardMouse;
        self.last_was_key = true;
    }

    pub fn mouse_moved(&mut self, dx: f32, dy: f32) {
        if self.mode == InputMode::KeyboardMouse {
            self.last_was_key = false;
            return;
        }
        self.travel += (dx * dx + dy * dy).sqrt();
        if self.travel >= MOUSE_SWITCH {
            self.mode = InputMode::KeyboardMouse;
            self.last_was_key = false;
            self.travel = 0.0;
        }
    }

    pub fn mouse_button(&mut self) {
        self.mode = InputMode::KeyboardMouse;
        self.last_was_key = false;
        self.travel = 0.0;
    }

    pub fn touch(&mut self) {
        self.mode = InputMode::Touch;
        self.travel = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_follow_input() {
        let mut t = Tracker::new(false);
        assert_eq!(t.mode(), InputMode::KeyboardMouse);
        t.pad_input(PadFamily::PlayStation);
        assert_eq!(t.hints(), Hints::Pad(PadFamily::PlayStation));
        // jitter keeps the controller
        t.mouse_moved(2.0, 1.0);
        assert_eq!(t.mode(), InputMode::Controller);
        t.mouse_moved(5.0, 5.0);
        assert_eq!(t.mode(), InputMode::KeyboardMouse);
        t.key_input();
        assert_eq!(t.hints(), Hints::Keys);
        t.touch();
        assert_eq!(t.hints(), Hints::None);
    }
}
