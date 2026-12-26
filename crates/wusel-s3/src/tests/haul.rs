// SPDX-License-Identifier: GPL-3.0-or-later

//! The balanced order of transports. The bench: a made-up settlement on a plain; each village has
//! a hundred planks, a hundred stones, fifty sites, and houses for wood, food and metal.
//! `ORDER=0|1 VILLAGES=1 CARRIERS=40 MINUTES=60 cargo test --release -p wusel-s3 haul_bench -- --ignored --nocapture`

use super::*;
use crate::geo::rings;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

const QUARTER: i32 = 46;
/// Sites a village begins with, and those it always has.
const SITES: usize = 50;
const OPEN: usize = 15;

struct Town {
    s: State,
    /// Sites and houses that were sites, by village.
    sites: Vec<Vec<BuildingId>>,
    corners: Vec<Pos>,
    height: i32,
    rnd: Rnd,
    trees: Vec<Pos>,
    stones: Vec<Pos>,
    ores: Vec<(Pos, Resource)>,
}

struct Rnd(u32);

impl Rnd {
    fn below(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.0 >> 16) as i32) % n
    }
}

fn town(order: u8, people_kind: People, villages: i32, carriers: i32) -> Town {
    use BuildingKind::*;
    let height = if villages > 14 { 58 } else { 80 };
    let columns = ((f64::from(villages).sqrt() * 0.75).ceil() as i32).max(1);
    let rows = (villages + columns - 1) / columns;
    let size = (columns * 3 * QUARTER + 40).max(rows * height + 40).max(200);
    let corner = |v: i32| at(20 + v % columns * 3 * QUARTER, 20 + v / columns * height);
    let (mut trees, mut stones, mut ores, mut water) = (Vec::new(), Vec::new(), Vec::new(), BTreeSet::new());
    for v in 0..villages {
        let (wood, food, rock) = (corner(v), corner(v).plus((QUARTER, 0)), corner(v).plus((2 * QUARTER, 0)));
        trees.extend(rings(wood.plus((8, 8)), 0, 7).filter(|p| (p.x + 2 * p.y) % 4 == 0));
        stones.extend(rings(wood.plus((36, 8)), 0, 5).filter(|p| (p.x + 2 * p.y) % 4 == 0));
        water.extend(rings(food.plus((22, 6)), 0, 3).map(|p| p.xy()));
        for (dx, kind) in [(10, Resource::Coal), (23, Resource::IronOre), (36, Resource::GoldOre)] {
            ores.extend(rings(rock.plus((dx, 9)), 0, 7).map(|p| (p, kind)));
        }
    }
    let rock: BTreeMap<_, _> = ores.iter().map(|&(p, r)| (p.xy(), r)).collect();
    let land = S3Ground::new(size, size, 1, |p| match rock.get(&p.xy()) {
        Some(&resource) => Tile { landscape: Landscape::Mountain, resource, amount: 127, height: 0 },
        None if water.contains(&p.xy()) => Tile { landscape: Landscape::River1, ..Tile::default() },
        None => Tile::default(),
    });
    let players = vec![Player::new(people_kind, 0), Player::new(People::Asian, 1)];
    let mut s = State::new(land, players, Options { players_lose: false, last_team_wins: false, transport_order: order, ..Default::default() }, 7);
    let mut rnd = Rnd(2);
    s.with(|w| {
        w.take_tiles(0, &(4..size - 4).flat_map(|y| (4..size - 4).map(move |x| at(x, y))).collect::<Vec<_>>());
    });
    let corners = (0..villages).map(corner).collect();
    let mut t = Town { s, sites: vec![Vec::new(); villages as usize], corners, height, rnd: Rnd(std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1)), trees, stones, ores };
    t.renew();
    let s = &mut t.s;
    for (kind, target) in [(MovableKind::Bricklayer, 40 * villages), (MovableKind::Digger, 10 * villages)] {
        s.apply(0, &Command::SetProfessionLimit { at: corner(0), kind, relative: false, target }).unwrap();
    }
    s.with(|w| {
        let house = |w: &mut World<'_>, kind, near: Pos, r: i32, done: bool| {
            let p = rings(near, 0, r).find(|&p| w.can_build(0, kind, p))?;
            // whoever works there comes at once, so that the carriers stay carriers
            if let Some(who) = crate::data::building(people_kind, kind).and_then(|d| d.worker) {
                let p = rings(p, 6, 30).find(|&p| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody)?;
                w.add_movable(who, 0, p);
            }
            w.add_building(0, kind, p, done)
        };
        for v in 0..villages {
            let (wood, food, rock) = (corner(v), corner(v).plus((QUARTER, 0)), corner(v).plus((2 * QUARTER, 0)));
            for (q, houses) in [
                (wood, &[
                    (Lumberjack, 6, 17), (Lumberjack, 12, 18), (Lumberjack, 17, 12), (Lumberjack, 16, 5),
                    (Stonecutter, 30, 14), (Stonecutter, 36, 16), (Stonecutter, 41, 13),
                    (Sawmill, 22, 22), (Sawmill, 30, 24), (Stock, 14, 34),
                ][..]),
                (food, &[
                    (Waterworks, 18, 11), (Waterworks, 26, 11), (Farm, 8, 24), (Farm, 24, 34), (Farm, 38, 26),
                    (Mill, 22, 20), (Baker, 30, 18), (Baker, 14, 16), (PigFarm, 38, 14), (Slaughterhouse, 38, 38),
                ]),
                (rock, &[
                    (CoalMine, 10, 9), (CoalMine, 13, 12), (IronMine, 23, 9), (IronMine, 26, 12), (GoldMine, 36, 9),
                    (IronMelt, 14, 24), (IronMelt, 23, 24), (GoldMelt, 34, 24), (Toolsmith, 16, 34), (Weaponsmith, 26, 34),
                    (Stock, 38, 36),
                ]),
            ] {
                for &(kind, dx, dy) in houses {
                    house(w, kind, q.plus((dx, dy)), 24, true).unwrap_or_else(|| panic!("no place for {kind:?}"));
                }
            }
            let stock = |w: &mut World<'_>, near, good, n| (0..n).for_each(|_| _ = w.drop_good_near(near, good).expect("room"));
            stock(w, wood.plus((40, 32)), Good::Plank, 100);
            stock(w, wood.plus((34, 34)), Good::Stone, 100);
            for good in [Good::Axe, Good::Pick, Good::Saw, Good::Scythe, Good::FishingRod, Good::Hammer, Good::Blade] {
                stock(w, food.plus((6, 6)), good, 8);
            }
            for good in [Good::Bread, Good::Meat, Good::Fish, Good::Coal] {
                stock(w, food.plus((40, 6)), good, 16);
            }
        }
        for v in 0..villages {
            for (kind, n) in [(MovableKind::Bricklayer, 40), (MovableKind::Digger, 10), (MovableKind::Bearer, carriers)] {
                for _ in 0..n {
                    let near = corner(v).plus((rnd.below(3 * QUARTER), rnd.below(QUARTER)));
                    let p = rings(near, 0, 30).find(|&p| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody).expect("a place");
                    w.add_movable(kind, 0, p);
                }
            }
        }
    });
    (0..villages as usize).for_each(|v| t.wishes(v, SITES));
    t
}

impl Town {
    /// The player wants more houses, all at once. They stay empty: as many people as before.
    fn wishes(&mut self, village: usize, n: usize) {
        use BuildingKind::*;
        let want = [SmallResidence, MediumResidence, SmallResidence, BigResidence, MediumResidence];
        for _ in 0..n {
            let kind = want[self.sites[village].len() % want.len()];
            for _ in 0..20 {
                let near = self.corners[village].plus((self.rnd.below(3 * QUARTER), 4 + self.rnd.below(self.height - 4)));
                let placed = self.s.with(|w| {
                    let p = rings(near, 0, 8).find(|&p| w.can_build(0, kind, p))?;
                    let id = w.add_building(0, kind, p, false)?;
                    if let Some(Part::Residence(r)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
                        r.settlers = u8::MAX;
                    }
                    Some(id)
                });
                if let Some(id) = placed.flatten() {
                    self.sites[village].push(id);
                    break;
                }
            }
        }
    }

    /// Now and then; returns how many houses were built.
    fn go_on(&mut self) -> usize {
        let mut all = 0;
        for v in 0..self.sites.len() {
            let stand = |id: &&BuildingId| self.s.buildings.get(**id).is_some_and(|b| b.is_finished());
            let done = self.sites[v].iter().filter(stand).count();
            all += done;
            let open = self.sites[v].len() - done;
            if open < OPEN {
                self.wishes(v, OPEN - open);
            }
        }
        all
    }

    /// Forests grow again, rock never becomes empty.
    fn renew(&mut self) {
        let Town { s, trees, stones, ores, .. } = self;
        if let Some(land) = s.land_mut() {
            trees.iter().for_each(|&p| _ = land.put_tree(p));
            stones.iter().for_each(|&p| _ = land.put_stone(p, 12));
        }
        s.with(|w| ores.iter().for_each(|&(p, r)| w.g.set_resource(p, r, 127)));
    }
}

/// What the sites have got of a good, with what is in the houses that already stand there.
fn brought(t: &mut Town, good: Good) -> u32 {
    let Town { s, sites, .. } = t;
    s.with(|w| {
        let open = w.s.economy.requests.iter().filter(|(_, r)| r.missing.is_some() && r.good == good);
        let lies: u32 = open.map(|(_, r)| u32::from(r.used) + u32::from(w.stack_size(r.at, good))).sum();
        let stand = sites.iter().flatten().filter_map(|&id| w.s.buildings.get(id)).filter(|b| b.is_finished());
        lies + stand.map(|b| w.s.numbers.cost(People::Roman, b.kind, good)).sum::<u32>()
    })
    .unwrap()
}

/// Planks and stones at the sites after some minutes, with this good moved to a place of the list.
fn planks_and_stones(order: u8, moved: Option<(Good, usize)>) -> (u32, u32) {
    let mut t = town(order, People::Roman, 1, 10);
    let s = &mut t.s;
    if let Some((good, to)) = moved {
        let mut list = s.with(|w| w.partition(w.partition_at(at(30, 30))).unwrap().settings.priorities.clone()).unwrap();
        list.retain(|&g| g != good);
        list.insert(to.min(list.len()), good);
        s.apply(0, &Command::SetGoodPriorities { at: at(30, 30), order: list }).unwrap();
    }
    run(s, 240);
    check(s);
    (brought(&mut t, Good::Plank), brought(&mut t, Good::Stone))
}

#[test]
fn planks_and_stones_come_side_by_side() {
    let (planks, stones) = planks_and_stones(0, None);
    let (p, q) = planks_and_stones(1, None);
    println!("planks and stones after four minutes: {planks} and {stones} in the original, {p} and {q} balanced");
    assert!(q > stones && q * 4 > p && p * 4 > q);
    assert!(p + q >= planks + stones);
}

#[test]
fn what_the_player_moves_up_is_carried_more() {
    let first = planks_and_stones(1, Some((Good::Stone, 0))).1;
    let later = planks_and_stones(1, Some((Good::Stone, 8))).1;
    println!("stones after four minutes: {first} when they are first, {later} at the ninth place");
    assert!(first > later && later > 0);
}

fn balanced() -> Options {
    Options { players_lose: false, transport_order: 1, ..Default::default() }
}

#[test]
fn saving_while_goods_wait() {
    let mut s = town(1, People::Egyptian, 1, 8).s;
    for part in 0..6 {
        run(&mut s, 20);
        let mut loaded = State::load(&s.save()).unwrap();
        run(&mut s, 10);
        run(&mut loaded, 10);
        assert_eq!((loaded.hash(), loaded.quick_hash()), (s.hash(), s.quick_hash()), "part {part}");
        s = loaded;
    }
}

#[test]
fn random_commands_with_the_balanced_order() {
    std::thread::scope(|s| (0..4).for_each(|i| _ = s.spawn(move || chaos_with(300 + i, balanced()))));
}

#[test]
#[ignore]
fn haul_bench() {
    let number = |name: &str, usual: i32| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let (order, villages, carriers, minutes) = (number("ORDER", 0), number("VILLAGES", 1), number("CARRIERS", 40), number("MINUTES", 60) as u32);
    let people_kind = People::ALL[number("PEOPLE", 0) as usize];
    let mut t = town(order as u8, people_kind, villages, carriers);
    let mut out = format!("s3 order={order} people={people_kind:?} villages={villages} carriers={carriers} seed={}", number("SEED", 1));
    let marks: Vec<usize> = [1, 10, 25, 50].iter().map(|n| n * villages as usize).chain([1]).collect();
    let mut when: BTreeMap<usize, u32> = BTreeMap::new();
    let mut under_way: BTreeMap<u32, (Key, Key)> = BTreeMap::new();
    let (mut trips, mut to_pile, mut loaded, mut idle, mut samples) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut lacks: BTreeMap<(BuildingId, Good), u32> = BTreeMap::new();
    let mut waits: Vec<u32> = Vec::new();
    let mut longest: BTreeMap<String, u32> = BTreeMap::new();
    let mut stand = 0;
    let (begin, mut worst) = (Instant::now(), Duration::ZERO);
    for tick in 1..=minutes * 60 * 40 {
        let b = Instant::now();
        t.s.step();
        worst = worst.max(b.elapsed());
        if tick % 400 == 0 {
            t.renew();
        }
        if tick % 10 == 0 {
            let e = &t.s.economy;
            let mut now = BTreeMap::new();
            for m in t.s.movables.iter() {
                let Job::Bearer(b) = &m.job else { continue };
                let (Some(offer), Some(request)) = (b.errand.offer(), b.errand.request()) else { continue };
                now.insert(m.id.0, (offer, request));
                if under_way.get(&m.id.0) != Some(&(offer, request))
                    && let (Some(o), Some(r)) = (e.offers.get(offer), e.requests.get(request))
                {
                    trips += 1;
                    to_pile += m.pos.distance(o.at) as u64;
                    loaded += o.at.distance(r.at) as u64;
                }
            }
            under_way = now;
            idle += e.partitions.iter().map(|p| p.idle_bearers() as u64).sum::<u64>();
            samples += 1;
        }
        if tick % 200 == 0 {
            // who lacks a good that is not even on its way, and whether it lies somewhere
            let mut now = BTreeMap::new();
            t.s.with(|w| {
                let there: BTreeSet<(PartitionId, Good)> = w.s.economy.offers.iter().filter(|(_, o)| o.amount > o.promised).map(|(_, o)| (w.partition_at(o.at), o.good)).collect();
                for (_, r) in w.s.economy.requests.iter() {
                    let wanted = r.missing.is_none_or(|m| m > r.coming) && r.stock.is_none();
                    // (whoever has no share of it does not wait in vain)
                    let kind = if r.missing.is_some() { crate::economy::settings::SITES } else { r.kind };
                    let shares = w.partition(w.partition_at(r.at)).and_then(|p| p.settings.distribution(r.good));
                    if shares.is_some_and(|s| s.get(kind) == 0) {
                        continue;
                    }
                    let works = r.missing.is_some() || w.s.buildings.get(r.building).is_some_and(|b| b.worker.is_some());
                    if wanted && works && r.coming == 0 && w.stack_size(r.at, r.good) == 0 {
                        now.insert((r.building, r.good), there.contains(&(w.partition_at(r.at), r.good)));
                    }
                }
            });
            for (k, waited) in &lacks {
                let who = t.s.buildings.get(k.0).map(|b| format!("{:?}{}", b.kind, if b.is_finished() { "" } else { "*" })).unwrap_or_default();
                let most = longest.entry(format!("{who}/{:?}", k.1)).or_default();
                *most = (*most).max(*waited);
            }
            lacks.retain(|k, waited| {
                let still = now.contains_key(k);
                if !still {
                    waits.push(*waited);
                }
                still
            });
            now.into_iter().for_each(|(k, lies)| *lacks.entry(k).or_insert(0) += if lies { 200 } else { 0 });
            stand = t.go_on();
            for &m in marks.iter().filter(|&&m| stand >= m) {
                when.entry(m).or_insert(tick);
            }
        }
        if tick % (15 * 2400) == 0 || tick == minutes * 2400 {
            let produced = &t.s.players[0].statistics.produced;
            let sum = |goods: &[Good]| goods.iter().map(|g| produced[g.index()]).sum::<u32>();
            let count = |done: bool| t.s.buildings.iter().filter(|b| b.is_finished() == done).count();
            let m = tick / 2400;
            out += &format!(
                " all{m}={} built{m}={stand} boards{m}={} stone{m}={} food{m}={} bars{m}={} tools{m}={} weapons{m}={} houses{m}={} sites{m}={} people{m}={}",
                produced.iter().sum::<u32>(),
                sum(&[Good::Plank]),
                sum(&[Good::Stone]),
                sum(&[Good::Bread, Good::Meat, Good::Fish]),
                sum(&[Good::Iron, Good::Gold]),
                sum(&Good::TOOLS),
                sum(&Good::WEAPONS),
                count(true),
                count(false),
                t.s.movables.len(),
            );
        }
    }
    for m in marks {
        out += &format!(" t{m}={}", when.get(&m).map_or("-".into(), |t| (t / 40).to_string()));
    }
    let end = minutes * 2400;
    let mut longest: Vec<_> = longest.into_iter().map(|(k, w)| (w / 40, k)).collect();
    longest.sort_by_key(|x| std::cmp::Reverse(x.0));
    longest.truncate(4);
    out += &format!(" longest={}", longest.iter().map(|(w, k)| format!("{k}:{w}")).collect::<Vec<_>>().join(","));
    waits.extend(lacks.values().copied());
    waits.retain(|&t| t > 0);
    waits.sort_unstable();
    let share = |per: usize| waits.get(waits.len().saturating_sub(1) * per / 100).copied().unwrap_or(0) / 40;
    let mean = waits.iter().map(|&x| u64::from(x)).sum::<u64>() / waits.len().max(1) as u64 / 40;
    let n = trips.max(1) as f64;
    println!(
        "{out} waitmean={mean} wait95={} wait99={} waitmax={} trips={trips} topile={:.1} loaded={:.1} idle={:.0} worst={:.2} tick={:.4} secs={:.0}",
        share(95),
        share(99),
        share(100),
        to_pile as f64 / n,
        loaded as f64 / n,
        idle as f64 / samples.max(1) as f64,
        worst.as_secs_f64() * 1000.0,
        begin.elapsed().as_secs_f64() * 1000.0 / f64::from(end),
        begin.elapsed().as_secs_f64(),
    );
    check(&mut t.s);
}
