// SPDX-License-Identifier: GPL-3.0-or-later

//! Tribes that live by the rules of another game: what these rules call a thing, and what it is
//! at home.

use wusel_formats::defines::{BUILDING_TYPES, SETTLER_TYPES};
use wusel_formats::own;
use wusel_game::folk;

/// What only the tribes of Settlers IV have by the rules of Settlers III: its name there, the
/// tribe's number at home and the name in Settlers IV.
const IN_THREE: [(&str, u8, &str); 32] = [
    ("AGAVE_FARM", 2, "BUILDING_AGAVEFARMERHUT"),
    ("AGAVE_DISTILLERY", 2, "BUILDING_TEQUILAMAKERHUT"),
    ("SUNFLOWER_FARM", 4, "BUILDING_SUNFLOWERFARMERHUT"),
    ("OIL_PRESS", 4, "BUILDING_SUNFLOWEROILMAKERHUT"),
    ("AGAVE_FARMER", 2, "SETTLER_AGAVEFARMER"),
    ("AGAVE_DISTILLER", 2, "SETTLER_TEQUILAMAKER"),
    ("SUNFLOWER_FARMER", 4, "SETTLER_SUNFLOWERFARMER"),
    ("OIL_PRESSER", 4, "SETTLER_SUNFLOWEROILMAKER"),
    ("AXE_WARRIOR_L1", 1, "SETTLER_AXEWARRIOR_01"),
    ("AXE_WARRIOR_L2", 1, "SETTLER_AXEWARRIOR_02"),
    ("AXE_WARRIOR_L3", 1, "SETTLER_AXEWARRIOR_03"),
    ("BLOWGUNNER_L1", 2, "SETTLER_BLOWGUNWARRIOR_01"),
    ("BLOWGUNNER_L2", 2, "SETTLER_BLOWGUNWARRIOR_02"),
    ("BLOWGUNNER_L3", 2, "SETTLER_BLOWGUNWARRIOR_03"),
    ("BACKPACK_CATAPULTIST_L1", 4, "SETTLER_BACKPACKCATAPULTIST_01"),
    ("BACKPACK_CATAPULTIST_L2", 4, "SETTLER_BACKPACKCATAPULTIST_02"),
    ("BACKPACK_CATAPULTIST_L3", 4, "SETTLER_BACKPACKCATAPULTIST_03"),
    ("MEDIC_L1", 0, "SETTLER_MEDIC_01"),
    ("MEDIC_L2", 0, "SETTLER_MEDIC_02"),
    ("MEDIC_L3", 0, "SETTLER_MEDIC_03"),
    ("THORS_HAMMER", 1, "VEHICLE_WARMACHINE"),
    ("POWDER_THROWER", 2, "VEHICLE_WARMACHINE"),
    ("ARROW_THROWER", 4, "VEHICLE_WARMACHINE"),
    ("STONE_THROWER", 0, "VEHICLE_WARMACHINE"),
    ("AGAVE", 2, "GOOD_AGAVE"),
    ("AGAVE_SPIRIT", 2, "GOOD_TEQUILA"),
    ("SUNFLOWER", 4, "GOOD_SUNFLOWER"),
    ("SUNFLOWER_OIL", 4, "GOOD_SUNFLOWEROIL"),
    ("BATTLE_AXE", 1, "GOOD_BATTLEAXE"),
    ("BLOWGUN", 2, "GOOD_BLOWGUN"),
    ("BACKPACK_CATAPULT", 4, "GOOD_BACKPACKCATAPULT"),
    ("MEDIC_BAG", 0, "GOOD_ARMOR"),
];

/// Something that only tribes of Settlers IV have in Settlers III. `Some(None)`: another one.
pub fn four_in_three(name: &str, home: u8) -> Option<Option<&'static str>> {
    let found = IN_THREE.iter().find(|t| t.0 == name)?;
    Some((found.1 == home).then_some(found.2))
}

/// Who makes a tribe's drink in Settlers IV, or something else that not all have, and where.
const CRAFTS: [(&str, &str); 11] = [
    ("SETTLER_VINTNER", "BUILDING_VINYARD"),
    ("SETTLER_BEEKEEPER", "BUILDING_BEEKEEPERHUT"),
    ("SETTLER_MEADMAKER", "BUILDING_MEADMAKERHUT"),
    ("SETTLER_AGAVEFARMER", "BUILDING_AGAVEFARMERHUT"),
    ("SETTLER_TEQUILAMAKER", "BUILDING_TEQUILAMAKERHUT"),
    ("SETTLER_SUNFLOWERFARMER", "BUILDING_SUNFLOWERFARMERHUT"),
    ("SETTLER_SUNFLOWEROILMAKER", "BUILDING_SUNFLOWEROILMAKERHUT"),
    ("SETTLER_BREWER", "BUILDING_BREWERY"),
    ("SETTLER_RICEFARMER", "BUILDING_RICEFARM"),
    ("SETTLER_DISTILLER", "BUILDING_DISTILLERY"),
    ("SETTLER_ALCHEMIST", "BUILDING_LABORATORY"),
];

/// Soldiers of which each tribe of Settlers IV has only one kind.
const FIGHTERS: [&str; 8] = [
    "MEDIC", "AXEWARRIOR", "BLOWGUNWARRIOR", "BACKPACKCATAPULTIST",
    "SLINGER", "FIRELANCER", "NETTHROWER", "STANDARDBEARER",
];

/// Settlers that only one of the tribes of Settlers IV has at home, by its number.
const ALONE: [(&str, u8); 16] = [
    ("SETTLER_VINTNER", 0),
    ("SETTLER_MEDIC_", 0),
    ("SETTLER_BEEKEEPER", 1),
    ("SETTLER_MEADMAKER", 1),
    ("SETTLER_AXEWARRIOR_", 1),
    ("SETTLER_AGAVEFARMER", 2),
    ("SETTLER_TEQUILAMAKER", 2),
    ("SETTLER_BLOWGUNWARRIOR_", 2),
    ("SETTLER_DARKGARDENER", 3),
    ("SETTLER_MUSHROOMFARMER", 3),
    ("SETTLER_SHAMAN", 3),
    ("SETTLER_SLAVED_SETTLER", 3),
    ("SETTLER_MANACOPTERMASTER", 3),
    ("SETTLER_SUNFLOWERFARMER", 4),
    ("SETTLER_SUNFLOWEROILMAKER", 4),
    ("SETTLER_BACKPACKCATAPULTIST_", 4),
];

/// The only tribe of Settlers IV with such settlers, if there is only one.
pub fn only_in_four(name: &str) -> Option<u8> {
    ALONE.iter().find(|a| name.starts_with(a.0)).map(|a| a.1)
}

/// The number of a building in Settlers IV, if this tribe of Settlers III has it there.
pub fn building_in_four(name: &str, tribe: u8) -> Option<u16> {
    let id = number(BUILDING_TYPES, own::BUILDING_TYPES, name)?;
    let theirs = |b: u16| folk::own_building(tribe, b);
    let is_theirs = if CRAFTS.iter().any(|c| c.1 == name) {
        let last = own::BUILDING_TYPES.iter().map(|b| b.0 as u16).max().unwrap_or(0);
        // it has the place of another one, or makes the drink
        folk::get(tribe).is_some_and(|f| f.brewing.contains(&id)) || (0..=last).any(|b| b != id && theirs(b) == Some(id))
    } else {
        theirs(id) == Some(id)
    };
    is_theirs.then_some(id)
}

/// The same for a settler.
pub fn settler_in_four(name: &str, tribe: u8) -> Option<u16> {
    let id = number(SETTLER_TYPES, own::SETTLER_TYPES, name)?;
    let kind = name.strip_prefix("SETTLER_")?;
    let is_theirs = if let Some((_, place)) = CRAFTS.iter().find(|c| c.0 == name) {
        building_in_four(place, tribe).is_some()
    } else if FIGHTERS.iter().any(|f| kind.rsplit_once('_').is_some_and(|k| k.0 == *f)) {
        folk::soldier(id).is_some_and(|s| s.0.tribe == tribe)
    } else {
        true
    };
    is_theirs.then_some(id)
}

/// The number of a name in one of the original's tables or in ours after it.
pub fn number(original: &[(i32, &'static str)], own: &[(i32, &'static str)], name: &str) -> Option<u16> {
    original.iter().chain(own).find(|e| e.1 == name).and_then(|e| u16::try_from(e.0).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats::defines::{GOODS, VEHICLE_TYPES};
    use wusel_s3::kinds::{BuildingKind, Good, MovableKind};

    #[test]
    fn all_names_exist() {
        for (three, _, four) in IN_THREE {
            let is_known = BuildingKind::from_name(three).is_some() || MovableKind::from_name(three).is_some() || Good::from_name(three).is_some();
            assert!(is_known, "{three}");
            let tables = [BUILDING_TYPES, SETTLER_TYPES, VEHICLE_TYPES, GOODS];
            assert!(tables.iter().any(|t| t.iter().any(|e| e.1 == four)), "{four}");
        }
        for (name, _) in ALONE {
            assert!(SETTLER_TYPES.iter().any(|t| t.1.starts_with(name)), "{name}");
        }
        for (who, place) in CRAFTS {
            assert!(number(SETTLER_TYPES, own::SETTLER_TYPES, who).is_some(), "{who}");
            assert!(number(BUILDING_TYPES, own::BUILDING_TYPES, place).is_some(), "{place}");
        }
    }

    #[test]
    fn everybody_has_only_what_is_theirs() {
        let [egyptians, asians, amazons, romans] = [folk::EGYPTIANS, folk::ASIANS, folk::AMAZONS, folk::ROMANS_3];
        let has = |name: &str| [egyptians, asians, amazons, romans].map(|t| building_in_four(name, t).is_some());
        assert_eq!(has("BUILDING_SAWMILL"), [true; 4]);
        assert_eq!(has("BUILDING_BREWERY"), [true, false, false, false]);
        assert_eq!(has("BUILDING_RICEFARM"), [false, true, false, false]);
        assert_eq!(has("BUILDING_BEEKEEPERHUT"), [false, false, true, false]);
        assert_eq!(has("BUILDING_LABORATORY"), [false, false, true, false]);
        assert_eq!(has("BUILDING_VINYARD"), [false, false, false, true]);
        assert_eq!(has("BUILDING_TEQUILAMAKERHUT"), [false; 4]);
        assert!(settler_in_four("SETTLER_SLINGER_02", egyptians).is_some() && settler_in_four("SETTLER_SLINGER_02", asians).is_none());
        assert!(settler_in_four("SETTLER_MEDIC_01", romans).is_none() && settler_in_four("SETTLER_BREWER", egyptians).is_some());
        assert_eq!(four_in_three("THORS_HAMMER", 1), Some(Some("VEHICLE_WARMACHINE")));
        assert_eq!((four_in_three("THORS_HAMMER", 0), four_in_three("FARMER", 0)), (Some(None), None));
    }
}
