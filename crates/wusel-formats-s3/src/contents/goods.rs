// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2017
// The original is under the MIT License, see NOTICE.md.

//! Pictures of the goods.

use super::{Good, PictureRef};

/// DAT file with the stacks of goods lying on the map.
pub const STACK_FILE: u8 = 1;

/// Settler sequence of the good's stack in file 1 and its icon (file, first of
/// three sizes). `None`: the good has no pictures of its own.
fn entry(good: Good) -> Option<(u16, u8, u16)> {
    Some(match good {
        Good::Axe => (46, 3, 153),
        Good::Bow => (63, 14, 114),
        Good::Blade => (55, 3, 138),
        Good::Bread => (49, 3, 186),
        Good::Coal => (34, 3, 144),
        Good::Crop => (50, 3, 180),
        Good::Fish => (47, 3, 189),
        Good::Fishingrod => (66, 3, 141),
        Good::Flour => (48, 3, 183),
        Good::Gold => (37, 3, 135),
        Good::Goldore => (36, 3, 150),
        Good::Hammer => (51, 3, 126),
        Good::Iron => (42, 3, 132),
        Good::Ironore => (39, 3, 147),
        Good::Meat => (52, 3, 162),
        Good::Pick => (53, 3, 129),
        Good::Pig => (73, 3, 159),
        Good::Plank => (33, 3, 168),
        Good::Saw => (54, 3, 177),
        Good::Scythe => (56, 3, 165),
        Good::Spear => (60, 14, 117),
        Good::Stone => (43, 3, 174),
        Good::Sword => (59, 14, 111),
        Good::Trunk => (41, 3, 171),
        Good::Water => (77, 3, 156),
        Good::Wine => (69, 14, 123),
        Good::Mead => (90, 14, 126),
        Good::Honey => (89, 14, 129),
        Good::Gems => (79, 24, 120),
        Good::Sulfur => (80, 34, 126),
        Good::Rice => (78, 34, 129),
        Good::Keg => (70, 24, 123),
        Good::Liquor => (71, 34, 132),
        Good::GunPowder => (82, 34, 135),
        Good::CannonAmmo => (86, 34, 249),
        Good::BallistaAmmo => (87, 24, 234),
        Good::CatapultAmmo => (88, 14, 240),
        Good::NoMaterial
        | Good::WhiteBread
        | Good::Basket
        | Good::Tree
        | Good::Plant
        | Good::EmptyBucket
        | Good::Chemicals
        | Good::Metals
        | Good::Sling
        | Good::FireLance
        | Good::Net
        | Good::Standard
        | Good::FirePots
        | Good::Grapes => return None,
    })
}

impl Good {
    /// Goods that only the rules of another game give to a people of this one. The files have no
    /// pictures of them.
    pub const GUESTS: [Self; 6] = [
        Good::Sling,
        Good::FireLance,
        Good::Net,
        Good::Standard,
        Good::FirePots,
        Good::Grapes,
    ];

    /// Settler sequence in file 1; frame `n` shows a stack of `n + 1` pieces
    /// (at most eight, of ammunition six).
    pub fn stack_sequence(self) -> Option<u16> {
        entry(self).map(|e| e.0)
    }

    /// A stack of `count` pieces (1–8); one of ammunition grows only to six.
    pub fn stack(self, count: u16) -> Option<PictureRef> {
        let ammunition = matches!(
            self,
            Good::CannonAmmo | Good::BallistaAmmo | Good::CatapultAmmo
        );
        let frame = count.checked_sub(1).filter(|&f| f < 8)?;
        let frame = frame.min(if ammunition { 5 } else { 7 });
        Some(PictureRef::settler(
            STACK_FILE,
            self.stack_sequence()?,
            frame,
        ))
    }

    /// Icon of the user interface in the smallest of its three sizes, see
    /// [`PictureRef::sized`].
    pub fn icon(self) -> Option<PictureRef> {
        entry(self).map(|e| PictureRef::gui(e.1, e.2))
    }
}
