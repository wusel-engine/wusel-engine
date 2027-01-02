// SPDX-License-Identifier: GPL-3.0-or-later

//! What a town consists of: stages, each with buildings and how many of them there shall be in all.
//! For now it is one order for everybody, the small one of the Romans with many goods at the start. Later the strategy chooses and changes it.

use serde::{Deserialize, Serialize};

/// The buildings by their numbers in the game.
pub mod b {
    pub use wusel_game::ids::building::{
        ANIMALRANCH as RANCH, BAKERY, COALMINE, FISHERHUT as FISHER, FORESTERHUT as FORESTER, GOLDMINE, GRAINFARM as FARM, HUNTERHUT as HUNTER,
        IRONMINE, MILL, SAWMILL, SMELTGOLD, SMELTIRON, STONECUTTERHUT as STONECUTTER, STONEMINE, TOOLSMITH, WATERWORKHUT as WATERWORKS, WEAPONSMITH,
        WOODCUTTERHUT as WOODCUTTER,
    };
    pub use wusel_game::military::bt::{BARRACKS, BIG_TOWER, CASTLE, SMALL_TOWER};
    pub const SLAUGHTER: u16 = 8;
    pub const STORE: u16 = 34;
    pub const HOME: u16 = 41;
    pub const HOMES: [u16; 3] = [40, 41, 42];
}

pub struct Stage {
    pub name: &'static str,
    pub wants: &'static [(u16, usize)],
}

const fn stage(name: &'static str, wants: &'static [(u16, usize)]) -> Stage {
    Stage { name, wants }
}

/// What a tower of the opening is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    None,
    /// The wood of the start.
    Wood,
    /// The rocks of the start, or else the way to the mountain.
    Rocks,
    Mountain,
    /// A mountain with this kind of ore (coal, iron, gold), and nothing else.
    Ore(usize),
}

/// The first buildings of the Romans on a random map with rich mountains and many goods, one after
/// the other just as RobS4 plays it (30 December 2026): until the toolsmith stands, all tools of the
/// start are used. Without the extra goods of a computer player it begins with 39 stones, which are just
/// enough for 5 woodcutters, 2 stonecutters, 2 sawmills, two towers and one home: so the second home
/// comes only after the 8 woodcutters and 3 sawmills. Each line says how many there are then in all; homes that are gone again count,
/// and so does the tower of the start.
pub static OPENING: &[(u16, usize, Aim)] = &[
    (b::SMALL_TOWER, 2, Aim::Wood),
    (b::SMALL_TOWER, 3, Aim::Rocks),
    (b::STONECUTTER, 2, Aim::None),
    (b::HOME, 1, Aim::None),
    (b::WOODCUTTER, 3, Aim::None),
    (b::SAWMILL, 1, Aim::None),
    (b::WOODCUTTER, 5, Aim::None),
    (b::SAWMILL, 2, Aim::None),
    (b::STONECUTTER, 3, Aim::None),
    (b::WOODCUTTER, 8, Aim::None),
    (b::SAWMILL, 3, Aim::None),
    (b::FORESTER, 4, Aim::None),
    // (the stones for all that follows, before the iron: four soldiers more after an hour)
    (b::STONECUTTER, 4, Aim::None),
    (b::HOME, 2, Aim::None),
    (b::SMELTIRON, 1, Aim::None),
    (b::TOOLSMITH, 1, Aim::None),
    (b::HOME, 3, Aim::None),
    (b::STONECUTTER, 5, Aim::None),
];

/// After the opening, in the order RobS4 played it (31 December 2026, 208 soldiers after an hour) and as he wants it since
/// 2 January 2027: iron and coal for the toolsmith and the wood up to 14 woodcutters, the sixth sawmill before the farms, the
/// bakeries right after the farms and the mill, then all smelters and weaponsmiths at once, and mines, as many as there are
/// pickaxes for. (Stonecutters come by need, see [`crate::quarry`], and the stores by the houses they belong to, see
/// [`crate::ground`].)
pub static STAGES: &[Stage] = &[
    stage("first mines", &[(b::COALMINE, 1), (b::IRONMINE, 1)]),
    stage("wood", &[(b::WOODCUTTER, 14), (b::SAWMILL, 6), (b::FORESTER, 7)]),
    // (RobS4, 31 December: the farms early, for they need the longest until the first grain; more mines come only then)
    stage("grain", &[(b::FARM, 5), (b::FISHER, 2), (b::MILL, 1), (b::WATERWORKS, 2)]),
    // (the toolsmith never stands still)
    stage("bread", &[(b::BAKERY, 2), (b::COALMINE, 2), (b::IRONMINE, 2), (b::SMELTIRON, 2), (b::BAKERY, 3)]),
    stage("meat and gold", &[(b::GOLDMINE, 1), (b::WOODCUTTER, 16), (b::FORESTER, 8), (b::RANCH, 2), (b::SLAUGHTER, 1), (b::GOLDMINE, 4)]),
    stage("heavy industry", &[
        (b::COALMINE, 4), (b::WEAPONSMITH, 2), (b::SMELTGOLD, 5), (b::BARRACKS, 1), (b::IRONMINE, 3), (b::SMELTIRON, 3), (b::COALMINE, 6), (b::WEAPONSMITH, 3),
        (b::BARRACKS, 2), (b::FISHER, 4), (b::GOLDMINE, 6), (b::COALMINE, 8), (b::IRONMINE, 4), (b::GOLDMINE, 10), (b::COALMINE, 11),
    ]),
    stage("more industry", &[
        (b::SMELTIRON, 4), (b::WEAPONSMITH, 5), (b::FISHER, 7), (b::SMELTGOLD, 10), (b::GOLDMINE, 11), (b::SMELTIRON, 5), (b::WEAPONSMITH, 6),
        (b::IRONMINE, 5), (b::COALMINE, 14),
    ]),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// "So many in all" never becomes less from one stage to the next, or a stage would ask for nothing.
    #[test]
    fn a_later_stage_never_wants_fewer() {
        let mut most = std::collections::BTreeMap::new();
        for s in STAGES {
            for &(t, n) in s.wants {
                let had = most.insert(t, n).unwrap_or(0);
                assert!(n >= had, "{}: {t} {had} -> {n}", s.name);
            }
        }
    }

    /// RobS4: about two smelters of gold for one of iron, and in the end enough mines for all of them.
    #[test]
    fn mines_go_with_those_who_use_them_up() {
        let mut has = std::collections::BTreeMap::from([(b::TOOLSMITH, 1), (b::SMELTIRON, 1)]);
        STAGES.iter().for_each(|s| has.extend(s.wants.iter().copied()));
        let n = |t: u16| has.get(&t).copied().unwrap_or(0);
        let burn = n(b::SMELTIRON) + n(b::SMELTGOLD) + n(b::WEAPONSMITH) + n(b::TOOLSMITH);
        assert!(n(b::COALMINE) > burn / 2, "{burn} burn coal");
        assert!(n(b::GOLDMINE) >= n(b::SMELTGOLD) && n(b::SMELTGOLD) > n(b::SMELTIRON));
        assert_eq!((n(b::WOODCUTTER), n(b::FARM)), (16, 5));
    }
}
