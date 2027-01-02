// SPDX-License-Identifier: GPL-3.0-or-later

//! The houses of Settlers IV, those of the tribes the engine adds, and those of the Dark Tribe
//! as people play it.

use crate::layout;
use crate::model::{Economy, Fact, Ground, House, How, Item, Nature, Need, Recipe, Worker, Yield};
use crate::topics;
use wusel_formats::gamedata::{BuildingInfo, JobNode};
use wusel_formats::{defines, own};
use wusel_game::dark::{self, play, set};
use wusel_game::game::BEAT;
use wusel_game::ids::{building, good, house, plant, settler, task};
use wusel_game::military::{DARK_TRIBE, PRIEST, bt};
use wusel_game::nature::Search;
use wusel_game::rules::Rules;
use wusel_game::vehicle::vt;
use wusel_game::{animals, barracks, production, workshop};

/// Ticks of a round of rest.
const REST: u32 = 14;
/// Fields to the next piece for somebody who works outside and could not have it better.
const NEAR: u32 = 5;
/// Building types end before this one.
const TYPES: u16 = 87;

fn word(table: &'static [(i32, &'static str)], own: &'static [(i32, &'static str)], id: i32) -> String {
    own::name(table, own, id).unwrap_or("").to_owned()
}

fn building_name(id: u16) -> String {
    word(defines::BUILDING_TYPES, own::BUILDING_TYPES, id.into())
}

fn good_name(id: i32) -> String {
    word(defines::GOODS, own::GOODS, id)
}

fn good_item(id: impl Into<i32>) -> Item {
    Item::Good(good_name(id.into()))
}

fn settler_name(id: u16) -> String {
    match id {
        dark::MANAKOPTER => "SETTLER_MANACOPTERMASTER".to_owned(),
        _ => word(defines::SETTLER_TYPES, own::SETTLER_TYPES, id.into()),
    }
}

fn settler_item(id: u16) -> Item {
    Item::Unit(settler_name(id))
}

fn vehicle_item(id: u8) -> Item {
    Item::Unit(word(defines::VEHICLE_TYPES, &[], id.into()))
}

/// All about the houses of a tribe. `full`: the Dark Tribe is one of its own, with a temple and a fortress. `None`: the files
/// have none for it.
pub fn economy(rules: &Rules, tribe: u8, full: bool) -> Option<Economy> {
    let table = rules.data.buildings.get(usize::from(tribe)).filter(|t| !t.is_empty())?;
    let houses: Vec<House> = if tribe == DARK_TRIBE && full {
        full_house_list(rules)
    } else if tribe == DARK_TRIBE {
        set::HOUSES.iter().map(|h| dark_house(h).tidy()).collect()
    } else {
        // (ports and shipyards have a type for every direction to the sea)
        let own = (1..TYPES).filter(|&t| building::canonical(t) == t);
        own.filter_map(|t| table.get(&t.into()).map(|info| Reader { rules, tribe, btype: t, info }.house().tidy())).collect()
    };
    let chains = layout::chains(&houses, &topics::of_s4);
    Some(Economy { houses, chains })
}

/// So many pieces a house makes in ten minutes (in one, with a digit more) if nothing is ever missing, there is always
/// room, and whoever works outside finds what he wants near his door: what 100 % means for it. Reckoned from the rules in
/// force. For a small temple it is mana, for a forester trees, for barracks soldiers. `None`: it makes nothing that could be
/// counted so; for workshops see [`vehicle_at_best`].
pub fn at_best(rules: &Rules, tribe: u8, btype: u16) -> Option<u32> {
    let info = rules.data.buildings.get(usize::from(tribe))?.get(&btype.into())?;
    let house = Reader { rules, tribe, btype, info };
    let n = &rules.numbers;
    let round = || production::round_ticks(rules, tribe, btype);
    let (own, person) = house.lists();
    let outdoor = person.get(1).or(own.first());
    let way = 2 * NEAR * u32::from(n.step_ticks(info.inhabitant.max(0) as u16, false));
    let trip = |list| house.ticks_of(list) + house.rest() + way;
    let (ticks, pieces) = match info.house_kind {
        house::WORKUP | house::PRODUCTION | house::MINE => (round()?, house.output()),
        house::SMALLTEMPLE => (round()?, rules.config.int("MAGIC", "ManaPerDonation", 1).clamp(1, 99) as u32),
        // (one more is there only now and then when they were fed, and once the pen is full a donkey leaves and the next one
        // takes its place)
        house::ANIMALRANCH if btype == building::DONKEYRANCH => (round()? * 200 / (n.donkey_chance.clamp(0, 100) as u32).max(1), 1),
        // (a sheep or a pig after 77 of 100 feedings, and a moment until it is outside)
        house::ANIMALRANCH => (round()? * 100 / 77 + 31, house.output()),
        house::GATHER => {
            let miss = if btype == building::FISHERHUT { n.fisher_miss.clamp(0, 99) as u32 } else { 0 };
            (trip(outdoor) * 100 / (100 - miss), house.output())
        }
        house::FARM => (trip(outdoor) + trip(person.get(2)), house.output()),
        house::SIMPLE if house.plants_trees() => (trip(outdoor), 1),
        // (one look whether somebody can go, and most of the time a tick more)
        _ if btype == bt::BARRACKS => (n.barracks_ticks.max(0) as u32 + 1, 1),
        _ => return None,
    };
    in_ten_minutes(ticks, pieces)
}

/// The same for a workshop that builds only vehicles of this kind.
pub fn vehicle_at_best(rules: &Rules, tribe: u8, btype: u16, vehicle: u8) -> Option<u32> {
    let info = rules.data.buildings.get(usize::from(tribe))?.get(&btype.into())?;
    let needs = rules.data.vehicles.get(usize::from(tribe))?.get(&vehicle.into())?;
    let rest = Reader { rules, tribe, btype, info }.rest();
    let mut ticks = 0;
    // (it is built piece by piece, and there is a list for the boards and one for the iron)
    for (pieces, list) in [needs.boards, needs.iron].into_iter().zip(&info.anim_lists).filter(|(n, _)| *n > 0) {
        ticks += pieces as u32 * (wusel_game::job::list_ticks(rules, tribe, *list, info.door)? + rest + 2);
    }
    in_ten_minutes(ticks, 1)
}

fn in_ten_minutes(ticks: u32, pieces: u32) -> Option<u32> {
    (ticks > 0).then(|| (BEAT.minutes(10) * pieces + ticks / 2) / ticks)
}

struct Reader<'a> {
    rules: &'a Rules,
    tribe: u8,
    btype: u16,
    info: &'a BuildingInfo,
}

impl Reader<'_> {
    fn house(&self) -> House {
        let info = self.info;
        let costs = [(good::BOARD, info.boards), (good::STONE, info.stone), (good::GOLDBAR, info.gold)];
        House {
            name: building_name(self.btype),
            recipes: self.recipes(),
            crew: self.crew(),
            cost: costs.into_iter().filter(|c| c.1 > 0).map(|(g, n)| (good_name(g.into()), n as u32)).collect(),
            ground: if info.house_kind == house::MINE {
                Ground::Mountain
            } else if matches!(self.btype, building::PORTA | building::SHIPYARDA) {
                Ground::Coast
            } else {
                Ground::Land
            },
            size: None,
            fields: info.footprint.cells(info.hotspot).count() as u32,
            facts: self.facts(),
        }
    }

    /// The goods of the piles, what matters most first: everybody needs water and coal.
    fn piles(&self, kind: i32) -> Vec<i32> {
        let mut goods: Vec<i32> = self.info.piles.iter().filter(|p| p.kind == kind).map(|p| p.good).collect();
        goods.retain(|g| *g > 0);
        goods.sort_by_key(|g| *g == i32::from(good::WATER) || *g == i32::from(good::COAL));
        goods
    }

    fn output(&self) -> u32 {
        self.rules.numbers.output(self.btype).into()
    }

    /// The lists of the building, then those of the person in it.
    fn lists(&self) -> (&[i32], &[i32]) {
        let person = self.rules.data.settlers[usize::from(self.tribe)].get(&self.info.inhabitant);
        (&self.info.anim_lists, person.map_or(&[], |s| &s.anim_lists))
    }

    /// Milliseconds of a list of jobs, without the ways to other places.
    fn work(&self, list: Option<&i32>) -> u32 {
        BEAT.ms(self.ticks_of(list)) as u32
    }

    fn ticks_of(&self, list: Option<&i32>) -> u32 {
        let jobs = self.rules.data.jobs.get(usize::from(self.tribe));
        let nodes = list.and_then(|l| jobs?.get(l)).map_or(&[][..], |l| &l[..]);
        nodes.iter().map(|n| self.ticks(n)).sum()
    }

    fn ticks(&self, node: &JobNode) -> u32 {
        let frames = self.rules.frames(self.tribe, node.job_part, node.dir).max(1);
        let wanted = if node.duration > 0 { node.duration as u32 } else { frames };
        match node.task {
            task::WAIT | task::WAIT_VIRTUAL => wanted,
            task::GET_GOOD | task::GET_GOOD_VIRTUAL | task::PUT_GOOD | task::PUT_GOOD_VIRTUAL => frames.max(2) - 1,
            task::WORK
            | task::WORK_VIRTUAL
            | task::PRODUCE_VIRTUAL
            | task::RESOURCE_GATHERING
            | task::RESOURCE_GATHERING_VIRTUAL
            | task::PLANT
            | task::WORK_ON_ENTITY
            | task::WORK_ON_ENTITY_VIRTUAL => (wanted.div_ceil(frames) * frames).max(2) - 1,
            _ => 0,
        }
    }

    /// Milliseconds from one piece of work to the next where nobody leaves the house, as a match takes
    /// them.
    fn round(&self) -> u32 {
        BEAT.ms(production::round_ticks(self.rules, self.tribe, self.btype).unwrap_or(0)) as u32
    }

    /// The rest between two pieces of work, in milliseconds.
    fn pause(&self) -> u32 {
        BEAT.ms(self.rest()) as u32
    }

    /// The same in ticks.
    fn rest(&self) -> u32 {
        // see `wusel_game::numbers`: two rounds more than the file says
        (self.info.production_delay.max(0) as u32 + 2) * REST
    }

    fn recipes(&self) -> Vec<Recipe> {
        let info = self.info;
        let (own, person) = self.lists();
        let outdoor = person.get(1).or(own.first());
        let inputs = || -> Vec<Need> { self.piles(1).into_iter().map(|g| Need::one(good_item(g))).collect() };
        let outputs = || -> Vec<Yield> { self.piles(0).into_iter().map(|g| Yield::of(good_item(g), self.output())).collect() };
        let one = |recipe: Recipe| vec![recipe];
        match info.house_kind {
            house::WORKUP if self.btype == building::CHARCOALMAKER && own.len() >= 2 => {
                // "fetch a log" several times, then "burn", which takes the last one
                let logs = self.rules.numbers.charcoal_input.max(1) as u32;
                let needs = self.piles(1).into_iter().map(|g| Need::of(good_item(g), logs)).collect();
                one(Recipe { needs, makes: outputs(), time: self.round(), ..Recipe::default() })
            }
            house::WORKUP => one(Recipe { needs: inputs(), makes: outputs(), time: self.round(), ..Recipe::default() }),
            house::PRODUCTION => one(Recipe {
                needs: inputs(),
                makes: outputs(),
                choice: true,
                time: self.round(),
                ..Recipe::default()
            }),
            house::ANIMALRANCH => {
                let makes = if self.btype == building::DONKEYRANCH {
                    let chance = self.rules.numbers.donkey_chance.clamp(1, 100) as u8;
                    vec![Yield { item: settler_item(settler::DONKEY), count: 1, chance }]
                } else {
                    outputs()
                };
                one(Recipe { needs: inputs(), makes, time: self.round(), ..Recipe::default() })
            }
            house::GATHER => {
                let searches = self.rules.data.settlers[usize::from(self.tribe)].get(&info.inhabitant).map(|s| &s.searches);
                let search = searches.and_then(|s| s.iter().copied().find(|&x| x > 0)).unwrap_or(info.search_type);
                let nature = match Search::from_id(search) {
                    _ if search == animals::SEARCH_VENISON => Some(Nature::Game),
                    Search::Fish => Some(Nature::Fish),
                    Search::Tree => Some(Nature::Tree),
                    Search::Stone => Some(Nature::Rocks),
                    Search::Water => Some(Nature::Water),
                    _ => None,
                };
                let mut makes = outputs();
                if nature == Some(Nature::Fish) {
                    makes.iter_mut().for_each(|y| y.chance = 100 - self.rules.numbers.fisher_miss.clamp(0, 99) as u8);
                }
                let needs = nature.map(|n| Need::one(Item::Nature(n))).into_iter().collect();
                one(Recipe { needs, makes, how: How::Outside, time: self.work(outdoor) + self.pause(), ..Recipe::default() })
            }
            house::FARM => {
                // he sows on one way and reaps on another
                let time = self.work(outdoor) + self.work(person.get(2)) + 2 * self.pause();
                one(Recipe { makes: outputs(), how: How::Fields, time, ..Recipe::default() })
            }
            house::SIMPLE if self.plants_trees() => one(Recipe {
                makes: vec![Yield::of(Item::Nature(Nature::Tree), 1)],
                how: How::Outside,
                time: self.work(outdoor) + self.pause(),
                ..Recipe::default()
            }),
            house::MINE => {
                let Some((_, foods)) = production::mine_kind(self.btype) else { return Vec::new() };
                let n = &self.rules.numbers;
                let lasts = |k: usize| if k == 0 { n.meal_favourite } else { n.meal_other }.max(1) as u32;
                let any = foods.iter().enumerate().map(|(k, &g)| (good_item(g), lasts(k))).collect();
                one(Recipe {
                    needs: vec![Need { any, count: 1 }],
                    makes: outputs(),
                    how: How::Below,
                    time: self.round(),
                    ..Recipe::default()
                })
            }
            house::SMALLTEMPLE => {
                let mana = self.rules.config.int("MAGIC", "ManaPerDonation", 1).max(0) as u32;
                one(Recipe {
                    needs: inputs(),
                    makes: vec![Yield::of(Item::Mana, mana)],
                    time: self.round(),
                    ..Recipe::default()
                })
            }
            house::BIGTEMPLE => {
                let mana = self.rules.config.int("MAGIC", "ManaPerBigTemple", 8).max(0) as u32;
                let priests = self.rules.numbers.priests.max(0) as u32;
                let all = [Yield::of(settler_item(PRIEST), priests), Yield::of(Item::Mana, mana)];
                one(Recipe { makes: all.into_iter().filter(|y| y.count > 0).collect(), ..Recipe::default() })
            }
            house::RESIDENCE => one(Recipe {
                makes: vec![Yield::of(settler_item(settler::CARRIER), info.dummy.max(0) as u32)],
                ..Recipe::default()
            }),
            house::WORKSHOP => self.vehicles(),
            _ if self.btype == bt::BARRACKS => self.soldiers(),
            _ => Vec::new(),
        }
    }

    fn plants_trees(&self) -> bool {
        let person = self.rules.data.settlers[usize::from(self.tribe)].get(&self.info.inhabitant);
        person.is_some_and(|s| s.plant == plant::TREE)
    }

    fn soldiers(&self) -> Vec<Recipe> {
        let needs = (0..10).filter_map(|slot| barracks::recruit_need(self.tribe, slot));
        let recipe = |n: barracks::RecruitNeed| {
            let price = self.rules.numbers.recruit(n.stype);
            let goods = [(n.weapon, price.weapon), (good::ARMOR, price.armor), (good::GOLDBAR, price.gold)];
            Recipe {
                needs: goods.into_iter().filter(|g| g.1 > 0).map(|(g, n)| Need::of(good_item(g), n as u32)).collect(),
                makes: vec![Yield::of(settler_item(n.stype), 1)],
                ..Recipe::default()
            }
        };
        needs.map(recipe).collect()
    }

    fn vehicles(&self) -> Vec<Recipe> {
        let mut recipes = Vec::new();
        for &v in workshop::products(self.btype) {
            let table = self.rules.data.vehicles.get(usize::from(self.tribe));
            let Some(info) = table.and_then(|t| t.get(&v.into())) else { continue };
            let goods = [(good::BOARD, info.boards), (good::IRONBAR, info.iron)];
            recipes.push(Recipe {
                needs: goods.into_iter().filter(|g| g.1 > 0).map(|(g, n)| Need::of(good_item(g), n as u32)).collect(),
                makes: vec![Yield::of(vehicle_item(v), 1)],
                ..Recipe::default()
            });
        }
        // warships load what they shoot at the yard
        if workshop::is_shipyard(self.btype) {
            if let Some(ammo) = wusel_game::game::Game::ammo_good(self.tribe) {
                recipes.push(Recipe {
                    needs: vec![Need::one(good_item(ammo))],
                    makes: vec![Yield::of(vehicle_item(vt::WARSHIP), 1)],
                    how: How::Supplies,
                    ..Recipe::default()
                });
            }
        }
        recipes
    }

    fn crew(&self) -> Vec<Worker> {
        let id = self.info.inhabitant;
        // (the file has carriers in houses where nobody works)
        let works = production::has_worker_role(self.info.house_kind) || self.btype == bt::LOOKOUT;
        if id <= 0 || !works {
            return Vec::new();
        }
        let person = self.rules.data.settlers[usize::from(self.tribe)].get(&id);
        let tool = person.map_or(0, |s| s.tool);
        let tools = if tool > 0 { vec![good_name(tool)] } else { Vec::new() };
        vec![Worker { name: settler_name(id as u16), count: 1, tools }]
    }

    fn facts(&self) -> Vec<Fact> {
        let info = self.info;
        let mut facts = Vec::new();
        let radius = info.working_area_radius.max(0) as u32;
        if matches!(info.house_kind, house::GATHER | house::FARM | house::SIMPLE) && radius > 0 {
            facts.push(Fact::Radius(radius));
        }
        match info.house_kind {
            house::SIMPLE if !self.plants_trees() => facts.push(Fact::Heals),
            house::RESIDENCE => facts.push(Fact::Beds(info.dummy.max(0) as u32)),
            house::STORAGE => facts.push(Fact::Stores),
            house::TRADE if self.btype == building::PORTA => facts.push(Fact::Harbour),
            house::TRADE => facts.push(Fact::Trades),
            _ => {}
        }
        if bt::is_tower(self.btype) {
            facts.push(garrison(info.soldiers.iter().map(|s| s.top)));
            facts.push(Fact::Territory(self.rules.numbers.territory_reach(self.btype).max(0) as u32));
        }
        if self.btype == bt::LOOKOUT {
            facts.push(Fact::Sight(self.rules.numbers.lookout_sight.max(0) as u32));
        }
        if building_name(self.btype).starts_with("BUILDING_EYECATCHER") {
            facts.push(Fact::Ornament);
            // see `Game::offence`: 256 are 100 %, and ornaments count three times (above 50 % less)
            let material = info.stone + info.boards + 2 * info.gold;
            let divisor = self.rules.config.int("LOGIC", "FightingStrengthDivisor", 1000);
            facts.push(Fact::Strength((3 * material * 1000 / divisor.max(1)).max(0) as u32));
        }
        facts
    }
}

fn garrison(tops: impl Iterator<Item = bool>) -> Fact {
    let (all, bowmen) = tops.fold((0, 0), |(all, top), above| (all + 1, top + u32::from(above)));
    Fact::Garrison { all, bowmen }
}

/// The houses of the Dark Tribe with a temple: farms and halls are built, both seats make all five kinds of people.
fn full_house_list(rules: &Rules) -> Vec<House> {
    let n = &rules.numbers.dark;
    let mana = |n: i32| Need::of(Item::Mana, n.max(0) as u32);
    let house = |id: u16, price: i32| House { name: building_name(id), facts: vec![Fact::PriceInMana(price.max(0) as u32)], ..House::default() };
    let of = |id: u16, needs: Vec<Need>, ticks: u32| {
        Recipe { needs, makes: vec![Yield::of(settler_item(id), 1)], time: BEAT.ms(ticks) as u32, ..Recipe::default() }
    };
    let farm = House {
        recipes: vec![Recipe {
            makes: vec![Yield::of(Item::Mana, n.farm_minute.max(0) as u32)],
            how: How::Fields,
            time: 60_000,
            ..Recipe::default()
        }],
        crew: vec![Worker { name: settler_name(dark::SLAVE), count: play::FARM_SLAVES as u32, tools: Vec::new() }],
        ..house(dark::bt::MUSHROOM_FARM, n.farm)
    };
    let hall = House { recipes: vec![of(dark::MANAKOPTER, vec![mana(n.kopter)], 0)], ..house(dark::bt::KOPTER_HALL, n.hall) };
    let seat = |mut h: House| {
        let units = dark::full::UNITS.iter().enumerate();
        h.recipes = units.map(|(slot, &unit)| of(unit, vec![mana(n.mana[slot])], n.time[slot].max(0) as u32)).collect();
        h.facts.push(Fact::Shoots);
        h
    };
    let fortress = seat(house(dark::bt::FORTRESS, n.fortress));
    let mut temple = seat(house(dark::bt::DARK_TEMPLE, 0));
    temple.facts[0] = Fact::NotBuilt;
    [farm, hall, fortress, temple].map(House::tidy).into()
}

/// The same as it was in the matches from before. The tribe pays with mana, which its farms bring in.
fn dark_house(h: &set::House) -> House {
    let mana = |n: u32| Need::of(Item::Mana, n);
    let made = |id: u16| Yield::of(settler_item(id), 1);
    let mut recipes = Vec::new();
    let mut facts = vec![Fact::PriceInMana(h.mana)];
    let mut crew = Vec::new();
    match h.id {
        set::FARM => {
            recipes.push(Recipe { makes: vec![Yield::of(Item::Mana, play::SPHERE_MANA)], how: How::Fields, ..Recipe::default() });
            crew.push(Worker { name: settler_name(dark::MUSHROOM_FARMER), count: 1, tools: Vec::new() });
            crew.push(Worker { name: settler_name(dark::SLAVE), count: play::FARM_SLAVES as u32, tools: Vec::new() });
        }
        set::CAMP => {
            let slaves = play::CAMP_SLAVES.max(0) as u32;
            recipes.push(Recipe { makes: vec![Yield::of(settler_item(dark::SLAVE), slaves)], ..Recipe::default() });
            facts.push(Fact::Beds(slaves));
        }
        set::HALL => {
            recipes.push(Recipe { needs: vec![mana(play::KOPTER_MANA)], makes: vec![made(dark::MANAKOPTER)], ..Recipe::default() });
        }
        _ => {}
    }
    for unit in [dark::SWORDSMAN, dark::BOWMAN, dark::SHAMAN, dark::DARK_GARDENER] {
        if let Some((price, ticks)) = play::unit_price(unit).filter(|_| play::made_in(unit, h.id)) {
            recipes.push(Recipe {
                needs: vec![mana(price)],
                makes: vec![made(unit)],
                time: BEAT.ms(ticks) as u32,
                ..Recipe::default()
            });
        }
    }
    if !h.garrison.is_empty() {
        facts.push(garrison(h.garrison.iter().map(|g| g.3)));
        facts.push(Fact::Territory(h.spreads as u32));
    }
    if matches!(h.id, set::FORTRESS | set::TEMPLE) {
        facts.push(Fact::Shoots);
    }
    House { name: building_name(h.id), recipes, crew, facts, ..House::default() }
}
