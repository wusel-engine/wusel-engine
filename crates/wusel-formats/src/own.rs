//! Goods, people and buildings that only the engine's own tribes have (those
//! of The Settlers III by the rules of The Settlers IV). Numbered after the
//! original's, whose names are in [`crate::defines`]. A number is for ever:
//! savegames have it.

pub const GOODS: &[(i32, &str)] = &[
    (43, "GOOD_BEER"),
    (44, "GOOD_RICE"),
    (45, "GOOD_LIQUOR"),
    (46, "GOOD_SLING"),
    (47, "GOOD_FIRELANCE"),
    (48, "GOOD_NET"),
    (49, "GOOD_STANDARD"),
    (50, "GOOD_CANNONBALL"),
    (51, "GOOD_BOLT"),
];

/// (69 and 70 are the tower door and the manakopter.)
pub const SETTLER_TYPES: &[(i32, &str)] = &[
    (71, "SETTLER_SLINGER_01"),
    (72, "SETTLER_SLINGER_02"),
    (73, "SETTLER_SLINGER_03"),
    (74, "SETTLER_FIRELANCER_01"),
    (75, "SETTLER_FIRELANCER_02"),
    (76, "SETTLER_FIRELANCER_03"),
    (77, "SETTLER_NETTHROWER_01"),
    (78, "SETTLER_NETTHROWER_02"),
    (79, "SETTLER_NETTHROWER_03"),
    (80, "SETTLER_STANDARDBEARER_01"),
    (81, "SETTLER_STANDARDBEARER_02"),
    (82, "SETTLER_STANDARDBEARER_03"),
    (83, "SETTLER_BREWER"),
    (84, "SETTLER_RICEFARMER"),
    (85, "SETTLER_DISTILLER"),
    (86, "SETTLER_ALCHEMIST"),
];

pub const BUILDING_TYPES: &[(i32, &str)] = &[
    (83, "BUILDING_BREWERY"),
    (84, "BUILDING_RICEFARM"),
    (85, "BUILDING_DISTILLERY"),
    (86, "BUILDING_LABORATORY"),
];

/// The name of a number in one of the original's tables or in ours after it.
pub fn name(original: &[(i32, &'static str)], own: &[(i32, &'static str)], value: i32) -> Option<&'static str> {
    original.iter().chain(own).find(|e| e.0 == value).map(|e| e.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defines;

    /// No number and no name twice.
    #[test]
    fn numbered_after_the_original() {
        for (original, own) in [
            (defines::GOODS, GOODS),
            (defines::SETTLER_TYPES, SETTLER_TYPES),
            (defines::BUILDING_TYPES, BUILDING_TYPES),
        ] {
            for (i, (number, word)) in own.iter().enumerate() {
                assert!(original.iter().all(|o| o.0 != *number && o.1 != *word), "{word}");
                assert!(own[..i].iter().all(|o| o.0 < *number && o.1 != *word), "{word}");
                assert_eq!(name(original, own, *number), Some(*word));
            }
        }
    }
}
