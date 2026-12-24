// SPDX-License-Identifier: GPL-3.0-or-later

//! The houses of a tribe of Widelands, also of tribes from add-ons.
//!
//! Its houses run programs: every program that takes, makes or fetches something is a
//! [`Recipe`]. What a ware is for is not written down anywhere either, so its topic is worked
//! out from who uses it ([`homes`]).

use crate::layout;
use crate::model::{Economy, Fact, Ground, House, How, Item, Nature, Need, Recipe, Size, Worker, Yield};
use crate::topics::{self, Topic};
use std::collections::BTreeMap;
use wusel_formats_wl::model::{
    AttributeId, Building, BuildingId, BuildingKind, BuildingSize, Data, Item as WlItem, ProductionSite, ResourceId, Tribe,
    WareId, WorkerId, WorkerKind,
};
use wusel_formats_wl::program::{Bob, FindBy, FindKind, SiteAction, WorkerAction};

/// Programs call each other; none of the original goes deeper than this.
const DEEP: usize = 6;

/// All about the houses of the tribe with this name.
pub fn economy(data: &Data, tribe: &str) -> Option<Economy> {
    let tribe = data.tribes.iter().find(|t| t.name == tribe)?;
    let reader = Reader { data, tribe };
    let built = |id: &BuildingId| !matches!(data.buildings[id.index()].kind, BuildingKind::ConstructionSite | BuildingKind::DismantleSite);
    let houses: Vec<House> = tribe.buildings.iter().map(|b| b.0).filter(built).map(|id| reader.house(id).tidy()).collect();
    let homes = homes(&reader, &houses);
    let chains = layout::chains(&houses, &|item| home(&homes, item));
    Some(Economy { houses, chains })
}

struct Reader<'a> {
    data: &'a Data,
    tribe: &'a Tribe,
}

/// Everything one program does, with the programs it calls.
#[derive(Default)]
struct Work {
    needs: Vec<Need>,
    makes: Vec<Yield>,
    found: Vec<Nature>,
    planted: Vec<Nature>,
    below: bool,
    outside: bool,
    trains: bool,
    time: u32,
    /// How often that is done; 0 is once.
    times: u32,
}

impl Work {
    fn is_something(&self) -> bool {
        self.trains || !(self.needs.is_empty() && self.makes.is_empty() && self.planted.is_empty())
    }
}

/// What a word of the objects on the map means. What nobody can name is a field: wheat, reed,
/// blackroot.
fn nature_of(word: &str) -> Nature {
    let has = |w: &str| word.contains(w);
    if has("tree") {
        Nature::Tree
    } else if has("rocks") {
        Nature::Rocks
    } else if has("bush") || has("berr") {
        Nature::Bush
    } else if has("pond") {
        Nature::Pond
    } else {
        Nature::Field
    }
}

impl Reader<'_> {
    fn ware(&self, id: WareId) -> Item {
        Item::good(self.data.wares[id.index()].object.name.as_str())
    }

    fn worker(&self, id: WorkerId) -> Item {
        Item::unit(self.data.workers[id.index()].object.name.as_str())
    }

    fn item(&self, item: WlItem) -> Item {
        match item {
            WlItem::Ware(w) => self.ware(w),
            WlItem::Worker(w) => self.worker(w),
        }
    }

    fn resource(&self, id: ResourceId) -> Nature {
        let name = self.data.resources[id.index()].name.as_str();
        match name.trim_start_matches("resource_") {
            "fish" => Nature::Fish,
            "water" => Nature::Water,
            "coal" => Nature::Coal,
            "iron" => Nature::IronOre,
            "gold" => Nature::GoldOre,
            _ => Nature::Granite,
        }
    }

    fn attribute(&self, id: AttributeId) -> Nature {
        nature_of(&self.data.attributes[id.index()])
    }

    fn house(&self, id: BuildingId) -> House {
        let b = &self.data.buildings[id.index()];
        let wares = |list: &[(WareId, u32)]| -> Vec<(String, u32)> {
            list.iter().map(|&(w, n)| (self.data.wares[w.index()].object.name.clone(), n)).collect()
        };
        // (a house made of another one costs that one and these)
        let from = b.enhanced_from.map(|f| &self.data.buildings[f.index()]);
        let enhancement = from.and_then(|f| f.enhancement.as_ref()).map(|e| &e.cost[..]);
        let (ground, size) = match b.size {
            Some(BuildingSize::Mine) => (Ground::Mountain, None),
            Some(BuildingSize::Port) => (Ground::Coast, Some(Size::Big)),
            Some(BuildingSize::Big) => (Ground::Land, Some(Size::Big)),
            Some(BuildingSize::Medium) => (Ground::Land, Some(Size::Medium)),
            Some(BuildingSize::Small) | None => (Ground::Land, Some(Size::Small)),
        };
        House {
            name: b.object.name.clone(),
            recipes: match &b.kind {
                BuildingKind::Warehouse(_) => self.newcomers(),
                _ => b.site().map_or(Vec::new(), |site| self.recipes(site)),
            },
            crew: b.site().map_or(Vec::new(), |site| self.crew(site)),
            cost: wares(b.buildcost.as_deref().or(enhancement).unwrap_or(&[])),
            ground,
            size,
            fields: 0,
            facts: self.facts(id, b),
        }
    }

    fn crew(&self, site: &ProductionSite) -> Vec<Worker> {
        let one = |&(id, count): &(WorkerId, u32)| {
            let worker = &self.data.workers[id.index()];
            let cost = worker.buildcost.iter().flatten();
            let tools = cost.filter_map(|(i, _)| if let WlItem::Ware(w) = i { Some(*w) } else { None });
            Worker {
                name: worker.object.name.clone(),
                count,
                tools: tools.map(|w| self.data.wares[w.index()].object.name.clone()).collect(),
            }
        };
        site.working_positions.iter().map(one).collect()
    }

    /// Those who cost nothing come by themselves, wherever goods are kept.
    fn newcomers(&self) -> Vec<Recipe> {
        let all = self.tribe.workers.iter().flatten().map(|w| w.worker);
        let free = all.filter(|w| self.data.workers[w.index()].buildcost.as_ref().is_some_and(Vec::is_empty));
        free.map(|w| Recipe { makes: vec![Yield::of(self.worker(w), 1)], side: true, ..Recipe::default() }).collect()
    }

    /// The programs that `main` calls, and `main` itself if it does something on its own. If it
    /// takes something for what it calls (a miner's meal lasts for two pieces of ore), all is
    /// one piece of work.
    fn recipes(&self, site: &ProductionSite) -> Vec<Recipe> {
        let Some(main) = site.program("main") else {
            // training: whichever soldier is there
            let of = |name: &String| {
                let mut work = Work::default();
                self.run(site, name, &mut work, DEEP);
                work
            };
            return self.sow_and_reap(site.programs.iter().map(|p| of(&p.program.name)).filter(|w| w.trains).collect());
        };
        let mut called: Vec<&str> = Vec::new();
        let mut own = Work::default();
        for action in &main.program.actions {
            match action {
                SiteAction::Call { program, .. } if !called.contains(&program.as_str()) => called.push(program),
                SiteAction::Call { .. } => {}
                action => self.act(site, action, &mut own, DEEP),
            }
        }
        if !own.needs.is_empty() && !called.is_empty() {
            let mut all = Work::default();
            self.run(site, "main", &mut all, DEEP);
            return self.sow_and_reap(vec![all]);
        }
        let mut works = vec![own];
        for name in called {
            let mut work = Work::default();
            self.run(site, name, &mut work, DEEP);
            works.push(work);
        }
        works.retain(Work::is_something);
        self.sow_and_reap(works)
    }

    fn run(&self, site: &ProductionSite, program: &str, work: &mut Work, deep: usize) {
        let actions = site.program(program).into_iter().flat_map(|p| &p.program.actions);
        if deep > 0 {
            actions.for_each(|a| self.act(site, a, work, deep - 1));
        }
    }

    fn act(&self, site: &ProductionSite, action: &SiteAction, work: &mut Work, deep: usize) {
        match action {
            SiteAction::Call { program, .. } => self.run(site, program, work, deep),
            SiteAction::CallWorker { program, .. } => {
                work.outside = true;
                let worker = site.working_positions.first().map(|w| &self.data.workers[w.0.index()]);
                let program = worker.and_then(|w| w.program(program));
                self.walk(program.map_or(&[], |p| &p.actions), worker, work, deep);
            }
            SiteAction::Sleep(ms) => work.time += ms,
            SiteAction::Animate { duration, .. } => work.time += duration,
            SiteAction::Consume(groups) => {
                for g in groups {
                    let any: Vec<(Item, u32)> = g.items.iter().map(|&i| (self.item(i), 1)).collect();
                    match work.needs.iter_mut().find(|n| n.any == any) {
                        Some(n) => n.count += g.amount,
                        None => work.needs.push(Need { any, count: g.amount }),
                    }
                }
            }
            SiteAction::Produce(list) => list.iter().for_each(|&(w, n)| add(&mut work.makes, self.ware(w), n)),
            SiteAction::Recruit(list) => list.iter().for_each(|&(w, n)| add(&mut work.makes, self.worker(w), n)),
            SiteAction::Mine { resource, .. } => match self.resource(*resource) {
                // a well stands on the plain
                Nature::Water => work.found.push(Nature::Water),
                _ => work.below = true,
            },
            SiteAction::Train { .. } => work.trains = true,
            SiteAction::Construct { object, .. } => {
                let hull = &self.data.immovables[object.index()];
                let is_ferry = hull.object.name.contains("ferry");
                let name = if is_ferry { self.worker(self.tribe.ferry) } else { self.ship() };
                add(&mut work.makes, name, 1);
                for &(w, n) in hull.buildcost.iter().flatten() {
                    work.needs.push(Need::of(self.ware(w), n));
                    // (each of them is carried there and built in)
                    work.times += n;
                }
                work.outside = true;
            }
            SiteAction::Return { .. } | SiteAction::CheckSoldier { .. } | SiteAction::PlaySound(_) | SiteAction::Script(_) => {}
        }
    }

    fn ship(&self) -> Item {
        Item::unit(self.data.ships[self.tribe.ship.index()].object.name.as_str())
    }

    /// What somebody does in the land around.
    fn walk(&self, actions: &[WorkerAction], worker: Option<&wusel_formats_wl::model::Worker>, work: &mut Work, deep: usize) {
        for action in actions {
            match action {
                WorkerAction::CreateWare(w) => add(&mut work.makes, self.ware(*w), 1),
                WorkerAction::Mine { resource, .. } => work.found.push(self.resource(*resource)),
                WorkerAction::Breed { resource, .. } => work.planted.push(self.resource(*resource)),
                WorkerAction::FindObject { kind: FindKind::Bob, .. } => work.found.push(Nature::Game),
                WorkerAction::FindObject { by: FindBy::Attribute(a), .. } => work.found.push(self.attribute(*a)),
                WorkerAction::Plant { attributes, .. } => {
                    work.planted.extend(attributes.iter().map(|a| self.attribute(*a)));
                }
                WorkerAction::CreateBob(all) => match all.first() {
                    Some(Bob::Worker(w)) => add(&mut work.makes, self.worker(*w), 1),
                    Some(Bob::Ship(_)) => add(&mut work.makes, self.ship(), 1),
                    // a gamekeeper's
                    Some(Bob::Critter(_)) => work.planted.push(Nature::Game),
                    None => {}
                },
                WorkerAction::Animate { duration, .. } => work.time += duration,
                WorkerAction::RepeatSearch { program, .. } if deep > 0 => {
                    let next = worker.and_then(|w| w.program(program)).map_or(&[][..], |p| &p.actions);
                    self.walk(next, worker, work, deep - 1);
                }
                _ => {}
            }
        }
    }

    /// A house that plants what it takes later needs nobody else for that: its sowing goes
    /// into its harvest.
    fn sow_and_reap(&self, works: Vec<Work>) -> Vec<Recipe> {
        let planted: Vec<Nature> = works.iter().flat_map(|w| w.planted.iter().copied()).collect();
        let found: Vec<Nature> = works.iter().flat_map(|w| w.found.iter().copied()).collect();
        let own = |n: &Nature| planted.contains(n) && found.contains(n);
        let sowing: u32 = works.iter().filter(|w| w.makes.is_empty() && w.planted.iter().any(own)).map(|w| w.time).sum();
        let sown: Vec<Need> = works.iter().filter(|w| w.makes.is_empty() && w.planted.iter().any(own)).flat_map(|w| w.needs.clone()).collect();
        let mut recipes = Vec::new();
        for work in works {
            let reaps = work.found.iter().any(own);
            let sows = work.makes.is_empty() && work.planted.iter().any(own);
            if sows && !reaps {
                continue;
            }
            let mut recipe = Recipe {
                how: match () {
                    _ if work.below => How::Below,
                    _ if reaps => How::Fields,
                    _ if work.outside => How::Outside,
                    _ => How::Inside,
                },
                needs: work.needs,
                makes: work.makes,
                time: work.time * work.times.max(1),
                ..Recipe::default()
            };
            let mut from: Vec<Nature> = work.found.into_iter().filter(|n| !own(n)).collect();
            from.sort();
            from.dedup();
            recipe.needs.extend(from.into_iter().map(|n| Need::one(Item::Nature(n))));
            let mut plants: Vec<Nature> = work.planted.into_iter().filter(|n| !own(n)).collect();
            plants.sort();
            plants.dedup();
            recipe.makes.extend(plants.into_iter().map(|n| Yield::of(Item::Nature(n), 1)));
            if reaps {
                recipe.time += sowing;
                recipe.needs.extend(sown.iter().cloned());
            }
            if work.trains {
                recipe.needs.insert(0, Need::one(self.worker(self.tribe.soldier)));
            }
            recipe.needs.sort_by_key(|n| n.items().all(|i| i.as_good().is_some_and(is_common)));
            recipes.push(recipe);
        }
        recipes
    }

    fn facts(&self, id: BuildingId, b: &Building) -> Vec<Fact> {
        let mut facts = Vec::new();
        let name = |id: BuildingId| self.data.buildings[id.index()].object.name.clone();
        match &b.kind {
            BuildingKind::MilitarySite(m) => facts.push(Fact::Garrison { all: m.max_soldiers, bowmen: 0 }),
            BuildingKind::Warehouse(_) => facts.push(Fact::Stores),
            BuildingKind::Market { .. } => facts.push(Fact::Trades),
            BuildingKind::TrainingSite(..) => facts.push(Fact::Trains),
            _ => {}
        }
        if b.size == Some(BuildingSize::Port) {
            facts.push(Fact::Harbour);
        }
        if b.conquers() > 0 {
            facts.push(Fact::Territory(b.conquers()));
        }
        if self.tribe.scouts_house == id {
            facts.push(Fact::Sight(b.vision()));
        }
        if let Some(&radius) = self.data.reach(id).last().filter(|_| b.site().is_some()) {
            facts.push(Fact::Radius(radius));
        }
        facts.extend(b.enhanced_from.map(|f| Fact::From(name(f))));
        facts.extend(b.enhancement.as_ref().map(|e| Fact::Into(name(e.building))));
        if b.buildcost.is_none() && b.enhanced_from.is_none() {
            facts.push(Fact::NotBuilt);
        }
        facts
    }
}

fn add(makes: &mut Vec<Yield>, item: Item, count: u32) {
    match makes.iter_mut().find(|y| y.item == item) {
        Some(y) => y.count += count,
        None => makes.push(Yield::of(item, count)),
    }
}

/// Needed nearly everywhere, so it says little about a house.
fn is_common(ware: &str) -> bool {
    ware == "water" || is_fuel(ware)
}

fn is_fuel(ware: &str) -> bool {
    ware.contains("coal")
}

fn home(homes: &BTreeMap<String, Topic>, item: &Item) -> Topic {
    match item {
        Item::Good(name) | Item::Unit(name) => homes.get(name).copied().unwrap_or(Topic::Food),
        Item::Nature(n) => topics::of_nature(*n),
        Item::Mana => Topic::Magic,
    }
}

/// The topic of every ware and every worker of a tribe:
///
/// 1. tools: what workers are made of;
/// 2. for soldiers: what they are made of, and what training uses up and is made of metal;
/// 3. what mines bring up, and what is made of that; but coal is no metal;
/// 4. what houses are built of;
/// 5. what is only good for one of these: wool for cloth;
/// 6. everything else ends in somebody's stomach.
fn homes(reader: &Reader, houses: &[House]) -> BTreeMap<String, Topic> {
    let (data, tribe) = (reader.data, reader.tribe);
    let mut homes: BTreeMap<String, Topic> = BTreeMap::new();
    let ware = |i: &WlItem| if let WlItem::Ware(w) = i { Some(data.wares[w.index()].object.name.clone()) } else { None };
    for w in tribe.workers.iter().flatten() {
        let worker = &data.workers[w.worker.index()];
        let topic = if worker.kind == WorkerKind::Soldier { Topic::Soldiers } else { Topic::Tools };
        for name in worker.buildcost.iter().flatten().filter_map(|(i, _)| ware(i)) {
            let old = homes.entry(name).or_insert(topic);
            *old = (*old).max(topic);
        }
        homes.insert(worker.object.name.clone(), match worker.kind {
            WorkerKind::Soldier => Topic::Soldiers,
            WorkerKind::Ferry => Topic::Ships,
            WorkerKind::Carrier => Topic::Trade,
            WorkerKind::Worker => Topic::Homes,
        });
    }
    if let Item::Unit(ship) = reader.ship() {
        homes.insert(ship, Topic::Ships);
    }
    let mined = |r: &&Recipe| r.how == How::Below;
    let recipes = || houses.iter().flat_map(|h| &h.recipes);
    // (even if somebody else works with it, too)
    let soldier = reader.worker(tribe.soldier);
    let arms = recipes().filter(|r| r.makes_item(&soldier)).flat_map(|r| &r.needs).flat_map(Need::items).filter_map(Item::as_good);
    homes.extend(arms.map(|n| (n.to_owned(), Topic::Soldiers)));
    let eaten: Vec<&str> = recipes().filter(mined).flat_map(|r| &r.needs).flat_map(Need::items).filter_map(Item::as_good).collect();
    let costs: Vec<&str> = houses.iter().flat_map(|h| &h.cost).map(|c| c.0.as_str()).collect();
    // what somebody cuts or digs outside is no metal, even if there is a mine for it, too
    let gathered: Vec<&str> =
        recipes().filter(|r| r.how == How::Outside).flat_map(|r| &r.makes).filter_map(|y| y.item.as_good()).collect();
    for name in recipes().filter(mined).flat_map(|r| &r.makes).filter_map(|y| y.item.as_good()) {
        let topic = if costs.contains(&name) && gathered.contains(&name) { Topic::Building } else { Topic::Mines };
        homes.entry(name.to_owned()).or_insert(topic);
    }
    // metals, and what is made of them
    for _ in 0..DEEP {
        for r in recipes() {
            let from = r.needs.iter().flat_map(Need::items).filter_map(Item::as_good).filter(|n| !is_fuel(n));
            let of_metal = from.map(|n| homes.get(n)).any(|t| t == Some(&Topic::Mines));
            for y in r.makes.iter().filter_map(|y| y.item.as_good()).filter(|_| of_metal) {
                if !homes.contains_key(y) && !eaten.contains(&y) {
                    homes.insert(y.to_owned(), Topic::Mines);
                }
            }
        }
    }
    // what soldiers in training use up beside their food: it is made of metal or of nothing else
    // that is eaten
    let training = houses.iter().filter(|h| h.facts.contains(&Fact::Trains)).flat_map(|h| &h.recipes);
    let used: Vec<&str> = training.flat_map(|r| &r.needs).filter(|n| n.any.len() == 1).flat_map(Need::items).filter_map(Item::as_good).collect();
    let made_of_metal = |name: &str| {
        let makers = recipes().filter(|r| r.makes.iter().any(|y| y.item.as_good() == Some(name)));
        makers.flat_map(|r| &r.needs).flat_map(Need::items).filter_map(Item::as_good).any(|n| is_metal(&homes, n))
    };
    let gear: Vec<&str> = used.into_iter().filter(|n| !eaten.contains(n) && made_of_metal(n)).collect();
    homes.extend(gear.into_iter().map(|n| (n.to_owned(), Topic::Soldiers)));
    for name in costs {
        homes.entry(name.to_owned()).or_insert(Topic::Building);
    }
    for name in eaten {
        homes.entry(name.to_owned()).or_insert(Topic::Food);
    }
    // backwards from what is made of them
    for _ in 0..DEEP {
        for w in tribe.wares.iter().flatten() {
            let name = &data.wares[w.ware.index()].object.name;
            if homes.contains_key(name) {
                continue;
            }
            let users = recipes().filter(|r| r.needs.iter().flat_map(Need::items).any(|i| i.as_good() == Some(name)));
            let mut topics: Vec<Option<Topic>> =
                users.flat_map(|r| &r.makes).map(|y| y.item.is_made().then(|| home_of(&homes, &y.item)).flatten()).collect();
            topics.sort();
            topics.dedup();
            if let [Some(one)] = topics[..] {
                homes.insert(name.clone(), one);
            }
        }
    }
    homes
}

fn home_of(homes: &BTreeMap<String, Topic>, item: &Item) -> Option<Topic> {
    match item {
        Item::Good(name) | Item::Unit(name) => homes.get(name).copied(),
        _ => None,
    }
}

fn is_metal(homes: &BTreeMap<String, Topic>, ware: &str) -> bool {
    !is_fuel(ware) && homes.get(ware) == Some(&Topic::Mines)
}
