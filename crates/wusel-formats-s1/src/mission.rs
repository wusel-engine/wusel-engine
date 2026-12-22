// SPDX-License-Identifier: GPL-3.0-or-later

//! The missions and training games. All take place on worlds of
//! [`Size::MISSION`](crate::map::Size::MISSION).

use crate::map::MapNumber;

/// One of the other parties of a mission. The three values go from 0 to 40.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opponent {
    /// See [`crate::content::face`].
    pub face: u8,
    pub intelligence: u8,
    pub supplies: u8,
    pub growth: u8,
    /// Column and row where the castle has to stand, if that is fixed.
    pub castle: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mission {
    pub password: &'static str,
    pub map: MapNumber,
    /// The player's own values.
    pub supplies: u8,
    pub growth: u8,
    pub castle: Option<(u8, u8)>,
    pub opponents: &'static [Opponent],
}

/// The mission with this password, in small or capital letters.
pub fn by_password(password: &str) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.password.eq_ignore_ascii_case(password.trim()))
}

const fn number(digits: u64) -> MapNumber {
    match MapNumber::from_digits(digits) {
        Some(n) => n,
        None => panic!("not a map number"),
    }
}

/// Worlds of the six training games. The player has supplies and growth
/// [`TRAINING_LEVEL`].
pub const TRAINING: [MapNumber; 6] = [
    number(3762665523225478),
    number(1616118277634871),
    number(2418554743842118),
    number(4454333314864658),
    number(4264118313621432),
    number(2487251185361288),
];
pub const TRAINING_LEVEL: u8 = 30;

type Place = Option<(u8, u8)>;

const fn mission(
    password: &'static str,
    map: u64,
    (supplies, growth): (u8, u8),
    castle: Place,
    opponents: &'static [Opponent],
) -> Mission {
    Mission { password, map: number(map), supplies, growth, castle, opponents }
}

const fn enemy(face: u8, values: (u8, u8, u8), castle: Place) -> Opponent {
    let (intelligence, supplies, growth) = values;
    Opponent { face, intelligence, supplies, growth, castle }
}

const fn at(column: u8, row: u8) -> Place {
    Some((column, row))
}

pub const MISSIONS: [Mission; 30] = [
    mission("START", 8667715887436237, (35, 30), None, &[
        enemy(1, (10, 5, 30), None),
    ]),
    mission("STATION", 2831713285431227, (30, 40), None, &[
        enemy(2, (12, 15, 30), None),
        enemy(3, (14, 15, 30), None),
    ]),
    mission("UNITY", 4632253338621228, (30, 30), None, &[
        enemy(2, (18, 10, 25), None),
        enemy(4, (18, 10, 25), None),
    ]),
    mission("WAVE", 8447342476811762, (25, 40), None, &[
        enemy(2, (16, 20, 30), None),
    ]),
    mission("EXPORT", 4276472414845177, (30, 30), None, &[
        enemy(3, (16, 25, 20), None),
        enemy(4, (16, 25, 20), None),
    ]),
    mission("OPTION", 2333577877517478, (30, 30), None, &[
        enemy(3, (20, 12, 14), None),
        enemy(5, (20, 12, 14), None),
    ]),
    mission("RECORD", 1416541231242884, (30, 40), None, &[
        enemy(3, (22, 30, 30), None),
    ]),
    mission("SCALE", 7845187715476348, (25, 30), None, &[
        enemy(4, (23, 25, 30), None),
        enemy(6, (24, 25, 30), None),
    ]),
    mission("SIGN", 5185768873118642, (25, 40), None, &[
        enemy(4, (26, 13, 30), None),
        enemy(5, (28, 13, 30), None),
        enemy(6, (30, 13, 30), None),
    ]),
    mission("ACORN", 3183215728814883, (20, 16), at(28, 14), &[
        enemy(4, (30, 19, 20), at(5, 47)),
    ]),
    mission("CHOPPER", 4376241846215474, (16, 20), at(16, 42), &[
        enemy(5, (33, 10, 20), at(52, 25)),
        enemy(7, (34, 13, 20), at(23, 12)),
    ]),
    mission("GATE", 6371557668231277, (23, 27), at(53, 13), &[
        enemy(5, (27, 17, 24), at(27, 10)),
        enemy(6, (27, 13, 24), at(29, 38)),
        enemy(7, (27, 13, 24), at(15, 32)),
    ]),
    mission("ISLAND", 8473352672411117, (24, 20), at(7, 26), &[
        enemy(5, (20, 30, 20), at(2, 10)),
    ]),
    mission("LEGION", 1167854231884464, (20, 23), at(19, 3), &[
        enemy(6, (28, 16, 20), at(55, 7)),
        enemy(8, (28, 16, 20), at(55, 46)),
    ]),
    mission("PIECE", 2571462671725414, (20, 17), at(41, 5), &[
        enemy(6, (40, 23, 20), at(19, 49)),
        enemy(7, (37, 20, 20), at(58, 52)),
        enemy(8, (40, 15, 15), at(43, 31)),
    ]),
    mission("RIVAL", 4563653871271587, (26, 23), at(36, 63), &[
        enemy(6, (28, 29, 40), at(14, 15)),
    ]),
    mission("SAVAGE", 7212145428156114, (25, 12), at(63, 59), &[
        enemy(7, (29, 17, 10), at(29, 24)),
        enemy(8, (29, 17, 10), at(39, 26)),
        enemy(9, (32, 17, 10), at(42, 49)),
    ]),
    mission("XAVER", 4276472414435177, (25, 40), at(15, 0), &[
        enemy(7, (40, 30, 35), at(34, 48)),
        enemy(9, (30, 30, 35), at(58, 5)),
    ]),
    mission("BLADE", 7142748441424786, (30, 20), at(13, 37), &[
        enemy(7, (40, 20, 20), at(32, 34)),
    ]),
    mission("BEACON", 6882188351133886, (9, 10), at(14, 42), &[
        enemy(8, (40, 16, 22), at(62, 1)),
        enemy(9, (40, 16, 23), at(32, 14)),
    ]),
    mission("PASTURE", 7742136435163436, (20, 11), at(38, 17), &[
        enemy(8, (30, 22, 13), at(32, 51)),
        enemy(9, (30, 23, 13), at(1, 50)),
        enemy(10, (30, 21, 13), at(4, 9)),
    ]),
    mission("OMNUS", 6764387728224725, (20, 40), at(42, 20), &[
        enemy(8, (36, 25, 40), at(48, 47)),
    ]),
    mission("TRIBUTE", 5848744734731253, (5, 11), at(53, 1), &[
        enemy(9, (35, 30, 10), at(20, 2)),
        enemy(10, (37, 30, 10), at(16, 55)),
    ]),
    mission("FOUNTAIN", 6183541838474434, (20, 12), at(3, 34), &[
        enemy(9, (30, 25, 10), at(47, 41)),
        enemy(10, (30, 26, 10), at(42, 52)),
    ]),
    mission("CHUDE", 7633126817245833, (20, 40), at(23, 38), &[
        enemy(9, (40, 25, 40), at(57, 52)),
    ]),
    mission("TRAILER", 5554144773646312, (20, 30), at(29, 11), &[
        enemy(10, (38, 30, 35), at(15, 40)),
    ]),
    mission("CANYON", 3122431112682557, (18, 28), at(49, 53), &[
        enemy(10, (39, 25, 40), at(14, 53)),
    ]),
    mission("REPRESS", 2568412624848266, (20, 40), at(44, 39), &[
        enemy(10, (39, 25, 40), at(44, 63)),
    ]),
    mission("YOKI", 3736685353284538, (5, 22), at(53, 8), &[
        enemy(11, (40, 15, 20), at(30, 22)),
    ]),
    mission("PASSIVE", 5471458635555317, (5, 20), at(25, 46), &[
        enemy(11, (40, 20, 20), at(51, 42)),
    ]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Map, Size};

    #[test]
    fn passwords() {
        assert_eq!(by_password("start"), Some(&MISSIONS[0]));
        assert_eq!(by_password(" PASSIVE "), Some(&MISSIONS[29]));
        assert_eq!(by_password(""), None);
    }

    #[test]
    fn values() {
        for m in &MISSIONS {
            assert!((1..=3).contains(&m.opponents.len()), "{}", m.password);
            assert!(m.supplies <= 40 && m.growth <= 40);
            for o in m.opponents {
                assert!((1..=11).contains(&o.face));
                assert!(o.intelligence <= 40 && o.supplies <= 40 && o.growth <= 40);
                assert_eq!(o.castle.is_some(), m.castle.is_some());
            }
        }
    }

    /// Castles need meadow all around, no obstacle next to them and gentle
    /// slopes. If numbers, places and generator did not belong together, more
    /// than half of the places would fail.
    #[test]
    fn castles_have_room() {
        let mut places = 0;
        for m in &MISSIONS {
            let map = Map::generate(m.map, Size::MISSION);
            let castles = m.opponents.iter().map(|o| o.castle).chain([m.castle]);
            for (column, row) in castles.flatten() {
                let cell = map.size.index(column as i32, row as i32);
                let near = |first, last| {
                    (first..=last).map(|i| map.size.moved(cell, crate::map::spiral(i)))
                };
                assert_eq!(map.around(cell), [5; 6], "{} {column},{row}", m.password);
                let mut ring = near(0, 6);
                assert!(ring.all(|c| !crate::content::object::is_obstacle(map.cells[c].object)));
                let heights: Vec<_> = near(7, 18).map(|c| map.cells[c].height).collect();
                let (low, high) = (heights.iter().min().unwrap(), heights.iter().max().unwrap());
                assert!(high - low < 9, "{} {column},{row}", m.password);
                places += 1;
            }
        }
        assert_eq!(places, 56);
    }
}
