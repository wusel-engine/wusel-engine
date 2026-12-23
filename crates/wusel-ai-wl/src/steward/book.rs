// SPDX-License-Identifier: GPL-3.0-or-later

//! What a tribe's data files say about its buildings: what each of them makes of
//! what, what it gathers, plants and digs for. No tribe and no building is
//! known by name here, so tribes from add-ons can be played as well.

use std::collections::{BTreeMap, BTreeSet};
use wusel_formats_wl::model::{AttributeId, BuildingId, BuildingKind, Data, ImmovableId, Item, ProductionSite, ResourceId, WareId, WorkerId, Wares};
use wusel_formats_wl::program::{Become, FindBy, FindKind, ImmovableAction, SiteAction, WorkerAction};

/// One way to make something: a program of a site.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recipe {
    pub makes: Vec<WareId>,
    pub recruits: Vec<WorkerId>,
    /// One ware of each of these lists.
    pub uses: Vec<Vec<WareId>>,
    /// How many of each: of what it makes, and of what it uses.
    pub many: Vec<u32>,
    pub few: Vec<u32>,
    /// How long it takes, about.
    pub seconds: u32,
}

/// Something that a building's worker looks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Sought {
    /// Trees, rocks, ripe fields.
    Thing(AttributeId),
    /// Game.
    Animal(AttributeId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Maker,
    Mine,
    Military,
    Training,
    Warehouse,
    /// Looks around only.
    Scout,
    /// To trade with others.
    Market,
}

/// A building the tribe can have.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: BuildingId,
    pub role: Role,
    pub cost: Wares,
    /// Only made of this one.
    pub from: Option<BuildingId>,
    pub into: Option<BuildingId>,
    pub recipes: Vec<Recipe>,
    pub seeks: Vec<(Sought, u32)>,
    /// Under the ground, with the radius.
    pub digs: Vec<(ResourceId, u32)>,
    /// Out of the water or the open land, by its worker.
    pub catches: Vec<(ResourceId, u32)>,
    /// Puts fish into the water, or water into the ground.
    pub breeds: Vec<(ResourceId, u32)>,
    /// How far it plants, and what comes of it in the end.
    pub plants: Option<(u32, BTreeSet<AttributeId>)>,
    pub workers: Vec<(WorkerId, u32)>,
}

impl Entry {
    /// What goes out and in, in thousandths a minute, when only the recipes
    /// are worked at that somebody has use for.
    pub fn flow(&self, wanted: impl Fn(&Recipe) -> bool, mut out: impl FnMut(WareId, u32), mut into: impl FnMut(&[WareId], u32)) {
        /// Seconds that it takes to find out that nobody needs something.
        const SKIP: u32 = 10;
        let on: Vec<bool> = self.recipes.iter().map(wanted).collect();
        let round: u32 = self.recipes.iter().zip(&on).map(|(r, on)| if *on { r.seconds } else { SKIP }).sum();
        for (r, _) in self.recipes.iter().zip(&on).filter(|r| *r.1) {
            r.makes.iter().zip(&r.many).for_each(|(w, n)| out(*w, n * 60_000 / round.max(1)));
            r.uses.iter().zip(&r.few).for_each(|(w, n)| into(w, n * 60_000 / round.max(1)));
        }
    }

    pub fn makes(&self, ware: WareId) -> bool {
        self.recipes.iter().any(|r| r.makes.contains(&ware))
    }

    /// It harvests what it sowed.
    pub fn farms(&self) -> bool {
        self.plants.as_ref().is_some_and(|(_, grows)| self.seeks.iter().any(|(s, _)| matches!(s, Sought::Thing(a) if grows.contains(a))))
    }

    /// Only helps others.
    pub fn helps(&self) -> bool {
        self.role == Role::Maker && self.recipes.iter().all(|r| r.makes.is_empty() && r.recruits.is_empty()) && (self.plants.is_some() || !self.breeds.is_empty())
    }

    /// What it plants is what the other one looks for.
    pub fn supports(&self, other: &Entry) -> bool {
        let grows = self.plants.as_ref().is_some_and(|(_, grows)| other.seeks.iter().any(|(s, _)| matches!(s, Sought::Thing(a) if grows.contains(a))));
        self.id != other.id && (grows || self.breeds.iter().any(|b| other.catches.iter().any(|c| c.0 == b.0)))
    }
}

pub struct Book {
    pub all: Vec<Entry>,
    by_id: BTreeMap<BuildingId, usize>,
    /// By immovable: everything it is or can become has these.
    becomes: Vec<BTreeSet<AttributeId>>,
    /// Signs of geologists: what they found, and whether there is much of it.
    pub signs: BTreeMap<ImmovableId, Option<(ResourceId, u32)>>,
}

impl Book {
    pub fn new(data: &Data, tribe: usize) -> Book {
        let becomes = growth(data);
        let t = &data.tribes[tribe];
        let ids = t.buildings.iter().map(|b| b.0);
        let all: Vec<Entry> = ids.filter_map(|id| entry(data, id, &becomes)).collect();
        let by_id = all.iter().enumerate().map(|(n, e)| (e.id, n)).collect();
        let mut signs = BTreeMap::new();
        for (resource, list) in &t.resource_indicators {
            for (n, (_, thing)) in list.iter().enumerate() {
                signs.insert(*thing, resource.map(|r| (r, n as u32 + 1)));
            }
        }
        Book { all, by_id, becomes, signs }
    }

    pub fn get(&self, id: BuildingId) -> Option<&Entry> {
        self.by_id.get(&id).map(|n| &self.all[*n])
    }

    /// Is it one, or will it be one: 2 and 1, else 0.
    pub fn is(&self, data: &Data, thing: ImmovableId, wanted: AttributeId) -> u32 {
        if data.immovables[thing.index()].object.attributes.binary_search(&wanted).is_ok() {
            2
        } else {
            self.becomes[thing.index()].contains(&wanted).into()
        }
    }

    pub fn makers(&self, ware: WareId) -> impl Iterator<Item = &Entry> {
        self.all.iter().filter(move |e| e.makes(ware))
    }

    /// Those who plant or breed for this one.
    pub fn helpers<'a>(&'a self, of: &'a Entry) -> impl Iterator<Item = &'a Entry> {
        self.all.iter().filter(move |e| e.supports(of))
    }
}

/// The attributes of everything that an immovable can become.
fn growth(data: &Data) -> Vec<BTreeSet<AttributeId>> {
    let next = |i: &wusel_formats_wl::model::Immovable| -> Vec<usize> {
        let actions = i.programs.iter().flat_map(|p| &p.actions);
        let into = actions.filter_map(|a| match a {
            ImmovableAction::Transform { into: Become::Immovable(i), .. } | ImmovableAction::Grow(i) => Some(i.index()),
            _ => None,
        });
        into.collect()
    };
    let steps: Vec<Vec<usize>> = data.immovables.iter().map(next).collect();
    let of = |first: usize| {
        let (mut seen, mut todo) = (BTreeSet::from([first]), vec![first]);
        while let Some(n) = todo.pop() {
            todo.extend(steps[n].iter().filter(|m| seen.insert(**m)));
        }
        seen.into_iter().flat_map(|n| data.immovables[n].object.attributes.iter().copied()).collect()
    };
    (0..data.immovables.len()).map(of).collect()
}

fn entry(data: &Data, id: BuildingId, becomes: &[BTreeSet<AttributeId>]) -> Option<Entry> {
    let b = &data.buildings[id.index()];
    // (ships, ferries and what only stands on something special come later)
    if b.needs_seafaring || b.needs_waterways || b.built_over.is_some() || (b.buildcost.is_none() && b.enhanced_from.is_none()) {
        return None;
    }
    let cost = match &b.buildcost {
        Some(cost) => cost.clone(),
        None => data.buildings[b.enhanced_from?.index()].enhancement.as_ref().map(|e| e.cost.clone()).unwrap_or_default(),
    };
    let mut e = Entry {
        id,
        role: Role::Maker,
        cost,
        from: b.enhanced_from.filter(|_| b.buildcost.is_none()),
        into: b.enhancement.as_ref().map(|e| e.building),
        recipes: Vec::new(),
        seeks: Vec::new(),
        digs: Vec::new(),
        catches: Vec::new(),
        breeds: Vec::new(),
        plants: None,
        workers: Vec::new(),
    };
    match &b.kind {
        BuildingKind::ProductionSite(site) => {
            read(data, site, becomes, &mut e);
            let digs = |r: &(ResourceId, u32)| data.resources[r.0.index()].detectable;
            let mine = b.size == Some(wusel_formats_wl::model::BuildingSize::Mine);
            e.role = match () {
                _ if mine && e.digs.iter().any(digs) => Role::Mine,
                _ if mine => return None,
                _ if e.recipes.iter().all(|r| r.makes.is_empty() && r.recruits.is_empty()) && e.plants.is_none() && e.breeds.is_empty() => Role::Scout,
                _ => Role::Maker,
            };
        }
        BuildingKind::TrainingSite(site, _) => {
            read(data, site, becomes, &mut e);
            e.role = Role::Training;
        }
        BuildingKind::MilitarySite(_) => e.role = Role::Military,
        BuildingKind::Market { .. } => e.role = Role::Market,
        BuildingKind::Warehouse(_) if b.buildcost.is_some() => e.role = Role::Warehouse,
        _ => return None,
    }
    Some(e)
}

fn read(data: &Data, site: &ProductionSite, becomes: &[BTreeSet<AttributeId>], e: &mut Entry) {
    e.workers = site.working_positions.clone();
    let main = site.working_positions.first().map(|w| &data.workers[w.0.index()]);
    let programs = |name: &str| main.and_then(|w| w.programs.iter().find(|p| p.name == name));
    for p in &site.programs {
        // (carrying it out takes a while, too)
        let mut r = Recipe { seconds: 5, ..Recipe::default() };
        let mut makes: Vec<(WareId, u32)> = Vec::new();
        for a in &p.program.actions {
            match a {
                SiteAction::Consume(groups) => {
                    let wares = |g: &wusel_formats_wl::program::Group| -> Vec<WareId> { g.items.iter().filter_map(|i| if let Item::Ware(w) = i { Some(*w) } else { None }).collect() };
                    for g in groups {
                        let list = wares(g);
                        if !list.is_empty() {
                            r.uses.push(list);
                            r.few.push(g.amount);
                        }
                    }
                }
                SiteAction::Sleep(time) | SiteAction::Animate { duration: time, .. } => r.seconds += time / 1000,
                SiteAction::Produce(wares) => makes.extend(wares),
                SiteAction::Recruit(workers) => r.recruits.extend(workers.iter().map(|w| w.0)),
                SiteAction::Mine { resource, radius, .. } => e.digs.push((*resource, *radius)),
                SiteAction::CallWorker { program, .. } => {
                    let mut todo = vec![program.as_str()];
                    let mut space = 0;
                    while let Some(p) = todo.pop().and_then(programs) {
                        for a in &p.actions {
                            match a {
                                WorkerAction::CreateWare(w) => makes.push((*w, 1)),
                                WorkerAction::Animate { duration, .. } => r.seconds += duration / 1000,
                                WorkerAction::FindObject { radius: Some(radius), kind, by: FindBy::Attribute(a), .. } => {
                                    let what = if *kind == FindKind::Bob { Sought::Animal(*a) } else { Sought::Thing(*a) };
                                    e.seeks.push((what, *radius));
                                    r.seconds += radius * 2;
                                }
                                WorkerAction::FindSpace { radius, .. } => {
                                    space = *radius;
                                    r.seconds += radius * 2;
                                }
                                WorkerAction::Mine { resource, radius } => e.catches.push((*resource, (*radius).max(space))),
                                WorkerAction::Breed { resource, radius } => e.breeds.push((*resource, (*radius).max(space))),
                                WorkerAction::Plant { attributes, .. } => {
                                    let made = data.immovables.iter().zip(becomes).filter(|(i, _)| attributes.iter().any(|a| i.object.attributes.binary_search(a).is_ok()));
                                    let grows = made.flat_map(|(_, b)| b.iter().copied());
                                    let plants = e.plants.get_or_insert((0, BTreeSet::new()));
                                    plants.0 = plants.0.max(space);
                                    plants.1.extend(grows);
                                }
                                WorkerAction::RepeatSearch { program, .. } => todo.push(program),
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !makes.is_empty() || !r.recruits.is_empty() || !r.uses.is_empty() {
            makes.sort();
            for (w, n) in makes {
                if r.makes.last() == Some(&w) {
                    *r.many.last_mut().expect("as many") += n;
                } else {
                    r.makes.push(w);
                    r.many.push(n);
                }
            }
            e.recipes.push(r);
        }
    }
    e.seeks.dedup();
    e.catches.dedup();
}
