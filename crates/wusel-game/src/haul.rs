//! Passes that go on as long as there are carriers, see `wusel_haul`: the balanced order of
//! transports (`Tweaks::transport_order`), and the goods in turns (`Tweaks::transport_plus`), or just
//! some more turns where goods are jammed (`Tweaks::limit_grows`).
//!
//! Everything a settlement has to carry in one pass is laid side by side: what the houses and
//! sites ask for, and what lies in the way where it was made and could go to a storage.

use crate::entity::{Id, JobRun, Kind, Pile, PileRole};
use crate::game::{Game, TICKS_PER_SECOND};
use crate::grid::Pos;
use crate::ids::{building, good, settler};
use std::collections::{BTreeMap, BTreeSet};
use wusel_haul::{Job, NO_KIND, Near, SITE_AGE, Share, Source, Town, Trip, site_need, store_need, work_need};

/// Since when a building waits for a good and when it asked last; in ticks. A site waits for all it
/// lacks together, as good 0. Since a tick to come: nobody got there with the good (or, for a pile,
/// nobody reached it), until then it is left alone.
pub(crate) type Waits = BTreeMap<(Id, u8), (u32, u32)>;

/// What sites are built of, in the order of their costs.
const MATERIAL: [u8; 3] = [good::BOARD, good::STONE, good::GOLDBAR];
/// Whoever has not asked for so long does not wait any more (a pile asks every 31 ticks).
const FORGOTTEN: u32 = 48;
/// More pieces of a good than this that are wanted, lie ready and are not on their way are a jam
/// (`Tweaks::limit_grows`).
pub const JAM: u32 = 30;
/// So long nobody is sent where there was no way.
const PAUSE: u32 = 30 * TICKS_PER_SECOND;

/// What one part of the land has to give and who is free there.
#[derive(Default)]
struct Region {
    /// (rank in the list of those who offer their work, who, where)
    carriers: Vec<((u32, u32), Id, Pos)>,
    piles: Vec<(Source, Id)>,
    /// Piles whose goods could go to a storage.
    full: Vec<usize>,
    storages: Vec<Id>,
}

struct Pass<'a> {
    g: &'a mut Game,
    owner: u8,
    /// The building of each job, 0: to a storage.
    whose: Vec<Id>,
    jobs: &'a [Job],
    region: &'a Region,
    waits: &'a mut Waits,
    /// How many pieces of each good may still go in this pass; `None`: as many as there are carriers.
    left: Option<BTreeMap<u8, u32>>,
}

impl Town for Pass<'_> {
    fn need(&self, job: usize) -> u32 {
        let (b, g) = (self.whose[job], self.jobs[job].good);
        self.g.input_pile(b, g).and_then(|p| self.g.need_at(b, p, g)).unwrap_or(1)
    }

    fn share(&mut self, good: u8, kinds: &[u16]) -> Share {
        self.g.share_of(self.owner, good, kinds)
    }

    fn send(&mut self, trip: Trip) -> bool {
        let (job, b) = (&self.jobs[trip.job], self.whose[trip.job]);
        if self.left.as_ref().is_some_and(|l| l.get(&job.good).is_none_or(|n| *n == 0)) {
            return false;
        }
        let (source, carrier) = (self.region.piles[trip.source].1, self.region.carriers[trip.carrier].1);
        let to = if b == 0 {
            let from = self.g.entities.get(source).map(|e| e.pos);
            from.and_then(|p| self.g.slot_among(&self.region.storages, job.good, p, self.waits))
        } else {
            self.g.input_pile(b, job.good)
        };
        let most = self.g.numbers().pile as u8;
        let Some(to) = to.filter(|&p| p != source && self.g.entities.pile(p).is_some_and(|p| p.has_space(most))) else { return false };
        // (a site asks every 15 ticks and a pass comes every 16: now and then it is on the list twice)
        if b != 0 && !self.g.lacks(b, job.good) {
            return false;
        }
        if b == 0 {
            // (a free slot is now reserved for the good)
            self.g.entities.pile_mut(to).expect("just found").good = job.good;
        } else {
            self.g.count_share(self.owner, job.kind, job.good);
            if let Some(w) = self.waits.get_mut(&(b, job.good)) {
                w.0 = self.g.tick;
            }
        }
        self.g.start_transport(carrier, source, to, job.good);
        if let Some(n) = self.left.as_mut().and_then(|l| l.get_mut(&job.good)) {
            *n -= 1;
        }
        true
    }
}

fn left_alone(waits: &Waits, whom: Id, good: u8, tick: u32) -> bool {
    waits.get(&(whom, good)).is_some_and(|w| w.0 > tick)
}

impl Game {
    /// All transports of all parts of the land that have something to carry. Not balanced: the
    /// goods take turns as in the original, but as long as there are carriers.
    pub(crate) fn full_pass(&mut self, balanced: bool) {
        let requests: Vec<Vec<Id>> = self.requests.iter_mut().map(std::mem::take).collect();
        // (part of the land, owner) → (building, good), as they asked
        let mut asked: BTreeMap<(u32, u8), Vec<(Id, u8)>> = BTreeMap::new();
        for (g, list) in requests.iter().enumerate() {
            for &b in list {
                let Some(owner) = self.entities.get(b).map(|e| e.owner) else { continue };
                let eco = self.entity_eco(b);
                if eco != 0 {
                    asked.entry((eco, owner)).or_default().push((b, g as u8));
                }
            }
        }
        let mut waits = std::mem::take(&mut self.waits);
        let (tick, no_sites) = (self.tick, BTreeSet::new());
        let is_site = |g: &Game, b: Id| g.entities.building(b).is_some_and(|b| b.site.is_some());
        // what the building sites wait for (they do not ask in every pass), if they come first
        let mut sites: BTreeMap<(u32, u8), BTreeSet<(Id, u8)>> = BTreeMap::new();
        if balanced && self.tweaks.sites_first {
            let waiting = waits.iter().filter(|(k, w)| k.1 != 0 && w.0 <= tick && tick - w.1 <= FORGOTTEN).map(|(&k, _)| k);
            for (b, g) in waiting.chain(asked.values().flatten().copied()).filter(|k| is_site(self, k.0)) {
                let Some(owner) = self.entities.get(b).map(|e| e.owner) else { continue };
                sites.entry((self.entity_eco(b), owner)).or_default().insert((b, g));
            }
        }
        for owner in (1..=self.players.len() as u8).filter(|&p| !self.town_rests(p)).collect::<Vec<_>>() {
            let mut regions = self.regions(owner, &waits);
            for (eco, region) in &mut regions {
                // whoever became free last is taken first
                region.carriers.sort_unstable_by_key(|c| std::cmp::Reverse(c.0));
                let asked = asked.get(&(*eco, owner)).map_or(&[][..], |a| a);
                if balanced {
                    let sites = sites.get(&(*eco, owner)).unwrap_or(&no_sites);
                    self.balanced_region(owner, asked, sites, region, &mut waits);
                } else {
                    self.region_in_turns(owner, asked, region, None, &mut waits);
                }
            }
        }
        waits.retain(|k, w| w.0 > tick || tick - w.1 <= FORGOTTEN || k.1 == 0 && is_site(self, k.0));
        self.waits = waits;
    }

    /// The pass of the original for the parts of the land where goods are jammed: every good has its turn
    /// as always, and then those with a jam have some more. The other parts keep their requests, all
    /// is as in the original there.
    pub(crate) fn pass_of_jams(&mut self) {
        let jams = self.jams();
        if jams.is_empty() {
            return;
        }
        let mut asked: BTreeMap<(u32, u8), Vec<(Id, u8)>> = BTreeMap::new();
        for g in 0..self.requests.len() {
            for b in std::mem::take(&mut self.requests[g]) {
                let whose = self.entities.get(b).map(|e| (self.entity_eco(b), e.owner));
                match whose.filter(|w| jams.contains_key(w)) {
                    Some(w) => asked.entry(w).or_default().push((b, g as u8)),
                    None => self.requests[g].push(b),
                }
            }
        }
        let mut waits = Waits::new();
        for owner in jams.keys().map(|k| k.1).collect::<BTreeSet<_>>() {
            let mut regions = self.regions(owner, &waits);
            for (&(eco, _), turns) in jams.iter().filter(|(k, _)| k.1 == owner) {
                let Some(region) = regions.get_mut(&eco) else { continue };
                region.carriers.sort_unstable_by_key(|c| std::cmp::Reverse(c.0));
                let asked = asked.get(&(eco, owner)).map_or(&[][..], |a| a);
                self.region_in_turns(owner, asked, region, Some(turns), &mut waits);
            }
        }
    }

    /// Where more than [`JAM`] pieces of a good could be carried at once (part of the land, owner):
    /// how many turns it gets in a pass. Two from there on, three above twice as many and so on, so
    /// because of the limit nobody waits longer than about [`JAM`] passes.
    fn jams(&self) -> BTreeMap<(u32, u8), BTreeMap<u8, u32>> {
        let most = self.numbers().pile as u8;
        let room = |p: &Pile| u32::from(most.saturating_sub(p.amount.saturating_add(p.coming)));
        // (part of the land, owner, good) → pieces that are wanted, pieces that lie ready
        let mut open: BTreeMap<(u32, u8, u8), (u32, u32)> = BTreeMap::new();
        for owner in (1..=self.players.len() as u8).filter(|&p| !self.town_rests(p)) {
            for e in self.entities.of(owner).filter(|e| e.alive) {
                let Kind::Pile(p) = &e.kind else { continue };
                if self.pile_offered(e.id) {
                    open.entry((self.eco_of(e.pos), owner, p.good)).or_default().1 += u32::from(p.available());
                } else if p.role == PileRole::Deliver && p.good != 0 && room(p) > 0 && self.takes_goods(p.building) {
                    let (Some(of), Some(x)) = (self.entities.get(p.building), self.entities.building(p.building)) else { continue };
                    if self.has_share(of.owner, p.good, building::canonical(x.btype)) {
                        open.entry((self.entity_eco(of.id), of.owner, p.good)).or_default().0 += room(p);
                    }
                }
            }
        }
        // (every site that lacks something asks in every pass)
        for (k, &g) in MATERIAL.iter().enumerate() {
            for b in self.requests[usize::from(g)].iter().copied().collect::<BTreeSet<_>>() {
                let (Some(e), Some(x)) = (self.entities.get(b), self.entities.building(b)) else { continue };
                let Some(site) = x.site.as_ref().filter(|_| self.has_share(e.owner, g, building::canonical(x.btype))) else { continue };
                let places = self.entities.pile(site.piles[k]).map_or(0, room);
                open.entry((self.entity_eco(b), e.owner, g)).or_default().0 += self.missing(site)[k].min(places);
            }
        }
        for (&b, t) in self.veh.trade.iter().filter(|(b, _)| self.trade_open(**b)) {
            let Some(owner) = self.entities.get(b).map(|e| e.owner) else { continue };
            for (p, &n) in t.wanted.iter().filter_map(|(&p, n)| Some((self.entities.pile(p)?, n))) {
                open.entry((self.entity_eco(b), owner, p.good)).or_default().0 += u32::from(n).min(room(p));
            }
        }
        let mut jams: BTreeMap<(u32, u8), BTreeMap<u8, u32>> = BTreeMap::new();
        for ((eco, owner, g), (wanted, ready)) in open {
            let jobs = wanted.min(ready);
            if eco != 0 && jobs > JAM {
                jams.entry((eco, owner)).or_default().insert(g, jobs.div_ceil(JAM));
            }
        }
        jams
    }

    /// A carrier found no way to a pile that is there: nobody else is sent for now.
    pub(crate) fn no_way_for_goods(&mut self, run: &JobRun, carrying: u8) {
        if !self.tweaks.balanced() {
            return;
        }
        let pile = if carrying == 0 { run.source } else { run.dest };
        let Some(p) = self.entities.pile(pile) else { return };
        let whom = if carrying == 0 || p.building == 0 { pile } else { p.building };
        self.waits.insert((whom, run.good), (self.tick + PAUSE, self.tick));
    }

    fn balanced_region(&mut self, owner: u8, asked: &[(Id, u8)], sites: &BTreeSet<(Id, u8)>, region: &Region, waits: &mut Waits) {
        let place = |p: Pos| (p.x, p.y);
        let order = &self.players[usize::from(owner) - 1].transport;
        let mut weights = [0; 256];
        for (i, &g) in order.iter().enumerate() {
            weights[usize::from(g)] = wusel_haul::weight(i);
        }
        // what there is after the building sites had theirs, with `Tweaks::sites_first`
        let mut spare = [i64::from(u32::MAX); 256];
        if self.tweaks.sites_first {
            spare = [0; 256];
            for (s, _) in &region.piles {
                spare[usize::from(s.good)] += i64::from(s.left);
            }
            for &(b, g) in sites {
                if !left_alone(waits, b, g, self.tick) && self.input_pile(b, g).and_then(|p| self.need_at(b, p, g)).is_some() {
                    spare[usize::from(g)] -= 1;
                }
            }
        }
        let (mut jobs, mut whose) = (Vec::new(), Vec::new());
        for &(b, g) in asked {
            let weight = weights[usize::from(g)];
            let (Some(at), Some(x)) = (self.entities.get(b).map(|e| e.pos), self.entities.building(b)) else { continue };
            // goods the tribe does not know are never carried
            if weight == 0 {
                continue;
            }
            let Some(need) = self.input_pile(b, g).and_then(|p| self.need_at(b, p, g)) else { continue };
            let kind = building::canonical(x.btype);
            let trades = kind == building::MARKETPLACE || kind == building::PORTA;
            if trades && !x.working {
                continue;
            }
            if left_alone(waits, b, g, self.tick) {
                continue;
            }
            let mut wait = |good| {
                let wait = waits.entry((b, good)).or_insert((self.tick, self.tick));
                wait.1 = self.tick;
                (self.tick - wait.0) / TICKS_PER_SECOND
            };
            let mut waited = wait(g);
            let site = x.site.is_some().then_some(b);
            if site.is_some() {
                waited = waited.max(wait(0).min(SITE_AGE));
            } else if spare[usize::from(g)] <= 0 {
                continue;
            }
            jobs.push(Job { good: g, kind: if trades { NO_KIND } else { kind }, to: place(at), from: None, not_stored: false, weight, need, waited, site });
            whose.push(b);
        }
        for &k in &region.full {
            let source = &region.piles[k].0;
            let need = store_need(if source.fresh { source.left } else { 0 });
            let weight = weights[usize::from(source.good)].max(16);
            jobs.push(Job { good: source.good, kind: NO_KIND, to: source.at, from: Some(k as u32), not_stored: false, weight, need, waited: 0, site: None });
            whose.push(0);
        }
        if jobs.is_empty() || region.carriers.is_empty() {
            return;
        }
        let sources: Vec<Source> = region.piles.iter().map(|p| p.0).collect();
        let carriers: Vec<_> = region.carriers.iter().map(|c| place(c.2)).collect();
        wusel_haul::plan(&jobs, &sources, &carriers, &mut Pass { g: self, owner, whose, jobs: &jobs, region, waits, left: None });
    }

    /// Transport+: the pass of the original (one piece of each good in the player's order, of coal
    /// two) again and again, until there are no carriers left or nobody can get anything. (In the
    /// original each part of the land has one such round every 16 ticks: 105 pieces of coal in a
    /// minute at most and 52 of any other good, however many carriers stand idle.)
    /// With `turns` each good has only so many of them, one if it is not among them.
    fn region_in_turns(&mut self, owner: u8, asked: &[(Id, u8)], region: &Region, turns: Option<&BTreeMap<u8, u32>>, waits: &mut Waits) {
        let order = &self.players[usize::from(owner) - 1].transport;
        let list: Vec<(u8, u32)> = order.iter().map(|&g| (g, if g == good::COAL { 2 } else { 1 })).collect();
        let left: Option<BTreeMap<u8, u32>> = turns.map(|t| list.iter().map(|&(g, n)| (g, n * t.get(&g).copied().unwrap_or(1))).collect());
        let mut lies: BTreeMap<u8, (Near, Vec<Source>)> = BTreeMap::new();
        for &(g, _) in &list {
            let those: Vec<Source> = region.piles.iter().map(|p| p.0).filter(|s| s.good == g).collect();
            if !those.is_empty() {
                lies.insert(g, (Near::new(those.iter().map(|s| s.at).collect()), those));
            }
        }
        let most = self.numbers().pile as u8;
        let (mut jobs, mut whose) = (Vec::new(), Vec::new());
        for &(b, g) in asked {
            let (Some(at), Some(x)) = (self.entities.get(b).map(|e| e.pos), self.entities.building(b)) else { continue };
            let Some(p) = self.input_pile(b, g).and_then(|p| self.entities.pile(p)).filter(|p| p.has_space(most)) else { continue };
            let kind = building::canonical(x.btype);
            let trades = kind == building::MARKETPLACE || kind == building::PORTA;
            let Some((near, those)) = lies.get(&g).filter(|_| !trades || x.working) else { continue };
            let to = (at.x, at.y);
            let Some((source, _)) = near.nearest(to, |k, d| if those[k].fresh { d / 2 } else { d }) else { continue };
            let way = wusel_haul::steps(to, those[source].at);
            let need = if x.site.is_some() {
                self.site_score()
            } else if trades && self.trade_before(b, g) {
                crate::eco::TRADE_SCORE
            } else {
                crate::eco::urgency(p.amount, p.coming, way)
            };
            if need > 0 {
                jobs.push(Job { good: g, kind: if trades { NO_KIND } else { kind }, to, from: None, not_stored: false, weight: 1, need, waited: 0, site: None });
                whose.push(b);
            }
        }
        if jobs.is_empty() || region.carriers.is_empty() {
            return;
        }
        let sources: Vec<Source> = region.piles.iter().map(|p| p.0).collect();
        let carriers: Vec<_> = region.carriers.iter().map(|c| (c.2.x, c.2.y)).collect();
        wusel_haul::turns(&list, &jobs, &sources, &carriers, &mut Pass { g: self, owner, whose, jobs: &jobs, region, waits, left });
    }

    /// Goods and free carriers of a player, by parts of the land.
    fn regions(&self, owner: u8, waits: &Waits) -> BTreeMap<u32, Region> {
        let mut regions: BTreeMap<u32, Region> = BTreeMap::new();
        for e in self.entities.of(owner).filter(|e| e.alive) {
            match &e.kind {
                Kind::Settler(s) => {
                    if s.stype == settler::CARRIER && s.is_idle() && s.home == 0 && s.carrying == 0 && !s.strike {
                        let eco = self.eco_of(e.pos);
                        if eco != 0 {
                            regions.entry(eco).or_default().carriers.push((crate::eco::offer_rank(e, s), e.id, e.pos));
                        }
                    }
                }
                Kind::Pile(p) => {
                    if !self.pile_offered(e.id) || left_alone(waits, e.id, p.good, self.tick) {
                        continue;
                    }
                    let eco = self.eco_of(e.pos);
                    if eco == 0 {
                        continue;
                    }
                    let r = regions.entry(eco).or_default();
                    let left = u32::from(p.available());
                    let fresh = p.role == PileRole::Production;
                    let source = Source { good: p.good, at: (e.pos.x, e.pos.y), left, fresh, stored: false };
                    // (each pile every other time)
                    let turn = (self.tick / 16 + e.id as u32) % 2 == 0;
                    if turn && (fresh && left >= 2 || p.role == PileRole::Anywhere || self.is_cleared(e.id)) {
                        r.full.push(r.piles.len());
                    }
                    r.piles.push((source, e.id));
                }
                Kind::Building(b) => {
                    if b.btype == building::STORAGEAREA && b.site.is_none() && b.working {
                        regions.entry(self.entity_eco(e.id)).or_default().storages.push(e.id);
                    }
                }
                _ => {}
            }
        }
        // no storage: nobody carries anything there
        for r in regions.values_mut().filter(|r| r.storages.is_empty()) {
            r.full.clear();
        }
        regions
    }

    /// How badly a house or a site needs one more of a good. `None`: it has no room.
    fn need_at(&self, b: Id, pile: Id, g: u8) -> Option<u32> {
        let p = self.entities.pile(pile).filter(|p| p.has_space(self.numbers().pile as u8))?;
        let x = self.entities.building(b)?;
        let Some(site) = &x.site else {
            // (what lies there counts twice as much as what is on its way, as in the original)
            let trades = p.role == PileRole::Trade;
            return Some(match trades {
                // (an empty workshop asks with 16)
                true if self.trade_before(b, g) => 64,
                true => 4,
                false => work_need(p.amount.into(), p.coming.into()),
            });
        };
        let k = MATERIAL.iter().position(|&x| x == g)?;
        let missing = self.missing(site);
        if missing[k] == 0 {
            return None;
        }
        // (nothing is asked for before a digger has come: no other site is before this one)
        let mut need = site_need(missing.iter().sum(), if site.stage < 4 { 4 } else { 0 });
        // the player said: this one first
        need = if x.priority { need * 4 } else { need };
        // the builders take one kind after the other: not yet
        need = need * 16 / (16 + missing[..k].iter().sum::<u32>());
        Some(need.max(1))
    }

    /// Whether `b` can use one more piece of `g`. What a site has too much of is lost when the house
    /// is ready; other houses take what there is room for.
    fn lacks(&self, b: Id, g: u8) -> bool {
        let Some(site) = self.entities.building(b).and_then(|x| x.site.as_ref()) else { return true };
        MATERIAL.iter().position(|&x| x == g).is_some_and(|k| self.missing(site)[k] > 0)
    }

    /// Boards, stones and gold that a site still needs and that are not on their way.
    fn missing(&self, site: &crate::entity::Site) -> [u32; 3] {
        std::array::from_fn(|k| {
            let there = self.entities.pile(site.piles[k]).map_or(0, |p| u32::from(p.amount + p.coming));
            u32::from(site.cost[k].saturating_sub(site.consumed[k])).saturating_sub(there)
        })
    }

    /// The slot for one more `good` in the nearest of these storages that takes it.
    fn slot_among(&self, storages: &[Id], good: u8, from: Pos, waits: &Waits) -> Option<Id> {
        let slots = storages.iter().filter(|&&s| !left_alone(waits, s, good, self.tick)).filter_map(|&s| self.slot_in(s, good));
        slots.min_by_key(|&p| self.entities.get(p).map_or(i32::MAX, |e| e.pos.dist(from)))
    }
}
