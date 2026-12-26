//! Numeric ids used by the rules.

pub mod settler {
    pub const CARRIER: u16 = 1;
    pub const DIGGER: u16 = 2;
    pub const BUILDER: u16 = 3;
    pub const PRIEST: u16 = 45;
    pub const DONKEY: u16 = 60;
}

pub mod good {
    pub const AMMO: u8 = 2;
    pub const ARMOR: u8 = 3;
    pub const AXE: u8 = 4;
    pub const BATTLEAXE: u8 = 5;
    pub const BLOWGUN: u8 = 6;
    pub const BOARD: u8 = 7;
    pub const BOW: u8 = 8;
    pub const BREAD: u8 = 9;
    pub const COAL: u8 = 10;
    pub const FISH: u8 = 11;
    pub const GOLDBAR: u8 = 14;
    pub const GOLDORE: u8 = 15;
    pub const GRAIN: u8 = 16;
    pub const HAMMER: u8 = 18;
    pub const IRONBAR: u8 = 20;
    pub const IRONORE: u8 = 21;
    pub const LOG: u8 = 22;
    pub const MEAT: u8 = 24;
    pub const PICKAXE: u8 = 25;
    pub const ROD: u8 = 27;
    pub const SAW: u8 = 28;
    pub const SCYTHE: u8 = 29;
    pub const SHOVEL: u8 = 31;
    pub const STONE: u8 = 32;
    pub const SULFUR: u8 = 33;
    pub const SWORD: u8 = 34;
    pub const WATER: u8 = 36;
    pub const BACKPACKCATAPULT: u8 = 38;
    /// The goods of the game's files. A match draws from these.
    pub const ORIGINAL: usize = 43;
    // those of the engine's own tribes (`folk`)
    pub const BEER: u8 = 43;
    pub const RICE: u8 = 44;
    pub const LIQUOR: u8 = 45;
    pub const SLING: u8 = 46;
    pub const FIRELANCE: u8 = 47;
    pub const NET: u8 = 48;
    pub const BOLT: u8 = 49;
    pub const COUNT: usize = 50;
}

pub mod building {
    pub const WOODCUTTERHUT: u16 = 1;
    pub const SAWMILL: u16 = 3;
    pub const STONECUTTERHUT: u16 = 4;
    pub const WATERWORKHUT: u16 = 5;
    pub const FISHERHUT: u16 = 6;
    pub const HUNTERHUT: u16 = 7;
    pub const MILL: u16 = 9;
    pub const BAKERY: u16 = 10;
    pub const GRAINFARM: u16 = 11;
    pub const ANIMALRANCH: u16 = 12;
    pub const DONKEYRANCH: u16 = 13;
    pub const STONEMINE: u16 = 14;
    pub const IRONMINE: u16 = 15;
    pub const GOLDMINE: u16 = 16;
    pub const COALMINE: u16 = 17;
    pub const SULFURMINE: u16 = 18;
    pub const SMELTGOLD: u16 = 19;
    pub const SMELTIRON: u16 = 20;
    pub const TOOLSMITH: u16 = 21;
    pub const WEAPONSMITH: u16 = 22;
    pub const VEHICLEHALL: u16 = 23;
    pub const CHARCOALMAKER: u16 = 25;
    pub const HEALERHUT: u16 = 27;
    pub const AMMOMAKERHUT: u16 = 28;
    pub const MARKETPLACE: u16 = 33;
    pub const STORAGEAREA: u16 = 34;
    pub const VINYARD: u16 = 35;
    pub const AGAVEFARMERHUT: u16 = 36;
    pub const TEQUILAMAKERHUT: u16 = 37;
    pub const BEEKEEPERHUT: u16 = 38;
    pub const MEADMAKERHUT: u16 = 39;
    pub const PORTA: u16 = 52;
    pub const SHIPYARDA: u16 = 58;
    pub const SUNFLOWERFARMERHUT: u16 = 82;
    // those of the engine's own tribes (`folk`)
    pub const BREWERY: u16 = 83;
    pub const RICEFARM: u16 = 84;
    pub const DISTILLERY: u16 = 85;
    pub const LABORATORY: u16 = 86;

    /// Orientation variants share their base type for logistics counters
    /// (ports B..H → port A, shipyards B..H → shipyard A; G/H are 76..79).
    pub fn canonical(t: u16) -> u16 {
        match t {
            53..=57 | 78 | 79 => PORTA,
            59..=63 | 76 | 77 => SHIPYARDA,
            _ => t,
        }
    }

    /// What the build menu and the map scripts call a building: "port" (32)
    /// or "shipyard" (31), whichever way it faces.
    pub fn plain(t: u16) -> u16 {
        match canonical(t) {
            PORTA => 32,
            SHIPYARDA => 31,
            _ => t,
        }
    }
}

/// Beside the `TRIGGER_*` of the workers' lists: a ranch has one animal more.
pub const HERD: i32 = 0;

pub mod house {
    pub const BUILDINGSITE: i32 = 0;
    pub const SIMPLE: i32 = 1;
    pub const WORKUP: i32 = 2;
    pub const ANIMALRANCH: i32 = 3;
    pub const PRODUCTION: i32 = 4;
    pub const WORKSHOP: i32 = 5;
    pub const GATHER: i32 = 6;
    pub const MINE: i32 = 7;
    pub const FARM: i32 = 8;
    pub const LOOKOUTTOWER: i32 = 9;
    pub const MILITARY: i32 = 10;
    pub const STORAGE: i32 = 12;
    pub const TRADE: i32 = 13;
    pub const RESIDENCE: i32 = 14;
    pub const CASTLE: i32 = 15;
    pub const SMALLTEMPLE: i32 = 16;
    pub const BIGTEMPLE: i32 = 17;
}

/// Plant types (settler `other`).
pub mod plant {
    pub const VINE: i32 = 0;
    pub const AGAVE: i32 = 1;
    pub const TREE: i32 = 2;
    pub const GRAIN: i32 = 3;
    pub const MUSHROOM: i32 = 4;
    pub const HIVE: i32 = 6;
    pub const SUNFLOWER: i32 = 7;
}

/// Map object types of crops.
pub mod object {
    pub const GRAPE: u16 = 162;
    pub const FLOWER1: u16 = 184;
    pub const FLOWER5: u16 = 188;
    pub const WHEAT1: u16 = 209;
    pub const WHEAT2: u16 = 210;
    pub const AGAVE: u16 = 211;
    /// Dark Tribe mushrooms (three looks).
    pub const MUSHROOM_DARK1: u16 = 212;
    pub const MUSHROOM_DARK3: u16 = 214;
    /// What the Dark Tribe's gardeners plant: it turns the land around it dark.
    pub const SHADOW_HERB: u16 = 216;
    pub const HIVE: u16 = 217;
    pub const SPECIAL_FLOWER: u16 = 221;
    pub const SUNFLOWER: u16 = 255;
}

pub mod task {
    pub const GO_VIRTUAL: i32 = 0;
    pub const WORK_VIRTUAL: i32 = 1;
    pub const WAIT_VIRTUAL: i32 = 2;
    pub const PRODUCE_VIRTUAL: i32 = 3;
    pub const PUT_GOOD_VIRTUAL: i32 = 4;
    pub const GET_GOOD_VIRTUAL: i32 = 5;
    pub const GO: i32 = 6;
    pub const GO_TO_POS: i32 = 7;
    pub const GO_TO_TARGET: i32 = 10;
    pub const RESOURCE_GATHERING: i32 = 13;
    pub const GO_HOME: i32 = 14;
    pub const WORK: i32 = 16;
    pub const WAIT: i32 = 17;
    pub const GO_TO_SOURCE_PILE: i32 = 18;
    pub const GO_TO_DESTINATION_PILE: i32 = 19;
    pub const PUT_GOOD: i32 = 21;
    pub const GET_GOOD: i32 = 22;
    pub const CHECKIN: i32 = 24;
    pub const PLANT: i32 = 25;
    pub const WORK_ON_ENTITY: i32 = 28;
    pub const WORK_ON_ENTITY_VIRTUAL: i32 = 29;
    pub const RESOURCE_GATHERING_VIRTUAL: i32 = 30;
}
