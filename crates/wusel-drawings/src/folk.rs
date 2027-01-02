// SPDX-License-Identifier: GPL-3.0-or-later

//! The people of Widelands for whom The Settlers II has nobody, in the manner of the latter: what they wear and carry, how they
//! work outside, and the pack animals ox, horse, reindeer and tapir.
//!
//! A person is not whole here. The pictures lie over and behind the plain thin helper of The Settlers II (the first set of its
//! file of trades), who walks in the player's colour and comes from the installation of the player. For each step there are four
//! layers, drawn in this order: the tool behind, the dress behind, the helper with his shadow, the dress, the tool. The dress is
//! a hat, an apron; it is always worn. The tool is left out while a ware is carried.
//!
//! The pack animals are whole. They have the size of the donkey of The Settlers II and its shadow fits them.
//!
//! # Work outside
//!
//! Who works in the land stands still and is drawn with a picture that The Settlers II has among its people at work, named here by
//! its number ([`Step::picture`]; the same numbers as for the jobs of that game). Around it lie ours, for each step in this order:
//! what is behind him, the picture itself without the pixels under [`Step::gone`], and what is over him. The clothes and the tool are the
//! ones he walks with, and they are in these layers: nothing of [`Trade::sheet`] is drawn while he works. There is one direction, as in
//! The Settlers II.
//! The steps go round and round from the beginning of the animation, each [`Work::step_ms`] long. That fits how long Widelands lets
//! them work: who sows for a second throws once, and the gamekeeper lets one hare go.
//!
//! Two movements of The Settlers II are used. *Digging* is the planer with his spade (253 to 266): he treads it in, lifts and
//! throws. His cap is `gone`, and the iron of his spade too where the trade has a hoe or a fork. *Hand* is the plain helper
//! who looks at us and holds his right arm down (1752), low (1753), out (1754) or up (1755, 1756); sowing, cutting, reaching and
//! pouring are made of these.
//!
//! | Worker | Animation in the program | Movement | What is seen |
//! |---|---|---|---|
//! | `claydigger` | `dig` | digging | spade, clods of clay, a heap of it beside him |
//! | `reed_farmer`, `berry_farmer`, `cocoa_farmer` | `dig` | digging | spade; what will be planted stands behind him |
//! | `cassava_farmer` | `dig` | digging | hoe, basket |
//! | `blackroot_farmer` | `harvesting` | digging | fork with three prongs, dark roots, basket |
//! | `reed_farmer`, `gardener` | `harvesting`, `harvest` | hand: out, low, down, low, out | a sickle, the reed falls over |
//! | `reed_farmer`, `blackroot_farmer` | `planting` | hand: down, low, out, low, down | sows from a bag |
//! | `gardener` | `plant` | hand: low, out, low | draws a rake towards him |
//! | `berry_farmer` | `planting` | hand: out, low, down, low | sets a bush |
//! | `berry_farmer` | `water` | hand: low, out, low | pours from a can |
//! | `cassava_farmer` | `planting_harvesting` | hand: up, out, low, up | the hoe comes down and brings roots up |
//! | `cocoa_farmer` | `planting_harvesting` | hand: up all the time | a knife on a pole, pods fall |
//! | `blackroot_farmer` | `gathering` | hand: low, down, low, out, low | roots into the basket |
//! | `fruit_collector` | `gather` | hand: out, up, out, low, down, low | reaches up, a fruit into the basket |
//! | `liana_cutter` | `work` | hand: up, out, up | knife at hanging lianas, one falls |
//! | `diker` | `work` | hand: up, out, up | hammer on the stakes of a wattle |
//! | `gamekeeper` | `releasein` | hand: out, low, down | sets a hare down |
//! | `gamekeeper` | `releaseout` | hand: waves, out, low | the hare runs off |
//! | `wilderness_keeper` | `release`, in `release_game` | hand: out, low, down, waves | both of these |
//! | `wilderness_keeper` | `release`, in `breed_fish` | hand: low, out, low, down | a fish leaps from his hand into the water |
//! | `fishbreeder` | `freeing` | hand: low, out, low | empties a tub with a fish into the water |
//! | `beekeeper` | `beeswarm` | hand: low, out, low | bees come to the hive he holds |
//!
//! The shepherd and the trades from [`Trade::SpiderBreeder`] on have nothing to do outside. Others in Widelands who work in the land have
//! somebody in The Settlers II who does the same.
//!
//! `art/people/people2.py`, `works.py` and `animals2.py` paint them, `pack_folk.py` there puts them into `folk/` and writes
//! `folk_table.rs` and `works_table.rs`.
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
//!
//! let digs = digger.work("dig", "dig").unwrap();
//! let step = digs.step(4);
//! assert_eq!(step.picture, 257); // of the people at work in The Settlers II
//! assert!(step.gone.covers(1, -23)); // his cap, over which we draw another one
//! assert!(!step.gone.covers(0, -9));
//! ```

use crate::folk_table::{BEASTS, LOADS, OUTFITS};
use crate::sheet::{Cut, Frame, Sheet};
use crate::works_table::WORKS;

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

    /// What he does outside while `animation` of Widelands is shown in `program`. The name of the program matters only where one
    /// animation stands for two kinds of work.
    pub fn work(self, animation: &str, program: &str) -> Option<&'static Work> {
        WORKS.iter().find(|w| w.trade == self && w.animation == animation && (w.program.is_empty() || w.program == program))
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

/// Work in the land: pictures of The Settlers II and what lies over and behind them.
pub struct Work {
    pub trade: Trade,
    /// Its name in Widelands.
    pub animation: &'static str,
    /// The program of Widelands it belongs to; empty if the animation is enough to know it.
    pub program: &'static str,
    /// The numbers of the pictures of The Settlers II, one for each step.
    pub pictures: &'static [u16],
    /// How long each of them is seen, in thousandths of a second.
    pub step_ms: u32,
    pub(crate) sheet: Sheet,
}

/// One moment of a [`Work`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The number of the picture of The Settlers II.
    pub picture: u16,
    pub behind: Cut,
    /// Where that picture is not drawn, as far as `over` does not hide it anyway.
    pub gone: Cut,
    pub over: Cut,
}

impl Work {
    pub fn all() -> &'static [Work] {
        &WORKS
    }

    /// Numbers beyond the last step start over.
    pub fn step(&self, step: usize) -> Step {
        let front = self.sheet.frame(0, step);
        Step {
            picture: self.pictures[step % self.pictures.len()],
            behind: self.sheet.frame(1, step).body,
            gone: front.shadow,
            over: front.body,
        }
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

    /// The same in the manner of The Settlers IV, `art/buildings/beasts4.py`.
    pub fn in_four(self, direction: usize, step: usize) -> Frame {
        crate::beasts4_table::BEASTS.frame(self as usize * 6 + direction % 6, step % 8)
    }

    /// Where its back is there, from its point.
    pub fn back_in_four(self, direction: usize, step: usize) -> [i8; 2] {
        crate::beasts4_table::BACKS[self as usize][direction % 6][step % 8]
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
    fn whoever_works_outside_has_something_in_hand_in_every_step() {
        let mut names = std::collections::HashSet::new();
        for work in Work::all() {
            let name = (work.trade, work.animation, work.program);
            assert!(names.insert(name), "{name:?} is there twice");
            assert_eq!((work.sheet.rows(), work.sheet.frames()), (2, work.pictures.len()), "{name:?}");
            assert!((90..=300).contains(&work.step_ms), "{name:?}");
            for n in 0..work.pictures.len() {
                let step = work.step(n);
                assert!(step.over.pixels.width > 5, "{name:?} {n}");
                assert_eq!(step, work.step(n + work.pictures.len()));
                match step.picture {
                    // The planer's cap makes room for the hat of the trade; his body stays.
                    253..=266 => assert!(step.gone.covers(1, -23) && !step.gone.covers(0, -9), "{name:?} {n}"),
                    1752..=1756 => assert_eq!(step.gone.pixels.width, 0, "{name:?} {n}"),
                    other => panic!("{name:?} shows {other}"),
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
        let keeper = |program| Trade::WildernessKeeper.work("release", program).map(|w| w.program);
        assert_eq!(keeper("release_game"), Some("release_game"));
        assert_eq!(keeper("breed_fish"), Some("breed_fish"));
        assert_eq!(keeper("something else"), None);
        assert_eq!(Trade::Gamekeeper.work("releaseout", "whatever").unwrap().trade, Trade::Gamekeeper);
        assert!(Trade::Shepherd.work("dig", "").is_none());
        assert_eq!(Trade::of_widelands("seamstress_master"), Some(Trade::MasterSeamstress));
        assert_eq!(Trade::of_widelands("carpenter"), None);
        assert_eq!(Beast::of_widelands("tapir"), Some(Beast::Tapir));
        assert_eq!(Beast::of_widelands("donkey"), None);
    }
}
