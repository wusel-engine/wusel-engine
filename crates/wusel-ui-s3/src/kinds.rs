// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The kinds of buildings, goods, soldiers and miracles as the pages show
//! them: which people has them, in which order, with which name (a number in
//! the game's text file 08) and picture.

use crate::guest::{self, Guest};
use wusel_formats_s3::contents::{self, Building, Good, People, PictureRef, Settler, ui};
use wusel_formats_s3::gfx::Language;

/// A kind of building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct House(pub Building);

const fn pic(file: u8, index: u16) -> PictureRef {
    PictureRef::gui(file, index)
}

impl House {
    /// A mine for stones, which the game did not have: on maps of The Settlers IV, where a match
    /// allows it. Its name is not among the texts, see `Ctx::house_name`.
    pub const STONE_MINE: House = House(Building::Stonemine);

    /// Whether the people has it.
    pub fn is_of(self, people: People) -> bool {
        contents::building(people, self.0).is_some()
    }

    /// Whose pictures show the building of a player; `None`: their people has none.
    pub fn whose(self, people: People, guest: Option<Guest>) -> Option<People> {
        match guest {
            Some(guest) => guest.whose(self.0),
            None => (self.is_of(people) || self == Self::STONE_MINE).then_some(people),
        }
    }

    /// The button in the building menus. `None`: the game has none, as the people never built it.
    pub fn icon(self, people: People) -> Option<PictureRef> {
        match (self.0, people) {
            // These two are mixed up in JSettlers' table.
            (Building::Hospital, People::Egyptian) => Some(pic(24, 87)),
            (Building::Dockyard, People::Egyptian) => Some(pic(24, 84)),
            (b, _) => contents::building(people, b).map(|b| b.icon),
        }
    }

    /// How far its picture lies from the middle of its place in the menus, on the largest panel. In the
    /// original they were laid by hand; those not listed were not seen there and stay in the middle.
    pub fn off_middle(self, people: People) -> (i32, i32) {
        use Building::*;
        match (people, self.0) {
            (People::Roman, Stonecutter) => (0, 1),
            (People::Roman, Lumberjack | Sawmill) => (0, -1),
            (People::Roman, Forester) => (-3, 0),
            (People::Roman, Ironmine) => (-3, 2),
            (People::Roman, Coalmine) => (-3, -2),
            (People::Roman, Goldmine) => (1, -1),
            (People::Roman, Ironmelt) => (-1, -1),
            (People::Roman, Goldmelt) => (2, -1),
            (People::Roman, Toolsmith) => (0, -2),
            (People::Roman, CharcoalBurner) => (-4, -1),
            (People::Roman, Weaponsmith) => (1, 0),
            (People::Roman, LookoutTower) => (-1, -1),
            (People::Roman, Castle) => (-2, -1),
            (People::Roman, Hospital) => (-1, 1),
            (People::Roman, Dockyard) => (0, 3),
            (People::Roman, MachineHall) => (5, 1),
            (People::Egyptian, Tower) => (-4, 1),
            (People::Egyptian, Fisher) => (-3, 2),
            (People::Egyptian, Lumberjack) => (-3, 3),
            (People::Egyptian, Coalmine) => (-2, 1),
            (People::Egyptian, Waterworks) => (-2, 3),
            (People::Egyptian, Dockyard) => (-1, 0),
            (People::Egyptian, Stock) => (0, 0),
            (People::Egyptian, Goldmine) => (0, 2),
            (People::Egyptian, Forester | Harbor) => (1, -1),
            (People::Egyptian, Gemsmine | Temple) => (1, 1),
            (People::Egyptian, Brewery) => (1, 2),
            (People::Egyptian, Mill) => (1, 3),
            (People::Egyptian, MachineHall) => (2, 0),
            (People::Egyptian, Barrack | BigTemple | BigTower | Castle | Hospital | PigFarm) => (2, 1),
            (People::Egyptian, Ironmine | MarketPlace | MediumLivinghouse | Slaughterhouse) => (2, 2),
            (People::Egyptian, Weaponsmith) => (3, 0),
            (People::Egyptian, BigLivinghouse | DonkeyFarm) => (3, 1),
            (People::Egyptian, Toolsmith) => (4, 0),
            (People::Egyptian, Stonecutter) => (4, 1),
            (People::Egyptian, Farm | Ironmelt) => (4, 2),
            (People::Egyptian, Baker) => (4, 3),
            (People::Egyptian, SmallLivinghouse) => (5, 2),
            (People::Egyptian, LookoutTower) => (6, 0),
            (People::Egyptian, Goldmelt | Sawmill) => (7, 1),
            _ => (0, 0),
        }
    }

    /// The finished building as it stands on the map, back to front.
    pub fn pictures(self, people: People) -> Vec<PictureRef> {
        contents::building(people, self.0).map_or(Vec::new(), |b| b.finished.to_vec())
    }

    /// Number of the name in the texts.
    pub fn name(self, people: People) -> u16 {
        use Building::*;
        let by_people = |names: [u16; 4]| names[people as usize];
        match self.0 {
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
            MachineHall => by_people([31, 47, 48, 350]),
            PowderMaker => 40,
            // (the one that digs for the same)
            Stonemine => 37,
        }
    }

    /// Every kind that anybody can build, in the order of the menus.
    pub fn all() -> impl Iterator<Item = House> {
        MENUS.iter().flat_map(|menu| menu.iter().copied())
    }

    /// Every kind the people can build, by building menu.
    pub fn menu(tab: usize, people: People, guest: Option<Guest>) -> Vec<House> {
        let all = MENUS.get(tab).copied().unwrap_or(&[]);
        all.iter().copied().filter(|h| h.whose(people, guest).is_some()).collect()
    }
}

const fn k(b: Building) -> House {
    House(b)
}

/// The four building menus: resources, food, military, others. The order is
/// JSettlers', where it is not the one of the running game.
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
        House(Building::PowderMaker),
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
        House(Building::MachineHall),
        k(Building::Barrack),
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
pub fn is_made_by(good: Good, people: People, guest: Option<Guest>) -> bool {
    use People::*;
    const SPECIAL: [Good; 9] = [
        Good::Wine, Good::Keg, Good::Liquor, Good::Rice, Good::GunPowder, Good::Mead, Good::Honey, Good::Gems, Good::Sulfur,
    ];
    if let Some(guest) = guest.filter(|_| SPECIAL.contains(&good)) {
        return guest.makes(good);
    }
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
    pub guest: Option<Guest>,
    pub number: u8,
}

/// Number of the text and of the picture.
const MIRACLES: [[(u16, u16); 8]; 4] = [
    [(50, 246), (51, 249), (52, 252), (53, 255), (54, 258), (55, 261), (56, 264), (57, 267)],
    [(58, 240), (59, 243), (60, 246), (61, 249), (62, 252), (63, 255), (64, 258), (65, 261)],
    [(66, 255), (67, 258), (68, 261), (69, 264), (70, 267), (71, 270), (72, 273), (73, 276)],
    [(365, 249), (364, 252), (363, 267), (362, 258), (360, 261), (361, 264), (358, 255), (359, 270)],
];

impl Miracle {
    /// From the top of the page to its bottom, as in the original; those of a guest: the dearest
    /// first.
    pub fn all(people: People, guest: Option<Guest>) -> impl Iterator<Item = Self> {
        (0..8).rev().map(move |number| Self { people, guest, number })
    }

    /// Number of the text and the button.
    fn entry(self) -> (u16, PictureRef) {
        let of = |people: People| MIRACLES[people as usize].map(|(text, icon)| (text, pic(people.file(4), icon)));
        let Some(guest) = self.guest else { return of(self.people)[self.number.min(7) as usize] };
        let name = guest.miracle(self.number);
        let like = guest::miracle(name).map_or(name, |m| m.1);
        let icon = ui::SPELLS.iter().find(|s| s.name == like).map(|s| s.icon);
        let mut all = People::ALL.iter().flat_map(|&p| of(p));
        all.find(|e| Some(e.1) == icon).unwrap_or(of(self.people)[0])
    }

    /// Number of the name in the texts, for all without an [`Miracle::own_name`].
    pub fn text(self) -> u16 {
        self.entry().0
    }

    /// The name of one that The Settlers III does not have.
    pub fn own_name(self, language: Language) -> Option<&'static str> {
        guest::miracle_name(self.guest?.miracle(self.number), language)
    }

    /// The name in the rules of one that The Settlers III does not have.
    pub fn own(self) -> Option<&'static str> {
        let name = self.guest?.miracle(self.number);
        guest::miracle(name).map(|_| name)
    }

    /// In the game's files; one that is not there has the picture of the most similar one.
    pub fn icon(self) -> PictureRef {
        self.entry().1
    }

    /// JSettlers' name and price in manna.
    pub fn spell(self) -> (&'static str, u16) {
        let own = self.guest.map(|g| g.miracle(self.number));
        if let Some((name, (manna, _))) = own.and_then(|name| Some((name, guest::miracle(name)?))) {
            return (name, manna);
        }
        let found = ui::SPELLS.iter().find(|s| s.icon == self.icon());
        found.map_or(("GIFTS", 10), |s| (s.name, s.manna))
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

/// What that machine shoots. The Amazons' gong needs nothing.
pub fn ammunition(people: People) -> Option<Good> {
    [Some(Good::CatapultAmmo), Some(Good::BallistaAmmo), Some(Good::CannonAmmo), None][people as usize]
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

    /// Laid by hand, but never far from the middle.
    #[test]
    fn pictures_in_the_menus() {
        for people in [People::Roman, People::Egyptian, People::Asian, People::Amazon] {
            for house in House::all() {
                let (x, y) = house.off_middle(people);
                assert!((-4..=7).contains(&x) && (-2..=3).contains(&y), "{house:?} of {people:?}: {x}, {y}");
            }
        }
        assert_eq!(k(Building::Tower).off_middle(People::Egyptian), (-4, 1));
        assert_eq!(k(Building::Sawmill).off_middle(People::Asian), (0, 0));
        let size = crate::look::Size::Small;
        assert_eq!([-4, 0, 1, 7].map(|v| size.of_large(v)), [-2, 0, 1, 4]);
    }

    #[test]
    fn building_menus() {
        for &people in People::ALL {
            let mut seen = HashSet::new();
            for tab in 0..4 {
                let menu = House::menu(tab, people, None);
                assert!(menu.len() <= 12, "{people:?} {tab}: {}", menu.len());
                seen.extend(menu);
            }
            // Everything the people has is in one of the menus.
            let known = Building::ALL.iter().map(|b| House(*b)).filter(|h| h.is_of(people));
            known.for_each(|h| assert!(seen.contains(&h), "{people:?} {h:?}"));
            let icons: HashSet<_> = seen.iter().map(|h| h.icon(people)).collect();
            assert_eq!(icons.len(), seen.len(), "{people:?}: two buildings with one picture");
            assert!(!icons.contains(&None), "{people:?}: a building without a picture");
            let names: HashSet<_> = seen.iter().map(|h| h.name(people)).collect();
            assert_eq!(names.len(), seen.len());
        }
        assert_eq!(House::menu(9, People::Roman, None), []);
    }

    #[test]
    fn goods_and_miracles() {
        assert_eq!(GOODS.iter().collect::<HashSet<_>>().len(), 34);
        for &people in People::ALL {
            let prices: Vec<u16> = Miracle::all(people, None).map(|m| m.spell().1).collect();
            assert!(prices.iter().all(|p| (2..=60).contains(p)), "{prices:?}");
            // from top to bottom, as in the original
            if people == People::Roman {
                assert_eq!(prices, [60, 20, 15, 10, 15, 8, 4, 2]);
            }
            let texts: HashSet<_> = Miracle::all(people, None).map(Miracle::text).collect();
            assert_eq!(texts.len(), 8);
        }
        for guest in Guest::ALL {
            let all: Vec<_> = Miracle::all(guest.like(), Some(guest)).collect();
            assert!(all.windows(2).all(|m| m[0].spell().1 >= m[1].spell().1), "{guest:?}: the dearest first");
            let names: HashSet<_> = all.iter().map(|m| (m.own_name(Language::English), m.spell().0)).collect();
            let icons: HashSet<_> = all.iter().map(|m| m.icon()).collect();
            assert_eq!((names.len(), icons.len()), (8, 8), "{guest:?}");
            let known = |m: &Miracle| m.own_name(Language::English).is_some() || ui::SPELLS.iter().any(|s| s.name == m.spell().0);
            assert!(all.iter().all(known), "{guest:?}");
        }
        assert_eq!(Arm::of(Settler::BowmanL3), Some((Arm::Bow, 2)));
        assert_eq!(Arm::of(Settler::Thief), None);
    }
}
