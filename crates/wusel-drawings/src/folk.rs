// SPDX-License-Identifier: GPL-3.0-or-later

//! The people of Widelands for whom The Settlers II has nobody, in the manner of the latter: what they wear and carry, and the
//! pack animals ox, horse, reindeer and tapir.
//!
//! A person is not whole here. The pictures lie over and behind the plain thin helper of The Settlers II (the first set of its
//! file of trades), who walks in the player's colour and comes from the installation of the player. For each step there are four
//! layers, drawn in this order: the tool behind, the dress behind, the helper with his shadow, the dress, the tool. The dress is
//! a hat, an apron; it is always worn. The tool is left out while a ware is carried.
//!
//! The pack animals are whole. They have the size of the donkey of The Settlers II and its shadow fits them.
//!
//! `art/people/people2.py` and `animals2.py` paint them, `pack_folk.py` there puts them into `folk/` and writes `folk_table.rs`.
//!
//! ```
//! use wusel_drawings::folk::{BEHIND, Beast, Part, Trade};
//!
//! let digger = Trade::of_widelands("claydigger").unwrap();
//! let (east, step) = (0, 3);
//! let cap = digger.sheet(Part::Dress).frame(east, step).body;
//! assert!(cap.pixels.width > 5 && cap.origin[1] > 12);
//! let behind = digger.sheet(Part::Dress).frame(BEHIND + east, step).body;
//! assert_eq!(behind.pixels.width, 0); // nothing there
//! assert!(Beast::Ox.load(east, step)[1] < -6);
//! ```

use crate::folk_table::{BEASTS, LOADS, OUTFITS};
use crate::sheet::Sheet;

/// The rows of a trade's sheet from here on are what lies behind the person, a row for each direction like the first ones: east,
/// south-east, south-west, west, north-west, north-east. The eight columns are the steps.
pub const BEHIND: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// Always worn.
    Dress,
    /// Only there while no ware is carried.
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trade {
    ReedFarmer,
    Gardener,
    BerryFarmer,
    CassavaFarmer,
    CocoaFarmer,
    BlackrootFarmer,
    FruitCollector,
    LianaCutter,
    ClayDigger,
    Diker,
    Gamekeeper,
    WildernessKeeper,
    FishBreeder,
    Beekeeper,
    Shepherd,
    SpiderBreeder,
    CattleBreeder,
    HorseBreeder,
    ReindeerBreeder,
    TapirBreeder,
    Recruit,
    Trainer,
    Weaver,
    Seamstress,
    MasterSeamstress,
    Dressmaker,
    Innkeeper,
    Landlady,
    Cook,
    Smoker,
    LimeBurner,
    Brickmaker,
    GoldSmelter,
    StoneCarver,
    Armorsmith,
    Helmsmith,
}

impl Trade {
    pub const ALL: [Self; 36] = [
        Self::ReedFarmer,
        Self::Gardener,
        Self::BerryFarmer,
        Self::CassavaFarmer,
        Self::CocoaFarmer,
        Self::BlackrootFarmer,
        Self::FruitCollector,
        Self::LianaCutter,
        Self::ClayDigger,
        Self::Diker,
        Self::Gamekeeper,
        Self::WildernessKeeper,
        Self::FishBreeder,
        Self::Beekeeper,
        Self::Shepherd,
        Self::SpiderBreeder,
        Self::CattleBreeder,
        Self::HorseBreeder,
        Self::ReindeerBreeder,
        Self::TapirBreeder,
        Self::Recruit,
        Self::Trainer,
        Self::Weaver,
        Self::Seamstress,
        Self::MasterSeamstress,
        Self::Dressmaker,
        Self::Innkeeper,
        Self::Landlady,
        Self::Cook,
        Self::Smoker,
        Self::LimeBurner,
        Self::Brickmaker,
        Self::GoldSmelter,
        Self::StoneCarver,
        Self::Armorsmith,
        Self::Helmsmith,
    ];

    pub fn sheet(self, part: Part) -> &'static Sheet {
        &OUTFITS[self as usize][part as usize]
    }

    /// The worker of Widelands with this name, if The Settlers II has nobody of the kind.
    pub fn of_widelands(name: &str) -> Option<Self> {
        Some(match name {
            "reed_farmer" => Self::ReedFarmer,
            "gardener" => Self::Gardener,
            "berry_farmer" => Self::BerryFarmer,
            "cassava_farmer" => Self::CassavaFarmer,
            "cocoa_farmer" => Self::CocoaFarmer,
            "blackroot_farmer" => Self::BlackrootFarmer,
            "fruit_collector" => Self::FruitCollector,
            "liana_cutter" => Self::LianaCutter,
            "claydigger" => Self::ClayDigger,
            "diker" => Self::Diker,
            "gamekeeper" => Self::Gamekeeper,
            "wilderness_keeper" => Self::WildernessKeeper,
            "fishbreeder" => Self::FishBreeder,
            "beekeeper" => Self::Beekeeper,
            "shepherd" => Self::Shepherd,
            "spiderbreeder" => Self::SpiderBreeder,
            "cattlebreeder" => Self::CattleBreeder,
            "horsebreeder" => Self::HorseBreeder,
            "reindeer_breeder" => Self::ReindeerBreeder,
            "tapir_breeder" => Self::TapirBreeder,
            "recruit" => Self::Recruit,
            "trainer" => Self::Trainer,
            "weaver" => Self::Weaver,
            "seamstress" => Self::Seamstress,
            "seamstress_master" => Self::MasterSeamstress,
            "dressmaker" => Self::Dressmaker,
            "innkeeper" => Self::Innkeeper,
            "landlady" => Self::Landlady,
            "cook" => Self::Cook,
            "smoker" => Self::Smoker,
            "lime_burner" => Self::LimeBurner,
            "brickmaker" => Self::Brickmaker,
            "gold_smelter" => Self::GoldSmelter,
            "stone_carver" => Self::StoneCarver,
            "armorsmith" => Self::Armorsmith,
            "helmsmith" => Self::Helmsmith,
            _ => return None,
        })
    }
}

/// An animal that carries wares. Its sheet has a row for each of the six directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Beast {
    Ox,
    Horse,
    Reindeer,
    Tapir,
}

impl Beast {
    pub const ALL: [Self; 4] = [Self::Ox, Self::Horse, Self::Reindeer, Self::Tapir];

    pub fn sheet(self) -> &'static Sheet {
        &BEASTS[self as usize]
    }

    /// Where the foot of the ware in its basket is, from its point.
    pub fn load(self, direction: usize, step: usize) -> [i8; 2] {
        LOADS[self as usize][direction % 6][step % 8]
    }

    pub fn of_widelands(name: &str) -> Option<Self> {
        Some(match name {
            "ox" => Self::Ox,
            "horse" => Self::Horse,
            "reindeer" => Self::Reindeer,
            "tapir" => Self::Tapir,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_wears_or_carries_something_in_every_step() {
        for (n, trade) in Trade::ALL.into_iter().enumerate() {
            assert_eq!(trade as usize, n);
            for direction in 0..6 {
                for step in 0..8 {
                    let there = |part| {
                        [direction, BEHIND + direction].into_iter().any(|row| {
                            let cut = trade.sheet(part).frame(row, step).body;
                            // Nothing hangs in the air far from the person.
                            assert!(cut.pixels.width == 0 || (-16..=16).contains(&(cut.pixels.width as i32 - cut.origin[0])), "{trade:?}");
                            cut.pixels.width > 0
                        })
                    };
                    assert!(there(Part::Dress), "{trade:?} {direction} {step}");
                    assert!(there(Part::Tool), "{trade:?} {direction} {step}");
                }
            }
        }
    }

    #[test]
    fn animals_stand_on_their_point_and_have_the_load_in_their_basket() {
        for (n, beast) in Beast::ALL.into_iter().enumerate() {
            assert_eq!(beast as usize, n);
            assert_eq!((beast.sheet().rows(), beast.sheet().frames()), (6, 8));
            for direction in 0..6 {
                for step in 0..8 {
                    let cut = beast.sheet().frame(direction, step).body;
                    let (w, h) = (cut.pixels.width as i32, cut.pixels.height as i32);
                    assert!((12..27).contains(&w) && (12..32).contains(&h), "{beast:?} {direction} {step}: {w} x {h}");
                    assert!((-1..5).contains(&(h - cut.origin[1])), "{beast:?} {direction} {step}");
                    let [x, y] = beast.load(direction, step);
                    assert!((-5..=5).contains(&x) && (-15..-6).contains(&y), "{beast:?} {direction} {step}: {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn names_of_widelands() {
        assert_eq!(Trade::of_widelands("seamstress_master"), Some(Trade::MasterSeamstress));
        assert_eq!(Trade::of_widelands("carpenter"), None);
        assert_eq!(Beast::of_widelands("tapir"), Some(Beast::Tapir));
        assert_eq!(Beast::of_widelands("donkey"), None);
    }
}
