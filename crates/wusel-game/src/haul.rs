//! The balanced order of transports (`Tweaks::transport_order`): see `wusel_haul`.
//!
//! Everything a settlement has to carry in one pass is laid side by side: what the houses and
//! sites ask for, and what lies in the way where it was made and could go to a storage.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{building, good, settler};
use std::collections::BTreeMap;
use wusel_haul::{Job, NO_KIND, Numbers, Share, Source, Town, Trip};

/// Since when a building waits for a good and when it asked last; in ticks.
type Waits = BTreeMap<(Id, u8), (u32, u32)>;

/// Whoever has not asked for so long does not wait any more (a pile asks every 31 ticks).
const FORGOTTEN: u32 = 48;

/// TEMPORARY: the ideas to compare, `WUSEL_HAUL="first=4,patience=30,…"`.
#[derive(Clone, Copy, Debug)]
pub struct Ideas {
    pub n: Numbers,
    /// Sites: what is needed next counts most.
    pub next: bool,
    /// Sites that lack little are finished first.
    pub finish: bool,
    /// The way to a storage waits with all others.
    pub store: bool,
}

pub fn ideas() -> &'static Ideas {
    static IDEAS: std::sync::OnceLock<Ideas> = std::sync::OnceLock::new();
    IDEAS.get_or_init(|| {
        let mut i = Ideas { n: Numbers::default(), next: true, finish: true, store: true };
        for part in std::env::var("WUSEL_HAUL").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').expect("key=value");
            let v: i32 = v.parse().expect("a number");
            match k {
                "first" => i.n.first = v as u32,
                "patience" => i.n.patience = v as u32,
                "hands" => i.n.hands = v as u32,
                "shares" => i.n.shares = v != 0,
                "way" => i.n.no_way = v == 0,
                "farthest" => i.n.farthest = v,
                "next" => i.next = v != 0,
                "finish" => i.finish = v != 0,
                "store" => i.store = v != 0,
                _ => panic!("{k}?"),
            }
        }
        i
    })
}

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
}

impl Town for Pass<'_> {
    fn share(&mut self, good: u8, kinds: &[u16]) -> Share {
        self.g.share_of(self.owner, good, kinds)
    }

    fn send(&mut self, trip: Trip) -> bool {
        let (job, b) = (&self.jobs[trip.job], self.whose[trip.job]);
        let (source, carrier) = (self.region.piles[trip.source].1, self.region.carriers[trip.carrier].1);
        let to = if b == 0 {
            let from = self.g.entities.get(source).map(|e| e.pos);
            from.and_then(|p| self.g.slot_among(&self.region.storages, job.good, p))
        } else {
            self.g.input_pile(b, job.good)
        };
        let most = self.g.numbers().pile as u8;
        let Some(to) = to.filter(|&p| p != source && self.g.entities.pile(p).is_some_and(|p| p.has_space(most))) else { return false };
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
        true
    }
}

impl Game {
    /// All transports of all parts of the land that have something to carry.
    pub(crate) fn balanced_pass(&mut self) {
        let ideas = ideas();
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
        for owner in 1..=self.players.len() as u8 {
            let mut regions = self.regions(owner, ideas.store);
            for (eco, region) in &mut regions {
                // whoever became free last is taken first
                region.carriers.sort_unstable_by_key(|c| std::cmp::Reverse(c.0));
                let asked = asked.get(&(*eco, owner)).map_or(&[][..], |a| a);
                self.balanced_region(ideas, owner, asked, region, &mut waits);
            }
        }
        let tick = self.tick;
        waits.retain(|_, w| tick - w.1 <= FORGOTTEN);
        self.waits = waits;
    }

    fn balanced_region(&mut self, ideas: &Ideas, owner: u8, asked: &[(Id, u8)], region: &Region, waits: &mut Waits) {
        let place = |p: Pos| (p.x, p.y);
        let order = &self.players[usize::from(owner) - 1].transport;
        let mut weights = [0; 256];
        for (i, &g) in order.iter().enumerate() {
            weights[usize::from(g)] = wusel_haul::weight(&ideas.n, i, order.len());
        }
        let (mut jobs, mut whose) = (Vec::new(), Vec::new());
        for &(b, g) in asked {
            let weight = weights[usize::from(g)];
            let (Some(at), Some(x)) = (self.entities.get(b).map(|e| e.pos), self.entities.building(b)) else { continue };
            // goods the tribe does not know are never carried
            if weight == 0 {
                continue;
            }
            let Some(need) = self.input_pile(b, g).and_then(|p| self.need_at(ideas, b, p, g)) else { continue };
            let kind = building::canonical(x.btype);
            let trades = kind == building::MARKETPLACE || kind == building::PORTA;
            if trades && !x.working {
                continue;
            }
            let wait = waits.entry((b, g)).or_insert((self.tick, self.tick));
            wait.1 = self.tick;
            let waited = (self.tick - wait.0) / crate::game::TICKS_PER_SECOND;
            jobs.push(Job { good: g, kind: if trades { NO_KIND } else { kind }, to: place(at), from: None, not_stored: false, weight, need, waited });
            whose.push(b);
        }
        for &k in &region.full {
            let source = &region.piles[k].0;
            // where goods pile up their maker soon has to stop
            let need = if source.fresh && source.left >= 6 { 12 } else { 1 };
            let weight = weights[usize::from(source.good)].max(16);
            jobs.push(Job { good: source.good, kind: NO_KIND, to: source.at, from: Some(k as u32), not_stored: false, weight, need, waited: 0 });
            whose.push(0);
        }
        if jobs.is_empty() || region.carriers.is_empty() {
            return;
        }
        let sources: Vec<Source> = region.piles.iter().map(|p| p.0).collect();
        let carriers: Vec<_> = region.carriers.iter().map(|c| place(c.2)).collect();
        let mut turns = std::mem::take(&mut self.turns);
        let turn = turns.entry(owner).or_insert_with(|| Box::new([0; 256]));
        wusel_haul::plan(&ideas.n, &jobs, &sources, &carriers, turn, &mut Pass { g: self, owner, whose, jobs: &jobs, region, waits });
        self.turns = turns;
    }

    /// Goods and free carriers of a player, by parts of the land.
    fn regions(&self, owner: u8, store: bool) -> BTreeMap<u32, Region> {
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
                    if !self.pile_offered(e.id) {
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
                    if store && turn && (fresh && left >= 2 || p.role == PileRole::Anywhere) {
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

    /// How badly a house or a site needs one more of a good, 1 to 48. `None`: it has no room.
    fn need_at(&self, ideas: &Ideas, b: Id, pile: Id, g: u8) -> Option<u32> {
        let p = self.entities.pile(pile).filter(|p| p.has_space(self.numbers().pile as u8))?;
        let has = u32::from(p.amount + p.coming);
        let x = self.entities.building(b)?;
        let Some(site) = &x.site else {
            // (what lies there counts twice as much as what is on its way, as in the original)
            let trades = p.role == PileRole::Trade;
            return Some(if trades { 4 } else { 16u32.saturating_sub(has + u32::from(p.amount)).max(1) });
        };
        let k = [good::BOARD, good::STONE, good::GOLDBAR].iter().position(|&x| x == g)?;
        let open = |k: usize| u32::from(site.cost[k].saturating_sub(site.consumed[k]));
        let mut need = if ideas.next {
            // so many pieces are used up before this one: all of the kinds before it, and what is there of its own
            let before: u32 = (0..k).map(open).sum::<u32>() + has;
            16u32.saturating_sub(before).max(2)
        } else {
            16u32.saturating_sub(2 * has).max(2)
        };
        if ideas.finish {
            let there = |k: usize| self.entities.pile(site.piles[k]).map_or(0, |p| u32::from(p.amount + p.coming));
            let missing: u32 = (0..3).filter(|&k| site.piles[k] != 0).map(|k| open(k).saturating_sub(there(k))).sum();
            need += need * 8 / (missing + 3);
        }
        // nobody can use it before the ground is level
        Some(if site.stage < 4 { (need / 2).max(1) } else { need })
    }

    /// The slot for one more `good` in the nearest of these storages that takes it.
    fn slot_among(&self, storages: &[Id], good: u8, from: Pos) -> Option<Id> {
        let slots = storages.iter().filter_map(|&s| self.slot_in(s, good));
        slots.min_by_key(|&p| self.entities.get(p).map_or(i32::MAX, |e| e.pos.dist(from)))
    }
}
