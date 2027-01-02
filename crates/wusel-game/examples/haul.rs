//! What the order of the transports does to a settlement:
//!
//! `haul town <order> <tribe> <villages> <carriers> <minutes>`: a made-up settlement on a plain,
//! each village with a hundred boards, a hundred stones, fifty sites, and houses for wood, food
//! and metal; `<carriers>` per village.
//! `haul coal <order> <smelters> <carriers> <minutes>`: iron smelters that have ore and coal enough,
//! in a storage in their middle.
//! `haul computers <order> <map or key of a random one> <minutes>`: computer players everywhere.
//!
//! `<order>`: original, grows (the original, its limit grows where goods are jammed), plus (all
//! transports that can start), balanced; classic and modern: these two with the building sites first
//! and the small repairs, as in the presets of these names.
//! Prints one line of `key=value` for comparisons.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_formats::map::MapFile;
use wusel_game::entity::{Activity, Building, Id, Kind, PileRole};
use wusel_game::game::{Game, LIMIT_GROWS, TICKS_PER_SECOND};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::{good, settler};
use wusel_game::rules::Rules;
use wusel_game::world::{flag, ground};

const GRASS: u8 = ground::GRASS;
/// Width of one quarter; a village has three of them in a row.
const QUARTER: i32 = 46;
/// Sites a village begins with, and those it always has.
const SITES: usize = 50;
const OPEN: usize = 15;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    let data = wusel_formats::install::find().expect("an installation");
    let rules = Arc::new(Rules::load(&data, false)?);
    match a[..] {
        ["town", order, tribe, villages, carriers, minutes] => {
            let mut t = Town::new(rules, tribe.parse()?, villages.parse()?, carriers.parse()?)?;
            set_order(&mut t.g, order)?;
            let name = format!("town order={order} tribe={tribe} villages={villages} carriers={carriers}");
            let g = std::mem::replace(&mut t.g, Game::from_map_with_tribes(&small(), t.rules.clone(), &[0])?);
            run(g, Some(t), villages.parse()?, minutes.parse()?, &name);
        }
        ["coal", order, smelters, carriers, minutes] => {
            let mut t = Town::new(rules, 0, 0, 0)?;
            set_order(&mut t.g, order)?;
            coal(t, smelters.parse()?, carriers.parse()?, minutes.parse()?, order);
        }
        ["computers", order, map, minutes] => {
            let path = std::path::PathBuf::from(map);
            let mut g = match wusel_game::randmap::Params::from_key(map) {
                Some(p) => {
                    let map = MapFile::parse(wusel_game::randmap::generate(&p))?;
                    // one of each people
                    Game::from_map_with_tribes(&map, rules, &[0, 1, 2, 4, 0, 1, 2, 4])?
                }
                None => Game::from_map_path(&MapFile::open(&path)?, &path, rules)?,
            };
            if let Some(seed) = std::env::var("SEED").ok().and_then(|s| s.parse::<u32>().ok()).filter(|&s| s > 1) {
                (0..seed).for_each(|_| _ = g.rng.next());
            }
            set_order(&mut g, order)?;
            let n = g.players.len() as u8;
            (1..=n).for_each(|p| g.set_ai(p, 2));
            let name = path.file_stem().unwrap_or_default().to_string_lossy().replace(' ', "_");
            run(g, None, i32::from(n), minutes.parse()?, &format!("computers order={order} map={name}"));
        }
        _ => anyhow::bail!("see the head of the file"),
    }
    Ok(())
}

fn small() -> MapFile {
    let p = wusel_game::randmap::Params { size: 256, players: 1, ..Default::default() };
    MapFile::parse(wusel_game::randmap::generate(&p)).expect("a map")
}

fn set_order(g: &mut Game, order: &str) -> anyhow::Result<()> {
    (g.tweaks.transport_plus, g.tweaks.transport_order) = match order {
        "original" => (false, 0),
        "grows" => (false, LIMIT_GROWS),
        "plus" => (true, 0),
        "balanced" => (false, 1),
        "classic" => (true, 0),
        "modern" => (false, 1),
        _ => anyhow::bail!("{order}?"),
    };
    if matches!(order, "classic" | "modern") {
        (g.tweaks.sites_first, g.tweaks.small_repairs) = (true, true);
    }
    Ok(())
}

/// Things that never run out.
#[derive(Default)]
struct Fields {
    trees: Vec<Pos>,
    stones: Vec<Pos>,
    ores: Vec<(Pos, u8)>,
}

struct Town {
    g: Game,
    rules: Arc<Rules>,
    /// Sites and houses that were sites, by village.
    sites: Vec<Vec<Id>>,
    corners: Vec<Pos>,
    height: i32,
    fields: Fields,
    rnd: u32,
}

impl Town {
    fn new(rules: Arc<Rules>, tribe: u8, villages: i32, carriers: i32) -> anyhow::Result<Town> {
        let size = match villages {
            0..=2 => 256,
            3..=14 => 576,
            _ => 1024,
        };
        let p = wusel_game::randmap::Params { seed: 1, size, land: 90, players: 1, ..Default::default() };
        let map = MapFile::parse(wusel_game::randmap::generate(&p))?;
        let mut g = Game::from_map_with_tribes(&map, rules.clone(), &[tribe])?;
        g.entities = Default::default();
        g.sched = Default::default();
        g.mil = Default::default();
        g.animals = Default::default();
        // (nobody loses for having no tower)
        g.tweaks.towers_decide_later = true;
        let edge = |w: &wusel_game::world::World, i: usize, n: i32| w.near_edge(w.pos(i), n);
        for i in 0..g.world.cells() {
            let w = &mut g.world;
            w.height[i] = 20;
            w.ground[i] = GRASS;
            w.shade[i] = 8;
            w.flags[i] = if edge(w, i, 1) { flag::BLOCKED } else { 0 };
            (w.map_obj[i], w.deco[i], w.deco_stage[i], w.pile[i], w.resource[i]) = (0, 0, 3, 0, 0);
            w.walk[i] = wusel_game::world::cost::NORMAL;
            w.owner[i] = u8::from(!edge(w, i, 12));
        }
        g.players[0].beds = 1_000_000;
        g.tweaks.settler_limit = 2;
        let height = if villages > 14 { 58 } else { 80 };
        let mut t = Town { g, rules, sites: Vec::new(), corners: Vec::new(), height, fields: Fields::default(), rnd: std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1) };
        // the villages lie in columns around the middle
        let (columns, mid) = ((size as i32 - 40) / (3 * QUARTER), size as i32 / 2);
        let columns = columns.min((f64::from(villages).sqrt() * 0.75).ceil() as i32).max(1);
        let rows = (villages + columns - 1) / columns;
        let corner = |v: i32| Pos::new(mid - columns * 3 * QUARTER / 2 + v % columns * 3 * QUARTER, mid - rows * height / 2 + v / columns * height);
        t.corners = (0..villages).map(corner).collect();
        t.sites = vec![Vec::new(); villages as usize];
        for v in 0..villages {
            t.ground(corner(v));
        }
        t.fields.renew(&mut t.g);
        t.g.rebuild_tiling();
        t.g.rebuild_border();
        for v in 0..villages {
            t.village(corner(v));
        }
        for v in 0..villages {
            t.wishes(v as usize, SITES);
            t.people(corner(v), carriers);
        }
        let accept: Vec<Id> = t.houses("STORAGEAREA");
        for id in accept {
            for good in 1..good::ORIGINAL as u8 {
                t.g.apply(1, &wusel_game::game::Command::SetStorageAccept { id, good, on: true });
            }
        }
        for good in 0..good::COUNT {
            // the smith never has nothing to do
            if t.g.players[0].tool_orders.len() > good {
                t.g.players[0].tool_orders[good] = 100;
            }
        }
        Ok(t)
    }

    fn random(&mut self, n: i32) -> i32 {
        self.rnd = self.rnd.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.rnd >> 16) as i32) % n
    }

    fn houses(&self, name: &str) -> Vec<Id> {
        let t = self.kind(name);
        self.g.entities.iter().filter(|e| matches!(&e.kind, Kind::Building(b) if b.btype == t)).map(|e| e.id).collect()
    }

    fn kind(&self, name: &str) -> u16 {
        self.g.rules().names().g(&format!("BUILDING_{name}")) as u16
    }

    /// Forest, quarry, brook and rock of a village.
    fn ground(&mut self, c: Pos) {
        let round = |c: Pos, r: usize| Spiral::get().up_to(r).iter().map(|e| c.offset(e.dx.into(), e.dy.into())).collect::<Vec<_>>();
        let (wood, food, rock) = (c, c.offset(QUARTER, 0), c.offset(2 * QUARTER, 0));
        self.fields.trees.extend(round(wood.offset(8, 8), 6).into_iter().filter(|p| (p.x + 2 * p.y) % 4 == 0));
        self.fields.stones.extend(round(wood.offset(36, 8), 4).into_iter().filter(|p| (p.x + 2 * p.y) % 4 == 0));
        for p in round(food.offset(22, 6), 2) {
            let i = self.g.world.idx(p);
            self.g.world.ground[i] = 0x60;
        }
        for (dx, kind) in [(10, 1), (23, 2), (36, 3)] {
            for p in round(rock.offset(dx, 9), 7) {
                let i = self.g.world.idx(p);
                self.g.world.ground[i] = 0x20;
                self.fields.ores.push((p, kind));
            }
        }
    }

    /// A finished house as near as possible.
    fn house(&mut self, name: &str, near: Pos) -> Id {
        let t = self.kind(name);
        let at = self.place_for(t, near, 24).unwrap_or_else(|| panic!("no place for {name}"));
        let id = self.g.place_finished_building(1, t, at).expect("a house");
        // whoever works there comes at once, so that the carriers stay carriers
        let who = self.g.building_info(self.g.tribe_of(1), t).map_or(0, |i| i.inhabitant);
        if who > 0 {
            let p = self.g.free_cell_near(at.offset(0, 6)).expect("a place");
            self.g.spawn_settler(1, who as u16, p);
        }
        id
    }

    fn place_for(&self, t: u16, near: Pos, r: usize) -> Option<Pos> {
        let at = |e: &wusel_game::grid::SpiralEntry| near.offset(e.dx.into(), e.dy.into());
        Spiral::get().up_to(r).iter().map(at).find(|&p| self.g.world.inside(p) && self.g.check_build(1, t, p).is_some())
    }

    fn village(&mut self, c: Pos) {
        let (wood, food, rock) = (c, c.offset(QUARTER, 0), c.offset(2 * QUARTER, 0));
        for (q, houses) in [
            (wood, &[
                ("WOODCUTTERHUT", 6, 17), ("WOODCUTTERHUT", 12, 18), ("WOODCUTTERHUT", 17, 12), ("WOODCUTTERHUT", 16, 5),
                ("STONECUTTERHUT", 30, 14), ("STONECUTTERHUT", 36, 16), ("STONECUTTERHUT", 41, 13),
                ("SAWMILL", 22, 22), ("SAWMILL", 30, 24), ("STORAGEAREA", 14, 34),
            ][..]),
            (food, &[
                ("WATERWORKHUT", 18, 11), ("WATERWORKHUT", 26, 11), ("GRAINFARM", 8, 24), ("GRAINFARM", 24, 34), ("GRAINFARM", 38, 26),
                ("MILL", 22, 20), ("BAKERY", 30, 18), ("BAKERY", 14, 16), ("ANIMALRANCH", 38, 14), ("SLAUGHTERHOUSE", 38, 38),
            ]),
            (rock, &[
                ("COALMINE", 10, 9), ("COALMINE", 13, 12), ("IRONMINE", 23, 9), ("IRONMINE", 26, 12), ("GOLDMINE", 36, 9),
                ("SMELTIRON", 14, 24), ("SMELTIRON", 23, 24), ("SMELTGOLD", 34, 24), ("TOOLSMITH", 16, 34), ("WEAPONSMITH", 26, 34),
                ("STORAGEAREA", 38, 36),
            ]),
        ] {
            for &(name, dx, dy) in houses {
                let id = self.house(name, q.offset(dx, dy));
                let info = self.g.entities.building(id).map(|b| b.piles.clone()).unwrap_or_default();
                for p in info {
                    if let Some(p) = self.g.entities.pile_mut(p).filter(|p| p.role == PileRole::Deliver) {
                        p.amount = 2;
                    }
                }
            }
        }
        // the example: a hundred of each
        self.stock(wood.offset(40, 32), good::BOARD, 100);
        self.stock(wood.offset(34, 34), good::STONE, 100);
        for g in [good::AXE, good::PICKAXE, good::SAW, good::SCYTHE, good::ROD, good::HAMMER, good::SHOVEL] {
            self.stock(food.offset(6, 6), g, 8);
        }
        for g in [good::BREAD, good::MEAT, good::FISH, good::COAL] {
            self.stock(food.offset(40, 6), g, 16);
        }
    }

    /// The player wants more houses, all at once. They stand empty: as many people as before.
    fn wishes(&mut self, village: usize, n: usize) {
        let want = ["RESIDENCESMALL", "RESIDENCEMEDIUM", "RESIDENCESMALL", "RESIDENCEBIG", "RESIDENCEMEDIUM"];
        for _ in 0..n {
            let t = self.kind(want[self.sites[village].len() % want.len()]);
            for _ in 0..20 {
                let near = self.corners[village].offset(self.random(3 * QUARTER), 4 + self.random(self.height - 4));
                let at = self.place_for(t, near, 8);
                if let Some(id) = at.and_then(|at| self.g.place_site(1, t, at)) {
                    self.sites[village].push(id);
                    break;
                }
            }
        }
    }

    fn stands(&self, id: Id) -> bool {
        self.g.entities.building(id).is_some_and(|b| b.site.is_none())
    }

    /// Now and then; returns how many houses were built.
    fn go_on(&mut self) -> usize {
        let mut all = 0;
        for v in 0..self.sites.len() {
            for k in 0..self.sites[v].len() {
                let id = self.sites[v][k];
                if let Some(b) = self.g.entities.building_mut(id).filter(|b| b.site.is_none()) {
                    b.to_release = 0;
                    all += 1;
                }
            }
            let open = self.sites[v].iter().filter(|&&s| !self.stands(s)).count();
            if open < OPEN {
                self.wishes(v, OPEN - open);
            }
        }
        all
    }

    fn people(&mut self, c: Pos, carriers: i32) {
        for (who, n) in [(settler::BUILDER, 40), (settler::DIGGER, 4), (settler::CARRIER, carriers)] {
            for _ in 0..n {
                let near = c.offset(self.random(3 * QUARTER), self.random(QUARTER));
                let at = self.g.free_cell_near(near).expect("a place");
                self.g.spawn_settler(1, who, at);
            }
        }
    }

    fn stock(&mut self, near: Pos, good: u8, mut n: u32) {
        for e in Spiral::get().up_to(20) {
            let p = near.offset(e.dx.into(), e.dy.into());
            let w = &self.g.world;
            let clear = |q: Pos| w.pile[w.idx(q)] == 0;
            if n > 0 && w.free(p) && w.flags[w.idx(p)] == 0 && w.deco[w.idx(p)] == 0 && clear(p) && (0..6).all(|d| clear(p.step(d))) {
                let k = n.min(8);
                self.g.create_pile(p, good, k as u8, PileRole::Storage, 0);
                n -= k;
            }
        }
        assert_eq!(n, 0, "room for the goods");
    }
}

impl Fields {
    /// Forests grow again, rock never becomes empty.
    fn renew(&self, g: &mut Game) {
        for &p in &self.trees {
            let i = g.world.idx(p);
            if g.world.deco[i] == 0 && g.world.map_obj[i] == 0 && g.world.pile[i] == 0 && g.world.flags[i] & !flag::WORK == 0 {
                g.plant_tree(p);
                g.world.deco_stage[i] = 3;
                g.world.resource[i] = wusel_game::nature::RES_WOOD | 1;
            }
        }
        for &p in &self.stones {
            let i = g.world.idx(p);
            if g.world.deco[i] == 0 && g.world.map_obj[i] == 0 && g.world.pile[i] == 0 && g.world.flags[i] & !flag::WORK == 0 {
                g.world.deco[i] = 124 + 11;
            }
            if g.world.deco[i] != 0 {
                g.world.resource[i] = 0x6C;
            }
        }
        for &(p, kind) in &self.ores {
            let i = g.world.idx(p);
            g.world.resource[i] = kind << 4 | 15;
        }
    }
}

/// Ticks between two looks at who lacks what.
const EVERY: u32 = 64;

/// What is measured on the way.
#[derive(Default)]
struct Watch {
    /// Transports: when they began, by carrier.
    under_way: BTreeMap<Id, (Id, Id, Pos)>,
    trips: u64,
    to_pile: u64,
    loaded: u64,
    /// Whoever lacks a good that is not even on its way while it lies somewhere, and how long.
    lacks: BTreeMap<(Id, u8), u32>,
    waits: Vec<u32>,
    longest: BTreeMap<String, u32>,
    idle: u64,
    samples: u64,
    /// What each site costs, and what it had got of that a tick ago.
    sites: BTreeMap<Id, ([u8; 3], [u8; 3])>,
    /// Sites that became houses, what they cost, and what lay there too much then: it is lost.
    ready: u32,
    cost: [u32; 3],
    lost: [u32; 3],
}

impl Watch {
    /// After each tick.
    fn too_much(&mut self, g: &Game) {
        for (id, (cost, got)) in std::mem::take(&mut self.sites) {
            if g.entities.building(id).is_some_and(|b| b.site.is_none()) {
                self.ready += 1;
                for k in 0..3 {
                    self.cost[k] += u32::from(cost[k]);
                    self.lost[k] += u32::from(got[k].saturating_sub(cost[k]));
                }
            }
        }
        for e in g.entities.iter().filter(|e| e.alive) {
            let Kind::Building(Building { site: Some(s), .. }) = &e.kind else { continue };
            let got = std::array::from_fn(|k| s.consumed[k] + g.entities.pile(s.piles[k]).map_or(0, |p| p.amount));
            self.sites.insert(e.id, (s.cost, got));
        }
    }

    /// After each pass.
    fn trips(&mut self, g: &Game) {
        let mut idle = 0;
        for e in g.entities.iter() {
            let Kind::Settler(s) = &e.kind else { continue };
            if !e.alive || s.stype != settler::CARRIER {
                continue;
            }
            match &s.activity {
                Activity::Job(run) if run.source != 0 && run.dest != 0 && run.good != 0 => {
                    let from = run.return_to.unwrap_or(e.pos);
                    let trip = (run.source, run.dest, from);
                    if self.under_way.get(&e.id) != Some(&trip) {
                        if let (Some(a), Some(b)) = (g.entities.get(run.source), g.entities.get(run.dest)) {
                            self.trips += 1;
                            self.to_pile += u64::from(from.dist(a.pos).unsigned_abs());
                            self.loaded += u64::from(a.pos.dist(b.pos).unsigned_abs());
                        }
                        self.under_way.insert(e.id, trip);
                    }
                }
                _ => {
                    self.under_way.remove(&e.id);
                    idle += u64::from(s.is_idle() && s.home == 0 && !s.strike);
                }
            }
        }
        self.idle += idle;
        self.samples += 1;
    }

    /// Every [`EVERY`] ticks.
    fn lacks(&mut self, g: &Game) {
        let mut now = BTreeSet::new();
        let mut there = BTreeSet::new();
        for e in g.entities.iter().filter(|e| e.alive) {
            if let Kind::Pile(p) = &e.kind {
                if p.available() > 0 && matches!(p.role, PileRole::Production | PileRole::Storage | PileRole::Anywhere | PileRole::Trade) {
                    there.insert((e.owner, g.eco_of(e.pos), p.good));
                }
            }
            let Kind::Building(b) = &e.kind else { continue };
            let mut look = |p: Id| {
                if let Some(p) = g.entities.pile(p).filter(|p| p.amount + p.coming == 0) {
                    now.insert((e.id, p.good));
                }
            };
            match &b.site {
                Some(s) if s.stage >= 4 => (0..3).filter(|&k| s.cost[k] > s.consumed[k]).for_each(|k| look(s.piles[k])),
                None if b.working && b.worker_inside => {
                    b.piles.iter().filter(|&&p| g.entities.pile(p).is_some_and(|p| p.role == PileRole::Deliver)).for_each(|&p| look(p));
                }
                _ => {}
            }
        }
        let over: Vec<_> = self.lacks.iter().filter(|(k, _)| !now.contains(k)).map(|(k, t)| (*k, *t)).collect();
        for (k, waited) in over {
            self.waits.push(waited);
            self.lacks.remove(&k);
        }
        for k in now {
            let Some(e) = g.entities.get(k.0) else { continue };
            // (whoever has no share of it does not wait in vain)
            let kind = g.entities.building(k.0).map_or(0, |b| wusel_game::ids::building::canonical(b.btype));
            let supply = &g.players[usize::from(e.owner) - 1].supply;
            let shared = supply.iter().any(|(s, w)| s.1 == k.1 && *w > 0);
            if shared && supply.get(&(kind, k.1)).is_none_or(|w| *w == 0) {
                continue;
            }
            let lies = there.contains(&(e.owner, g.entity_eco(k.0), k.1));
            let waited = self.lacks.entry(k).or_insert(0);
            *waited += if lies { EVERY } else { 0 };
            let site = g.entities.building(k.0).is_some_and(|b| b.site.is_some());
            let most = self.longest.entry(format!("{kind}{}/{}", if site { "*" } else { "" }, k.1)).or_default();
            *most = (*most).max(*waited);
        }
    }
}

/// Who does what (`HAUL_LOOK`, each minute).
fn look(g: &Game) {
    println!("--- tick {}", g.tick);
    let mut all: BTreeMap<String, u32> = BTreeMap::new();
    for e in g.entities.iter().filter(|e| e.alive) {
        let what = match &e.kind {
            Kind::Settler(s) => {
                let a = match &s.activity {
                    Activity::Job(r) => format!("job {} node {}", r.list, r.node),
                    a => format!("{a:?}").chars().take(24).collect(),
                };
                format!("settler {} {a} {:?} strike {}", s.stype, s.walker.state, s.strike)
            }
            Kind::Building(b) if b.site.is_some() => {
                let x = b.site.as_ref().unwrap();
                format!("site stage {} level {}/{} diggers {} builders {} came {}", x.stage, x.level_left, x.level_total, x.diggers.len(), x.builders.len(), x.digger_came)
            }
            Kind::Building(b) => {
                let piles: Vec<String> = b.piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| format!("{:?}:{}={}+{}-{}", p.role, p.good, p.amount, p.coming, p.leaving)).collect();
                format!("house {} {:?} working {} inside {} {piles:?}", b.btype, b.role, b.working, b.worker_inside)
            }
            Kind::Pile(p) => format!("pile {:?} {} eco {}", p.role, p.good, g.eco_of(e.pos) != 0),
            _ => "other".into(),
        };
        *all.entry(what).or_default() += 1;
    }
    for (what, n) in all {
        println!("{n:4} {what}");
    }
}

/// Bars per minute of many smelters, after ten minutes to get going.
fn coal(mut t: Town, smelters: usize, carriers: i32, minutes: u32, order: &str) {
    let mid = Pos::new(128, 128);
    for (k, good) in [good::COAL, good::IRONORE].into_iter().enumerate() {
        t.stock(mid.offset(8 * k as i32 - 4, 0), good, 8 * 12);
    }
    for i in 0..smelters as i32 {
        t.house("SMELTIRON", mid.offset(i * 37 % 100 - 50, i * 23 % 80 - 40));
    }
    for _ in 0..carriers {
        let near = mid.offset(t.random(60) - 30, t.random(60) - 30);
        let at = t.g.free_cell_near(near).expect("a place");
        t.g.spawn_settler(1, settler::CARRIER, at);
    }
    let g = &mut t.g;
    g.prof = Some(Default::default());
    let mut before = 0;
    for tick in 1..=(10 + minutes) * 60 * TICKS_PER_SECOND {
        g.step(&[]);
        if tick % 16 == 0 {
            // nothing runs out, and the bars are gone at once
            let piles: Vec<Id> = g.entities.iter().filter(|e| e.alive && matches!(e.kind, Kind::Pile(_))).map(|e| e.id).collect();
            for p in piles {
                match g.entities.pile_mut(p) {
                    Some(p) if p.role == PileRole::Storage => p.amount = 8,
                    Some(p) if p.role == PileRole::Production => p.amount = p.leaving,
                    _ => {}
                }
            }
        }
        if tick == 10 * 60 * TICKS_PER_SECOND {
            before = g.players[0].produced[good::IRONBAR as usize];
        }
    }
    let bars = g.players[0].produced[good::IRONBAR as usize] - before;
    let pass = g.prof.as_ref().map(|p| p[6]).unwrap_or_default().as_secs_f64() * 1000.0 / f64::from((10 + minutes) * 60 * TICKS_PER_SECOND / 16);
    println!("coal order={order} smelters={smelters} carriers={carriers} bars_per_minute={:.1} pass={pass:.3}", f64::from(bars) / f64::from(minutes));
}

fn run(mut g: Game, mut town: Option<Town>, villages: i32, minutes: u32, name: &str) {
    let ticks = minutes * 60 * TICKS_PER_SECOND;
    let mut w = Watch::default();
    let mut out = format!("{name} seed={}", std::env::var("SEED").unwrap_or_else(|_| "1".into()));
    // houses that stand, per village and in all
    let marks: Vec<usize> = [1, 10, 25, 50].iter().map(|n| n * villages.max(1) as usize).chain([1]).collect();
    let mut stand = 0;
    let mut when: BTreeMap<usize, u32> = BTreeMap::new();
    g.prof = Some(Default::default());
    let begin = Instant::now();
    let mut worst = Duration::ZERO;
    for t in 1..=ticks {
        let before = g.prof.as_ref().map(|p| p[6]).unwrap_or_default();
        g.step(&[]);
        worst = worst.max(g.prof.as_ref().map(|p| p[6]).unwrap_or_default() - before);
        w.too_much(&g);
        if g.tick % 16 == 15 {
            w.trips(&g);
        }
        if t % EVERY == 0 {
            w.lacks(&g);
        }
        if std::env::var_os("HAUL_LOOK").is_some() && t % (60 * TICKS_PER_SECOND) == 0 {
            look(&g);
        }
        if let Some(town) = town.as_mut().filter(|_| t % 64 == 0) {
            std::mem::swap(&mut town.g, &mut g);
            stand = town.go_on();
            if t % 192 == 0 {
                town.fields.renew(&mut town.g);
            }
            std::mem::swap(&mut town.g, &mut g);
            for &m in marks.iter().filter(|&&m| stand >= m) {
                when.entry(m).or_insert(t);
            }
        }
        if t % (15 * 60 * TICKS_PER_SECOND) == 0 || t == ticks {
            let sum = |goods: &[&str]| -> u32 {
                let of = |n: &&str| g.rules().names().g(&format!("GOOD_{n}")) as usize;
                goods.iter().map(|n| g.players.iter().map(|p| p.produced[of(n)]).sum::<u32>()).sum()
            };
            let all: u32 = g.players.iter().map(|p| p.produced.iter().sum::<u32>()).sum();
            let count = |site: bool| g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Building(b) if b.site.is_some() == site)).count();
            let people = g.entities.iter().filter(|e| e.alive && matches!(e.kind, Kind::Settler(_))).count();
            let m = t / 60 / TICKS_PER_SECOND;
            out += &format!(
                " all{m}={all} built{m}={stand} boards{m}={} stone{m}={} food{m}={} bars{m}={} tools{m}={} weapons{m}={} houses{m}={} sites{m}={} people{m}={people}",
                sum(&["BOARD"]),
                sum(&["STONE"]),
                sum(&["BREAD", "MEAT", "FISH"]),
                sum(&["IRONBAR", "GOLDBAR"]),
                sum(&["AXE", "PICKAXE", "SAW", "SCYTHE", "ROD", "HAMMER", "SHOVEL"]),
                sum(&["SWORD", "BOW", "ARMOR", "BATTLEAXE", "BLOWGUN", "BACKPACKCATAPULT"]),
                count(false),
                count(true),
            );
        }
    }
    for m in marks {
        out += &format!(" t{m}={}", when.get(&m).map_or("-".into(), |t| (t / TICKS_PER_SECOND).to_string()));
    }
    let open: Vec<u32> = w.lacks.values().copied().collect();
    w.waits.extend(open);
    w.waits.retain(|&t| t > 0);
    w.waits.sort_unstable();
    let at = |per: usize| w.waits.get(w.waits.len().saturating_sub(1) * per / 100).copied().unwrap_or(0) / TICKS_PER_SECOND;
    let mean = w.waits.iter().map(|&x| u64::from(x)).sum::<u64>() / w.waits.len().max(1) as u64 / u64::from(TICKS_PER_SECOND);
    let trips = w.trips.max(1);
    let mut longest: Vec<_> = w.longest.iter().map(|(k, w)| (w / TICKS_PER_SECOND, k)).collect();
    longest.sort_by_key(|x| std::cmp::Reverse(x.0));
    let three = |n: [u32; 3]| n.map(|n| n.to_string()).join(",");
    out += &format!(" ready={} cost={} lost={}", w.ready, three(w.cost), three(w.lost));
    out += &format!(" longest={}", longest.iter().take(4).map(|(w, k)| format!("{k}:{w}")).collect::<Vec<_>>().join(","));
    let pass = g.prof.as_ref().map(|p| p[6]).unwrap_or_default().as_secs_f64() * 1000.0 / f64::from(ticks / 16);
    println!(
        "{out} waitmean={mean} wait95={} wait99={} waitmax={} trips={} topile={:.1} loaded={:.1} idle={:.0} pass={pass:.3} worst={:.2} tick={:.3} secs={:.0}",
        at(95),
        at(99),
        at(100),
        w.trips,
        w.to_pile as f64 / trips as f64,
        w.loaded as f64 / trips as f64,
        w.idle as f64 / w.samples.max(1) as f64,
        worst.as_secs_f64() * 1000.0,
        begin.elapsed().as_secs_f64() * 1000.0 / f64::from(ticks),
        begin.elapsed().as_secs_f64(),
    );
}
