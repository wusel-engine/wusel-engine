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
    pub const SITE: u32 = 0x900_0000;
}

/// Kinds of ore (and stone) that a geologist finds.
pub const ORES: usize = 5;
/// Of [`Wishes::finds`]: places good for a mine, a bit for every kind, and traces.
pub const MINES: u16 = 0x1f;
pub const TRACES: u16 = MINES << ORES;

/// What was found, in a bit that the classes of the original do not use: which kind (from 1) and
/// whether there is enough of it for a mine.
fn found(what: u8, mine: bool) -> u32 {
    kind::FOUND | u32::from(what) << 28 | u32::from(mine) << 31
}

/// The bit of [`Wishes::finds`] for such a kind.
fn find(kind: u32) -> Option<u16> {
    let what = (kind >> 28 & 7).checked_sub(1)?;
    (kind & kind::FOUND == kind::FOUND).then_some(1 << what << if kind >> 31 != 0 { 0 } else { ORES })
}

/// The bit of the group a kind belongs to.
fn group(kind: u32) -> u32 {
    match kind {
        0 => 0,
        k => 1 << (k.trailing_zeros() / 8 * 8),
    }
}

/// What the player wants to hear about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wishes {
    /// The classes of the original, a bit for each and one for its group.
    mask: u32,
    /// Option `message_kinds`: every switch stands for itself, and there is one for everything
    /// that can be found. In the original each of them switches its whole group off as well.
    finds: Option<u16>,
}

impl Wishes {
    pub fn now() -> Self {
        let s = crate::settings::get();
        Wishes { mask: s.msg_mask, finds: crate::options::on("message_kinds").then_some(s.message_finds) }
    }

    pub fn keep(self) {
        crate::settings::update(|s| {
            s.msg_mask = self.mask;
            s.message_finds = self.finds.unwrap_or(s.message_finds);
        });
    }

    pub fn finds(self) -> Option<u16> {
        self.finds
    }

    /// The settings let messages of this kind through. Kind 0 is no warning.
    pub fn lets(self, kind: u32) -> bool {
        match self.finds.and_then(|finds| Some(finds & find(kind)? != 0)) {
            Some(found) => found,
            None => kind == 0 || (self.is_on(kind) && (self.finds.is_some() || group(kind) & self.mask != 0)),
        }
    }

    /// The switch of a class is on.
    pub fn is_on(self, class: u32) -> bool {
        let class = class & 0xfff_ffff;
        let bits = if self.finds.is_some() { class & !group(class) } else { class };
        self.mask & bits != 0
    }

    pub fn turn(&mut self, class: u32) {
        match (self.is_on(class), self.finds.is_some()) {
            (true, true) => self.mask &= !(class & !group(class)),
            (true, false) => self.mask &= !class,
            (false, _) => self.mask |= class,
        }
    }

    /// These finds are all wanted, or none of them any more.
    pub fn turn_finds(&mut self, bits: u16) {
        if let Some(finds) = &mut self.finds {
            *finds = if *finds & bits != 0 { *finds & !bits } else { *finds | bits };
        }
    }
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

/// A notice about something the original does not know. `left`: seconds until the peace is over, if it ends.
pub fn own_words(what: Notice, left: Option<u32>) -> Option<String> {
    match what {
        Notice::PeaceSoon => Some(tr!("peace-soon")),
        Notice::PeaceEnds => Some(tr!("peace-ends")),
        Notice::PeaceOver => Some(tr!("peace-over")),
        Notice::ArmsFree => Some(tr!("peace-arms-free")),
        Notice::Wall => Some(left.map_or_else(|| tr!("peace-wall-stays"), |s| tr!("peace-wall", minutes = s.div_ceil(60)))),
        // (as good as the messages of the others who find nothing: with the other new ones)
        Notice::NoAnimals if crate::options::on("message_kinds") => Some(tr!("no-animals")),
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
            found(r, false),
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
            found(r, true),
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
        Notice::PeaceEnds | Notice::PeaceOver | Notice::PeaceSoon | Notice::ArmsFree | Notice::Wall | Notice::NoAnimals => return None,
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
            assert!(wishes(u32::MAX, None).lets(k));
        }
        assert!(!wishes(!kind::BATTLE, None).lets(kind::BATTLE));
        assert!(wishes(!kind::BATTLE, None).lets(kind::TOOL));
        assert!(wishes(0, None).lets(0));
        assert_eq!(icon(found(3, true)), 168);
        assert_eq!(icon(kind::SITE), 168);
    }

    fn wishes(mask: u32, finds: Option<u16>) -> Wishes {
        Wishes { mask, finds }
    }

    /// In the original a switch takes the rest of its group along; here only if all is to be so.
    #[test]
    fn a_switch_stands_for_itself() {
        for finds in [None, Some(MINES)] {
            let mut w = wishes(u32::MAX, finds);
            w.turn(kind::BATTLE);
            assert!(!w.is_on(kind::BATTLE) && !w.lets(kind::BATTLE));
            assert!(w.is_on(kind::LOSS));
            assert_eq!(w.lets(kind::LOSS), finds.is_some());
            w.turn(kind::BATTLE);
            assert_eq!(w, wishes(u32::MAX, finds));
        }
    }

    #[test]
    fn places_for_mines_and_traces() {
        let kinds = |w: Wishes, mine| (1..=ORES as u8).map(|r| w.lets(found(r, mine))).collect::<Vec<_>>();
        assert!([true, false].iter().all(|&mine| kinds(wishes(u32::MAX, None), mine) == [true; ORES]));
        let mut w = wishes(u32::MAX, Some(MINES));
        assert_eq!((kinds(w, true), kinds(w, false)), (vec![true; ORES], vec![false; ORES]));
        w.turn_finds(1);
        w.turn_finds(1 << (ORES + 4));
        assert_eq!((kinds(w, true), kinds(w, false)), (vec![false, true, true, true, true], vec![false, false, false, false, true]));
        w.turn_finds(MINES);
        assert_eq!(kinds(w, true), [false; ORES]);
        w.turn_finds(TRACES);
        assert_eq!(w.finds(), Some(0));
    }
}
