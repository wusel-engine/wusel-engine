// Copyright (c) 2015 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! How many buildings of each kind the map has room and resources for (`AiMapInformation`).

use super::minister;
use serde::{Deserialize, Serialize};
use std::ops::{Add, Index, IndexMut};
use wusel_s3::data;
use wusel_s3::kinds::{BuildingKind, People, Resource};

/// A number for every kind of building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerKind(Vec<u32>);

impl Default for PerKind {
    fn default() -> Self {
        Self(vec![0; BuildingKind::COUNT])
    }
}

impl PerKind {
    /// Whether it has a number for every kind. A saved one of an older version gets a 0 for the
    /// kinds that are new since then: they come last.
    pub fn fits(&mut self) -> bool {
        const OLDEST: usize = BuildingKind::StoneMine as usize;
        if (OLDEST..BuildingKind::COUNT).contains(&self.0.len()) {
            self.0.resize(BuildingKind::COUNT, 0);
        }
        self.0.len() == BuildingKind::COUNT
    }

    pub fn sum(&self) -> u32 {
        self.0.iter().sum()
    }
}

impl Index<BuildingKind> for PerKind {
    type Output = u32;

    fn index(&self, kind: BuildingKind) -> &u32 {
        &self.0[kind.index()]
    }
}

impl IndexMut<BuildingKind> for PerKind {
    fn index_mut(&mut self, kind: BuildingKind) -> &mut u32 {
        &mut self.0[kind.index()]
    }
}

/// What a part of the map has to offer, in tiles. How much lies below a tile does not matter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Riches {
    pub grass: u32,
    pub moor: u32,
    pub stones: u32,
    pub ore: [u32; Resource::COUNT],
}

impl Add for Riches {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.with(other, |a, b| a + b)
    }
}

impl Riches {
    fn with(self, other: Self, f: impl Fn(u32, u32) -> u32) -> Self {
        let mut ore = self.ore;
        ore.iter_mut().zip(other.ore).for_each(|(a, b)| *a = f(*a, b));
        let [grass, moor, stones] =
            [(self.grass, other.grass), (self.moor, other.moor), (self.stones, other.stones)].map(|(a, b)| f(a, b));
        Self { grass, moor, stones, ore }
    }

    /// An equal share for each of so many players.
    pub fn shared_by(self, players: u32) -> Self {
        let players = players.max(1);
        self.with(self, |a, _| (2 * a + players) / (2 * players))
    }

    /// When only a part of the land is known, the rest is thought to be like it.
    pub fn stretched(self, known: u32, all: u32) -> Self {
        let known = known.max(1);
        self.with(self, |a, _| (u64::from(a) * u64::from(all.max(known)) / u64::from(known)) as u32)
    }
}

/// So many of the buildings that everything else is worked out from there may be.
#[derive(Clone, Copy, Debug)]
struct Most {
    smiths: u32,
    fishers: u32,
    gold_melts: u32,
    gems_mines: u32,
    mana: u32,
    big_temples: u32,
    rice_farms: u32,
}

/// How many buildings of each kind a player should have in the end. `riches`: its own ones and
/// its share of what belongs to nobody. `right`: without the original's mistake, see
/// [`super::Fixes::right_counts`].
pub fn building_counts(riches: &Riches, people: People, right: bool) -> PerKind {
    let ore = |resource: Resource| riches.ore[resource.index()];
    let mut coal = ore(Resource::Coal).div_ceil(100);
    let mut iron = ore(Resource::IronOre).div_ceil(100);
    if iron > coal / 2 + 1 {
        iron = coal.div_ceil(2) + 1;
    }
    coal = coal.min(iron * 2 + 1);
    let has_gems = matches!(people, People::Egyptian | People::Amazon);
    let mut most = Most {
        smiths: coal * 9 / 5,
        fishers: fishers(ore(Resource::Fish)),
        gold_melts: if ore(Resource::GoldOre) > 0 { 2 } else { 0 },
        gems_mines: if has_gems { ore(Resource::Gemstone).div_ceil(100) } else { 0 },
        mana: 3,
        big_temples: 1,
        rice_farms: riches.moor / 60,
    };
    loop {
        let counts = counts(most, riches, people);
        if is_enough_space(&counts, riches.grass, people) {
            return counts;
        }
        if !reduce(&mut most, right) {
            // the original gives up here
            return if right { counts } else { PerKind::default() };
        }
    }
}

/// One for 80 tiles with fish, but not many more than seven: they would only empty the sea.
fn fishers(tiles: u32) -> u32 {
    /// Powers of e, rounded up.
    const POWERS: [u32; 8] = [3, 8, 21, 55, 149, 404, 1097, 2981];
    match tiles.div_ceil(80).max(1) {
        n @ ..=7 => n,
        n => 7 + 3 * POWERS.iter().filter(|&&p| p <= n - 7).count() as u32,
    }
}

/// Takes away what is needed least; false when nothing is left.
fn reduce(most: &mut Most, right: bool) -> bool {
    if most.smiths > 10 {
        most.smiths -= 1;
    } else if most.mana > 2 {
        most.mana -= 1;
        if !right {
            // the original mixes the two up here
            (most.mana, most.gems_mines) = (most.gems_mines, most.mana);
        }
    } else if most.gold_melts > 1 {
        most.gold_melts -= 1;
    } else if most.mana > 1 {
        most.mana -= 1;
    } else if most.rice_farms > 0 {
        most.big_temples = 0;
        most.rice_farms -= 1;
    } else if most.mana > 0 {
        most.big_temples = 0;
        most.mana -= 1;
    } else if most.fishers > 0 {
        most.big_temples = 0;
        most.fishers -= 1;
    } else if most.smiths > 0 {
        most.big_temples = 0;
        most.smiths -= 1;
    } else {
        return false;
    }
    true
}

fn counts(most: Most, riches: &Riches, people: People) -> PerKind {
    use BuildingKind::*;
    let smiths = most.smiths;
    let fishers = (smiths * 3 / 2).min(most.fishers);
    let hungry = smiths.saturating_sub(fishers * 2 / 3);
    let for_beer = if people == People::Egyptian { most.mana } else { 0 };
    let farms = (hungry.div_ceil(2) + for_beer).max((riches.grass + 3100) / 6200);
    let for_drink = match people.drink_maker() {
        MeadBrewery | AgaveDistillery => most.mana,
        _ => 0,
    };
    let lumberjacks = ((riches.grass + 680) / 1360).min((smiths * 2 / 5).max(8)).max(3);
    let lumberjacks = if minister::likes_wood(people) { 2 * lumberjacks } else { lumberjacks };
    let mut counts = PerKind::default();
    for (kind, count) in [
        (CoalMine, smiths),
        (IronMine, (smiths + 3) / 2),
        (IronMelt, smiths),
        (Weaponsmith, smiths),
        (Barrack, smiths.div_ceil(3)),
        (Toolsmith, 1),
        (Fisher, fishers),
        (Farm, farms),
        (Baker, farms),
        (Mill, farms.div_ceil(3)),
        (Waterworks, farms.div_ceil(3) + for_drink),
        (Slaughterhouse, farms.div_ceil(6)),
        (PigFarm, farms.div_ceil(3)),
        (Lumberjack, lumberjacks),
        (Forester, lumberjacks / 2),
        (Sawmill, lumberjacks / 2),
        (Stonecutter, (riches.stones / 10).max(1)),
        (GemsMine, most.gems_mines),
        (GoldMelt, most.gold_melts),
        (GoldMine, most.gold_melts.min(1)),
        (BigTemple, most.big_temples),
        (RiceFarm, most.rice_farms),
        (Beekeeping, most.mana * 5 / 2),
        (AgaveFarm, 2 * most.mana),
        (SunflowerFarm, 2 * most.mana),
        (Temple, most.mana),
        (people.drink_maker(), most.mana),
    ] {
        counts[kind] = count;
    }
    counts
}

/// Two thirds of the grass are left for trees and fields.
fn is_enough_space(counts: &PerKind, grass: u32, people: People) -> bool {
    let area = |&kind: &BuildingKind| {
        let data = data::building(people, kind).filter(|d| !d.mine);
        data.map_or(0, |d| d.area.len() as u32 * counts[kind])
    };
    BuildingKind::ALL.iter().map(area).sum::<u32>() <= (2 * grass + 3) / 6
}

#[cfg(test)]
mod tests {
    use super::*;
    use BuildingKind::*;

    fn riches(grass: u32) -> Riches {
        let mut riches = Riches { grass, moor: 600, stones: 90, ..Default::default() };
        riches.ore[Resource::Coal.index()] = 800;
        riches.ore[Resource::IronOre.index()] = 400;
        riches.ore[Resource::GoldOre.index()] = 40;
        riches.ore[Resource::Gemstone.index()] = 200;
        riches.ore[Resource::Fish.index()] = 480;
        riches
    }

    #[test]
    fn plans_fit_the_land() {
        let counts = building_counts(&riches(90_000), People::Roman, true);
        assert_eq!([CoalMine, IronMine, IronMelt, Barrack].map(|k| counts[k]), [14, 8, 14, 5]);
        assert_eq!([Fisher, Farm, Lumberjack, Stonecutter].map(|k| counts[k]), [6, 15, 8, 9]);
        assert_eq!([Winegrower, Temple, BigTemple, GoldMelt, GemsMine].map(|k| counts[k]), [3, 3, 1, 2, 0]);
        for people in People::ALL {
            let counts = building_counts(&riches(90_000), *people, true);
            assert!(counts[Temple] > 0 && counts[people.drink_maker()] == counts[Temple], "{people:?}");
            assert!(people.drink_farm().is_none_or(|farm| counts[farm] > counts[Temple]), "{people:?}");
        }
        // less land, fewer buildings
        let mut before = counts.sum();
        for grass in [40_000, 20_000, 15_000] {
            for people in People::ALL {
                let counts = building_counts(&riches(grass), *people, true);
                assert!(is_enough_space(&counts, grass, *people));
                if *people == People::Roman {
                    assert!(counts.sum() <= before, "{grass}: {} after {before}", counts.sum());
                    before = counts.sum();
                }
            }
        }
        // the original plans nothing at all when there is little land
        let least = |right| building_counts(&riches(2_000), People::Roman, right);
        assert_eq!(least(false).sum(), 0);
        assert!([Lumberjack, Sawmill, Stonecutter].iter().all(|&kind| least(true)[kind] > 0));
    }

    #[test]
    fn the_original_takes_gems_for_mana() {
        let temples = |right| {
            let plan = move |grass| building_counts(&riches(grass), People::Roman, right)[Temple];
            [17_000, 15_000].map(plan)
        };
        assert_eq!(temples(true), [3, 1]);
        assert_eq!(temples(false), [3, 0]);
    }

    #[test]
    fn shares_are_rounded() {
        let share = riches(7).shared_by(2);
        assert_eq!((share.grass, share.stones), (4, 45));
        assert_eq!(riches(10).stretched(100, 250).grass, 25);
        assert_eq!([0, 500, 560, 561, 1200, 3000].map(fishers), [1, 7, 7, 7, 13, 16]);
    }
}
