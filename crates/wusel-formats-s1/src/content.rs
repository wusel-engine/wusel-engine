// SPDX-License-Identifier: GPL-3.0-or-later

//! What is where in the archive: numbers of the entries that a renderer and
//! an interface need. Settlers are in [`crate::settler`], the ground in
//! [`crate::ground`]. Times are in ticks of 1/100 s.

/// Entries with colours.
pub mod palette {
    pub const GAME: usize = 3;
    /// For [`super::screen::END`] and what moves on it.
    pub const END: usize = 3997;
    pub const CREDITS: usize = 3998;

    /// The palette entry for a picture.
    pub fn of(picture: usize) -> usize {
        match picture {
            1 | 5..=21 => END,
            40 | 41 => CREDITS,
            _ => GAME,
        }
    }
}

/// The settlers' shadow, the same for all.
pub const SETTLER_SHADOW: usize = 4;
/// Pointer, 16 x 16.
pub const CURSOR: usize = 3999;

/// The entry with the shadow of a map object, flag or building.
pub fn shadow(entry: usize) -> usize {
    entry + 250
}

/// Goods in the game's order, as pictures and saved games have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Good {
    Fish = 1,
    Pig,
    Meat,
    Wheat,
    Flour,
    Bread,
    Trunk,
    Plank,
    Boat,
    Stone,
    IronOre,
    Steel,
    Coal,
    GoldOre,
    Gold,
    Shovel,
    Hammer,
    Rod,
    Cleaver,
    Scythe,
    Axe,
    Saw,
    Pick,
    Pincers,
    Sword,
    Shield,
}

impl Good {
    pub const ALL: [Self; 26] = [
        Self::Fish,
        Self::Pig,
        Self::Meat,
        Self::Wheat,
        Self::Flour,
        Self::Bread,
        Self::Trunk,
        Self::Plank,
        Self::Boat,
        Self::Stone,
        Self::IronOre,
        Self::Steel,
        Self::Coal,
        Self::GoldOre,
        Self::Gold,
        Self::Shovel,
        Self::Hammer,
        Self::Rod,
        Self::Cleaver,
        Self::Scythe,
        Self::Axe,
        Self::Saw,
        Self::Pick,
        Self::Pincers,
        Self::Sword,
        Self::Shield,
    ];

    /// 1 to 26.
    pub fn number(self) -> usize {
        self as usize
    }

    pub fn from_number(number: usize) -> Option<Self> {
        Self::ALL.get(number.checked_sub(1)?).copied()
    }

    /// Lying at a flag.
    pub fn picture(self) -> usize {
        320 + self.number()
    }

    pub fn icon(self) -> usize {
        icon(33 + self.number())
    }

    /// The icon on a dark background, for charts.
    pub fn chart_icon(self) -> usize {
        icon(137 + self.number())
    }
}

/// Occupations with their numbers in saved games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Job {
    Carrier,
    Sailor,
    Digger,
    Builder,
    /// Carries goods out of a stock or castle.
    Storekeeper,
    Lumberjack,
    Sawmiller,
    Stonecutter,
    Forester,
    Miner,
    Smelter,
    Fisher,
    PigFarmer,
    Butcher,
    Farmer,
    Miller,
    Baker,
    BoatBuilder,
    Toolmaker,
    WeaponSmith,
    Geologist,
    /// Waits in a stock for an occupation.
    Free,
    /// The lowest rank; the others follow.
    Knight1,
    Knight2,
    Knight3,
    Knight4,
    Knight5,
}

impl Job {
    pub const ALL: [Self; 27] = [
        Self::Carrier,
        Self::Sailor,
        Self::Digger,
        Self::Builder,
        Self::Storekeeper,
        Self::Lumberjack,
        Self::Sawmiller,
        Self::Stonecutter,
        Self::Forester,
        Self::Miner,
        Self::Smelter,
        Self::Fisher,
        Self::PigFarmer,
        Self::Butcher,
        Self::Farmer,
        Self::Miller,
        Self::Baker,
        Self::BoatBuilder,
        Self::Toolmaker,
        Self::WeaponSmith,
        Self::Geologist,
        Self::Free,
        Self::Knight1,
        Self::Knight2,
        Self::Knight3,
        Self::Knight4,
        Self::Knight5,
    ];

    /// 0 to 26.
    pub fn number(self) -> usize {
        self as usize
    }

    pub fn from_number(number: usize) -> Option<Self> {
        Self::ALL.get(number).copied()
    }

    /// The icon with the head; the storekeeper has none.
    pub fn icon(self) -> Option<usize> {
        let number = match self.number() {
            n @ 0..=3 => 9 + n,
            4 => return None,
            n @ 5..=20 => 8 + n,
            21 => 130,
            n => 7 + n,
        };
        Some(icon(number))
    }
}

/// Buildings with their numbers in saved games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Building {
    Fisher = 1,
    Lumberjack,
    BoatBuilder,
    Stonecutter,
    StoneMine,
    CoalMine,
    IronMine,
    GoldMine,
    Forester,
    Stock,
    Hut,
    Farm,
    Butcher,
    PigFarm,
    Mill,
    Baker,
    Sawmill,
    SteelSmelter,
    Toolmaker,
    WeaponSmith,
    Tower,
    Fortress,
    GoldSmelter,
    Castle,
}

/// A picture that is shown at a building while it works, moved by `x`, `y`
/// from the building's point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    /// First of eight pictures, each shown for 8 ticks.
    pub first: usize,
    pub x: i32,
    pub y: i32,
}

impl Building {
    pub const ALL: [Self; 24] = [
        Self::Fisher,
        Self::Lumberjack,
        Self::BoatBuilder,
        Self::Stonecutter,
        Self::StoneMine,
        Self::CoalMine,
        Self::IronMine,
        Self::GoldMine,
        Self::Forester,
        Self::Stock,
        Self::Hut,
        Self::Farm,
        Self::Butcher,
        Self::PigFarm,
        Self::Mill,
        Self::Baker,
        Self::Sawmill,
        Self::SteelSmelter,
        Self::Toolmaker,
        Self::WeaponSmith,
        Self::Tower,
        Self::Fortress,
        Self::GoldSmelter,
        Self::Castle,
    ];

    /// 1 to 24.
    pub fn number(self) -> usize {
        self as usize
    }

    pub fn from_number(number: usize) -> Option<Self> {
        Self::ALL.get(number.checked_sub(1)?).copied()
    }

    /// The finished house (the mill has [`MILL_PICTURES`]).
    pub fn picture(self) -> usize {
        self.pictures().0
    }

    /// Shown while the house is built. The castle has none: it appears from
    /// the bottom up, as all other houses do in front of their full scaffold.
    pub fn scaffold(self) -> Option<usize> {
        (self != Self::Castle).then_some(self.pictures().1)
    }

    fn pictures(self) -> (usize, usize) {
        match self {
            Self::Fisher => (1417, 1436),
            Self::Lumberjack => (1418, 1436),
            Self::BoatBuilder => (1424, 1436),
            Self::Stonecutter => (1419, 1436),
            Self::StoneMine => (1413, 1435),
            Self::CoalMine => (1414, 1435),
            Self::IronMine => (1415, 1435),
            Self::GoldMine => (1416, 1435),
            Self::Forester => (1420, 1436),
            Self::Stock => (1442, 1443),
            Self::Hut => (1421, 1436),
            Self::Farm => (1404, 1427),
            Self::Butcher => (1406, 1434),
            Self::PigFarm => (1405, 1427),
            Self::Mill => (1438, 1437),
            Self::Baker => (1412, 1433),
            Self::Sawmill => (1410, 1431),
            Self::SteelSmelter => (1411, 1432),
            Self::Toolmaker => (1403, 1426),
            Self::WeaponSmith => (1407, 1434),
            Self::Tower => (1408, 1429),
            Self::Fortress => (1402, 1425),
            Self::GoldSmelter => (1409, 1430),
            Self::Castle => (1428, 1428),
        }
    }

    /// Smoke from the chimney.
    pub fn smoke(self) -> Option<Effect> {
        let (first, x, y) = match self {
            Self::Baker => (effect::WHITE_SMOKE, 5, -21),
            Self::SteelSmelter => (effect::DARK_SMOKE, 6, -32),
            Self::WeaponSmith => (effect::DARK_SMOKE, -16, -21),
            Self::GoldSmelter => (effect::DARK_SMOKE, -7, -33),
            _ => return None,
        };
        Some(Effect { first, x, y })
    }
}

/// The four positions of the mill's sails, each shown for 16 ticks.
pub const MILL_PICTURES: [usize; 4] = [1438, 1439, 1440, 1441];
/// The first mark on a new building site.
pub const SITE_CROSS: usize = 1394;
/// Laid when the ground is level.
pub const CORNER_STONE: usize = 1395;
/// Where the basket and its rope hang at a mine.
pub const MINE_BASKET_PLACE: (i32, i32) = (-6, -39);
/// Where the boat grows at the boat builder's.
pub const BOAT_PLACE: (i32, i32) = (3, 13);

/// Moving and small pictures on the map.
pub mod effect {
    pub const DARK_SMOKE: usize = 448;
    pub const SMALL_FLAME: usize = 456;
    pub const LARGE_FLAME: usize = 464;
    pub const MINE_BASKET: usize = 472;
    pub const MINE_ROPE: usize = 473;
    pub const WHITE_SMOKE: usize = 474;
    /// Twelve pictures.
    pub const PIG: usize = 482;
    /// Eight stages of a boat being built.
    pub const BOAT: usize = 494;
    /// Four pictures for each of four threat levels.
    pub const GARRISON_FLAG: usize = 502;
    /// Four flashes of a fight.
    pub const FIGHT: usize = 518;
    /// Sixteen pictures.
    pub const WAVE: usize = 630;
}

/// The waving flag of a player (0 to 3); each picture is shown for 8 ticks.
pub fn flag(player: usize, picture: usize) -> usize {
    1378 + player % 4 * 4 + picture % 4
}

/// Posts along a border: on grass, on desert and mountain, on snow, three
/// slopes each. [`BORDER_BUOY`] is for water.
pub const BORDER_POSTS: usize = 610;
pub const BORDER_BUOY: usize = 619;

/// Numbers of objects in [`crate::map::Cell::object`].
pub mod object {
    pub const FLAG: u8 = 1;
    pub const SMALL_BUILDING: u8 = 2;
    pub const LARGE_BUILDING: u8 = 3;
    pub const CASTLE: u8 = 4;
    /// Eight kinds, which are also the eight pictures of swaying.
    pub const TREE: u8 = 8;
    /// Eight kinds, like the trees.
    pub const PINE: u8 = 16;
    /// Four kinds, also the pictures of swaying.
    pub const PALM: u8 = 24;
    /// Four kinds, also the pictures of swaying.
    pub const WATER_TREE: u8 = 28;
    /// Eight sizes, the largest first.
    pub const STONE: u8 = 72;
    /// Two kinds; cannot be cut.
    pub const SANDSTONE: u8 = 80;
    pub const CROSS: u8 = 82;
    pub const STUMP: u8 = 83;
    /// Two kinds that are not in the way.
    pub const SMALL_STONE: u8 = 84;
    pub const SKELETON: u8 = 86;
    pub const WATER_STONE: u8 = 88;
    pub const CACTUS: u8 = 90;
    pub const DEAD_TREE: u8 = 92;
    /// Five pictures.
    pub const FELLED_PINE: u8 = 93;
    /// Five pictures.
    pub const FELLED_TREE: u8 = 98;
    pub const NEW_PINE: u8 = 103;
    pub const NEW_TREE: u8 = 104;
    /// Six stages of growing.
    pub const FIELD: u8 = 105;
    pub const OLD_FIELD: u8 = 111;
    /// Large and small for each of gold, iron, coal, stone.
    pub const SIGN: u8 = 112;
    pub const EMPTY_SIGN: u8 = 120;
    /// Six stages of ripe corn, which look the same.
    pub const RIPE_FIELD: u8 = 121;

    /// Settlers cannot walk through it.
    pub fn is_obstacle(object: u8) -> bool {
        matches!(object, 28..=31 | 72..=81 | 88 | 89)
    }

    /// The entry with the picture, `None` for flags, buildings and numbers
    /// without an object.
    pub fn picture(object: u8) -> Option<usize> {
        match object {
            8..=31 | 72..=120 => Some(1242 + object as usize),
            121..=126 => Some(1352),
            _ => None,
        }
    }
}

/// Marks around the pointer.
pub mod pointer {
    pub const NOTHING: usize = 352;
    pub const DOT: usize = 353;
    pub const FRAME: usize = 354;
    /// Nine slopes from steep down to steep up, the fifth is flat.
    pub const SLOPE: usize = 355;
    pub const IMPOSSIBLE: usize = 364;
    pub const UNDO: usize = 365;
    pub const FLAG: usize = 367;
    pub const MINE: usize = 368;
    pub const SMALL_HOUSE: usize = 369;
    pub const LARGE_HOUSE: usize = 370;
}

/// Whole pictures and the parts of the screen.
pub mod screen {
    /// Uses [`super::palette::END`].
    pub const END: usize = 1;
    /// Fourteen pictures for the end of a game and between the missions.
    pub const NEWS: usize = 25;
    /// Both use [`super::palette::CREDITS`].
    pub const CREDITS_CASTLE: usize = 40;
    pub const CREDITS_SIGN: usize = 41;
    /// Posts and bar around the picture.
    pub const POSTS: [usize; 2] = [600, 601];
    pub const BAR: usize = 602;
    /// Top, bottom, left and right side of a window.
    pub const WINDOW: [usize; 4] = [660, 661, 662, 663];
    /// A dull and a lit lamp for each player.
    pub const LAMP: usize = 670;
    /// The buttons of the panel, 32 x 32.
    pub const BUTTON: usize = 1750;
    pub const PANEL: usize = 1780;
    pub const PANEL_SHIELD: usize = 1786;
    pub const PANEL_STRIP: usize = 1787;
    pub const PANEL_GAP: usize = 1800;
    pub const WOOD: usize = 3880;
}

/// The entry with an icon, 0 to 317.
pub fn icon(number: usize) -> usize {
    870 + number
}

/// Numbers for [`icon`].
pub mod icons {
    /// Land, land with owners, owners.
    pub const MAP_MODE: usize = 0;
    pub const EXIT: usize = 60;
    pub const TURN_PAGE: usize = 61;
    pub const DIGIT: usize = 78;
    pub const MINUS: usize = 220;
    pub const PLUS: usize = 221;
    pub const ATTACK: usize = 222;
    /// Mission, training, one player, two players, demo.
    pub const GAME_KIND: usize = 260;
    /// Opponents 1 to 11, the player, a friend; see [`super::FACES`].
    pub const FACE: usize = 268;
    pub const NOBODY: usize = 281;
}

/// Numbers of the sounds, see [`crate::Game::sound`]. No file names them, so
/// some names may be wrong; 58 and 66 have none yet.
pub mod sound {
    pub const MESSAGE: usize = 1;
    pub const ACCEPTED: usize = 2;
    pub const REFUSED: usize = 4;
    pub const UNDO: usize = 6;
    pub const CLICK: usize = 8;
    pub const FIGHT: [usize; 4] = [10, 14, 18, 22];
    pub const GEOLOGIST_FINDS: usize = 26;
    pub const PICK: usize = 28;
    pub const WEAPON_SMITH: usize = 30;
    pub const AXE: usize = 32;
    pub const TREE_FALLS: usize = 34;
    pub const WOOD_HAMMER: usize = 36;
    pub const MINE_LIFT: usize = 38;
    pub const BUILDER: usize = 40;
    pub const SAW: usize = 42;
    pub const MILL: usize = 43;
    pub const BUTCHER: usize = 44;
    pub const GEOLOGIST: usize = 46;
    pub const PLANTING: usize = 48;
    pub const DIGGING: usize = 50;
    pub const MOWING: usize = 52;
    pub const FISHING: usize = 54;
    pub const PIG: usize = 60;
    pub const SMELTER: usize = 62;
    pub const ROWING: usize = 64;
    pub const KNIGHT_DIES: usize = 69;
    pub const BIRDS: [usize; 4] = [70, 74, 78, 82];
    /// A castle is placed, a building has burnt down.
    pub const AHH: usize = 76;
    pub const FIRE: usize = 84;
    pub const WAVES: usize = 86;
    pub const WIND: usize = 88;
}

/// Number of faces.
pub const FACES: u8 = 13;

/// The icon entry of a face, 1 to [`FACES`].
pub fn face(number: u8) -> Option<usize> {
    (1..=FACES).contains(&number).then(|| icon(icons::FACE - 1 + number as usize))
}

/// Letters of 8 x 8 pixels in the order they are stored.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÜ0123456789.-:?%";
const LETTER: usize = 750;
const LETTER_SHADOW: usize = 810;
/// Distance from one letter to the next.
pub const LETTER_WIDTH: i32 = 8;

/// The entries of a letter and of its shadow. The pixels have index 0: give
/// them a colour with [`crate::Picture::recolored`]. The font has only
/// capitals; `None` for everything else, also for the space, the comma and
/// the apostrophe.
pub fn letter(c: char) -> Option<(usize, usize)> {
    let place = LETTERS.chars().position(|l| l == c)?;
    Some((LETTER + place, LETTER_SHADOW + place))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names() {
        for (i, g) in Good::ALL.into_iter().enumerate() {
            assert_eq!((g.number(), Good::from_number(i + 1)), (i + 1, Some(g)));
        }
        for (i, b) in Building::ALL.into_iter().enumerate() {
            assert_eq!((b.number(), Building::from_number(i + 1)), (i + 1, Some(b)));
        }
        for (i, j) in Job::ALL.into_iter().enumerate() {
            assert_eq!((j.number(), Job::from_number(i)), (i, Some(j)));
        }
        assert_eq!((Good::from_number(0), Good::from_number(27)), (None, None));
        assert_eq!(Job::from_number(27), None);
        let heads = [Job::Builder, Job::Storekeeper, Job::Lumberjack, Job::Geologist, Job::Knight5];
        let want = [Some(882), None, Some(883), Some(898), Some(903)];
        assert_eq!(heads.map(Job::icon), want);
        assert_eq!((Building::from_number(0), Building::from_number(25)), (None, None));
        assert_eq!(Good::Shield.picture(), 346);
        assert_eq!(Good::Fish.icon(), 904);
        assert_eq!(Building::Castle.scaffold(), None);
        assert_eq!((face(1), face(13), face(0), face(14)), (Some(1138), Some(1150), None, None));
    }

    #[test]
    fn letters() {
        assert_eq!(letter('A'), Some((750, 810)));
        assert_eq!(letter('%'), Some((793, 853)));
        assert_eq!((letter('a'), letter(' ')), (None, None));
    }

    #[test]
    fn objects() {
        assert_eq!(object::picture(object::TREE), Some(1250));
        assert_eq!(object::picture(object::EMPTY_SIGN), Some(1362));
        assert_eq!(object::picture(object::RIPE_FIELD), object::picture(110));
        assert_eq!([1, 50, 127].map(object::picture), [None; 3]);
    }
}
