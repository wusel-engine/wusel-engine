// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Pictures of the user interface. Interface pictures come in three sizes at
//! consecutive numbers; the constants here name the smallest, see
//! [`PictureRef::sized`]. All of the game's own panels, not only what
//! JSettlers uses, are in files 2, 3 and 14/24/34/44.

use super::{People, PictureRef, Settler};

/// Colours of the players. The first 20 are the original game's.
#[rustfmt::skip]
pub const PLAYER_COLORS: [u32; 32] = [
    0xF71000, 0x108CF7, 0xF7F700, 0x29B552, 0xF78C00, 0x00F7F7, 0xF700F7, 0x292929,
    0xF7F7F7, 0x0010F7, 0xCE4A10, 0x8C8C8C, 0xAD08DE, 0x006B00, 0xF7BDBD, 0x84EFA5,
    0x9C0831, 0xCE8CE7, 0xF7CE94, 0x8CBDEF, 0xBAFF45, 0xCD0973, 0xD9F1AF, 0x6E005F,
    0xA3C503, 0x64B3B9, 0xB3F6FB, 0x8E592B, 0x8E882B, 0xD9E0FF, 0xD4D4D4, 0xFF578F,
];

/// Red, green, blue of a player; from number 32 on those that all games share.
pub fn player_color(player: u8) -> [u8; 3] {
    let player = usize::from(player);
    PLAYER_COLORS.get(player).map_or_else(|| wusel_players::color::color(player), |c| [16, 8, 0].map(|bits| (c >> bits) as u8))
}

/// A button with its normal and its pressed or selected picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub normal: PictureRef,
    pub active: PictureRef,
}

const fn button(normal: u16, active: u16) -> Button {
    Button {
        normal: g(normal),
        active: g(active),
    }
}

const fn g(index: u16) -> PictureRef {
    PictureRef::gui(3, index)
}

/// Main tabs: buildings, goods, settlers.
pub const MAIN_TABS: [Button; 3] = [button(51, 60), button(54, 63), button(57, 66)];
/// Building tabs: basics, food, military, society.
pub const BUILDING_TABS: [Button; 4] = [
    button(69, 81),
    button(72, 84),
    button(75, 87),
    button(78, 90),
];
/// Goods tabs: stock, tools, distribution, transport priority.
pub const GOODS_TABS: [Button; 4] = [
    button(258, 270),
    button(261, 273),
    button(264, 276),
    button(267, 279),
];
/// Settler tabs: numbers, professions, warriors, soldier production.
pub const SETTLER_TABS: [Button; 4] = [
    button(234, 246),
    button(237, 249),
    button(240, 252),
    button(243, 255),
];
pub const GAME_MENU: Button = button(93, 96);
/// Scroll, swords, signpost, pots; without a function in JSettlers.
pub const MESSAGE_BUTTONS: [Button; 4] = [
    button(111, 99),
    button(114, 102),
    button(117, 105),
    button(120, 108),
];
/// Wide button for text.
pub const TEXT_BUTTON: Button = button(324, 327);

/// Frame around the selected building button.
pub const SELECTED_BUILDING: PictureRef = g(123);
/// Background of the selected good.
pub const SELECTED_GOOD: PictureRef = g(339);
pub const SOLDIER_MISSING: PictureRef = g(45);
pub const SOLDIER_COMING: PictureRef = g(48);
/// Garrison: more bowmen, pikemen, swordsmen.
pub const MORE_SOLDIERS: [PictureRef; 3] = [g(21), g(24), g(27)];
/// Garrison: fewer bowmen, pikemen, swordsmen.
pub const FEWER_SOLDIERS: [PictureRef; 3] = [g(30), g(33), g(36)];
pub const ALL_SOLDIERS: PictureRef = g(39);
pub const ONE_SOLDIER: PictureRef = g(42);
/// Work stopped, normal, preferred.
pub const PRIORITY: [PictureRef; 3] = [g(192), g(195), g(378)];
pub const DESTROY_BUILDING: PictureRef = g(198);
pub const WORK_AREA: PictureRef = g(201);
/// Trade: 8 more, 8 fewer, 1 more, 1 fewer.
pub const TRADE_AMOUNT: [PictureRef; 4] = [g(219), g(222), g(225), g(228)];
pub const TRADE_UNLIMITED: PictureRef = g(384);
pub const TRADE_NOTHING: PictureRef = g(387);
/// Way of the donkeys. JSettlers counts from 374, the last size of the
/// picture before, probably by mistake.
pub const TRADE_ROUTE_LAND: PictureRef = g(374);
pub const TRADE_ROUTE_SEA: PictureRef = g(377);
pub const PLACE_DOCK: PictureRef = g(390);
/// Two arrows to change a number.
pub const COUNT_ARROWS: PictureRef = g(231);
pub const CHAT: Button = button(318, 321);
/// Filling of the bars that set a share.
pub const BAR: PictureRef = g(336);
/// Land on the minimap: only land and sea, whole areas, landscapes.
pub const MINIMAP_LAND: [PictureRef; 3] = [g(342), g(345), g(348)];
/// Settlers on the minimap: not shown, all, soldiers.
pub const MINIMAP_SETTLERS: [PictureRef; 3] = [g(351), g(354), g(357)];
/// Buildings on the minimap (normal = not shown).
pub const MINIMAP_BUILDINGS: Button = button(363, 360);
/// Promotion to rank 2 and 3 (normal = not possible).
pub const PROMOTE_SWORDSMEN: [Button; 2] = [button(399, 396), button(405, 402)];
pub const PROMOTE_BOWMEN: [Button; 2] = [button(411, 408), button(417, 414)];
pub const PROMOTE_PIKEMEN: [Button; 2] = [button(423, 420), button(429, 426)];
/// Scroll bar of lists: upper end, middle, lower end. Only one size.
pub const SCROLL_BAR: [PictureRef; 3] = [
    PictureRef::gui(2, 2),
    PictureRef::gui(2, 3),
    PictureRef::gui(2, 4),
];

/// Backgrounds of the main panel in settler sequences of file 4: left and
/// right of the minimap, the panel, its right border. The frame is the size (0–2).
pub const PANEL_LEFT_OF_MINIMAP: PictureRef = PictureRef::settler(4, 0, 0);
pub const PANEL_RIGHT_OF_MINIMAP: PictureRef = PictureRef::settler(4, 1, 0);
pub const PANEL: PictureRef = PictureRef::settler(4, 2, 0);
pub const PANEL_RIGHT_BORDER: PictureRef = PictureRef::settler(4, 3, 0);

/// Dots of goods to be made and of places to build: green, yellow, red. The
/// whole sequence goes from green to red (also: health of a settler).
pub const DOTS: [PictureRef; 3] = [
    PictureRef::settler(4, 6, 0),
    PictureRef::settler(4, 6, 3),
    PictureRef::settler(4, 6, 7),
];

/// Icon of a settler that can be ordered or selected.
#[rustfmt::skip]
pub fn settler_icon(people: People, settler: Settler) -> Option<PictureRef> {
    let icons: [(u8, u16); 4] = match settler {
        Settler::SwordsmanL1 => [(14, 207), (24, 201), (34, 216), (44, 210)],
        Settler::SwordsmanL2 => [(14, 216), (24, 210), (34, 225), (44, 219)],
        Settler::SwordsmanL3 => [(14, 225), (24, 219), (34, 234), (44, 228)],
        Settler::PikemanL1 => [(14, 210), (24, 204), (34, 219), (44, 213)],
        Settler::PikemanL2 => [(14, 219), (24, 213), (34, 228), (44, 222)],
        Settler::PikemanL3 => [(14, 228), (24, 222), (34, 237), (44, 231)],
        Settler::BowmanL1 => [(14, 213), (24, 207), (34, 222), (44, 216)],
        Settler::BowmanL2 => [(14, 222), (24, 216), (34, 231), (44, 225)],
        Settler::BowmanL3 => [(14, 231), (24, 225), (34, 240), (44, 234)],
        Settler::Pioneer => [(14, 204), (24, 198), (34, 210), (44, 207)],
        Settler::Geologist => [(14, 186), (24, 180), (34, 192), (44, 189)],
        Settler::Thief => [(14, 183), (24, 177), (34, 189), (44, 186)],
        Settler::Mage => [(14, 201), (24, 195), (34, 213), (44, 204)],
        Settler::Bearer => [(14, 132), (24, 126), (34, 138), (44, 135)],
        Settler::Digger => [(14, 135), (24, 129), (34, 141), (44, 138)],
        Settler::Bricklayer => [(14, 138), (24, 132), (34, 144), (44, 141)],
        Settler::Smith => [(14, 150), (24, 144), (34, 156), (44, 153)],
        _ => return None,
    };
    let (file, index) = icons[people as usize];
    Some(PictureRef::gui(file, index))
}

/// Icon of a ship to be built; `None` for other settlers.
#[rustfmt::skip]
pub fn ship_icon(people: People, ship: Settler) -> Option<Button> {
    let icons: [(u8, u16, u16); 4] = match ship {
        Settler::Ferry => [(14, 270, 273), (24, 270, 273), (34, 279, 282), (44, 273, 276)],
        Settler::CargoShip => [(14, 276, 279), (24, 264, 267), (34, 285, 288), (44, 279, 282)],
        _ => return None,
    };
    let (file, normal, active) = icons[people as usize];
    Some(Button {
        normal: PictureRef::gui(file, normal),
        active: PictureRef::gui(file, active),
    })
}

/// Swordsman standing in the door of a tower, seen from the left or right
/// side. JSettlers shows pikemen the same way; bowmen stand on the roof with
/// their normal pictures.
#[rustfmt::skip]
pub fn garrison(people: People, soldier: Settler, right: bool) -> Option<PictureRef> {
    let sequences: [u16; 4] = match soldier {
        Settler::SwordsmanL1 | Settler::PikemanL1 => [31, 37, 31, 29],
        Settler::SwordsmanL2 | Settler::PikemanL2 => [31, 35, 31, 29],
        Settler::SwordsmanL3 | Settler::PikemanL3 => [28, 33, 28, 27],
        _ => return None,
    };
    Some(PictureRef::settler(people.file(2), sequences[people as usize], right as u16))
}

/// Spells of the priests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spell {
    /// JSettlers' name.
    pub name: &'static str,
    /// `None` = all peoples (the picture is in each people's file; this is
    /// the Romans' one).
    pub people: Option<People>,
    /// Price in manna.
    pub manna: u16,
    pub icon: PictureRef,
}

const fn spell(
    name: &'static str,
    people: Option<People>,
    manna: u16,
    file: u8,
    index: u16,
) -> Spell {
    Spell {
        name,
        people,
        manna,
        icon: PictureRef::gui(file, index),
    }
}

pub static SPELLS: &[Spell] = &[
    spell("ROMAN_EYE", Some(People::Roman), 2, 14, 246),
    spell("IRRIGATE", Some(People::Roman), 4, 14, 249),
    spell("GREEN_THUMB", Some(People::Roman), 8, 14, 252),
    spell("DEFEATISM", Some(People::Roman), 15, 14, 255),
    spell("DESERTIFICATION", Some(People::Egyptian), 20, 24, 240),
    spell("DRAIN_MOOR", Some(People::Egyptian), 15, 24, 243),
    spell("CONVERT_FOOD", Some(People::Egyptian), 10, 24, 246),
    spell("BURN_FOREST", Some(People::Egyptian), 20, 24, 249),
    spell("MELT_SNOW", Some(People::Asian), 10, 34, 255),
    spell("SUMMON_STONE", Some(People::Asian), 12, 34, 258),
    spell("SUMMON_FISH", Some(People::Asian), 10, 34, 261),
    spell("AMAZON_EYE", Some(People::Amazon), 30, 44, 249),
    spell("SUMMON_FOREST", Some(People::Amazon), 10, 44, 252),
    spell("FREEZE_FOES", Some(People::Amazon), 15, 44, 255),
    spell("SEND_GOODS", Some(People::Amazon), 15, 44, 258),
    spell("GIFTS", None, 10, 14, 258),
    spell("GILDING", Some(People::Roman), 15, 14, 261),
    spell("CURSE_MOUNTAIN", Some(People::Roman), 20, 14, 264),
    spell("DEFECT", Some(People::Roman), 60, 14, 267),
    spell("INCREASE_MORALE", Some(People::Egyptian), 25, 24, 255),
    spell("SEND_FOES", Some(People::Egyptian), 20, 24, 258),
    spell("CURSE_BOWMAN", Some(People::Egyptian), 15, 24, 261),
    spell("MELT_STONE", Some(People::Asian), 25, 34, 267),
    spell("SHIELD", Some(People::Asian), 20, 34, 270),
    spell("MOTIVATE_SWORDSMAN", Some(People::Asian), 15, 34, 273),
    spell("CALL_HELP", Some(People::Asian), 10, 34, 276),
    spell("REMOVE_GOLD", Some(People::Amazon), 10, 44, 264),
    spell("CALL_GOODS", Some(People::Amazon), 2, 44, 267),
    spell("DESTROY_ARROWS", Some(People::Amazon), 20, 44, 270),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        assert_eq!(player_color(0), [0xf7, 0x10, 0]);
        assert_ne!(player_color(32), player_color(0));
        assert_eq!(
            settler_icon(People::Asian, Settler::Bearer),
            Some(PictureRef::gui(34, 138))
        );
        assert_eq!(settler_icon(People::Asian, Settler::Donkey), None);
        assert_eq!(
            garrison(People::Amazon, Settler::PikemanL3, true),
            Some(PictureRef::settler(42, 27, 1))
        );
        assert_eq!(SPELLS.len(), 29);
    }
}
