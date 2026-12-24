// SPDX-License-Identifier: GPL-3.0-or-later

//! The houses of Settlers III, also those of the peoples who come from Settlers IV.

use crate::layout;
use crate::model::{Economy, Fact, Ground, House, How, Item, Nature, Need, Recipe, Worker, Yield};
use crate::topics;
use wusel_s3::data::{self, BuildingData};
use wusel_s3::kinds::{Arm, BuildingKind, Good, MovableKind, People, SoldierClass};
use wusel_s3::numbers::Numbers;
use wusel_s3::state::Options;

fn good(g: Good) -> Item {
    Item::good(g.name())
}

fn unit(kind: MovableKind) -> Item {
    Item::unit(kind.name())
}

/// All about the houses of a people.
pub fn economy(numbers: &Numbers, options: &Options, people: People) -> Economy {
    let read = |&kind: &BuildingKind| data::building(people, kind).map(|data| Reader { numbers, people, kind, data }.house());
    // (only with granite in the mountains, as maps of Settlers IV have it)
    let there = |k: &&BuildingKind| **k != BuildingKind::StoneMine || options.stone_mine;
    let houses: Vec<House> = BuildingKind::ALL.iter().filter(there).filter_map(read).collect();
    let chains = layout::chains(&houses, &topics::of_s3);
    Economy { houses, chains }
}

struct Reader<'a> {
    numbers: &'a Numbers,
    people: People,
    kind: BuildingKind,
    data: &'a BuildingData,
}

/// The parts of a price that are not nothing.
fn needs(price: &[(Good, u8)]) -> Vec<Need> {
    price.iter().filter(|p| p.1 > 0).map(|&(g, n)| Need::of(good(g), n.into())).collect()
}

impl Reader<'_> {
    fn house(&self) -> House {
        let mut cost: Vec<(String, u32)> = Vec::new();
        for (g, n) in self.numbers.build(self.people, self.kind).filter(|c| c.1 > 0) {
            // (two piles of one good)
            match cost.iter_mut().find(|c| c.0 == g.name()) {
                Some(c) => c.1 += u32::from(n),
                None => cost.push((g.name().to_owned(), n.into())),
            }
        }
        let worker = |kind: MovableKind| Worker {
            name: kind.name().to_owned(),
            count: 1,
            tools: kind.tool().map(|t| t.name().to_owned()).into_iter().collect(),
        };
        House {
            name: self.kind.name().to_owned(),
            recipes: self.recipes(),
            crew: self.data.worker.map(worker).into_iter().collect(),
            cost,
            ground: match self.kind {
                _ if self.data.mine => Ground::Mountain,
                BuildingKind::Dockyard | BuildingKind::Harbor => Ground::Coast,
                _ => Ground::Land,
            },
            size: None,
            fields: self.data.area.len() as u32,
            facts: self.facts(),
        }
    }

    /// The goods it asks for, what matters most first: everybody needs water and coal.
    fn wants(&self) -> Vec<Good> {
        let mut goods: Vec<Good> = self.data.wants.iter().filter_map(|w| w.good).collect();
        goods.sort_by_key(|g| matches!(g, Good::Water | Good::Coal));
        goods.dedup();
        goods
    }

    fn inputs(&self, times: u32) -> Vec<Need> {
        let need = |g: Good| Need::of(good(g), u32::from(self.numbers.input(self.kind, g)) * times);
        self.wants().into_iter().map(need).filter(|n| n.count > 0).collect()
    }

    fn outputs(&self) -> Vec<Yield> {
        let output = self.numbers.house_of(self.people, self.kind).output;
        self.data.gives.iter().filter_map(|g| g.good).map(|g| Yield::of(good(g), output.into())).collect()
    }

    fn recipes(&self) -> Vec<Recipe> {
        use BuildingKind as K;
        let n = self.numbers;
        let house = n.house_of(self.people, self.kind);
        let time = house.pause + house.time;
        let inside = |needs: Vec<Need>, makes: Vec<Yield>| vec![Recipe { needs, makes, time, ..Recipe::default() }];
        let gather = |from: Nature| {
            vec![Recipe { needs: vec![Need::one(Item::Nature(from))], makes: self.outputs(), how: How::Outside, time, ..Recipe::default() }]
        };
        let fields = || {
            // sows on one way and reaps on another
            let time = 2 * house.pause + house.time + house.plant_time;
            vec![Recipe { makes: self.outputs(), how: How::Fields, time, ..Recipe::default() }]
        };
        let smith = |goods: &[Good]| {
            let makes = goods.iter().map(|&g| Yield::of(good(g), house.output.into())).collect();
            vec![Recipe { needs: self.inputs(1), makes, choice: true, time, ..Recipe::default() }]
        };
        match self.kind {
            K::Forester => {
                let makes = vec![Yield::of(Item::Nature(Nature::Tree), 1)];
                vec![Recipe { makes, how: How::Outside, time, ..Recipe::default() }]
            }
            K::Lumberjack => gather(Nature::Tree),
            K::Stonecutter => gather(Nature::Rocks),
            K::Fisher => gather(Nature::Fish),
            K::Waterworks => gather(Nature::Water),
            K::Farm | K::Winegrower | K::RiceFarm | K::Beekeeping | K::AgaveFarm | K::SunflowerFarm => fields(),
            K::CoalMine | K::IronMine | K::GoldMine | K::SulfurMine | K::GemsMine | K::StoneMine => self.mine(time),
            K::Sawmill
            | K::Mill
            | K::Baker
            | K::Slaughterhouse
            | K::GoldMelt
            | K::IronMelt
            | K::Brewery
            | K::Distillery
            | K::MeadBrewery
            | K::PowderMaker
            | K::AgaveDistillery
            | K::OilPress => inside(self.inputs(1), self.outputs()),
            K::CharcoalBurner => {
                let logs = self.wants().contains(&Good::Trunk);
                let count = if logs { n.charcoal_logs } else { n.charcoal_boards };
                inside(self.wants().into_iter().map(|g| Need::of(good(g), count)).collect(), self.outputs())
            }
            K::Laboratory => {
                // each piece may be one or the other
                let makes = self.data.gives.iter().filter_map(|g| g.good);
                let of = |g: Good| Yield { item: good(g), count: n.metals, chance: n.metal_chance.min(100) as u8 };
                vec![Recipe { needs: self.inputs(1), makes: makes.map(of).collect(), choice: true, time, ..Recipe::default() }]
            }
            K::Toolsmith => smith(&Good::TOOLS),
            K::Weaponsmith => smith(&self.people.weapons()),
            K::PigFarm => {
                vec![Recipe { needs: self.inputs(1), makes: self.outputs(), time: n.pig_growth, ..Recipe::default() }]
            }
            K::DonkeyFarm => {
                let meals = u32::from(n.donkey_meals);
                let makes = vec![Yield::of(unit(MovableKind::Donkey), 1)];
                vec![Recipe { needs: self.inputs(meals + 1), makes, time: meals * n.donkey_growth, ..Recipe::default() }]
            }
            K::Barrack => [Arm::Swordsman, Arm::Pikeman, Arm::Bowman]
                .into_iter()
                .map(|arm| Recipe {
                    needs: vec![Need::one(good(self.people.weapon(arm)))],
                    makes: vec![Yield::of(unit(self.people.soldier(arm, 0)), 1)],
                    ..Recipe::default()
                })
                .collect(),
            K::Dockyard => [MovableKind::Ferry, MovableKind::CargoShip]
                .into_iter()
                .map(|ship| Recipe {
                    needs: needs(&n.ship_cost(self.people, ship)),
                    makes: vec![Yield::of(unit(ship), 1)],
                    ..Recipe::default()
                })
                .collect(),
            K::MachineHall => {
                let m = n.machine(self.people);
                let machine = unit(MovableKind::machine_of(self.people));
                let mut recipes =
                    vec![Recipe { needs: needs(&m.cost), makes: vec![Yield::of(machine, 1)], time: m.time, ..Recipe::default() }];
                if m.ammo_output > 0 {
                    // (no good of its own: it stays in the hall until a machine comes for it)
                    let makes = ammunition(self.people).map(|g| Yield::of(good(g), m.ammo_output.into())).into_iter().collect();
                    recipes.push(Recipe { needs: needs(&m.ammo_cost), makes, time: m.ammo_time, ..Recipe::default() });
                }
                recipes
            }
            K::Temple => inside(self.inputs(1), vec![Yield::of(Item::Mana, n.offering_mana(self.people))]),
            K::BigTemple => {
                let mut makes = vec![Yield::of(unit(MovableKind::Mage), 1)];
                makes.retain(|_| n.priests > 0);
                vec![Recipe { makes, time: house.pause, ..Recipe::default() }]
            }
            K::SmallResidence | K::MediumResidence | K::BigResidence => {
                vec![Recipe { makes: vec![Yield::of(unit(MovableKind::Bearer), house.residents.into())], ..Recipe::default() }]
            }
            K::LookoutTower | K::Tower | K::BigTower | K::Castle | K::Hospital | K::Harbor | K::Stock | K::MarketPlace => Vec::new(),
        }
    }

    fn mine(&self, time: u32) -> Vec<Recipe> {
        let Some(work) = &self.data.mine_work else { return Vec::new() };
        let lasts = |k: usize| if k == 0 { self.numbers.favourite_food } else { self.numbers.other_food }.max(1).into();
        let any = work.foods.iter().enumerate().map(|(k, &g)| (good(g), lasts(k))).collect();
        let makes = self.kind.mined().map(|(_, g)| Yield::of(good(g), self.numbers.house(self.kind).output.into()));
        vec![Recipe {
            needs: vec![Need { any, count: 1 }],
            makes: makes.into_iter().collect(),
            how: How::Below,
            time,
            ..Recipe::default()
        }]
    }

    fn facts(&self) -> Vec<Fact> {
        use BuildingKind as K;
        let house = self.numbers.house_of(self.people, self.kind);
        let mut facts = Vec::new();
        if house.radius > 0 && self.data.worker.is_some() && !self.data.mine {
            facts.push(Fact::Radius(house.radius as u32));
        }
        match self.kind {
            K::Hospital => facts.push(Fact::Heals),
            K::SmallResidence | K::MediumResidence | K::BigResidence => facts.push(Fact::Beds(house.residents.into())),
            K::Stock => facts.push(Fact::Stores),
            K::MarketPlace => facts.push(Fact::Trades),
            K::Harbor => facts.push(Fact::Harbour),
            K::LookoutTower => facts.push(Fact::Sight(self.numbers.sight(self.kind).max(0) as u32)),
            K::Tower | K::BigTower | K::Castle => {
                let places = self.numbers.garrison(self.people, self.kind);
                let bowmen = places.iter().filter(|p| p.class == SoldierClass::Bowman).count() as u32;
                facts.push(Fact::Garrison { all: places.len() as u32, bowmen });
                facts.push(Fact::Territory(house.territory.max(0) as u32));
            }
            _ => {}
        }
        facts
    }
}

/// The picture of what a machine shoots, where the game has one.
fn ammunition(people: People) -> Option<Good> {
    match people {
        People::Roman | People::RomanFour => Some(Good::CatapultAmmo),
        People::Egyptian => Some(Good::BallistaAmmo),
        People::Asian => Some(Good::CannonAmmo),
        People::Amazon | People::Viking | People::Mayan | People::Trojan => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a match on a map of Settlers IV can have one.
    #[test]
    fn a_stone_mine_only_where_it_may_stand() {
        for people in People::ALL.iter().copied() {
            let of = |stone_mine| {
                let options = Options { stone_mine, ..Options::default() };
                economy(&Numbers::new(&wusel_s3::mono::base(&options), Default::default()), &options, people)
            };
            assert!(of(false).house("STONEMINE").is_none(), "{people:?}");
            let with = of(true);
            let mine = with.house("STONEMINE").unwrap_or_else(|| panic!("{people:?} has none"));
            assert!(mine.ground == Ground::Mountain && mine.makes_item(&good(Good::Stone)), "{people:?}");
            assert!(!mine.recipes[0].needs[0].any.is_empty(), "{people:?}");
            assert_eq!(with.makers(&good(Good::Stone)).count(), 2, "{people:?}");
        }
    }
}
