// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! The kinds of buildings, goods, soldiers and miracles as the pages show
//! them: which people has them, in which order, with which name (a number in
//! the game's text file 08) and picture.

use wusel_formats_s3::contents::{self, Building, Good, People, PictureRef, Settler, ui};

/// A kind of building. The tables of `wusel-formats-s3` lack two of the
/// original's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum House {
    Known(Building),
    /// Catapults, ballistas, cannons or gongs are made here.
    MachineHall,
    /// Gunpowder is made here (Asians).
    PowderMaker,
}

const fn pic(file: u8, index: u16) -> PictureRef {
    PictureRef::gui(file, index)
}

impl House {
    /// Whether the people has it.
    pub fn is_of(self, people: People) -> bool {
        match self {
            House::Known(b) => contents::building(people, b).is_some(),
            House::MachineHall => true,
            House::PowderMaker => people == People::Asian,
        }
    }

    /// The button in the building menus.
    pub fn icon(self, people: People) -> PictureRef {
        match (self, people) {
            // These two are mixed up in JSettlers' table.
            (House::Known(Building::Hospital), People::Egyptian) => pic(24, 87),
            (House::Known(Building::Dockyard), People::Egyptian) => pic(24, 84),
            (House::Known(b), _) => {
                contents::building(people, b).map_or(ui::PLACE_DOCK, |b| b.icon)
            }
            (House::MachineHall, _) => [pic(14, 96), pic(24, 99), pic(34, 111), pic(44, 102)][people as usize],
            (House::PowderMaker, _) => pic(34, 105),
        }
    }

    /// The finished building as it stands on the map, back to front.
    pub fn pictures(self, people: People) -> Vec<PictureRef> {
        let one = |file, sequence| vec![PictureRef::settler(file, sequence, 0)];
        match self {
            House::Known(b) => contents::building(people, b).map_or(Vec::new(), |b| b.finished.to_vec()),
            House::MachineHall => match people {
                People::Roman => one(13, 27),
                People::Egyptian => one(23, 31),
                People::Asian => one(33, 34),
                People::Amazon => one(43, 32),
            },
            House::PowderMaker => one(33, 28),
        }
    }

    /// Number of the name in the texts.
    pub fn name(self, people: People) -> u16 {
        use Building::*;
        let by_people = |names: [u16; 4]| names[people as usize];
        let building = match self {
            House::Known(b) => b,
            House::MachineHall => return by_people([31, 47, 48, 350]),
            House::PowderMaker => return 40,
        };
        match building {
            Stock => 1,
            Lumberjack => 2,
            Stonecutter => 3,
            Sawmill => 4,
            Forester => 5,
            LookoutTower => 6,
            Coalmine => 7,
            Goldmine => 8,
            Ironmine => 9,
            Goldmelt => 10,
            Ironmelt => 11,
            Toolsmith => 12,
            Weaponsmith => 13,
            Winegrower => 14,
            Tower => 15,
            BigTower => 16,
            Mill => 17,
            Castle => 18,
            Barrack => 19,
            Baker => 20,
            Slaughterhouse => 21,
            Distillery => 22,
            PigFarm => 23,
            Farm => 24,
            Fisher => 25,
            SmallLivinghouse => 26,
            MediumLivinghouse => 27,
            BigLivinghouse => 28,
            Sulfurmine => 29,
            Waterworks => 30,
            Dockyard => 32,
            Harbor => 33,
            MarketPlace => 34,
            Hospital => 35,
            RiceFarm => 36,
            Gemsmine => 37,
            Brewery => 38,
            CharcoalBurner => 39,
            BigTemple => by_people([43, 41, 45, 43]),
            Temple => by_people([44, 42, 46, 44]),
            DonkeyFarm => 49,
            Beekeeping => 351,
            MeadBrewery => 352,
            Laboratory => 353,
        }
    }

    /// Every kind the people can build, by building menu.
    pub fn menu(tab: usize, people: People) -> Vec<House> {
        let all = MENUS.get(tab).copied().unwrap_or(&[]);
        all.iter().copied().filter(|h| h.is_of(people)).collect()
    }
}

const fn k(b: Building) -> House {
    House::Known(b)
}

/// The four building menus: resources, food, military, others. The order is
/// JSettlers'; for the first menu the manual and a screenshot confirm it.
const MENUS: [&[House]; 4] = [
    &[
        k(Building::Lumberjack),
        k(Building::Sawmill),
        k(Building::Stonecutter),
        k(Building::Forester),
        k(Building::Ironmine),
        k(Building::Ironmelt),
        k(Building::Goldmine),
        k(Building::Goldmelt),
        k(Building::Coalmine),
        k(Building::Toolsmith),
        k(Building::CharcoalBurner),
        k(Building::Sulfurmine),
        House::PowderMaker,
        k(Building::Gemsmine),
    ],
    &[
        k(Building::Fisher),
        k(Building::Farm),
        k(Building::PigFarm),
        k(Building::Mill),
        k(Building::Slaughterhouse),
        k(Building::Baker),
        k(Building::Waterworks),
        k(Building::DonkeyFarm),
        k(Building::Winegrower),
        k(Building::Brewery),
        k(Building::Distillery),
        k(Building::RiceFarm),
        k(Building::Beekeeping),
        k(Building::MeadBrewery),
    ],
    &[
        k(Building::Tower),
        k(Building::BigTower),
        k(Building::Castle),
        k(Building::LookoutTower),
        k(Building::Weaponsmith),
        k(Building::Barrack),
        House::MachineHall,
        k(Building::Dockyard),
        k(Building::Hospital),
    ],
    &[
        k(Building::SmallLivinghouse),
        k(Building::MediumLivinghouse),
        k(Building::BigLivinghouse),
        k(Building::Stock),
        k(Building::MarketPlace),
        k(Building::Harbor),
        k(Building::Temple),
        k(Building::BigTemple),
        k(Building::Laboratory),
    ],
];

/// All goods as the pages for stock, production and trade show them, six in
/// a row.
pub const GOODS: [Good; 34] = [
    Good::Plank,
    Good::Stone,
    Good::Trunk,
    Good::Coal,
    Good::Ironore,
    Good::Goldore,
    Good::Iron,
    Good::Hammer,
    Good::Blade,
    Good::Axe,
    Good::Saw,
    Good::Pick,
    Good::Fishingrod,
    Good::Scythe,
    Good::Sword,
    Good::Bow,
    Good::Spear,
    Good::Mead,
    Good::Fish,
    Good::Pig,
    Good::Meat,
    Good::Crop,
    Good::Flour,
    Good::Bread,
    Good::Water,
    Good::Wine,
    Good::Keg,
    Good::Liquor,
    Good::Rice,
    Good::Honey,
    Good::Gold,
    Good::Gems,
    Good::Sulfur,
    Good::GunPowder,
];

pub const TOOLS: [Good; 7] = [
    Good::Hammer,
    Good::Blade,
    Good::Pick,
    Good::Axe,
    Good::Saw,
    Good::Scythe,
    Good::Fishingrod,
];
pub const WEAPONS: [Good; 3] = [Good::Sword, Good::Bow, Good::Spear];

/// Goods whose distribution can be set, in the order of the page.
pub const SHARED: [Good; 12] = [
    Good::Coal,
    Good::Iron,
    Good::Plank,
    Good::Stone,
    Good::Trunk,
    Good::Rice,
    Good::Honey,
    Good::Crop,
    Good::Water,
    Good::Bread,
    Good::Meat,
    Good::Fish,
];

/// "Select coal" and so on.
pub fn select_text(good: Good) -> Option<u16> {
    Some(match good {
        Good::Coal => 131,
        Good::Iron => 132,
        Good::Plank => 133,
        Good::Stone => 134,
        Good::Trunk => 135,
        Good::Rice => 136,
        Good::Crop => 137,
        Good::Water => 138,
        Good::Bread => 139,
        Good::Meat => 140,
        Good::Fish => 141,
        Good::Honey => 367,
        _ => return None,
    })
}

/// Whether the people makes or gathers the good.
pub fn is_made_by(good: Good, people: People) -> bool {
    use People::*;
    match good {
        Good::Wine => people == Roman,
        Good::Keg => people == Egyptian,
        Good::Liquor | Good::Rice | Good::GunPowder => people == Asian,
        Good::Mead | Good::Honey => people == Amazon,
        Good::Gems => matches!(people, Egyptian | Amazon),
        Good::Sulfur => matches!(people, Asian | Amazon),
        _ => GOODS.contains(&good),
    }
}

/// Kinds of soldiers in the order of the original's pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arm {
    Sword,
    Bow,
    Spear,
}

impl Arm {
    pub const ALL: [Self; 3] = [Self::Sword, Self::Bow, Self::Spear];

    pub fn weapon(self) -> Good {
        WEAPONS[self as usize]
    }

    /// `level`: 0 to 2.
    pub fn soldier(self, level: usize) -> Settler {
        let of = match self {
            Self::Sword => [Settler::SwordsmanL1, Settler::SwordsmanL2, Settler::SwordsmanL3],
            Self::Bow => [Settler::BowmanL1, Settler::BowmanL2, Settler::BowmanL3],
            Self::Spear => [Settler::PikemanL1, Settler::PikemanL2, Settler::PikemanL3],
        };
        of[level.min(2)]
    }

    pub fn of(settler: Settler) -> Option<(Self, usize)> {
        Self::ALL.iter().flat_map(|a| (0..3).map(|l| (*a, l))).find(|(a, l)| a.soldier(*l) == settler)
    }
}

/// One of the eight miracles of a people's god, the cheapest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Miracle {
    pub people: People,
    pub number: u8,
}

/// Number of the text and of the picture.
const MIRACLES: [[(u16, u16); 8]; 4] = [
    [(50, 246), (51, 249), (52, 252), (53, 255), (54, 258), (55, 261), (56, 264), (57, 267)],
    [(58, 240), (59, 243), (60, 246), (61, 249), (62, 252), (63, 255), (64, 258), (65, 261)],
    [(66, 255), (67, 258), (68, 261), (69, 264), (70, 267), (71, 270), (72, 273), (73, 276)],
    [(365, 249), (364, 252), (362, 258), (363, 267), (360, 261), (361, 264), (358, 255), (359, 270)],
];

impl Miracle {
    /// From the top of the page to its bottom: the dearest first.
    pub fn all(people: People) -> impl Iterator<Item = Self> {
        (0..8).rev().map(move |number| Self { people, number })
    }

    fn entry(self) -> (u16, u16) {
        MIRACLES[self.people as usize][self.number.min(7) as usize]
    }

    /// Number of the name in the texts.
    pub fn text(self) -> u16 {
        self.entry().0
    }

    pub fn icon(self) -> PictureRef {
        pic(self.people.file(4), self.entry().1)
    }

    /// JSettlers' name and price in manna.
    pub fn spell(self) -> (&'static str, u16) {
        let found = ui::SPELLS.iter().find(|s| s.icon == self.icon());
        found.map_or(("GIFTS", 20), |s| (s.name, s.manna))
    }
}

/// Pictures of the machine a people builds and of its ammunition, with their
/// darker versions, and the numbers of the texts for building one.
pub fn machine(people: People) -> ([ui::Button; 2], u16) {
    let b = |normal, active| ui::Button { normal, active };
    let f = people.file(4);
    let (first, text) = [(234, 162), (228, 163), (243, 164), (237, 366)][people as usize];
    let p = |n: u16| pic(f, first + n);
    ([b(p(0), p(3)), b(p(6), p(9))], text)
}

pub fn settler_icon(people: People, settler: Settler) -> PictureRef {
    match settler {
        Settler::Donkey => pic(3, 0),
        _ => ui::settler_icon(people, settler).unwrap_or(pic(people.file(4), [201, 195, 213, 204][people as usize])),
    }
}

/// The name of a settler, as far as the texts have one: "Select geologist"
/// and "Promote swordsmen" do not count.
pub fn settler_name(settler: Settler) -> Option<u16> {
    (settler == Settler::Mage).then_some(267)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn building_menus() {
        for &people in People::ALL {
            let mut seen = HashSet::new();
            for tab in 0..4 {
                let menu = House::menu(tab, people);
                assert!(menu.len() <= 12, "{people:?} {tab}: {}", menu.len());
                seen.extend(menu);
            }
            // Everything the people has is in one of the menus.
            let known = Building::ALL.iter().map(|b| House::Known(*b)).filter(|h| h.is_of(people));
            known.for_each(|h| assert!(seen.contains(&h), "{people:?} {h:?}"));
            let icons: HashSet<_> = seen.iter().map(|h| h.icon(people)).collect();
            assert_eq!(icons.len(), seen.len(), "{people:?}: two buildings with one picture");
            let names: HashSet<_> = seen.iter().map(|h| h.name(people)).collect();
            assert_eq!(names.len(), seen.len());
        }
        assert_eq!(House::menu(9, People::Roman), []);
    }

    #[test]
    fn goods_and_miracles() {
        assert_eq!(GOODS.iter().collect::<HashSet<_>>().len(), 34);
        for &people in People::ALL {
            let prices: Vec<u16> = Miracle::all(people).map(|m| m.spell().1).collect();
            assert!(prices[0] == 40 && prices[7] == 10, "{prices:?}");
            let texts: HashSet<_> = Miracle::all(people).map(Miracle::text).collect();
            assert_eq!(texts.len(), 8);
        }
        assert_eq!(Arm::of(Settler::BowmanL3), Some((Arm::Bow, 2)));
        assert_eq!(Arm::of(Settler::Thief), None);
    }
}
