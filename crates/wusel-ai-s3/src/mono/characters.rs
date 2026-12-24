// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Who plays how (`ai.json`, `AiCharacter`, `EarlyArmyTrait`): what they build in which order,
//! when they fight, and the habits of each. Shares are in percent.

use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::People;

/// What a character does besides what all of them do. The first one that has something to say
/// about where idle soldiers stand decides it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    /// Mines, iron melt, smith and barrack come right after wood and stones.
    EarlyArmy,
    /// Only towers close to an enemy are full, one soldier is enough for the others.
    FrontGarrison,
    /// Thieves fetch what lies at the edge of enemy land.
    Thieves,
    /// Idle soldiers stand at some of the towers, every minute at others.
    RotatingTowers,
    /// Idle soldiers stand where enemies are close.
    GuardByThreat,
    /// Mana that is left over becomes goods.
    Summoner,
    /// Attacks for some minutes, and then leaves everybody alone for some.
    Waves,
    /// A few attack from the front, the others come from the side.
    Pincer,
    /// Bowmen go ahead and the others wait behind them until somebody comes close.
    Formation,
    /// Idle soldiers stand at every other tower.
    EveryOtherTower,
    /// Idle soldiers stand at the towers that face the enemy.
    FrontTowers,
}

/// Attacks on towers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Campaigns {
    /// So much stronger than the defence they must be, and at least so many.
    pub ratio: u32,
    pub fewest: usize,
    /// Given up on the way when they are weaker than this.
    pub abort: u32,
    /// So much stronger than all of the enemy the whole army must be; 0: does not matter.
    pub army: u32,
    /// So many of the other soldiers come along, in percent. More than in the original, for here
    /// a tower falls slowly enough for everybody around to come to its help.
    pub commit: u32,
    /// No farther from the own land than this; 0: does not matter.
    pub reach: i32,
}

/// Attacks on soldiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strikes {
    pub ratio: u32,
    /// How far from the own towers.
    pub range: i32,
    /// Who is weaker than this goes home, from towers, too.
    pub retreat: u32,
    /// Enemies who only stand around so deep in their land are left alone; 0: they are not.
    pub depth: i32,
    /// The badly wounded leave a small fight.
    pub spares_wounded: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Character {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub habits: &'static [Habit],
    pub campaigns: Campaigns,
    pub strikes: Strikes,
    /// Building sites at the same time, without towers.
    pub sites: u32,
    /// Calm and attack of [`Habit::Waves`], in seconds.
    pub waves: (u32, u32),
    /// Mine and melt gold this many places earlier.
    pub early_gold: usize,
}

impl Character {
    pub fn has(&self, habit: Habit) -> bool {
        self.habits.contains(&habit)
    }

    /// What to build, one after the other: the kind, and how many there are then.
    pub fn build_order(&self, people: People) -> Vec<(BuildingKind, u32)> {
        let is_later = |&(kind, count): &(BuildingKind, u32)| !FIRST.iter().any(|f| f.0 == kind && f.1 >= count);
        let mut order = FIRST.to_vec();
        order.extend(build_order(people).into_iter().filter(is_later));
        for kind in [GoldMine, GoldMelt] {
            if let Some(i) = order.iter().position(|o| o.0 == kind) {
                let entry = order.remove(i);
                order.insert(i.saturating_sub(self.early_gold), entry);
            }
        }
        // our rules give a big temple nothing before the first small one
        let place = |kind| order.iter().position(|o| o.0 == kind);
        if let (Some(big), Some(small)) = (place(BigTemple), place(Temple))
            && big < small
        {
            let entry = order.remove(big);
            order.insert(small, entry);
        }
        if self.has(Habit::EarlyArmy) {
            // in the original without mines, for there is more iron at the beginning
            for (kind, to) in [CoalMine, IronMine, IronMelt, Weaponsmith, Barrack].into_iter().zip(FIRST.len()..) {
                if let Some(i) = order.iter().position(|o| o.0 == kind) {
                    let entry = order.remove(i);
                    order.insert(to, entry);
                }
            }
        }
        // Weapons take twice as much coal as iron, and every new miner brings a meal along, which
        // is more than the first farms give for a long time.
        let place = |kind| order.iter().position(|o: &(BuildingKind, u32)| o.0 == kind);
        if let Some(melt) = place(IronMelt) {
            for (i, entry) in [(CoalMine, 2), (Fisher, 2)].into_iter().enumerate() {
                order.retain(|o| *o != entry);
                order.insert(melt + 1 + i, entry);
            }
        }
        if let Some(barrack) = order.iter().position(|o| o.0 == Barrack) {
            for (i, entry) in [(CoalMine, 3), (IronMine, 2)].into_iter().enumerate() {
                order.retain(|o| *o != entry);
                order.insert(barrack + 1 + i, entry);
            }
        }
        // mana makes every soldier better, so the first comes with the first weapons
        for (after, count) in [((IronMine, 2), 1), ((Weaponsmith, 2), 2)] {
            let mana = mana(people, count);
            order.retain(|o| !mana.contains(o));
            let at = order.iter().position(|o| *o == after).map_or(order.len(), |i| i + 1);
            order.splice(at..at, mana);
        }
        order
    }
}

const CAMPAIGNS: Campaigns = Campaigns { ratio: 150, fewest: 4, abort: 150, army: 150, commit: 70, reach: 0 };
const STRIKES: Strikes = Strikes { ratio: 150, range: 100, retreat: 100, depth: 0, spares_wounded: true };

pub const STANDARD: Character = Character {
    id: "standard",
    name: "Standard",
    text: "Builds, guards and attacks without any special habits. Made for all tribes alike. \
           Weaker than JSettlers on the same level.",
    habits: &[],
    campaigns: CAMPAIGNS,
    strikes: STRIKES,
    // two more than in the original, for here they are levelled first; the same for Legion
    sites: 6,
    waves: (480, 180),
    early_gold: 0,
};

pub const GENERAL: Character = Character {
    id: "general",
    name: "General",
    text: "Leads its soldiers in formation, attacks from two sides and spreads its guards over its towers. Made \
           for all tribes alike. \
           Weaker than JSettlers on the same level.",
    habits: &[Habit::Pincer, Habit::Formation, Habit::EveryOtherTower, Habit::GuardByThreat],
    campaigns: Campaigns { ratio: 120, abort: 120, army: 120, ..CAMPAIGNS },
    strikes: Strikes { range: 40, ..STRIKES },
    ..STANDARD
};

pub const HOTHEAD: Character = Character {
    id: "hothead",
    name: "Hothead",
    text: "Made for the Egyptians. Has soldiers early, attacks with everybody as soon as it is a little stronger, \
           and steals. \
           Weaker than JSettlers on the same level.",
    habits: &[Habit::EarlyArmy, Habit::FrontGarrison, Habit::Thieves],
    campaigns: Campaigns { ratio: 120, abort: 120, army: 100, commit: 100, fewest: 3, ..CAMPAIGNS },
    strikes: Strikes { ratio: 120, range: 120, spares_wounded: false, ..STRIKES },
    ..STANDARD
};

pub const UNYIELDING: Character = Character {
    id: "unyielding",
    name: "Unyielding",
    text: "Made for the Asians. Hardly ever gives up an attack, and nobody knows which of its towers its soldiers \
           guard. \
           Weaker than JSettlers on the same level.",
    habits: &[Habit::RotatingTowers, Habit::GuardByThreat, Habit::Summoner],
    campaigns: Campaigns { ratio: 140, abort: 50, army: 140, ..CAMPAIGNS },
    strikes: Strikes { retreat: 50, ..STRIKES },
    ..STANDARD
};

pub const LEGION: Character = Character {
    id: "legion",
    name: "Legion",
    text: "Made for the Romans. A strong economy with early gold, and attacks in waves, from two sides at once. \
           Weaker than JSettlers on the same level.",
    habits: &[
        Habit::Waves,
        Habit::Pincer,
        Habit::Formation,
        Habit::EveryOtherTower,
        Habit::GuardByThreat,
        Habit::Summoner,
    ],
    campaigns: Campaigns { fewest: 8, commit: 85, ..CAMPAIGNS },
    sites: 7,
    waves: (420, 240),
    early_gold: 10,
    ..STANDARD
};

pub const SKIRMISHER: Character = Character {
    id: "skirmisher",
    name: "Skirmisher",
    text: "Made for the Amazons. Plays safe at home, wears its enemies down with raids far away, and steals. \
           Weaker than JSettlers on the same level.",
    habits: &[
        Habit::Formation,
        Habit::FrontTowers,
        Habit::GuardByThreat,
        Habit::FrontGarrison,
        Habit::Thieves,
        Habit::Summoner,
    ],
    campaigns: Campaigns { ratio: 200, abort: 200, army: 0, fewest: 2, commit: 30, reach: 60 },
    strikes: Strikes { range: 150, depth: 8, ..STRIKES },
    ..STANDARD
};

/// All of them. The one for each tribe is found with [`of_people`].
pub const ALL: [&Character; 6] = [&HOTHEAD, &UNYIELDING, &LEGION, &SKIRMISHER, &GENERAL, &STANDARD];

/// Whom the original project lets play a tribe. Those from The Settlers IV are not there.
pub fn of_people(people: People) -> &'static Character {
    match people {
        People::Roman | People::RomanFour => &LEGION,
        People::Egyptian | People::Viking => &HOTHEAD,
        People::Asian | People::Trojan => &UNYIELDING,
        People::Amazon | People::Mayan => &SKIRMISHER,
    }
}

/// The people of The Settlers III that builds with as much wood and stone.
fn like(people: People) -> People {
    match people {
        People::Viking => People::Asian,
        People::Mayan => People::Egyptian,
        People::Trojan | People::RomanFour => People::Roman,
        native => native,
    }
}

/// What so many small temples need, and they themselves.
fn mana(people: People, temples: u32) -> Vec<(BuildingKind, u32)> {
    // Egyptians brew of the corn that all farms grow; one field of agaves or sunflowers is not
    // enough for one who presses them
    let farm = people.drink_farm().filter(|&farm| farm != Farm);
    let farms = farm.map(|farm| (farm, temples * if matches!(farm, AgaveFarm | SunflowerFarm) { 2 } else { 1 }));
    farms.into_iter().chain([(people.drink_maker(), temples), (Temple, temples)]).collect()
}

/// Finished sawmills and stonecutters it takes for big houses, and for medium ones.
pub fn houses(people: People) -> [(BuildingKind, u32, u32); 2] {
    let [big, medium] = match like(people) {
        People::Egyptian => [(1, 5), (1, 3)],
        People::Asian => [(3, 2), (2, 1)],
        People::Amazon => [(2, 2), (1, 1)],
        _ => [(2, 3), (2, 2)],
    };
    [(BigResidence, big.0, big.1), (MediumResidence, medium.0, medium.1)]
}

/// What everybody begins with. The original builds some of it later, but here everything waits for
/// planks for half an hour when it does, and trees need long until they can be cut.
const FIRST: [(BuildingKind, u32); 8] = [
    (Lumberjack, 1),
    (Sawmill, 1),
    (Stonecutter, 1),
    (Lumberjack, 2),
    (Forester, 1),
    (Stonecutter, 2),
    (Lumberjack, 3),
    (Lumberjack, 4),
];

type Order = &'static [(BuildingKind, u32)];

fn build_order(people: People) -> Vec<(BuildingKind, u32)> {
    let list = match like(people) {
        People::Egyptian => EGYPTIANS,
        People::Asian => ASIANS,
        People::Amazon => AMAZONS,
        _ => ROMANS,
    };
    if people.is_native() {
        return list.to_vec();
    }
    // the others have drinks of their own, and nobody but Egyptians builds with gems
    let own = mana(like(people), 1);
    let is_theirs = |o: &&(BuildingKind, u32)| o.0 != GemsMine && !own.contains(o);
    list.iter().filter(is_theirs).copied().chain(mana(people, 1)).collect()
}

#[rustfmt::skip]
const ROMANS: Order = &[
    (Lumberjack, 1), (Sawmill, 1), (Stonecutter, 1), (Forester, 1), (Lumberjack, 2), (Fisher, 1), (CoalMine, 1),
    (IronMine, 1), (Stonecutter, 2), (Lumberjack, 3), (Forester, 2), (Sawmill, 2), (Waterworks, 1), (Farm, 1),
    (Mill, 1), (Baker, 1), (IronMelt, 1), (Weaponsmith, 1), (Barrack, 1), (PigFarm, 1), (Slaughterhouse, 1),
    (BigTemple, 1), (Winegrower, 1), (Temple, 1), (Farm, 2), (Waterworks, 2), (Fisher, 2), (CoalMine, 2),
    (IronMine, 2), (IronMelt, 2), (Weaponsmith, 2), (GoldMine, 1), (GoldMelt, 1), (Lumberjack, 4), (Forester, 3),
    (Stonecutter, 3), (Farm, 3), (Mill, 2), (Baker, 2), (CoalMine, 3), (Fisher, 3), (PigFarm, 2), (Slaughterhouse, 2),
];

#[rustfmt::skip]
const EGYPTIANS: Order = &[
    (Lumberjack, 1), (Sawmill, 1), (Stonecutter, 1), (Forester, 1), (Stonecutter, 2), (Lumberjack, 2),
    (Stonecutter, 3), (Fisher, 1), (CoalMine, 1), (IronMine, 1), (Waterworks, 1), (Farm, 1), (Mill, 1), (Baker, 1),
    (IronMelt, 1), (Stonecutter, 4), (Forester, 2), (Weaponsmith, 1), (Barrack, 1), (PigFarm, 1), (Slaughterhouse, 1),
    (BigTemple, 1), (Brewery, 1), (Temple, 1), (Farm, 2), (Waterworks, 2), (Fisher, 2), (CoalMine, 2), (IronMine, 2),
    (IronMelt, 2), (Weaponsmith, 2), (GoldMine, 1), (GoldMelt, 1), (GemsMine, 1), (Stonecutter, 5), (Lumberjack, 3),
    (Farm, 3), (Mill, 2), (Baker, 2), (CoalMine, 3), (Fisher, 3), (PigFarm, 2), (Slaughterhouse, 2),
];

#[rustfmt::skip]
const ASIANS: Order = &[
    (Lumberjack, 1), (Sawmill, 1), (Stonecutter, 1), (Forester, 1), (Lumberjack, 2), (Lumberjack, 3), (Forester, 2),
    (Sawmill, 2), (Fisher, 1), (CoalMine, 1), (IronMine, 1), (Waterworks, 1), (Farm, 1), (Mill, 1), (Baker, 1),
    (IronMelt, 1), (Lumberjack, 4), (Forester, 3), (Stonecutter, 2), (Weaponsmith, 1), (Barrack, 1), (PigFarm, 1),
    (Slaughterhouse, 1), (BigTemple, 1), (RiceFarm, 1), (Distillery, 1), (Temple, 1), (Farm, 2), (Waterworks, 2),
    (Fisher, 2), (CoalMine, 2), (IronMine, 2), (IronMelt, 2), (Weaponsmith, 2), (GoldMine, 1), (GoldMelt, 1),
    (Lumberjack, 5), (Lumberjack, 6), (Forester, 4), (Sawmill, 3), (Farm, 3), (Mill, 2), (Baker, 2), (CoalMine, 3),
    (Fisher, 3), (PigFarm, 2), (Slaughterhouse, 2), (Stonecutter, 3),
];

#[rustfmt::skip]
const AMAZONS: Order = &[
    (Lumberjack, 1), (Sawmill, 1), (Stonecutter, 1), (Forester, 1), (Lumberjack, 2), (Lumberjack, 3), (Forester, 2),
    (Sawmill, 2), (CoalMine, 1), (IronMine, 1), (IronMelt, 1), (Weaponsmith, 1), (Farm, 1), (Waterworks, 1), (Mill, 1),
    (Baker, 1), (Lumberjack, 4), (Forester, 3), (Stonecutter, 2), (Barrack, 1), (PigFarm, 1), (Slaughterhouse, 1),
    (BigTemple, 1), (Beekeeping, 1), (MeadBrewery, 1), (Temple, 1), (Farm, 2), (Waterworks, 2), (Fisher, 2),
    (CoalMine, 2), (IronMine, 2), (IronMelt, 2), (Weaponsmith, 2), (Fisher, 1), (GoldMine, 1), (GoldMelt, 1),
    (Lumberjack, 5), (Lumberjack, 6), (Forester, 4), (Sawmill, 3), (Farm, 3), (Mill, 2), (Baker, 2), (CoalMine, 3),
    (Fisher, 3), (PigFarm, 2), (Slaughterhouse, 2), (Stonecutter, 3),
];

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s3::data;

    #[test]
    fn everybody_can_build_what_is_planned() {
        for people in People::ALL {
            for character in ALL {
                let order = character.build_order(*people);
                let is_there = |o: &(BuildingKind, u32)| order.iter().filter(|p| *p == o).count() == 1;
                assert!(build_order(*people).iter().chain(&order).all(is_there), "{people:?}: {order:?}");
                assert!(order.iter().all(|o| data::building(*people, o.0).is_some()), "{people:?}: {order:?}");
            }
        }
    }

    #[test]
    fn habits_change_the_order() {
        let at = |c: &Character, kind| c.build_order(People::Roman).iter().position(|o| o.0 == kind).unwrap();
        assert_eq!([CoalMine, IronMelt, Weaponsmith, Barrack].map(|kind| at(&HOTHEAD, kind)), [8, 10, 13, 14]);
        // Legion has gold before the second smelter, the others long after it
        let smelters = |c: &Character| c.build_order(People::Roman).iter().position(|o| *o == (IronMelt, 2)).unwrap();
        assert!(at(&LEGION, GoldMine) < smelters(&LEGION) && at(&STANDARD, GoldMine) > smelters(&STANDARD));
        assert!(at(&LEGION, GoldMine) < at(&LEGION, GoldMelt));
    }
}
