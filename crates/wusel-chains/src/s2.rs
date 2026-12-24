// SPDX-License-Identifier: GPL-3.0-or-later

//! The houses of Settlers I and II, with the add-ons that are on.

use crate::layout;
use crate::model::{Economy, Fact, Ground, House, How, Item, Nature, Need, Recipe, Size, Worker, Yield};
use crate::topics;
use wusel_s2::data::{BuildingType, Class, FRAME_MS, Good, Job, Nation, Product, Quality, Tool};
use wusel_s2::first;
use wusel_s2::numbers::{Numbers, SHIP};
use wusel_s2::settings::{FirstPace, Options};

/// All about the houses of Settlers II.
pub fn economy(numbers: &Numbers, options: &Options, nation: Nation) -> Economy {
    make(Reader { numbers, options, nation, first: false })
}

/// The same for Settlers I, which has one people.
pub fn first_economy(numbers: &Numbers, options: &Options) -> Economy {
    make(Reader { numbers, options, nation: Nation::Romans, first: true })
}

fn make(reader: Reader) -> Economy {
    let known = |t: &BuildingType| {
        if reader.first { first::BUILDINGS.contains(t) } else { reader.options.has_building(*t) }
    };
    let houses: Vec<House> = BuildingType::ALL.into_iter().filter(known).map(|t| reader.house(t)).collect();
    let chains = layout::chains(&houses, &topics::of_s2);
    Economy { houses, chains }
}

struct Reader<'a> {
    numbers: &'a Numbers,
    options: &'a Options,
    nation: Nation,
    first: bool,
}

fn job(job: Job) -> String {
    format!("{job:?}")
}

impl Reader<'_> {
    fn good_name(&self, good: Good) -> String {
        format!("{:?}", good.for_nation(self.nation))
    }

    fn good(&self, good: Good) -> Item {
        Item::Good(self.good_name(good))
    }

    fn house(&self, typ: BuildingType) -> House {
        let (info, house) = (typ.info(), self.numbers.house(typ));
        let needs = if self.first { first::needs(typ) } else { info.needs };
        let (ground, size) = match needs {
            Quality::Mine => (Ground::Mountain, None),
            Quality::Harbor => (Ground::Coast, Some(Size::Big)),
            Quality::Castle => (Ground::Land, Some(Size::Big)),
            Quality::House => (Ground::Land, Some(Size::Medium)),
            Quality::Hut | Quality::Flag | Quality::Nothing => (Ground::Land, Some(Size::Small)),
        };
        let cost = [(Good::Boards, house.boards), (Good::Stones, house.stones)];
        House {
            name: format!("{typ:?}"),
            recipes: self.recipes(typ),
            crew: self.crew(typ),
            cost: cost.into_iter().filter(|c| c.1 > 0).map(|(g, n)| (self.good_name(g), n.into())).collect(),
            ground,
            size,
            fields: 0,
            facts: self.facts(typ),
        }
    }

    fn crew(&self, typ: BuildingType) -> Vec<Worker> {
        let Some(who) = typ.info().job.filter(|_| typ.class() == Class::Usual) else { return Vec::new() };
        let recruit = if self.first { first::recruit(who) } else { who.info().recruit };
        vec![Worker { name: job(who), count: 1, tools: recruit.tools().map(|t| self.good_name(t)).collect() }]
    }

    fn recipes(&self, typ: BuildingType) -> Vec<Recipe> {
        use BuildingType as B;
        let (info, house) = (typ.info(), self.numbers.house(typ));
        let time = (house.pause + house.time) * FRAME_MS;
        // What matters most first: everybody needs water and coal.
        let mut inputs: Vec<(Good, u8)> = info.goods.iter().copied().zip(house.input).filter(|i| i.1 > 0).collect();
        inputs.sort_by_key(|i| matches!(i.0, Good::Water | Good::Coal));
        let needs = || inputs.iter().map(|&(g, n)| Need::of(self.good(g), n.into())).collect::<Vec<_>>();
        let outside = |from: Nature| match info.product {
            Product::Good(g) => vec![Recipe {
                needs: vec![Need::one(Item::Nature(from))],
                makes: vec![Yield::of(self.good(g), house.output.into())],
                how: How::Outside,
                time,
                ..Recipe::default()
            }],
            _ => Vec::new(),
        };
        match typ {
            B::Headquarters | B::Storehouse | B::HarborBuilding => {
                let [swords, shields, beer] = self.numbers.recruit;
                // (the knights of the first game need no beer)
                let price = [(Good::Sword, swords), (Good::ShieldRomans, shields), (Good::Beer, if self.first { 0 } else { beer })];
                let needs = price.into_iter().filter(|p| p.1 > 0).map(|(g, n)| Need::of(self.good(g), n)).collect();
                let makes = vec![Yield::of(Item::Unit(job(Job::Private)), 1)];
                vec![Recipe { needs, makes, side: typ != B::Headquarters, ..Recipe::default() }]
            }
            B::Barracks | B::Guardhouse | B::Watchtower | B::Fortress => {
                let gear = [(Good::Coins, true), (Good::Armor, !self.first && self.options.leather)];
                let one = |(g, _): (Good, bool)| Recipe { needs: vec![Need::one(self.good(g))], side: true, ..Recipe::default() };
                gear.into_iter().filter(|g| g.1).map(one).collect()
            }
            B::Woodcutter => outside(Nature::Tree),
            B::Quarry => outside(Nature::Rocks),
            B::Hunter => outside(Nature::Game),
            B::Fishery => {
                let mut all = outside(Nature::Fish);
                if !self.first {
                    // (more where there is more fish)
                    all.iter_mut().flat_map(|r| &mut r.makes).for_each(|y| y.chance = self.numbers.fishery_chance.clamp(1, 100) as u8);
                }
                all
            }
            B::Forester => vec![Recipe {
                makes: vec![Yield::of(Item::Nature(Nature::Tree), 1)],
                how: How::Outside,
                time,
                ..Recipe::default()
            }],
            B::Farm | B::Vineyard | B::Charburner => {
                let Product::Good(g) = info.product else { return Vec::new() };
                // one way for the seed, one for the harvest
                vec![Recipe {
                    needs: needs(),
                    makes: vec![Yield::of(self.good(g), house.output.into())],
                    how: How::Fields,
                    time: 2 * time,
                    ..Recipe::default()
                }]
            }
            B::GraniteMine | B::CoalMine | B::IronMine | B::GoldMine => {
                let Product::Good(g) = info.product else { return Vec::new() };
                // (in the first game a miner is hungry before one round of eight)
                let lasts = if self.first && self.options.first_pace == FirstPace::Original { 8 } else { 1 };
                let any = inputs.iter().map(|i| (self.good(i.0), lasts)).collect();
                let count = inputs.first().map_or(0, |i| i.1.into());
                vec![Recipe {
                    needs: if count > 0 { vec![Need { any, count }] } else { Vec::new() },
                    makes: vec![Yield::of(self.good(g), house.output.into())],
                    how: How::Below,
                    time,
                    ..Recipe::default()
                }]
            }
            B::Armory => {
                let both = [Good::Sword, Good::ShieldRomans].map(|g| Yield::of(self.good(g), house.output.into())).to_vec();
                // one set of material may do for both
                let cheap = self.first || self.options.half_cost_weapons;
                vec![Recipe { needs: needs(), makes: both, choice: !cheap, time: if cheap { 2 * time } else { time }, ..Recipe::default() }]
            }
            B::Metalworks => {
                let has = |t: &Tool| !self.first || first::TRANSPORT_ORDER.contains(&t.good());
                let makes = Tool::ALL.into_iter().filter(has).map(|t| Yield::of(self.good(t.good()), house.output.into()));
                vec![Recipe { needs: needs(), makes: makes.collect(), choice: true, time, ..Recipe::default() }]
            }
            B::Shipyard => {
                let boat = Recipe { needs: needs(), makes: vec![Yield::of(self.good(Good::Boat), house.output.into())], time, ..Recipe::default() };
                let steps = u32::from(self.numbers.ship_steps);
                let ship = Recipe {
                    needs: inputs.iter().map(|&(g, n)| Need::of(self.good(g), u32::from(n) * steps)).collect(),
                    makes: vec![Yield::of(Item::unit(SHIP), 1)],
                    how: How::Outside,
                    time: steps * (house.pause + self.numbers.ship_work) * FRAME_MS,
                    ..Recipe::default()
                };
                if self.first { vec![boat] } else { vec![boat, ship] }
            }
            // stones for its shots
            B::Catapult => vec![Recipe { needs: needs(), time, ..Recipe::default() }],
            B::LookoutTower | B::Unused => Vec::new(),
            B::Slaughterhouse
            | B::Brewery
            | B::IronSmelter
            | B::PigFarm
            | B::Mill
            | B::Bakery
            | B::Sawmill
            | B::Mint
            | B::Well
            | B::DonkeyBreeder
            | B::Winery
            | B::Temple
            | B::Skinner
            | B::Tannery
            | B::LeatherWorks => {
                let made = match info.product {
                    Product::Good(g) => Some((self.good(g), house.output)),
                    Product::Job(j) => Some((Item::Unit(job(j)), 1)),
                    Product::Nothing | Product::Work => None,
                };
                let makes = made.map(|(item, n)| Yield::of(item, n.into())).into_iter().collect();
                let mut needs = needs();
                if typ == B::Well {
                    needs.push(Need::one(Item::Nature(Nature::Water)));
                }
                vec![Recipe { needs, makes, time, ..Recipe::default() }]
            }
        }
    }

    fn facts(&self, typ: BuildingType) -> Vec<Fact> {
        use BuildingType as B;
        let house = self.numbers.house(typ);
        let mut facts = Vec::new();
        let radius = match typ {
            B::Forester => self.options.forester_radius.into(),
            B::Woodcutter => self.options.woodcutter_radius.into(),
            B::Quarry => self.options.stonemason_radius.into(),
            B::Catapult => self.numbers.catapult_range,
            _ => house.radius,
        };
        if radius > 0 {
            facts.push(Fact::Radius(radius));
        }
        if typ.is_warehouse() {
            facts.push(Fact::Stores);
        }
        match typ {
            B::Headquarters => facts.push(Fact::NotBuilt),
            B::HarborBuilding => facts.push(Fact::Harbour),
            B::Catapult => facts.push(Fact::Shoots),
            B::LookoutTower => facts.push(Fact::Sight(self.numbers.lookout_sight)),
            _ => {}
        }
        if house.troops > 0 {
            facts.push(Fact::Garrison { all: house.troops, bowmen: 0 });
            facts.push(Fact::Trains);
        }
        if house.territory > 0 {
            facts.push(Fact::Territory(house.territory));
        }
        facts
    }
}
