//! Which controller it is; that decides the pictures of its buttons.
//!
//! The numbers are the USB vendor and product ids the controllers report,
//! as listed in SDL's `usb_ids.h`.

use crate::device::PadButton;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadKind {
    Xbox,
    PlayStation4,
    PlayStation5,
    SwitchPro,
    /// Both halves used as one controller.
    JoyCons,
    /// One half alone, held sideways.
    JoyConLeft,
    JoyConRight,
    /// Steam Deck and Steam Controller.
    SteamDeck,
    /// Unknown: buttons are shown by their place.
    #[default]
    Generic,
}

pub const PAD_KINDS: [PadKind; 9] = [
    PadKind::Xbox,
    PadKind::PlayStation4,
    PadKind::PlayStation5,
    PadKind::SwitchPro,
    PadKind::JoyCons,
    PadKind::JoyConLeft,
    PadKind::JoyConRight,
    PadKind::SteamDeck,
    PadKind::Generic,
];

/// The virtual controller Steam makes when it translates a real one.
pub const STEAM_VIRTUAL: (u16, u16) = (0x28de, 0x11ff);

impl PadKind {
    /// The name in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            PadKind::Xbox => "xbox",
            PadKind::PlayStation4 => "playstation4",
            PadKind::PlayStation5 => "playstation5",
            PadKind::SwitchPro => "switch-pro",
            PadKind::JoyCons => "joycons",
            PadKind::JoyConLeft => "joycon-left",
            PadKind::JoyConRight => "joycon-right",
            PadKind::SteamDeck => "steam-deck",
            PadKind::Generic => "generic",
        }
    }

    pub fn from_id(id: &str) -> Option<PadKind> {
        PAD_KINDS.into_iter().find(|k| k.id() == id)
    }

    /// From the ids first, then the name.
    pub fn detect(vendor: u16, product: u16, name: &str) -> PadKind {
        PadKind::from_ids(vendor, product).unwrap_or_else(|| PadKind::from_name(name))
    }

    fn from_ids(vendor: u16, product: u16) -> Option<PadKind> {
        Some(match (vendor, product) {
            (0x054c, 0x0ce6 | 0x0df2) => PadKind::PlayStation5,
            (0x054c, 0x0268 | 0x05c4 | 0x05c5 | 0x09cc | 0x0ba0) => PadKind::PlayStation4,
            // the original Switch and its successor
            (0x057e, 0x2006 | 0x2067) => PadKind::JoyConLeft,
            (0x057e, 0x2007 | 0x2066) => PadKind::JoyConRight,
            (0x057e, 0x2008 | 0x200e | 0x2068) => PadKind::JoyCons,
            (0x057e, _) => PadKind::SwitchPro,
            // Steam's virtual controller has the buttons of an Xbox one
            STEAM_VIRTUAL => PadKind::Xbox,
            (0x28de, _) => PadKind::SteamDeck,
            (0x045e, _) => PadKind::Xbox,
            _ => return None,
        })
    }

    fn from_name(name: &str) -> PadKind {
        let n = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        if has(&["steam deck", "steam controller"]) {
            PadKind::SteamDeck
        } else if has(&["dualsense", "ps5", "playstation 5"]) {
            PadKind::PlayStation5
        } else if has(&["dualshock", "ps4", "ps3", "playstation"]) || n == "wireless controller" {
            // "Wireless Controller" is all the DualShock 4 says about itself
            PadKind::PlayStation4
        } else if has(&["joy-con", "joycon"]) {
            // "Nintendo Switch Left Joy-Con", "Joy-Con (R)", "… Combined Joy-Cons"
            if has(&["left", "(l)"]) && !has(&["right", "(r)", "(l/r)"]) {
                PadKind::JoyConLeft
            } else if has(&["right", "(r)"]) && !has(&["left", "(l/r)"]) {
                PadKind::JoyConRight
            } else {
                PadKind::JoyCons
            }
        } else if has(&["nintendo", "switch", "pro controller"]) {
            PadKind::SwitchPro
        } else if has(&["xbox", "x-box", "xinput", "microsoft"]) {
            PadKind::Xbox
        } else {
            PadKind::Generic
        }
    }

    /// A and B change places compared to the others: the right button says
    /// "A" and confirms.
    pub fn confirms_right(self) -> bool {
        matches!(
            self,
            PadKind::SwitchPro | PadKind::JoyCons | PadKind::JoyConLeft | PadKind::JoyConRight
        )
    }

    /// What is printed on a button, for texts ("Press LB"). The pictures
    /// are in `icon`.
    pub fn label(self, b: PadButton) -> &'static str {
        use PadButton as B;
        use PadKind as K;
        match b {
            B::Up => return "D-pad up",
            B::Down => return "D-pad down",
            B::Left => return "D-pad left",
            B::Right => return "D-pad right",
            B::Guide => return "Home",
            _ => {}
        }
        let i = match b {
            B::South => 0,
            B::East => 1,
            B::West => 2,
            B::North => 3,
            B::LeftBumper => 4,
            B::RightBumper => 5,
            B::LeftTrigger => 6,
            B::RightTrigger => 7,
            B::LeftStick => 8,
            B::RightStick => 9,
            B::View => 10,
            _ => 11,
        };
        let row = match self {
            K::Xbox => ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "LS", "RS", "View", "Menu"],
            K::PlayStation4 => {
                ["Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "L3", "R3", "Share", "Options"]
            }
            K::PlayStation5 => {
                ["Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "L3", "R3", "Create", "Options"]
            }
            K::SwitchPro | K::JoyCons | K::JoyConLeft | K::JoyConRight => {
                ["B", "A", "Y", "X", "L", "R", "ZL", "ZR", "LS", "RS", "Minus", "Plus"]
            }
            K::SteamDeck => ["A", "B", "X", "Y", "L1", "R1", "L2", "R2", "L3", "R3", "View", "Menu"],
            K::Generic => [
                "Bottom button",
                "Right button",
                "Left button",
                "Top button",
                "L1",
                "R1",
                "L2",
                "R2",
                "L3",
                "R3",
                "Select",
                "Start",
            ],
        };
        row[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_from_ids_and_names() {
        let id = |v, p| PadKind::detect(v, p, "whatever");
        assert_eq!(id(0x045e, 0x0b13), PadKind::Xbox);
        assert_eq!(id(0x054c, 0x09cc), PadKind::PlayStation4);
        assert_eq!(id(0x054c, 0x0df2), PadKind::PlayStation5);
        assert_eq!(id(0x057e, 0x2009), PadKind::SwitchPro);
        assert_eq!(id(0x057e, 0x2069), PadKind::SwitchPro);
        assert_eq!(id(0x057e, 0x2006), PadKind::JoyConLeft);
        assert_eq!(id(0x28de, 0x1205), PadKind::SteamDeck);
        assert_eq!(id(0x28de, 0x11ff), PadKind::Xbox);
        let name = |n| PadKind::detect(0, 0, n);
        assert_eq!(name("Sony Interactive Entertainment DualSense Wireless Controller"), PadKind::PlayStation5);
        assert_eq!(name("Wireless Controller"), PadKind::PlayStation4);
        assert_eq!(name("Nintendo Switch Left Joy-Con"), PadKind::JoyConLeft);
        assert_eq!(name("Joy-Con (R)"), PadKind::JoyConRight);
        assert_eq!(name("Nintendo Switch Combined Joy-Cons"), PadKind::JoyCons);
        assert_eq!(name("Joy-Con (L/R)"), PadKind::JoyCons);
        assert_eq!(name("Microsoft X-Box 360 pad"), PadKind::Xbox);
        assert_eq!(name("USB Gamepad"), PadKind::Generic);
    }

    #[test]
    fn ids_round_trip() {
        for k in PAD_KINDS {
            assert_eq!(PadKind::from_id(k.id()), Some(k));
        }
    }
}
