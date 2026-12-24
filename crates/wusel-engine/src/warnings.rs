//! What a game of Settlers IV tells its player (`wusel_game::notices`), as lines of the message
//! window: the original's texts, and its kinds of warnings, which the settings page can turn off
//! and which decide the picture before the line.

use wusel_game::ids::good;
use wusel_game::notices::Notice;

/// Kinds of warnings, as in `Config/WarningTypes.cfg` and `MsgLevelMask`: the lowest bit of a
/// byte is for the whole group, one of the others for the kind.
pub mod kind {
    pub const BATTLE: u32 = 0x300;
    pub const LOSS: u32 = 0x500;
    pub const RESOURCES: u32 = 0x3_0000;
    pub const TOOL: u32 = 0x5_0000;
    pub const HOUSE: u32 = 0x9_0000;
    pub const FOUND: u32 = 0x500_0000;
}

/// The bit of the group a kind belongs to.
fn group(kind: u32) -> u32 {
    match kind {
        0 => 0,
        k => 1 << (k.trailing_zeros() / 8 * 8),
    }
}

/// The settings (`mask`) let messages of this kind through. Kind 0 is no warning.
pub fn wanted(kind: u32, mask: u32) -> bool {
    kind == 0 || (kind & mask != 0 && group(kind) & mask != 0)
}

/// Its picture in the message window.
pub fn icon(kind: u32) -> u16 {
    match group(kind) {
        0x100_0000 => 168,
        0x1_0000 => 166,
        0x100 => 167,
        _ => 165,
    }
}

/// A notice about something the original does not know.
pub fn own_words(what: Notice) -> Option<String> {
    match what {
        Notice::PeaceEnds => Some(tr!("peace-ends")),
        Notice::PeaceOver => Some(tr!("peace-over")),
        _ => None,
    }
}

/// Name of the text and kind of a notice.
pub fn line(what: Notice) -> Option<(&'static str, u32)> {
    use wusel_game::vehicle::vt;
    Some(match what {
        Notice::Attacked | Notice::Alarm => ("GUI_WARN_ATTACK_GEN", kind::BATTLE),
        Notice::Sabotaged => ("GUI_WARN_ATTACK_BUILD", kind::BATTLE),
        Notice::Captured => ("GUI_WARN_CAPTURE", kind::LOSS),
        Notice::Destroyed => ("GUI_WARN_DESTROY_BLD", kind::LOSS),
        Notice::ShipSunk => ("GUI_WARN_DESTROY_SHIP", kind::LOSS),
        Notice::NoSoldiers => ("GUI_WARN_BUILD_NOWAR", kind::HOUSE),
        Notice::NoSettler => ("GUI_WARN_BUILD_NOSETTLER", kind::HOUSE),
        Notice::NoTool(tool) => (
            match tool {
                good::AXE => "GUI_WARN_BUILD_NOAXE",
                good::BOW => "AO_GUI_WARN_BUILD_NOBOW",
                good::HAMMER => "GUI_WARN_BUILD_NOHAMMER",
                good::PICKAXE => "GUI_WARN_BUILD_NOPICK",
                good::ROD => "GUI_WARN_BUILD_NOROD",
                good::SAW => "GUI_WARN_BUILD_NOSAW",
                good::SCYTHE => "GUI_WARN_BUILD_NOSCYTHE",
                good::SHOVEL => "GUI_WARN_BUILD_NOSHOVEL",
                _ => return None,
            },
            kind::TOOL,
        ),
        Notice::NoWood => ("GUI_WARN_WOODCUT_NOWOOD", kind::RESOURCES),
        Notice::NoStone => ("GUI_WARN_STONECUT_NOSTONE", kind::RESOURCES),
        // (a text only the History Edition has)
        Notice::NoFish => ("GUI_WARN_FISHERHUT_NOFISH", kind::RESOURCES),
        Notice::NoDonkey => ("GUI_WARN_NODONKEY", kind::RESOURCES),
        Notice::CartLacks(g) => (
            match g {
                good::BOARD => "GUI_WARN_CART_PLANKS",
                good::STONE => "GUI_WARN_CART_STONE",
                _ => "GUI_WARN_CART_HAMMER",
            },
            kind::RESOURCES,
        ),
        Notice::Found(r) => (
            match r {
                1 => "GUI_MSG_FINDCOAL",
                2 => "GUI_MSG_FINDIRON",
                3 => "GUI_MSG_FINDGOLD",
                4 => "GUI_MSG_FINDSULFUR",
                5 => "GUI_MSG_FINDSTONE",
                _ => return None,
            },
            kind::FOUND,
        ),
        Notice::Mine(r) => (
            match r {
                1 => "GUI_MSG_MINECOAL",
                2 => "GUI_MSG_MINEIRON",
                3 => "GUI_MSG_MINEGOLD",
                4 => "GUI_MSG_MINESULFUR",
                5 => "GUI_MSG_MINESTONE",
                _ => return None,
            },
            kind::FOUND,
        ),
        Notice::Vehicle { vtype, tribe } => (
            match (vtype, tribe) {
                (vt::WARSHIP, _) => "GUI_MSG_WARSHIP",
                (vt::FERRY, _) => "GUI_MSG_FERRY",
                (vt::TRANSPORT, _) => "GUI_MSG_GOODSTRANSP",
                (vt::CART, _) => "GUI_MSG_CART",
                (_, 1) => "GUI_MSG_THOR",
                (_, 2) => "GUI_MSG_FIRESPIT",
                (_, 4) => "AO_GUI_MSG_BALIST",
                _ => "GUI_MSG_CATAPULT",
            },
            0,
        ),
        Notice::StorageReady => ("AO_STORAGEAREA_READY", 0),
        // (the game has no words for these: [`own_words`])
        Notice::PeaceEnds | Notice::PeaceOver => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_the_pictures_and_switches_of_the_original() {
        for (k, picture) in [
            (kind::BATTLE, 167),
            (kind::LOSS, 167),
            (kind::RESOURCES, 166),
            (kind::TOOL, 166),
            (kind::HOUSE, 166),
            (kind::FOUND, 168),
            (0, 165),
        ] {
            assert_eq!(icon(k), picture, "{k:#x}");
            assert!(wanted(k, u32::MAX));
        }
        assert!(!wanted(kind::BATTLE, !kind::BATTLE));
        assert!(wanted(kind::TOOL, !kind::BATTLE));
        assert!(wanted(0, 0));
    }
}
