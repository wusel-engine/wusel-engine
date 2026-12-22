// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers are put together from a body in the player's colour, arms with
//! what they hold, and a head. A *look* says which pictures these are; the
//! frame of an [animation](crate::animation) chooses one of them.

use crate::content::Good;
use crate::{Archive, Picture, Result, palette::PLAYER_BASES};

const BODIES: usize = 2500;
const ARMS: usize = 1850;
const HEADS: usize = 3150;
/// Of these heads only the first of each six, one per direction, is stored.
const ONE_SIDED_HEADS: std::ops::Range<usize> = 300..588;
/// A boat above the sailor's head looks the same from both sides, so the last
/// three of its six pictures are not stored.
const BOAT_HEADS: std::ops::Range<usize> = 615..618;

/// Whether an entry is a body, whose colours count from the player's base
/// ([`PLAYER_BASES`]).
pub fn is_body(entry: usize) -> bool {
    (BODIES..HEADS).contains(&entry)
}

/// What a settler looks like, see [`look`].
pub type Look = u8;

/// First body and first head of every look.
const LOOKS: [(u16, Option<u16>); 0x89] = {
    const fn h(body: u16, head: u16) -> (u16, Option<u16>) {
        (body, Some(head))
    }
    const fn n(body: u16) -> (u16, Option<u16>) {
        (body, None)
    }
    [
        // 00
        h(0, 0), h(48, 6), n(96), h(48, 24), n(240), h(48, 30), n(248), h(48, 12),
        h(48, 18), h(96, 306), h(96, 300), h(48, 54), h(48, 72), h(48, 36), h(0, 48), n(272),
        // 10
        h(48, 60), n(264), h(48, 42), n(280), h(48, 66), h(96, 312), h(500, 600), h(48, 318),
        h(48, 78), h(0, 84), h(48, 90), h(48, 96), h(48, 102), h(48, 108), h(48, 114), h(96, 324),
        // 20
        h(96, 330), h(96, 336), h(96, 342), h(96, 348), h(48, 354), h(48, 360), h(48, 366), h(48, 372),
        h(48, 378), h(48, 384), h(504, 604), n(509), h(48, 120), n(288), h(288, 420), h(48, 126),
        // 30
        h(48, 132), h(96, 426), h(0, 138), n(304), h(48, 390), h(48, 144), h(96, 432), h(48, 198),
        h(510, 608), h(48, 204), h(48, 402), h(48, 150), h(96, 438), h(48, 156), n(312), n(320),
        // 40
        h(48, 162), h(48, 168), h(96, 444), h(0, 174), n(513), h(48, 408), h(48, 180), h(96, 450),
        h(0, 186), n(520), h(48, 414), h(48, 192), h(96, 456), n(328), h(48, 210), n(344),
        // 50
        h(48, 6), h(48, 6), h(48, 216), n(528), h(48, 534), h(48, 528), h(48, 288), h(48, 282),
        h(48, 222), n(533), h(48, 540), h(48, 546), h(48, 552), h(48, 558), h(48, 564), h(96, 468),
        // 60
        h(96, 462), h(48, 570), h(48, 576), h(48, 582), h(48, 396), h(48, 228), h(48, 234), h(48, 240),
        h(48, 246), h(48, 252), h(48, 258), h(48, 264), h(48, 270), h(48, 276), h(96, 474), h(96, 480),
        // 70
        h(96, 486), h(96, 492), h(96, 498), h(96, 504), h(96, 510), h(96, 516), h(96, 522), h(96, 612),
        h(144, 294), h(144, 588), h(144, 594), h(144, 618), h(144, 624), h(401, 294), h(352, 297), h(401, 588),
        // 80
        h(352, 591), h(401, 594), h(352, 597), h(401, 618), h(352, 621), h(401, 624), h(352, 627), n(450),
        n(192),
    ]
};

/// Who has which look.
pub mod look {
    use super::Look;

    pub const CARRIER: Look = 0x00;
    /// Frames 0 to 9: standing on a road and passing the time.
    pub const IDLE_CARRIER: Look = 0x88;
    pub const SAILOR: Look = 0x01;
    pub const SAILOR_IN_BOAT: Look = 0x02;
    pub const DIGGER: Look = 0x03;
    pub const DIGGER_WORKS: Look = 0x04;
    pub const BUILDER: Look = 0x05;
    pub const BUILDER_WORKS: Look = 0x06;
    pub const LUMBERJACK: Look = 0x0b;
    pub const LUMBERJACK_WORKS: Look = 0x0f;
    pub const LUMBERJACK_TRUNK: Look = 0x10;
    pub const SAWMILLER: Look = 0x0c;
    pub const SAWMILLER_WORKS: Look = 0x16;
    pub const SAWMILLER_PLANKS: Look = 0x17;
    pub const FORESTER: Look = 0x0e;
    pub const FORESTER_WORKS: Look = 0x11;
    pub const STONECUTTER: Look = 0x0d;
    pub const STONECUTTER_WORKS: Look = 0x13;
    pub const STONECUTTER_STONE: Look = 0x12;
    pub const MINER: Look = 0x18;
    pub const MINER_WORKS: Look = 0x2b;
    pub const MINER_GOLD_ORE: Look = 0x24;
    pub const MINER_IRON_ORE: Look = 0x25;
    pub const MINER_COAL: Look = 0x26;
    pub const MINER_STONE: Look = 0x27;
    pub const SMELTER: Look = 0x19;
    pub const SMELTER_WORKS: Look = 0x2a;
    pub const SMELTER_GOLD: Look = 0x28;
    pub const SMELTER_STEEL: Look = 0x29;
    pub const GEOLOGIST: Look = 0x39;
    pub const GEOLOGIST_WORKS: Look = 0x4d;
    pub const FISHER: Look = 0x2c;
    pub const FISHER_WORKS: Look = 0x2d;
    pub const FISHER_CATCH: Look = 0x2e;
    pub const FISHER_FISH: Look = 0x2f;
    pub const PIG_FARMER: Look = 0x32;
    pub const PIG_FARMER_WORKS: Look = 0x33;
    pub const PIG_FARMER_PIG: Look = 0x34;
    pub const BUTCHER: Look = 0x37;
    pub const BUTCHER_WORKS: Look = 0x38;
    pub const BUTCHER_MEAT: Look = 0x3a;
    pub const FARMER: Look = 0x3d;
    pub const FARMER_SOWS: Look = 0x3e;
    pub const FARMER_MOWS: Look = 0x3f;
    pub const FARMER_WHEAT: Look = 0x40;
    pub const MILLER: Look = 0x43;
    pub const MILLER_WORKS: Look = 0x44;
    pub const MILLER_FLOUR: Look = 0x45;
    pub const BAKER: Look = 0x48;
    pub const BAKER_WORKS: Look = 0x49;
    pub const BAKER_BREAD: Look = 0x4a;
    pub const BOAT_BUILDER: Look = 0x4e;
    pub const BOAT_BUILDER_WORKS: Look = 0x4f;
    pub const BOAT_BUILDER_BOAT: Look = 0x50;
    pub const WEAPON_SMITH: Look = 0x52;
    pub const WEAPON_SMITH_WORKS: Look = 0x53;
    pub const WEAPON_SMITH_SHIELD: Look = 0x54;
    pub const WEAPON_SMITH_SWORD: Look = 0x55;
    pub const TOOLMAKER: Look = 0x58;
    pub const TOOLMAKER_WORKS: Look = 0x59;
    /// With shovel, hammer, rod, cleaver, scythe, axe, saw, pick, pincers.
    pub const TOOLMAKER_TOOL: [Look; 9] = [0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x61, 0x62, 0x63, 0x64];
    /// By rank, the lowest first, like the next two.
    pub const KNIGHT: [Look; 5] = [0x78, 0x79, 0x7a, 0x7b, 0x7c];
    pub const KNIGHT_ATTACKS: [Look; 5] = [0x7d, 0x7f, 0x81, 0x83, 0x85];
    pub const KNIGHT_DEFENDS: [Look; 5] = [0x7e, 0x80, 0x82, 0x84, 0x86];
    pub const KNIGHT_DIES: Look = 0x87;
}

const CARRIER_WITH: [Look; 26] = [
    0x30, 0x35, 0x3b, 0x41, 0x46, 0x4b, 0x14, 0x07, 0x51, 0x08, 0x1c, 0x1d, 0x1e, 0x1a, 0x1b, 0x68,
    0x6d, 0x65, 0x67, 0x6b, 0x6a, 0x66, 0x69, 0x6c, 0x57, 0x56,
];
const SAILOR_WITH: [Look; 26] = [
    0x31, 0x36, 0x3c, 0x42, 0x47, 0x4c, 0x15, 0x09, 0x77, 0x0a, 0x21, 0x22, 0x23, 0x1f, 0x20, 0x6e,
    0x6f, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x5f, 0x60,
];

/// A carrier with a load.
pub fn carrier_with(good: Good) -> Look {
    CARRIER_WITH[good.number() - 1]
}

/// A sailor in the boat with a load.
pub fn sailor_with(good: Good) -> Look {
    SAILOR_WITH[good.number() - 1]
}

/// Entries of a settler's pictures. Draw the
/// [shadow](crate::content::SETTLER_SHADOW), the body
/// ([recolored](Picture::recolored) with the player's base) and the arms at
/// the settler's feet, the head at the place that the arms' picture names
/// ([`Picture::head`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub body: usize,
    pub arms: usize,
    pub head: Option<usize>,
}

/// The pictures of a look in one frame of an animation; `None` if the frame
/// does not belong to any settler. Not every frame fits every look.
pub fn parts(look: Look, frame: u8) -> Option<Parts> {
    let (body, head) = *LOOKS.get(look as usize)?;
    let attacks = look::KNIGHT_ATTACKS.contains(&look);
    let defends = look::KNIGHT_DEFENDS.contains(&look);
    let (step, turn) = match frame {
        // walking: six directions of eight steps
        0..0x30 => (frame, frame >> 3),
        // fighting knights face each other all the time
        _ if attacks => (frame.checked_sub(0x80).filter(|s| *s <= 0x30)?, 0),
        _ if defends => (frame.checked_sub(0xc0).filter(|s| *s <= 0x30)?, 0),
        // working
        0x80..0xb0 => (frame - 0x80, (frame - 0x80) >> 3),
        // working with the head turned; the eighth step is the third again
        0xb0..0xd0 => (if frame & 7 == 7 { 2 } else { frame & 7 }, (frame - 0xb0) >> 3),
        _ => return None,
    };
    let picture = body as usize + step as usize;
    let head = head.map(|first| {
        let head = first as usize + turn as usize;
        HEADS
            + match head {
                h if ONE_SIDED_HEADS.contains(&h) => h - h % 6,
                h if BOAT_HEADS.contains(&h) => h - 3,
                h => h,
            }
    });
    Some(Parts { body: BODIES + picture, arms: ARMS + picture, head })
}

/// A settler of a player (0 to 3), drawn together without the shadow. The
/// picture's point is at the feet.
pub fn figure(archive: &Archive, parts: Parts, player: usize) -> Result<Picture> {
    let base = PLAYER_BASES[player % PLAYER_BASES.len()];
    let body = archive.picture(parts.body)?.recolored(base);
    let arms = archive.picture(parts.arms)?;
    let head = parts.head.map(|n| archive.picture(n)).transpose()?;
    let mut layers = vec![(&body, 0, 0), (&arms, 0, 0)];
    if let Some(head) = &head {
        layers.push((head, arms.head.0 as i32, arms.head.1 as i32));
    }
    Picture::stack(&layers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::build;

    #[test]
    fn frames() {
        let numbers = |p: Parts| (p.body - BODIES, p.head.map(|h| h - HEADS));
        let p = |look, frame| parts(look, frame).map(numbers);
        // walking down left, step 3
        assert_eq!(p(look::CARRIER, 0x13), Some((0x13, Some(2))));
        assert_eq!(p(look::SAILOR_IN_BOAT, 3), Some((99, None)));
        assert_eq!(p(look::SAWMILLER_WORKS, 0x81), Some((501, Some(600))));
        assert_eq!(p(look::SAWMILLER_WORKS, 0xb7), Some((502, Some(600))));
        assert_eq!(p(look::SAWMILLER_WORKS, 0xc3), Some((503, Some(602))));
        // the same head for all directions
        assert_eq!(p(0x09, 0x28), Some((136, Some(306))));
        assert_eq!(p(sailor_with(Good::Boat), 0x28), Some((136, Some(614))));
        assert_eq!(p(look::KNIGHT_ATTACKS[0], 0x88), Some((409, Some(294))));
        assert_eq!(p(look::KNIGHT_DEFENDS[0], 0xc8), Some((360, Some(297))));
        assert_eq!(p(look::KNIGHT_ATTACKS[4], 0xb0), Some((449, Some(624))));
        assert_eq!(p(look::KNIGHT_DEFENDS[4], 0xf0), Some((400, Some(627))));
        assert_eq!((p(0x89, 0), p(0, 0x30), p(0, 0xd0), p(0, 0xFF)), (None, None, None, None));
    }

    #[test]
    fn loads() {
        assert_eq!(carrier_with(Good::Fish), 0x30);
        assert_eq!(carrier_with(Good::Shield), 0x56);
        assert_eq!(sailor_with(Good::Boat), 0x77);
        assert_eq!(sailor_with(Good::Shield), 0x60);
    }

    #[test]
    fn put_together() {
        // one pixel each; the arms say that the head is at -1, -2
        let dot = |head: (i8, i8), color: u8| {
            vec![head.0 as u8, head.1 as u8, 1, 0, 1, 0, 0, 0, 0, 0, 0, 1, color]
        };
        let entries =
            [(BODIES, dot((1, 0), 2)), (ARMS, dot((-1, -2), 9)), (HEADS, dot((1, 0), 30))];
        let mut archive = Archive::parse(build(&entries)).unwrap();
        let one = parts(look::CARRIER, 0).unwrap();
        let f = figure(&archive, one, 1).unwrap();
        assert_eq!((f.width, f.height, f.x, f.y), (2, 3, -1, -2));
        assert_eq!((f.pixel(0, 0), f.pixel(1, 2)), (Some(30), Some(9)));
        archive = Archive::parse(build(&entries[..2])).unwrap();
        assert!(figure(&archive, one, 1).is_err());
        let headless = figure(&archive, Parts { head: None, ..one }, 1).unwrap();
        assert_eq!(headless.pixels, [Some(9)]);
    }
}
