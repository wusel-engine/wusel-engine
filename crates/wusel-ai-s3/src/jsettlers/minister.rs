// Copyright (c) 2016 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What to build, and in which order (`BuildingListEconomyMinister`).
//!
//! The list has every building the player should have in the end. The first one on it that is
//! still missing is built next. It begins with what gives planks and stones. Then weapons, food
//! and more building material follow, mixed so that all three are complete at the same time.

use super::{EASY, Level};
use super::plan::PerKind;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::People;

/// What the player began with. It decides about the first buildings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goods {
    Low,
    Medium,
    High,
}

impl Goods {
    pub fn of(axes: u32, saws: u32, picks: u32) -> Self {
        match (axes, saws, picks) {
            (8.., 3.., 5..) => Self::High,
            (6.., 2.., 4..) => Self::Medium,
            _ => Self::Low,
        }
    }
}

/// What the list depends on.
#[derive(Clone, Copy)]
pub struct Situation<'a> {
    pub people: People,
    pub level: &'a Level,
    /// So many of each there may be, see [`super::plan::building_counts`].
    pub counts: &'a PerKind,
    pub goods: Goods,
    /// Own buildings, with those under construction.
    pub all: &'a PerKind,
    pub finished: &'a PerKind,
    pub soldiers: u32,
    /// See [`super::Fixes::quick_start`].
    pub quick_start: bool,
    /// See [`super::Fixes::right_food`].
    pub right_food: bool,
    /// Buildings of all enemies together, and how many enemies there are.
    pub enemies: Option<(&'a PerKind, u32)>,
}

/// The list, and how often each kind is on it.
struct List<'a> {
    s: &'a Situation<'a>,
    items: Vec<BuildingKind>,
    count: PerKind,
}

/// The buildings to have, the most urgent first, and how many stonecutters are left when the
/// first stones are used up.
///
/// With `quick_start` a strong player begins like an easy one, and what only a strong one has
/// follows when all that is there. All of it at once would cost it an hour: the material goes into
/// workshops that have nothing to do, and food and iron come later than those of the easy player.
pub fn buildings(s: &Situation) -> (Vec<BuildingKind>, u32) {
    let (own, stonecutters) = whole_list(s);
    if !s.quick_start || s.level.smiths.of(100) <= EASY.smiths.of(100) {
        return (own, stonecutters);
    }
    let mut list = whole_list(&Situation { level: EASY, ..*s }).0;
    let mut first = PerKind::default();
    list.iter().for_each(|&kind| first[kind] += 1);
    let mut count = PerKind::default();
    for kind in own {
        count[kind] += 1;
        if count[kind] > first[kind] {
            list.push(kind);
        }
    }
    (list, stonecutters)
}

fn whole_list(s: &Situation) -> (Vec<BuildingKind>, u32) {
    let mut list = List { s, items: Vec::new(), count: PerKind::default() };
    list.push(Tower);
    list.first_buildings();
    list.hospitals();
    let is_very_small = s.counts[Lumberjack] < 8;
    if is_very_small {
        for kind in [Fisher, CoalMine, IronMine, IronMelt, Weaponsmith, Barrack] {
            list.push(kind);
        }
        list.industry();
        list.mana();
    } else if s.quick_start {
        list.industry();
        list.mana_after_weapons();
    } else {
        list.mana();
        list.industry();
    }
    if !is_very_small {
        if s.level.smiths.of(s.counts[Weaponsmith]) >= 16 {
            list.items.insert(list.items.len().min(80), Toolsmith);
        }
    }
    let half = if likes_stone(s.people) { 1 } else { 2 };
    let stonecutters = list.count[Stonecutter] / half;
    (list.items, stonecutters)
}

/// What is built first when an enemy may come before there are weapons.
pub const AGAINST_A_RUSH: [BuildingKind; 11] = [
    Lumberjack,
    Sawmill,
    Stonecutter,
    IronMelt,
    Weaponsmith,
    Barrack,
    SmallResidence,
    CoalMine,
    IronMine,
    MediumResidence,
    Hospital,
];

/// Builds with twice as much stone as wood.
fn likes_stone(people: People) -> bool {
    matches!(people, People::Egyptian | People::Mayan)
}

/// Builds with more than twice as much wood as stone.
pub fn likes_wood(people: People) -> bool {
    matches!(people, People::Asian | People::Viking)
}

impl List<'_> {
    fn push(&mut self, kind: BuildingKind) {
        self.count[kind] += 1;
        self.items.push(kind);
    }

    /// Adds it if there may be one more.
    fn add(&mut self, kind: BuildingKind) {
        if kind.is_military() {
            return self.push(kind);
        }
        let most = match kind {
            Lumberjack | Forester | Sawmill | Stonecutter => self.s.level.industry.of(self.s.counts[kind]),
            _ => self.s.counts[kind],
        };
        let of_enemies = match self.s.enemies {
            Some((all, count)) if self.s.level.like_enemies => (all[kind] / count.max(1)).max(1),
            _ => u32::MAX,
        };
        if self.count[kind] < most.min(of_enemies) {
            self.push(kind);
        }
    }

    fn add_all(&mut self, kinds: &[BuildingKind]) {
        for &kind in kinds {
            match kind {
                // always as many as here
                SmallResidence | MediumResidence => self.push(kind),
                _ => self.add(kind),
            }
        }
    }

    /// The temples follow the first barracks.
    fn mana_after_weapons(&mut self) {
        let end = self.items.len();
        self.mana();
        let mana = self.items.split_off(end);
        let barracks = self.items.iter().position(|&kind| kind == Barrack);
        let at = barracks.map_or(end, |i| (i + 4).min(end));
        self.items.splice(at..at, mana);
    }

    /// Building material above all.
    fn first_buildings(&mut self) {
        const LJ: BuildingKind = Lumberjack;
        const SC: BuildingKind = Stonecutter;
        const FO: BuildingKind = Forester;
        const HOUSE: BuildingKind = MediumResidence;
        let (likes_stone, likes_wood) = (likes_stone(self.s.people), likes_wood(self.s.people));
        if self.s.quick_start {
            self.add_all(&[LJ, SC, Sawmill, LJ, SC, LJ, FO, HOUSE, LJ]);
            self.add_all(&[Fisher, CoalMine, IronMine, IronMelt, Toolsmith, Fisher, Farm, Fisher]);
            if self.s.right_food {
                self.add_all(&[Waterworks, Mill, Baker, CoalMine, IronMine, Weaponsmith, Barrack]);
                self.add_all(&[Farm, PigFarm, Slaughterhouse]);
            }
        }
        match self.s.goods {
            Goods::High if likes_stone => {
                self.add_all(&[SC, SC, SC, HOUSE, LJ, Sawmill, LJ, SC, LJ, FO, SC, SC, IronMelt, Toolsmith]);
                self.add_all(&[SC, SC, LJ, Sawmill, SC, FO, LJ, SC, LJ, Fisher]);
            }
            Goods::High => {
                self.add_all(&[LJ, Sawmill, LJ, LJ, FO, HOUSE, SC, LJ, Sawmill, LJ, LJ, FO, FO, LJ, Sawmill, LJ, FO, SC]);
                self.add_all(if likes_wood { &[LJ, Sawmill, LJ, LJ, FO] } else { &[SC, SC, SC] });
            }
            Goods::Medium if likes_stone => {
                self.add_all(&[SC, HOUSE, LJ, Sawmill, SC, LJ, SC, HOUSE, LJ, FO, SC, SC]);
            }
            Goods::Medium => {
                self.add_all(&[LJ, Sawmill, LJ, LJ, FO, HOUSE, SC, HOUSE, LJ, Sawmill, LJ, LJ, FO, SC]);
                self.add_all(&[IronMelt, Toolsmith, FO, LJ, Sawmill, LJ, FO]);
                self.add_all(if likes_wood { &[] } else { &[SC, SC, SC] });
            }
            Goods::Low => {
                self.add_all(&[LJ, Sawmill, LJ, SmallResidence, SC, LJ, FO, HOUSE, HOUSE, IronMelt, Toolsmith]);
                self.add_all(&[CoalMine, IronMine, Fisher, Farm, Waterworks, Mill, Baker, CoalMine]);
                self.add_all(&[Sawmill, LJ, FO, SC, LJ, LJ, FO, LJ, Sawmill, LJ, FO, HOUSE, SC, SC, SC]);
            }
        }
    }

    fn hospitals(&mut self) {
        let mines = self.s.all[CoalMine];
        let reasons = [mines >= 2, mines >= 3, self.s.soldiers > 200, self.s.soldiers > 300, self.s.soldiers > 400];
        reasons.into_iter().filter(|&r| r).for_each(|_| self.push(Hospital));
    }

    fn mana(&mut self) {
        let (s, producer) = (self.s, self.s.people.drink_maker());
        if s.people == People::Asian {
            (0..s.counts[RiceFarm]).for_each(|_| self.add(RiceFarm));
        }
        let mut count = s.counts[producer];
        if producer == Brewery {
            count = count.min(s.finished[Farm]);
        }
        let mut hives = 0;
        for i in 0..count {
            if producer == MeadBrewery {
                while s.counts[Beekeeping] * i > hives * count {
                    (0..3).for_each(|_| self.add(Beekeeping));
                    hives += 1;
                }
                self.add(Waterworks);
            }
            if let Some(farm @ (AgaveFarm | SunflowerFarm)) = s.people.drink_farm() {
                self.add_all(&[farm, farm]);
            }
            if producer == AgaveDistillery {
                self.add(Waterworks);
            }
            self.add(producer);
            self.add(Temple);
        }
        if s.counts[BigTemple] > 0 {
            self.add(BigTemple);
        }
    }

    /// Weapons, food and building material, mixed.
    fn industry(&mut self) {
        let share = self.s.level.smiths;
        let lists = [self.weapons(), self.food(), self.material()];
        let all = lists.iter().map(VecDeque::len).sum::<usize>() as u64;
        // A weaker player shall have more food and material than it needs for its weapons. So
        // the share of these two is divided by that of the smiths.
        let weights = [u64::from(share.0), u64::from(share.1), u64::from(share.1)];
        let sizes: Vec<u64> = lists.iter().map(|l| l.len() as u64).collect();
        let target = |i: usize| sizes[i] * weights[i];
        let mut lists = lists;
        // the longest decides, and the others follow in their turn
        let (weapons, food, material) = (target(0), target(1), target(2));
        let (first, others) = if weapons > food && weapons > material {
            (0, [1, 2])
        } else if material > food && material > weapons {
            (2, [0, 1])
        } else {
            (1, [0, 2])
        };
        for _ in 0..sizes.iter().max().copied().unwrap_or(0) {
            if let Some(kind) = lists[first].pop_front() {
                self.add(kind);
            }
            let left = lists.iter().map(VecDeque::len).sum::<usize>() as u64;
            // both are compared with what was there before either of them gets something
            let is_late = |i: &usize| lists[*i].len() as u64 * weights[0] * all > target(*i) * left;
            let late: Vec<usize> = others.into_iter().filter(is_late).collect();
            for i in late {
                if let Some(kind) = lists[i].pop_front() {
                    self.add(kind);
                }
            }
        }
    }

    fn material(&self) -> VecDeque<BuildingKind> {
        let (counts, industry) = (self.s.counts, self.s.level.industry);
        let mut list = VecDeque::new();
        if likes_stone(self.s.people) {
            for i in 0..industry.of(counts[Stonecutter]) {
                list.extend([Stonecutter, Lumberjack]);
                list.extend((i % 3 == 1).then_some(Forester));
                list.extend((i % 2 == 1).then_some(Sawmill));
            }
            return list;
        }
        let stones = match self.s.people {
            People::Roman | People::RomanFour | People::Trojan => 2,
            People::Amazon => 3,
            People::Viking => 5,
            _ => 8,
        };
        // eight of them were first
        for i in 0..industry.of(counts[Lumberjack]).saturating_sub(8) {
            list.push_back(Lumberjack);
            list.extend((i % 3 == 1).then_some(Forester));
            list.extend((i % 2 == 1).then_some(Sawmill));
            list.extend((i % stones == 1).then_some(Stonecutter));
        }
        list
    }

    fn food(&self) -> VecDeque<BuildingKind> {
        let counts = self.s.counts;
        let mut list: VecDeque<_> = (0..counts[Fisher]).map(|_| Fisher).collect();
        for i in 0..counts[Farm] {
            list.push_back(Farm);
            list.extend((i % 2 == 0).then_some(Waterworks));
            match i % 3 {
                0 => list.extend([Mill, Baker, Baker]),
                1 => list.push_back(Baker),
                _ => {}
            }
            list.extend(matches!(i % 6, 1 | 2 | 5).then_some(PigFarm));
            list.extend((i % 6 == 1).then_some(Slaughterhouse));
        }
        list
    }

    fn weapons(&self) -> VecDeque<BuildingKind> {
        let smiths = self.s.counts[Weaponsmith];
        let mut list = VecDeque::new();
        for i in 0..self.s.level.smiths.of(smiths) {
            list.push_back(CoalMine);
            list.extend((i % 2 == 0).then_some(IronMine));
            list.push_back(IronMelt);
            list.extend((i == 0 && self.count[Toolsmith] == 0).then_some(Toolsmith));
            list.push_back(Weaponsmith);
            list.extend((i % 3 == 0).then_some(Barrack));
            match i {
                2 => list.push_back(Tower),
                3 => self.gold(&mut list),
                6 => list.push_back(BigTower),
                16 => list.push_back(Castle),
                _ => {}
            }
        }
        if smiths < 4 {
            self.gold(&mut list);
        }
        list
    }

    fn gold(&self, list: &mut VecDeque<BuildingKind>) {
        let counts = self.s.counts;
        if counts[GoldMelt] > 0 {
            list.push_back(GoldMine);
            (0..counts[GoldMelt]).for_each(|_| list.extend([GoldMelt, Stock]));
        }
        if self.s.people == People::Egyptian {
            (0..counts[GemsMine]).for_each(|_| list.extend([GemsMine, Stock]));
        }
    }
}

/// A part of the whole: so many of so many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share(pub u32, pub u32);

impl Share {
    /// This part of a number, rounded up.
    pub fn of(self, number: u32) -> u32 {
        (number * self.0).div_ceil(self.1)
    }
}

/// What a building needs others for before it is worth building: of `needs` there must be at
/// least `for_each.0` for every `for_each.1` of this one.
fn requirements(people: People, kind: BuildingKind) -> &'static [(BuildingKind, (u32, u32))] {
    match kind {
        IronMine => &[(CoalMine, (2, 1))],
        IronMelt => &[(CoalMine, (5, 9)), (IronMine, (5, 18))],
        Weaponsmith => &[(IronMelt, (1, 1))],
        Barrack => &[(Weaponsmith, (3, 1))],
        Mill | PigFarm => &[(Farm, (3, 1))],
        Baker => &[(Farm, (1, 1))],
        Slaughterhouse => &[(Farm, (6, 1))],
        Sawmill | Forester => &[(Lumberjack, (2, 1))],
        Distillery => &[(RiceFarm, (2, 1))],
        MeadBrewery => &[(Beekeeping, (5, 2))],
        AgaveDistillery => &[(AgaveFarm, (2, 1))],
        OilPress => &[(SunflowerFarm, (2, 1))],
        Temple => match people {
            People::Roman | People::RomanFour => &[(Winegrower, (1, 1))],
            People::Egyptian => &[(Brewery, (1, 1))],
            People::Asian => &[(Distillery, (1, 1))],
            People::Amazon | People::Viking => &[(MeadBrewery, (1, 1))],
            People::Mayan => &[(AgaveDistillery, (1, 1))],
            People::Trojan => &[(OilPress, (1, 1))],
        },
        _ => &[],
    }
}

/// Whether there is enough of what this building lives from.
pub fn is_supplied(people: People, kind: BuildingKind, all: &PerKind, finished: &PerKind) -> bool {
    let has = |&(needs, (left, right)): &(BuildingKind, (u32, u32))| all[needs] * right >= all[kind] * left;
    match kind {
        Brewery => finished[Farm] > 0,
        // for bread or for the priests' drink
        Waterworks => [(Farm, (3, 1)), (MeadBrewery, (1, 1)), (AgaveDistillery, (1, 1))].iter().any(has),
        _ => requirements(people, kind).iter().all(has),
    }
}
