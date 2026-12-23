// SPDX-License-Identifier: GPL-3.0-or-later

//! What to build next. It begins with what the town lacks and goes back from
//! there: no axes, so a workshop; the workshop stands still, so iron; no iron,
//! so a mine.

use super::Level;
use super::book::{Entry, Recipe, Role};
use super::land::Look;
use super::town::Town;
use std::collections::{BTreeMap, BTreeSet};
use wusel_formats_wl::model::{BuildingId, Item, WareId, WorkerId};
use wusel_wl::Order;
use wusel_wl::economy::Priority;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    pub kind: BuildingId,
    /// 100: nothing works without it.
    pub urgency: i32,
    /// It is made of a building of this kind.
    pub of: Option<BuildingId>,
}

/// What is made and used by all houses together, in thousandths a minute, when
/// those that are being built work, too.
pub struct Flows {
    pub made: Vec<u32>,
    pub used: Vec<u32>,
}

impl Flows {
    pub fn new(look: Look, level: &Level) -> Flows {
        let Look { book, town, .. } = look;
        let mut f = Flows { made: vec![0; town.wares.len()], used: vec![0; town.wares.len()] };
        for h in town.houses.iter().filter(|h| !h.leaves) {
            let Some(e) = book.get(h.kind) else { continue };
            // who gathers something may find little; who only waits for something could do more
            let percent = match e.recipes.iter().any(|r| !r.uses.is_empty()) {
                false if h.done && h.age > 240 => h.productivity,
                // (dug out)
                _ if e.role == Role::Mine && h.age > 600 && h.lacks.is_empty() => h.productivity,
                _ if e.role != Role::Training && h.done && h.age > 240 && !h.lacks.is_empty() => h.productivity,
                _ if e.role == Role::Training => 35,
                _ => 85,
            };
            let mut used = Vec::new();
            let wanted = |r: &Recipe| r.makes.is_empty() || r.makes.iter().any(|w| town.ware(*w) < town.targets[w.index()]);
            e.flow(wanted, |_, _| {}, |list, n| used.push((list.to_vec(), n)));
            // it could make this even if nobody needs it now
            let mut products: Vec<WareId> = e.recipes.iter().flat_map(|r| r.makes.iter().copied()).collect();
            products.sort();
            products.dedup();
            for p in products {
                e.flow(|r| r.makes.contains(&p) || wanted(r), |w, n| f.made[w.index()] += if w == p { n * percent / 100 } else { 0 }, |_, _| {});
            }
            for (list, n) in used {
                // of several kinds it takes what there is
                let most = list.iter().max_by_key(|w| (town.ware(**w), std::cmp::Reverse(w.index())));
                most.iter().for_each(|w| f.used[w.index()] += n * percent / 100);
            }
        }
        // the houses that will be built
        let plain: Vec<&Entry> = book.all.iter().filter(|e| e.from.is_none() && matches!(e.role, Role::Maker | Role::Military | Role::Mine)).collect();
        for (w, n) in plain.iter().flat_map(|e| &e.cost) {
            f.used[w.index()] += n * level.pace * 100 / plain.len() as u32;
        }
        f
    }

    /// What the building sites wait for will be there in a few minutes, so another one could begin.
    pub fn enough(&self, town: &Town, e: &Entry) -> bool {
        e.cost.iter().all(|(w, _)| town.owed[w.index()] <= town.ware(*w) + self.made[w.index()] * 4 / 1000)
    }

    /// The last of something that nobody makes now belongs to those who will make it.
    pub fn spare(&self, town: &Town, e: &Entry) -> bool {
        const LAST: u32 = 10;
        e.cost.iter().all(|(w, _)| self.made[w.index()] > 0 || town.ware(*w) >= LAST + town.owed[w.index()])
    }

    /// Minutes until there is nothing left. `None`: there will be enough.
    pub fn left(&self, town: &Town, w: WareId) -> Option<u32> {
        let (stock, made, used) = (town.ware(w), self.made[w.index()], self.used[w.index()]);
        (made < used || stock == 0 && used > 0).then(|| stock * 1000 / used.saturating_sub(made).max(1))
    }

    /// Less comes than goes.
    pub fn short(&self, w: WareId) -> bool {
        self.made[w.index()] * 10 < self.used[w.index()] * 11
    }
}

pub struct Plan<'a> {
    look: Look<'a>,
    level: &'a Level,
    flows: &'a Flows,
    wishes: BTreeMap<BuildingId, Wish>,
    asked: BTreeSet<WareId>,
}

/// All that the data files' advice calls the basis is there.
pub fn stands(look: Look) -> bool {
    look.book.all.iter().all(|e| look.town.count(e.id).0 >= look.s.data.buildings[e.id.index()].ai.basic_amount)
}

/// What the town cannot grow without: the material of its houses, tools of which
/// there is none, and all that these are made of.
pub fn precious(look: Look) -> BTreeSet<WareId> {
    let Look { book, town, s, .. } = look;
    let mut all: BTreeSet<WareId> = book.all.iter().filter(|e| e.from.is_none()).flat_map(|e| &e.cost).map(|c| c.0).collect();
    let workers = book.all.iter().flat_map(|e| &e.workers);
    let tools = workers.flat_map(|w| s.data.workers[w.0.index()].buildcost.iter().flatten());
    all.extend(tools.filter_map(|(i, _)| if let Item::Ware(w) = i { Some(*w) } else { None }).filter(|w| town.ware(*w) == 0));
    with_what_it_takes(look, all, true)
}

/// Goods, and all that they are made of. `here`: by the houses there are.
fn with_what_it_takes(look: Look, mut all: BTreeSet<WareId>, here: bool) -> BTreeSet<WareId> {
    let mut todo: Vec<WareId> = all.iter().copied().collect();
    while let Some(w) = todo.pop() {
        for e in look.book.makers(w).filter(|e| !here || look.town.count(e.id).0 > 0) {
            let uses = e.recipes.iter().filter(|r| r.makes.contains(&w)).flat_map(|r| r.uses.iter().flatten());
            todo.extend(uses.filter(|u| all.insert(**u)));
        }
    }
    all
}

/// What soldiers get, when they become soldiers and when they are trained.
fn arms(look: Look) -> BTreeSet<WareId> {
    let there = look.book.all.iter().filter(|e| look.town.all(e.id) > 0);
    let recipes = there.flat_map(|e| e.recipes.iter().filter(|r| !r.recruits.is_empty() || e.role == Role::Training));
    with_what_it_takes(look, recipes.flat_map(|r| r.uses.iter().flatten().copied()).collect(), true)
}

/// How much each house should keep in store. What is scarce goes to those who
/// make something of it that everybody waits for.
pub fn stores(look: Look) -> Vec<Order> {
    let Look { book, town, s, .. } = look;
    let precious = precious(look);
    let arms = arms(look);
    let mut out = Vec::new();
    for h in town.houses.iter().filter(|h| h.done) {
        let (Some(e), Some(b)) = (book.get(h.kind), s.as_building(h.id)) else { continue };
        if e.recipes.is_empty() {
            continue;
        }
        let makes = |some: &BTreeSet<WareId>| e.recipes.iter().flat_map(|r| &r.makes).any(|w| some.contains(w));
        let (useful, arms) = (makes(&precious), makes(&arms) || e.role == Role::Training);
        for q in &b.queues {
            let Item::Ware(w) = q.item else { continue };
            let wanted = match town.ware(w) {
                n if n >= 14 => q.size,
                // (it goes up and down all the time)
                6..14 if q.wanted >= 2 => continue,
                _ if precious.contains(&w) && !useful => if arms { 2 } else { 0 },
                _ => 4,
            };
            // (as long as more is in it, it makes no difference)
            if q.wanted != wanted.min(q.size) && q.filled() < q.wanted.max(wanted) {
                out.push(Order::Queue { building: h.id, item: q.item, wanted: wanted.min(q.size) });
            }
        }
    }
    out.truncate(8);
    out
}

/// Who gets the material first: a house that makes what all others wait for,
/// and if there is none the soldiers' houses, for new land.
pub fn hurry(look: Look) -> Vec<Order> {
    let Look { book, town, s, .. } = look;
    let precious = precious(look);
    let helps = |e: &Entry| e.recipes.iter().flat_map(|r| &r.makes).any(|w| precious.contains(w) && town.ware(*w) < 2);
    let sites: Vec<_> = town.sites().filter_map(|h| Some((h, book.get(h.kind)?))).collect();
    let needed = sites.iter().any(|(_, e)| helps(e));
    let mut out = Vec::new();
    for (h, e) in sites {
        let Some(b) = s.as_building(h.id) else { continue };
        let priority = match () {
            () if helps(e) => Priority::VeryHigh,
            () if e.role == Role::Military && !needed => Priority::High,
            () => Priority::Normal,
        };
        for q in &b.queues {
            if let Item::Ware(ware) = q.item
                && b.priority(q.item) != priority
                && q.filled() < q.wanted
            {
                out.push(Order::Priority { building: h.id, ware, priority });
            }
        }
    }
    out.truncate(8);
    out
}

/// Everybody waits for something that nobody can make, because those who could
/// wait for it as well: a finished house is taken apart to have some of it.
pub fn rescue(look: Look) -> Option<Order> {
    let Look { book, town, s, .. } = look;
    let missing = |w: WareId| town.ware(w) == 0 && book.makers(w).all(|e| town.of(e.id).all(|h| h.productivity < 5));
    let precious = precious(look);
    let sites = town.sites().filter(|h| book.get(h.kind).is_some_and(|e| e.recipes.iter().flat_map(|r| &r.makes).any(|w| precious.contains(w))));
    let lacks = sites.filter_map(|h| s.as_building(h.id)).flat_map(|b| &b.queues).filter(|q| q.filled() < q.wanted);
    let w = lacks.filter_map(|q| if let Item::Ware(w) = q.item { Some(w) } else { None }).find(|w| missing(*w))?;
    let chain = with_what_it_takes(look, BTreeSet::from([w]), false);
    let worth = |h: &&super::town::House| {
        let e = book.get(h.kind)?;
        let back = s.data.buildings[h.kind.index()].return_on_dismantle.iter().flatten().find(|r| r.0 == w)?.1 as i32;
        let needed = town.count(h.kind).0 < 2 && e.recipes.iter().flat_map(|r| &r.makes).any(|m| chain.contains(m));
        let use_of_it = if e.role == Role::Military { 25 } else { h.productivity as i32 / 4 };
        (!needed && s.may_dismantle(h.id)).then_some(10 * back - use_of_it)
    };
    let (_, h) = town.houses.iter().filter(|h| h.done).filter_map(|h| Some((worth(&h)?, h))).max_by_key(|h| h.0)?;
    Some(Order::Dismantle { building: h.id, keep: false })
}

pub fn wishes(look: Look, level: &Level, flows: &Flows) -> Vec<Wish> {
    let mut p = Plan { look, level, flows, wishes: BTreeMap::new(), asked: BTreeSet::new() };
    // (some map has no place for one of them)
    let stands = stands(look) || look.s.time > 50 * 60_000;
    p.empty();
    p.material();
    p.basis();
    p.helpers();
    p.stores();
    p.market();
    p.recruits(stands);
    if stands {
        p.supplies();
        p.training();
    }
    let mut all: Vec<Wish> = p.wishes.into_values().collect();
    all.sort_by_key(|w| (std::cmp::Reverse(w.urgency), w.kind));
    all
}

impl<'a> Plan<'a> {
    fn price(e: &Entry) -> u32 {
        e.cost.iter().map(|c| c.1).sum()
    }

    /// `false`: not now.
    fn want(&mut self, e: &Entry, urgency: i32) -> bool {
        let (town, ai) = (self.look.town, &self.look.s.data.buildings[e.id.index()].ai);
        let now = self.look.s.time / 1000;
        let limit = ai.limits.get(self.level.limit).copied().flatten().unwrap_or(u32::MAX);
        if town.all(e.id) >= limit || (now < ai.prohibited_till && urgency < 95) {
            return false;
        }
        // nobody could work there, and nobody can be taught
        let nobody = |w: &(WorkerId, u32)| town.worker(w.0) == 0 && self.look.s.data.workers[w.0.index()].buildcost.is_none();
        if e.workers.iter().any(nobody) {
            return false;
        }
        if e.from.is_none() && self.staff(e, urgency) {
            return true;
        }
        if let Some(base) = e.from {
            let Some(b) = self.look.book.get(base) else { return false };
            // what the old building makes is still needed
            let others = b.recipes.iter().flat_map(|r| &r.makes).any(|w| !e.makes(*w));
            if town.count(base).0 < if others { 2 } else { 1 } {
                return self.want(b, urgency - 1);
            }
            self.wish(Wish { kind: e.id, urgency, of: Some(base) });
        } else {
            self.wish(Wish { kind: e.id, urgency, of: None });
        }
        true
    }

    fn wish(&mut self, w: Wish) {
        let old = self.wishes.entry(w.kind).or_insert(w);
        old.urgency = old.urgency.max(w.urgency);
    }

    /// How many more could be sent to work, with the tools there are.
    fn hands(&self, worker: WorkerId) -> u32 {
        let Look { book, town, s, .. } = self.look;
        let tools = s.data.workers[worker.index()].buildcost.iter().flatten();
        let new = tools.filter_map(|(i, n)| if let Item::Ware(w) = i { Some(town.ware(*w) / n.max(&1)) } else { None }).min().unwrap_or(99);
        let waiting = town.houses.iter().filter(|h| !h.leaves && !h.manned || !h.done && !h.leaves);
        let taken = waiting.filter_map(|h| book.get(h.kind)).flat_map(|e| &e.workers).filter(|w| w.0 == worker).map(|w| w.1).sum();
        (town.worker(worker) + new).saturating_sub(taken)
    }

    /// The workers of a building need tools. `true`: they have to be made first.
    fn staff(&mut self, e: &Entry, urgency: i32) -> bool {
        let data = &self.look.s.data;
        let mut lacks = false;
        for (worker, n) in &e.workers {
            // (a tool takes its time: before the last one is used)
            let hands = self.hands(*worker);
            if hands >= *n + 2 {
                continue;
            }
            for (item, _) in data.workers[worker.index()].buildcost.iter().flatten() {
                if let Item::Ware(w) = item && self.look.town.ware(*w) == 0 {
                    lacks |= hands < *n;
                    self.need(*w, if hands < *n { urgency + 1 } else { urgency - 3 }, 0);
                }
            }
        }
        lacks
    }

    /// Finished houses without workers.
    fn empty(&mut self) {
        let kinds: BTreeSet<BuildingId> = self.look.town.houses.iter().filter(|h| h.done && !h.manned && h.age > 60).map(|h| h.kind).collect();
        for e in kinds.into_iter().filter_map(|k| self.look.book.get(k)) {
            self.staff(e, 84);
        }
    }

    /// There is too little of something: look for the reason.
    fn need(&mut self, ware: WareId, urgency: i32, depth: u32) {
        if depth > 7 || !self.asked.insert(ware) {
            return;
        }
        let Look { book, town, .. } = self.look;
        let makers: Vec<&Entry> = book.makers(ware).filter(|e| matches!(e.role, Role::Maker | Role::Mine)).collect();
        let houses: Vec<_> = town.houses.iter().filter(|h| !h.leaves && makers.iter().any(|e| e.id == h.kind)).collect();
        let mut cheapest = makers.clone();
        cheapest.sort_by_key(|e| (e.from.is_some(), Self::price(e), e.id));
        if houses.is_empty() {
            for e in cheapest {
                if self.want(e, urgency) {
                    self.feed(e, ware, urgency - 3, depth);
                    break;
                }
            }
            return;
        }
        // whoever waits for something, or will soon
        let mut hungry = false;
        let mut asked: Vec<&[WareId]> = Vec::new();
        for h in &houses {
            let Some(e) = book.get(h.kind) else { continue };
            for uses in e.recipes.iter().filter(|r| r.makes.contains(&ware)).flat_map(|r| &r.uses) {
                let stock: u32 = uses.iter().map(|w| town.ware(*w)).sum();
                let waits = stock == 0 && (!h.done || uses.iter().all(|w| h.lacks.contains(w)));
                let soon = stock < 12 && uses.iter().all(|w| self.flows.short(*w));
                // a second one would only take it away from the first
                hungry |= waits || soon;
                if (waits || soon) && !asked.contains(&&uses[..]) {
                    asked.push(uses);
                    self.one_of(uses, (urgency + i32::from(waits)).min(97), depth + 1);
                }
            }
        }
        let sites = houses.iter().filter(|h| !h.done).count();
        let crafts = makers.iter().any(|e| e.recipes.iter().any(|r| r.makes.contains(&ware) && !r.uses.is_empty()));
        // one that could do more, too
        let idle = crafts && houses.iter().any(|h| h.done && h.age > 300 && h.productivity < 50 && h.manned);
        let plenty = idle || town.ware(ware) > 24 + self.flows.used[ware.index()] / 250;
        if !hungry && !plenty && sites < if crafts { 1 } else { 3 } && self.flows.short(ware) {
            let urgency = urgency - (10 * self.flows.made[ware.index()] / self.flows.used[ware.index()].max(1)) as i32 - 2 * sites as i32;
            for e in cheapest {
                if self.want(e, urgency) {
                    break;
                }
            }
        }
    }

    fn feed(&mut self, e: &Entry, ware: WareId, urgency: i32, depth: u32) {
        for uses in e.recipes.iter().filter(|r| r.makes.contains(&ware)).flat_map(|r| &r.uses) {
            if uses.iter().all(|w| self.look.town.ware(*w) < 4) {
                self.one_of(uses, urgency, depth + 1);
            }
        }
    }

    /// The first one that somebody makes already, else the first.
    fn one_of(&mut self, wares: &[WareId], urgency: i32, depth: u32) {
        let made = |w: &&WareId| self.look.book.makers(**w).any(|e| self.look.town.all(e.id) > 0);
        if let Some(w) = wares.iter().find(made).or(wares.first()).copied() {
            self.need(w, urgency, depth);
        }
    }

    /// What everything is built of: the sooner it is used up, the more urgent.
    fn material(&mut self) {
        let Look { book, town, .. } = self.look;
        let all: BTreeSet<WareId> = book.all.iter().filter(|e| e.from.is_none()).flat_map(|e| &e.cost).map(|c| c.0).collect();
        for w in all {
            let Some(left) = self.flows.left(town, w) else { continue };
            self.need(w, match left {
                ..4 => 94,
                4..8 => 91,
                8..15 => 86,
                15..30 => 80,
                30..60 => 66,
                _ => continue,
            }, 0);
        }
    }

    fn basis(&mut self) {
        let Look { book, town, s, .. } = self.look;
        for e in &book.all {
            let ai = &s.data.buildings[e.id.index()].ai;
            let there = town.all(e.id);
            if there < ai.basic_amount {
                let late = ai.forced_after > 0 && s.time / 1000 > ai.forced_after;
                // it would only stand there
                let idle = !e.recipes.is_empty() && e.recipes.iter().all(|r| r.uses.iter().any(|u| u.iter().all(|w| town.ware(*w) < 4 && self.flows.made[w.index()] == 0)));
                self.want(e, 70 - 8 * there as i32 + if late { 20 } else { 0 } - if idle { 20 } else { 0 });
            }
        }
    }

    /// Foresters for the woodcutters and the like.
    fn helpers(&mut self) {
        let Look { book, town, .. } = self.look;
        for e in &book.all {
            let there = town.all(e.id);
            let plenty = || e.recipes.iter().flat_map(|r| &r.makes).all(|w| town.ware(*w) >= 60);
            if there == 0 || e.farms() || plenty() {
                continue;
            }
            let helpers: Vec<&Entry> = book.helpers(e).collect();
            let helping: u32 = helpers.iter().map(|h| town.all(h.id)).sum();
            let wanted = if e.catches.is_empty() { there } else { there / 2 };
            if helping < wanted
                && let Some(h) = helpers.iter().min_by_key(|h| (h.from.is_some(), Self::price(h), h.id))
            {
                self.want(h, if e.catches.is_empty() { 68 } else { 30 });
            }
        }
    }

    fn stores(&mut self) {
        let Look { book, town, .. } = self.look;
        let houses = town.houses.iter().filter(|h| h.done && book.get(h.kind).is_some_and(|e| matches!(e.role, Role::Maker | Role::Mine | Role::Training))).count() as u32;
        for e in book.all.iter().filter(|e| e.role == Role::Warehouse).take(1) {
            if town.all(e.id) < houses / 25 {
                self.want(e, 45);
            }
        }
    }

    /// Only when somebody offers something.
    fn market(&mut self) {
        let look = self.look;
        for e in look.book.all.iter().filter(|e| e.role == Role::Market).take(1) {
            if look.town.all(e.id) == 0 && super::trade::needs_market(look) {
                self.want(e, 42);
            }
        }
    }

    /// Who teaches people to be soldiers, and other helpers that are bred.
    fn recruits(&mut self, stands: bool) {
        let Look { book, town, s, player, .. } = self.look;
        let soldier = s.tribe(player).soldier;
        for e in book.all.iter().filter(|e| e.role == Role::Maker) {
            for r in e.recipes.iter().filter(|r| !r.recruits.is_empty()) {
                let fights = r.recruits.contains(&soldier);
                if town.all(e.id) == 0 && (stands || fights) {
                    self.want(e, if fights { 60 } else { 26 });
                }
                if fights && town.count(e.id).0 > 0 && town.worker(soldier) < self.level.soldiers {
                    for uses in &r.uses {
                        if uses.iter().all(|w| town.ware(*w) < 2) {
                            self.one_of(uses, 58, 0);
                        }
                    }
                }
            }
        }
    }

    /// What the stock should have.
    fn supplies(&mut self) {
        let town = self.look.town;
        for n in 0..town.targets.len() {
            let (stock, target) = (town.wares[n], town.targets[n]);
            if stock < target {
                self.need(WareId(n as u16), if stock * 3 < target { 44 } else { 24 }, 0);
            }
        }
    }

    fn training(&mut self) {
        let Look { book, town, .. } = self.look;
        let sites: u32 = book.all.iter().filter(|e| e.role == Role::Training).map(|e| town.all(e.id)).sum();
        for e in book.all.iter().filter(|e| e.role == Role::Training) {
            if town.all(e.id) == 0 && sites < self.level.schools {
                self.want(e, 34);
            }
            for uses in e.recipes.iter().filter(|_| town.count(e.id).0 > 0).flat_map(|r| &r.uses) {
                if uses.iter().all(|w| town.ware(*w) == 0) {
                    self.one_of(uses, 28, 0);
                }
            }
        }
    }
}
