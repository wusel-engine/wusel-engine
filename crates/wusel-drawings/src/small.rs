// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own drawings of small things: goods that a tribe of The Settlers III or IV does not have at
//! home, as piles, in the hands of carriers and as pictures for the panels, signs, the buttons of
//! spells, and what is seen of these.
//!
//! Nothing here comes from a game. `art/people/wares.py`, `signs.py` and `effects.py` model and
//! paint them, `pack_small.py` puts their work into `small/` and writes `small_table.rs`.
//!
//! ```
//! use wusel_drawings::small::{Small, Ware, find};
//!
//! let (number, slings) = find(Small::Pile(Ware::Sling)).unwrap();
//! assert_eq!(slings.frames(), 8);
//! assert!(slings.frame(0, 7).body.pixels.width > slings.frame(0, 0).body.pixels.width);
//! assert!(std::ptr::eq(slings, wusel_drawings::small::get(number).unwrap()));
//! ```

use crate::sheet::Sheet;
use crate::small_table::ALL;

/// A good. A picture pixel is one of the game whose tribe has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ware {
    /// The weapon of the Egyptians' own fighter.
    Sling,
    /// That of the Asians' one.
    FireLance,
    /// That of the Amazons' one.
    Net,
    /// That of the Romans' one.
    Standard,
    /// What the Amazons shoot.
    FirePot,
    /// What the Romans of III press.
    Grapes,
    /// What the Romans' catapult throws. The Settlers III has the piles itself.
    StoneBalls,
    /// The same for the Egyptians' ballista.
    Bolts,
    /// For the tribes of IV.
    Gems,
    /// The weapon of the medics of IV's Romans.
    MedicBag,
    /// What the Trojans' arrow thrower shoots.
    ArrowBundle,
    /// What the Mayans' powder thrower does.
    PowderCharge,
}

impl Ware {
    pub const ALL: [Self; 12] = [
        Self::Sling,
        Self::FireLance,
        Self::Net,
        Self::Standard,
        Self::FirePot,
        Self::Grapes,
        Self::StoneBalls,
        Self::Bolts,
        Self::Gems,
        Self::MedicBag,
        Self::ArrowBundle,
        Self::PowderCharge,
    ];

    /// Which of The Settlers its tribe is from.
    pub const fn game(self) -> u8 {
        match self {
            Self::Gems | Self::MedicBag | Self::ArrowBundle | Self::PowderCharge => 4,
            _ => 3,
        }
    }
}

/// A miracle or spell that no tribe of the other game has. The first eleven are those of the tribes
/// of IV, for the panels of III; the others those of the peoples of III, at last what they make of
/// what: goods of goods and one ground of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spell {
    Bloodlust,
    Fear,
    WrathOfThor,
    PunishBowmen,
    RaiseRank,
    RestockMines,
    FortifyDoors,
    Invisibility,
    Pacify,
    Lightning,
    MoreResources,
    /// Bowmen become pioneers.
    Pioneers,
    /// A wood burns down.
    BurnWood,
    /// Trees grow at once.
    Forest,
    /// Arrows do no harm.
    NoArrows,
    /// Soldiers come from afar.
    CallHelp,
    FishToMeat,
    StoneToIron,
    GoldToStone,
    IronToGold,
    /// Meadow instead of a swamp.
    Drain,
    /// Rock instead of snow.
    Thaw,
    /// Desert instead of a meadow.
    MakeDesert,
    /// The other way round.
    MakeMeadow,
}

impl Spell {
    pub const ALL: [Self; 24] = [
        Self::Bloodlust,
        Self::Fear,
        Self::WrathOfThor,
        Self::PunishBowmen,
        Self::RaiseRank,
        Self::RestockMines,
        Self::FortifyDoors,
        Self::Invisibility,
        Self::Pacify,
        Self::Lightning,
        Self::MoreResources,
        Self::Pioneers,
        Self::BurnWood,
        Self::Forest,
        Self::NoArrows,
        Self::CallHelp,
        Self::FishToMeat,
        Self::StoneToIron,
        Self::GoldToStone,
        Self::IronToGold,
        Self::Drain,
        Self::Thaw,
        Self::MakeDesert,
        Self::MakeMeadow,
    ];

    /// By a name like `RAISE_RANK`, or like that of the variant.
    pub fn named(name: &str) -> Option<Self> {
        let plain = |s: &str| s.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect::<String>();
        Self::ALL.into_iter().find(|s| plain(&format!("{s:?}")) == plain(name))
    }

    /// Whose panels have the button: it is made like its neighbours there.
    pub const fn panel(self) -> u8 {
        match self {
            Self::Bloodlust
            | Self::Fear
            | Self::WrathOfThor
            | Self::PunishBowmen
            | Self::RaiseRank
            | Self::RestockMines
            | Self::FortifyDoors
            | Self::Invisibility
            | Self::Pacify
            | Self::Lightning
            | Self::MoreResources => 3,
            _ => 4,
        }
    }
}

/// What a sheet shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Small {
    /// On the ground: eight frames, one to eight pieces.
    Pile(Ware),
    /// Carried: six directions, east first, then clockwise. Its point is that of the carrier; what
    /// his trunk hides is left out, so it is drawn over him.
    Carried(Ware),
    /// For the panels of the other game, and its height in pixels.
    Icon(Ware, u8),
    /// The geologist's sign for gems in IV: a few, more, many.
    GemSign,
    /// The button of a spell, and its height in pixels. Those of IV have two frames, the second
    /// for the one under the mouse.
    Spell(Spell, u8),
    /// What is seen where one of the first eleven spells works, once from the first frame to the
    /// last, about two seconds. Its point lies on the ground.
    Effect(Spell),
    /// Ten pixels wide, over the head of somebody under a spell; its point is its middle.
    Mark(Spell),
    /// The blow of the Vikings' war machine, Thor's hammer: a flash comes out of the sky, hits the
    /// ground with frame [`LANDS`] and leaves sparks. Its point lies on the ground.
    Blow,
    /// A net on its way: it opens. Its point is its middle.
    Net,
    /// The net over somebody: the first [`FALLS`] frames it falls over him, the others go round
    /// while he tugs at it. Its point is that of the man.
    Caught,
    /// The stone of a catapult. In the first row it turns once on its way, its point is its middle;
    /// in the second one is its shadow on the ground.
    Boulder,
}

/// The frame in which the blow of Thor's hammer hits.
pub const LANDS: usize = 2;

/// Frames in which a net falls over somebody.
pub const FALLS: usize = 4;

/// A sheet by its number.
pub fn get(number: usize) -> Option<&'static Sheet> {
    ALL.get(number).map(|a| &a.1)
}

/// A sheet and its number; `None`: nobody has drawn it.
pub fn find(what: Small) -> Option<(usize, &'static Sheet)> {
    ALL.iter().enumerate().find(|(_, a)| a.0 == what).map(|(n, a)| (n, &a.1))
}

/// The picture for a panel whose height comes closest.
pub fn icon(ware: Ware, height: u32) -> Option<(usize, &'static Sheet)> {
    closest(height, |what| match what {
        Small::Icon(w, size) if w == ware => Some(size),
        _ => None,
    })
}

/// The button of a spell whose height comes closest.
pub fn spell(spell: Spell, height: u32) -> Option<(usize, &'static Sheet)> {
    closest(height, |what| match what {
        Small::Spell(s, size) if s == spell => Some(size),
        _ => None,
    })
}

fn closest(height: u32, size: impl Fn(Small) -> Option<u8>) -> Option<(usize, &'static Sheet)> {
    let all = ALL.iter().enumerate();
    let sizes = all.filter_map(|(n, (what, sheet))| Some((u32::from(size(*what)?).abs_diff(height), n, sheet)));
    sizes.min_by_key(|s| s.0).map(|(_, n, sheet)| (n, sheet))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ware_is_complete() {
        for ware in Ware::ALL {
            let carried = find(Small::Carried(ware)).unwrap_or_else(|| panic!("{ware:?}: nobody carries it")).1;
            assert_eq!((carried.rows(), carried.frames()), (6, 1), "{ware:?}");
            for row in 0..6 {
                let f = carried.frame(row, 0);
                let size = f.body.pixels.rgba.chunks(4).filter(|p| p[3] > 0).count();
                assert!(size >= 6, "{ware:?} {row}: only {size} pixels are seen");
                // On the back or in a hand of somebody whose feet are at the point.
                assert!(f.body.origin[1] > 8, "{ware:?} {row}: {:?}", f.body.origin);
            }
            // The Settlers III has these itself.
            if matches!(ware, Ware::StoneBalls | Ware::Bolts) {
                continue;
            }
            let pile = find(Small::Pile(ware)).unwrap_or_else(|| panic!("{ware:?}: no pile")).1;
            assert_eq!((pile.rows(), pile.frames()), (1, 8), "{ware:?}");
            let seen = |n| pile.frame(0, n).body.pixels.rgba.chunks(4).filter(|p| p[3] > 0).count();
            assert!((1..8).all(|n| seen(n) > seen(n - 1)), "{ware:?}: a pile that does not grow");
            assert!(pile.frame(0, 7).shadow.pixels.width > 0, "{ware:?}: no shadow");
            assert!(icon(ware, 30).is_some(), "{ware:?}: no picture for the panels");
        }
    }

    #[test]
    fn every_spell_has_its_buttons() {
        for s in Spell::ALL {
            let sizes: &[(u8, u32)] = if s.panel() == 4 { &[(34, 48)] } else { &[(24, 36), (32, 48), (40, 60)] };
            for &(h, w) in sizes {
                let sheet = find(Small::Spell(s, h)).unwrap_or_else(|| panic!("{s:?}: no button")).1;
                assert_eq!((sheet.rows(), sheet.frames()), (1, if s.panel() == 4 { 2 } else { 1 }), "{s:?}");
                let size = sheet.frame(0, sheet.frames() - 1).body.pixels;
                assert_eq!((size.width, size.height), (w, u32::from(h)), "{s:?}");
                assert!(std::ptr::eq(spell(s, u32::from(h)).unwrap().1, sheet));
            }
            assert_eq!(Spell::named(&format!("{s:?}")), Some(s));
        }
        assert_eq!(Spell::named("RAISE_RANK"), Some(Spell::RaiseRank));
        assert_eq!(Spell::named("GIFTS"), None);
    }

    #[test]
    fn everything_that_happens_can_be_seen() {
        let seen = |sheet: &Sheet, n| sheet.frame(0, n).body.pixels.rgba.chunks(4).filter(|p| p[3] > 0).count();
        for s in Spell::ALL.into_iter().filter(|s| s.panel() == 3) {
            let sheet = find(Small::Effect(s)).unwrap_or_else(|| panic!("{s:?}: nothing is seen of it")).1;
            assert!(sheet.rows() == 1 && sheet.frames() >= 6, "{s:?}");
            let most = (0..sheet.frames()).map(|n| seen(sheet, n)).max();
            assert!(most > Some(100), "{s:?}: {most:?} pixels");
        }
        let blow = find(Small::Blow).expect("a blow").1;
        assert!(blow.frames() == 8 && (0..blow.frames()).all(|n| seen(blow, n) > 0));
        assert!((0..blow.frames()).all(|n| seen(blow, n) <= seen(blow, LANDS)), "it hits earlier or later");
        for s in [Spell::Bloodlust, Spell::Fear, Spell::Invisibility] {
            let sign = find(Small::Mark(s)).unwrap_or_else(|| panic!("{s:?}: no sign")).1.frame(0, 0).body;
            assert_eq!((sign.pixels.width, sign.pixels.height, sign.origin), (10, 10, [5, 5]), "{s:?}");
        }
        let stone = find(Small::Boulder).expect("a stone").1;
        assert!(stone.rows() == 2 && (0..8).all(|n| seen(stone, n) > 100));
        assert!(stone.frame(1, 0).shadow.pixels.width > 8 && stone.frame(1, 0).body.pixels.width == 0);
        let (net, over) = (find(Small::Net).expect("a net").1, find(Small::Caught).expect("a net").1);
        assert!((1..net.frames()).all(|n| seen(net, n) > 0) && seen(net, net.frames() - 1) > seen(net, 0));
        assert!(over.frames() > FALLS + 2);
        // He stands in it: it reaches from the ground to over his head.
        let last = over.frame(0, over.frames() - 1).body;
        assert!(last.origin[1] > 24 && last.pixels.height as i32 > last.origin[1]);
    }

    #[test]
    fn numbers_and_names_belong_together() {
        for (n, (what, sheet)) in ALL.iter().enumerate() {
            let (number, found) = find(*what).expect("it is there");
            assert_eq!(number, n, "{what:?} twice");
            assert!(std::ptr::eq(found, sheet) && std::ptr::eq(get(n).expect("a number"), sheet));
        }
        let sign = find(Small::GemSign).expect("a sign").1;
        assert_eq!((sign.rows(), sign.frames()), (1, 3));
    }
}
