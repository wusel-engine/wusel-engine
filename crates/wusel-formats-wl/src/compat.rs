// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Names that maps from older versions use for things that are called
//! something else today.

/// What a name stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Resource,
    Terrain,
    Critter,
    Immovable,
    Building,
}

/// The four worlds of old maps. Since then there is only one, and names are
/// unique in all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldWorld {
    Greenland,
    Blackland,
    Winterland,
    Desert,
}

impl OldWorld {
    pub fn parse(name: &str) -> Option<OldWorld> {
        match name {
            "greenland" => Some(OldWorld::Greenland),
            "blackland" => Some(OldWorld::Blackland),
            "winterland" => Some(OldWorld::Winterland),
            "desert" => Some(OldWorld::Desert),
            _ => None,
        }
    }

    /// The theme that a map of this world has now.
    pub fn theme(self) -> &'static str {
        match self {
            OldWorld::Greenland => "summer",
            OldWorld::Blackland => "wasteland",
            OldWorld::Winterland => "winter",
            OldWorld::Desert => "desert",
        }
    }
}

/// Today's name; most names did not change.
pub fn current(world: Option<OldWorld>, kind: Kind, name: &str) -> &str {
    let table: &[(&'static str, &'static str)] = match (kind, world) {
        (Kind::Building, _) => &[(
            "amazons_cassava_root_plantation",
            "amazons_cassava_plantation",
        )],
        (Kind::Resource, None) => RESOURCES,
        (Kind::Resource, Some(_)) => OLD_RESOURCES,
        (Kind::Terrain, None) => TERRAINS,
        (Kind::Terrain, Some(OldWorld::Greenland)) => GREENLAND_TERRAINS,
        (Kind::Terrain, Some(OldWorld::Blackland)) => BLACKLAND_TERRAINS,
        (Kind::Terrain, Some(OldWorld::Winterland)) => WINTERLAND_TERRAINS,
        (Kind::Terrain, Some(OldWorld::Desert)) => DESERT_TERRAINS,
        (Kind::Critter, None) => CRITTERS,
        (Kind::Critter, Some(OldWorld::Greenland)) => GREENLAND_CRITTERS,
        (Kind::Critter, Some(OldWorld::Winterland)) => WINTERLAND_CRITTERS,
        (Kind::Critter, Some(OldWorld::Blackland | OldWorld::Desert)) => &[],
        (Kind::Immovable, None) => IMMOVABLES,
        (Kind::Immovable, Some(OldWorld::Greenland)) => GREENLAND_IMMOVABLES,
        (Kind::Immovable, Some(OldWorld::Blackland)) => BLACKLAND_IMMOVABLES,
        (Kind::Immovable, Some(OldWorld::Winterland)) => WINTERLAND_IMMOVABLES,
        (Kind::Immovable, Some(OldWorld::Desert)) => DESERT_IMMOVABLES,
    };
    match table.binary_search_by(|entry| entry.0.cmp(name)) {
        Ok(at) => table[at].1,
        Err(_) => name,
    }
}

/// Old names of resources.
const RESOURCES: &[(&str, &str)] = &[
    ("coal", "resource_coal"),
    ("fish", "resource_fish"),
    ("gold", "resource_gold"),
    ("granite", "resource_stones"),
    ("iron", "resource_iron"),
    ("stones", "resource_stones"),
    ("water", "resource_water"),
];

/// Old names of terrains.
const TERRAINS: &[(&str, &str)] = &[
    ("ashes", "ashes1"),
    ("berg1", "summer_mountain1"),
    ("berg2", "summer_mountain2"),
    ("berg3", "summer_mountain3"),
    ("berg4", "summer_mountain4"),
    ("bergwiese", "summer_mountain_meadow"),
    ("schnee", "summer_snow"),
    ("steppe", "summer_steppe"),
    ("steppe_kahl", "summer_steppe_barren"),
    ("strand", "summer_beach"),
    ("sumpf", "summer_swamp"),
    ("taiga", "winter_tundra"),
    ("tundra", "winter_taiga1"),
    ("tundra2", "winter_taiga2"),
    ("tundra3", "winter_taiga3"),
    ("wasser", "summer_water"),
    ("wiese1", "summer_meadow1"),
    ("wiese2", "summer_meadow2"),
    ("wiese3", "summer_meadow3"),
    ("wiese4", "summer_meadow4"),
];

/// Old names of critters.
const CRITTERS: &[(&str, &str)] = &[("elk", "moose")];

/// Old names of immovables.
const IMMOVABLES: &[(&str, &str)] = &[
    ("blackland_stones1", "blackland_rocks1"),
    ("blackland_stones2", "blackland_rocks2"),
    ("blackland_stones3", "blackland_rocks3"),
    ("blackland_stones4", "blackland_rocks4"),
    ("blackland_stones5", "blackland_rocks5"),
    ("blackland_stones6", "blackland_rocks6"),
    ("cassavarootfield_harvested", "cassavafield_harvested"),
    ("cassavarootfield_medium", "cassavafield_medium"),
    ("cassavarootfield_ripe", "cassavafield_ripe"),
    ("cassavarootfield_small", "cassavafield_small"),
    ("cassavarootfield_tiny", "cassavafield_tiny"),
    ("desert_stones1", "desert_rocks1"),
    ("desert_stones2", "desert_rocks2"),
    ("desert_stones3", "desert_rocks3"),
    ("desert_stones4", "desert_rocks4"),
    ("desert_stones5", "desert_rocks5"),
    ("desert_stones6", "desert_rocks6"),
    ("greenland_stones1", "greenland_rocks1"),
    ("greenland_stones2", "greenland_rocks2"),
    ("greenland_stones3", "greenland_rocks3"),
    ("greenland_stones4", "greenland_rocks4"),
    ("greenland_stones5", "greenland_rocks5"),
    ("greenland_stones6", "greenland_rocks6"),
    ("winterland_stones1", "winterland_rocks1"),
    ("winterland_stones2", "winterland_rocks2"),
    ("winterland_stones3", "winterland_rocks3"),
    ("winterland_stones4", "winterland_rocks4"),
    ("winterland_stones5", "winterland_rocks5"),
    ("winterland_stones6", "winterland_rocks6"),
];

/// Of maps that belong to one of the four old worlds.
const OLD_RESOURCES: &[(&str, &str)] = &[
    ("coal", "resource_coal"),
    ("fish", "resource_fish"),
    ("gold", "resource_gold"),
    ("granit", "resource_stones"),
    ("iron", "resource_iron"),
    ("stones", "resource_stones"),
    ("water", "resource_water"),
];

/// World "greenland".
const GREENLAND_TERRAINS: &[(&str, &str)] = &[
    ("ashes", "ashes1"),
    ("berg1", "summer_mountain1"),
    ("berg2", "summer_mountain2"),
    ("berg3", "summer_mountain3"),
    ("berg4", "summer_mountain4"),
    ("bergwiese", "summer_mountain_meadow"),
    ("schnee", "summer_snow"),
    ("steppe", "summer_steppe"),
    ("steppe_kahl", "summer_steppe_barren"),
    ("strand", "summer_beach"),
    ("sumpf", "summer_swamp"),
    ("taiga", "winter_tundra"),
    ("tundra", "winter_taiga1"),
    ("tundra2", "winter_taiga2"),
    ("tundra3", "winter_taiga3"),
    ("wasser", "summer_water"),
    ("wiese1", "summer_meadow1"),
    ("wiese2", "summer_meadow2"),
    ("wiese3", "summer_meadow3"),
    ("wiese4", "summer_meadow4"),
];

/// World "greenland".
const GREENLAND_CRITTERS: &[(&str, &str)] = &[("deer", "stag"), ("elk", "moose")];

/// World "greenland".
const GREENLAND_IMMOVABLES: &[(&str, &str)] = &[
    ("sstones1", "standing_stone1_summer"),
    ("sstones2", "standing_stone2_summer"),
    ("sstones3", "standing_stone3_summer"),
    ("sstones4", "standing_stone4_summer"),
    ("sstones5", "standing_stone5_summer"),
    ("sstones6", "standing_stone6"),
    ("sstones7", "standing_stone7"),
    ("stones1", "greenland_rocks1"),
    ("stones2", "greenland_rocks2"),
    ("stones3", "greenland_rocks3"),
    ("stones4", "greenland_rocks4"),
    ("stones5", "greenland_rocks5"),
    ("stones6", "greenland_rocks6"),
    ("tree1", "aspen_summer_old"),
    ("tree1_m", "aspen_summer_mature"),
    ("tree1_s", "aspen_summer_pole"),
    ("tree1_t", "aspen_summer_sapling"),
    ("tree2", "oak_summer_old"),
    ("tree2_m", "oak_summer_mature"),
    ("tree2_s", "oak_summer_pole"),
    ("tree2_t", "oak_summer_sapling"),
    ("tree3", "spruce_summer_old"),
    ("tree3_m", "spruce_summer_mature"),
    ("tree3_s", "spruce_summer_pole"),
    ("tree3_t", "spruce_summer_sapling"),
    ("tree4", "alder_summer_old"),
    ("tree4_m", "alder_summer_mature"),
    ("tree4_s", "alder_summer_pole"),
    ("tree4_t", "alder_summer_sapling"),
    ("tree5", "birch_summer_old"),
    ("tree5_m", "birch_summer_mature"),
    ("tree5_s", "birch_summer_pole"),
    ("tree5_t", "birch_summer_sapling"),
    ("tree6", "beech_summer_old"),
    ("tree6_m", "beech_summer_mature"),
    ("tree6_s", "beech_summer_pole"),
    ("tree6_t", "beech_summer_sapling"),
    ("tree7", "larch_summer_old"),
    ("tree7_m", "larch_summer_mature"),
    ("tree7_s", "larch_summer_pole"),
    ("tree7_t", "larch_summer_sapling"),
    ("tree8", "rowan_summer_old"),
    ("tree8_m", "rowan_summer_mature"),
    ("tree8_s", "rowan_summer_pole"),
    ("tree8_t", "rowan_summer_sapling"),
];

/// World "blackland".
const BLACKLAND_TERRAINS: &[(&str, &str)] = &[
    ("ashes", "ashes1"),
    ("mountain1", "wasteland_mountain1"),
    ("mountain2", "wasteland_mountain2"),
    ("mountain3", "wasteland_mountain3"),
    ("mountain4", "wasteland_mountain4"),
    ("strand", "wasteland_beach"),
    ("taiga", "winter_tundra"),
    ("tundra", "winter_taiga1"),
    ("tundra2", "winter_taiga2"),
    ("tundra3", "winter_taiga3"),
    ("water", "wasteland_water"),
];

/// World "blackland".
const BLACKLAND_IMMOVABLES: &[(&str, &str)] = &[
    ("sstones1", "standing_stone1_wasteland"),
    ("sstones2", "standing_stone2_wasteland"),
    ("sstones3", "standing_stone3_wasteland"),
    ("sstones4", "standing_stone4_wasteland"),
    ("sstones5", "standing_stone5_wasteland"),
    ("sstones6", "standing_stone6"),
    ("sstones7", "standing_stone7"),
    ("stones1", "blackland_rocks1"),
    ("stones2", "blackland_rocks2"),
    ("stones3", "blackland_rocks3"),
    ("stones4", "blackland_rocks4"),
    ("stones5", "blackland_rocks5"),
    ("stones6", "blackland_rocks6"),
    ("tree1", "umbrella_red_wasteland_old"),
    ("tree1_m", "umbrella_red_wasteland_mature"),
    ("tree1_s", "umbrella_red_wasteland_pole"),
    ("tree1_t", "umbrella_red_wasteland_sapling"),
    ("tree2", "mushroom_dark_wasteland_old"),
    ("tree2_m", "mushroom_dark_wasteland_mature"),
    ("tree2_s", "mushroom_dark_wasteland_pole"),
    ("tree2_t", "mushroom_dark_wasteland_sapling"),
    ("tree3", "twine_wasteland_old"),
    ("tree3_m", "twine_wasteland_mature"),
    ("tree3_s", "twine_wasteland_pole"),
    ("tree3_t", "twine_wasteland_sapling"),
    ("tree4", "umbrella_green_wasteland_old"),
    ("tree4_m", "umbrella_green_wasteland_mature"),
    ("tree4_s", "umbrella_green_wasteland_pole"),
    ("tree4_t", "umbrella_green_wasteland_sapling"),
    ("tree5", "mushroom_red_wasteland_old"),
    ("tree5_m", "mushroom_red_wasteland_mature"),
    ("tree5_s", "mushroom_red_wasteland_pole"),
    ("tree5_t", "mushroom_red_wasteland_sapling"),
    ("tree6", "mushroom_green_wasteland_old"),
    ("tree6_m", "mushroom_green_wasteland_mature"),
    ("tree6_s", "mushroom_green_wasteland_pole"),
    ("tree6_t", "mushroom_green_wasteland_sapling"),
    ("tree7", "cirrus_wasteland_old"),
    ("tree7_m", "cirrus_wasteland_mature"),
    ("tree7_s", "cirrus_wasteland_pole"),
    ("tree7_t", "cirrus_wasteland_sapling"),
    ("tree8", "liana_wasteland_old"),
    ("tree8_m", "liana_wasteland_mature"),
    ("tree8_s", "liana_wasteland_pole"),
    ("tree8_t", "liana_wasteland_sapling"),
];

/// World "winterland".
const WINTERLAND_TERRAINS: &[(&str, &str)] = &[
    ("ashes", "ashes1"),
    ("ice_flows", "ice_floes"),
    ("ice_flows2", "ice_floes2"),
    ("mountain1", "winter_mountain1"),
    ("mountain2", "winter_mountain2"),
    ("mountain3", "winter_mountain3"),
    ("mountain4", "winter_mountain4"),
    ("strand", "winter_beach"),
    ("taiga", "winter_tundra"),
    ("tundra", "winter_taiga1"),
    ("tundra2", "winter_taiga2"),
    ("tundra3", "winter_taiga3"),
    ("water", "winter_water"),
];

/// World "winterland".
const WINTERLAND_CRITTERS: &[(&str, &str)] = &[("deer", "stag"), ("elk", "moose")];

/// World "winterland".
const WINTERLAND_IMMOVABLES: &[(&str, &str)] = &[
    ("sstones1", "standing_stone1_winter"),
    ("sstones2", "standing_stone2_winter"),
    ("sstones3", "standing_stone3_winter"),
    ("sstones4", "standing_stone4_winter"),
    ("sstones5", "standing_stone5_winter"),
    ("sstones6", "standing_stone6"),
    ("sstones7", "standing_stone7"),
    ("stones1", "winterland_rocks1"),
    ("stones2", "winterland_rocks2"),
    ("stones3", "winterland_rocks3"),
    ("stones4", "winterland_rocks4"),
    ("stones5", "winterland_rocks5"),
    ("stones6", "winterland_rocks6"),
    ("track", "track_winter"),
    ("tree1", "aspen_summer_old"),
    ("tree1_m", "aspen_summer_mature"),
    ("tree1_s", "aspen_summer_pole"),
    ("tree1_t", "aspen_summer_sapling"),
    ("tree2", "oak_summer_old"),
    ("tree2_m", "oak_summer_mature"),
    ("tree2_s", "oak_summer_pole"),
    ("tree2_t", "oak_summer_sapling"),
    ("tree3", "spruce_summer_old"),
    ("tree3_m", "spruce_summer_mature"),
    ("tree3_s", "spruce_summer_pole"),
    ("tree3_t", "spruce_summer_sapling"),
    ("tree4", "maple_winter_old"),
    ("tree4_m", "maple_winter_mature"),
    ("tree4_s", "maple_winter_pole"),
    ("tree4_t", "maple_winter_sapling"),
    ("tree5", "birch_summer_old"),
    ("tree5_m", "birch_summer_mature"),
    ("tree5_s", "birch_summer_pole"),
    ("tree5_t", "birch_summer_sapling"),
    ("tree6", "beech_summer_old"),
    ("tree6_m", "beech_summer_mature"),
    ("tree6_s", "beech_summer_pole"),
    ("tree6_t", "beech_summer_sapling"),
    ("tree7", "larch_summer_old"),
    ("tree7_m", "larch_summer_mature"),
    ("tree7_s", "larch_summer_pole"),
    ("tree7_t", "larch_summer_sapling"),
    ("tree8", "rowan_summer_old"),
    ("tree8_m", "rowan_summer_mature"),
    ("tree8_s", "rowan_summer_pole"),
    ("tree8_t", "rowan_summer_sapling"),
];

/// World "desert".
const DESERT_TERRAINS: &[(&str, &str)] = &[
    ("ashes", "ashes1"),
    ("beach", "desert_beach"),
    ("steppe", "desert_steppe"),
    ("taiga", "winter_tundra"),
    ("tundra", "winter_taiga1"),
    ("tundra2", "winter_taiga2"),
    ("tundra3", "winter_taiga3"),
    ("wasser", "desert_water"),
];

/// World "desert".
const DESERT_IMMOVABLES: &[(&str, &str)] = &[
    ("deadtree2", "deadtree5"),
    ("deadtree3", "deadtree6"),
    ("sstones1", "standing_stone1_desert"),
    ("sstones2", "standing_stone2_desert"),
    ("sstones3", "standing_stone3_desert"),
    ("sstones4", "standing_stone4_desert"),
    ("sstones5", "standing_stone5_desert"),
    ("sstones6", "standing_stone6"),
    ("sstones7", "standing_stone7"),
    ("stones1", "desert_rocks1"),
    ("stones2", "desert_rocks2"),
    ("stones3", "desert_rocks3"),
    ("stones4", "desert_rocks4"),
    ("stones5", "desert_rocks5"),
    ("stones6", "desert_rocks6"),
    ("tree1", "palm_date_desert_old"),
    ("tree1_m", "palm_date_desert_mature"),
    ("tree1_s", "palm_date_desert_pole"),
    ("tree1_t", "palm_date_desert_sapling"),
    ("tree2", "palm_borassus_desert_old"),
    ("tree2_m", "palm_borassus_desert_mature"),
    ("tree2_s", "palm_borassus_desert_pole"),
    ("tree2_t", "palm_borassus_desert_sapling"),
    ("tree3", "palm_coconut_desert_old"),
    ("tree3_m", "palm_coconut_desert_mature"),
    ("tree3_s", "palm_coconut_desert_pole"),
    ("tree3_t", "palm_coconut_desert_sapling"),
    ("tree4", "palm_roystonea_desert_old"),
    ("tree4_m", "palm_roystonea_desert_mature"),
    ("tree4_s", "palm_roystonea_desert_pole"),
    ("tree4_t", "palm_roystonea_desert_sapling"),
    ("tree5", "palm_oil_desert_old"),
    ("tree5_m", "palm_oil_desert_mature"),
    ("tree5_s", "palm_oil_desert_pole"),
    ("tree5_t", "palm_oil_desert_sapling"),
    ("tree6", "beech_summer_old"),
    ("tree6_m", "beech_summer_mature"),
    ("tree6_s", "beech_summer_pole"),
    ("tree6_t", "beech_summer_sapling"),
    ("tree7", "larch_summer_old"),
    ("tree7_m", "larch_summer_mature"),
    ("tree7_s", "larch_summer_pole"),
    ("tree7_t", "larch_summer_sapling"),
    ("tree8", "rowan_summer_old"),
    ("tree8_m", "rowan_summer_mature"),
    ("tree8_s", "rowan_summer_pole"),
    ("tree8_t", "rowan_summer_sapling"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted_and_names_change_once() {
        let kinds = [
            Kind::Resource,
            Kind::Terrain,
            Kind::Critter,
            Kind::Immovable,
        ];
        let worlds = [
            None,
            Some(OldWorld::Greenland),
            Some(OldWorld::Blackland),
            Some(OldWorld::Winterland),
            Some(OldWorld::Desert),
        ];
        for table in [
            RESOURCES,
            TERRAINS,
            CRITTERS,
            IMMOVABLES,
            OLD_RESOURCES,
            GREENLAND_TERRAINS,
            GREENLAND_CRITTERS,
            GREENLAND_IMMOVABLES,
            BLACKLAND_TERRAINS,
            BLACKLAND_IMMOVABLES,
            WINTERLAND_TERRAINS,
            WINTERLAND_CRITTERS,
            WINTERLAND_IMMOVABLES,
            DESERT_TERRAINS,
            DESERT_IMMOVABLES,
        ] {
            assert!(
                table.windows(2).all(|pair| pair[0].0 < pair[1].0),
                "{table:?}"
            );
        }
        for world in worlds {
            for kind in kinds {
                assert_eq!(current(world, kind, "no_such_name"), "no_such_name");
            }
        }
        assert_eq!(current(None, Kind::Terrain, "wiese1"), "summer_meadow1");
        let winter = OldWorld::parse("winterland");
        assert_eq!(
            current(winter, Kind::Immovable, "tree4"),
            "maple_winter_old"
        );
        assert_eq!(current(winter, Kind::Resource, "granit"), "resource_stones");
    }
}
