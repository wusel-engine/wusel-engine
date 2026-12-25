// SPDX-License-Identifier: GPL-3.0-or-later

//! Why goods lie about in a town of Settlers IV: every good that somebody puts down on his way is
//! counted, with the reason and the place.
//!
//! `dropped <seed of the land> <size> <players> <minutes> [level of the computer players] [preset 0 to 2] [style] [towns]`
//!
//! With `towns` as the last word every town is described at each of the twelve times, to see what
//! an economy lacks: people, houses (all, those standing still by order, those without a worker, how
//! busy they were), sites (all, stopped, and what they wait for), stock, what is asked for, and what
//! was made since the last time.
//!
//! Reasons: `gone` (the place it was meant for is no more), `stopped` (the site is not worked at for
//! now), `coarse` (no way at all), `fine` (there is a way, but not the next piece of it), `other`.

use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_game::entity::{Activity, Kind, PileRole};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::path::{WalkerKind, coarse_path, fine_path};
use wusel_match::ai::{Computer, Crew, S4_OWN};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook, files};

struct Carried {
    good: u8,
    dest: u32,
    building: u32,
    target: Pos,
    pos: Pos,
    owner: u8,
}

fn carriers(g: &Game) -> BTreeMap<u32, Carried> {
    let on_the_way = g.entities.iter().filter(|e| e.alive).filter_map(|e| {
        let Kind::Settler(s) = &e.kind else { return None };
        let Activity::Job(run) = &s.activity else { return None };
        if s.carrying == 0 || run.return_to.is_none() {
            return None;
        }
        let dest = g.entities.get(run.dest)?;
        let building = g.entities.pile(run.dest)?.building;
        Some((e.id, Carried { good: s.carrying, dest: run.dest, building, target: dest.pos, pos: e.pos, owner: e.owner }))
    });
    on_the_way.collect()
}

/// Goods lying about, by player: how many, and the most within ten steps of one place.
fn lying(g: &Game) -> (u32, u32, Pos) {
    let all: Vec<(Pos, u32)> = g.entities.iter().filter(|e| e.alive).filter_map(|e| match &e.kind {
        Kind::Pile(p) if p.role == PileRole::Anywhere => Some((e.pos, p.amount.into())),
        _ => None,
    }).collect();
    let near = |p: Pos| all.iter().filter(|(q, _)| q.dist(p) <= 10).map(|(_, n)| n).sum::<u32>();
    let most = all.iter().map(|(p, _)| (near(*p), *p)).max_by_key(|(n, _)| *n).unwrap_or((0, Pos::default()));
    (all.iter().map(|(_, n)| n).sum(), most.0, most.1)
}

fn reason(g: &Game, c: &Carried) -> &'static str {
    if g.entities.pile(c.dest).is_none() {
        return "gone";
    }
    if g.entities.building(c.building).is_some_and(|b| b.site.is_some() && !b.working) {
        return "stopped";
    }
    let (w, t) = (&g.world, g.tiling());
    let kind = WalkerKind::Worker { owner: c.owner };
    let Some(way) = coarse_path(w, t, kind, c.pos, c.target, false) else { return "coarse" };
    let nobody = |_: Pos| None;
    let mut at = c.pos;
    for p in way {
        // (the next piece only; a way that is longer than the window of the search is looked for in parts)
        if at.dist(p) > 40 {
            break;
        }
        if at != p && fine_path(w, t, kind, &nobody, at, p).is_none() {
            return "fine";
        }
        at = p;
    }
    "other"
}

/// `GOOD_BOARD` is `board`.
fn short(table: &[(i32, &'static str)], n: usize) -> String {
    let name = wusel_formats::defines::name(table, n as i32).unwrap_or("?");
    name.split_once('_').map_or(name, |n| n.1).to_lowercase()
}

/// What a town has and lacks. `made`: what it had made by the last time.
fn town(g: &Game, owner: u8, made: &mut Vec<u32>) -> String {
    use wusel_formats::defines::{BUILDING_TYPES, GOODS, SETTLER_TYPES};
    use wusel_game::ai::eco::Entry;
    #[derive(Default)]
    struct Houses {
        all: u32,
        still: u32,
        nobody: u32,
        busy: u32,
        asked: u32,
    }
    let (mut people, mut idle) = (BTreeMap::<u16, u32>::new(), 0);
    let (mut houses, mut sites) = (BTreeMap::<u16, Houses>::new(), BTreeMap::<u16, (u32, u32)>::new());
    let (mut stock, mut lies, mut lacks) = (BTreeMap::<u8, u32>::new(), 0, [0u32; 3]);
    for e in g.entities.iter().filter(|e| e.alive && e.owner == owner) {
        match &e.kind {
            Kind::Settler(s) => {
                *people.entry(s.stype).or_default() += 1;
                idle += u32::from(s.stype == 1 && matches!(s.activity, Activity::Idle));
            }
            Kind::Building(b) => match &b.site {
                Some(x) => {
                    let n = sites.entry(b.btype).or_default();
                    (n.0, n.1) = (n.0 + 1, n.1 + u32::from(!b.working));
                    (0..3).for_each(|i| lacks[i] += u32::from(x.cost[i].saturating_sub(x.consumed[i])));
                }
                None => {
                    let h = houses.entry(b.btype).or_default();
                    h.all += 1;
                    h.still += u32::from(!b.working);
                    h.nobody += u32::from(b.worker == 0);
                    h.busy += b.history.count_ones();
                    h.asked += u32::from(b.history_len);
                }
            },
            Kind::Pile(p) if matches!(p.role, PileRole::Anywhere | PileRole::Storage | PileRole::Production | PileRole::Trade) => {
                *stock.entry(p.good).or_default() += u32::from(p.amount);
                lies += u32::from(p.role == PileRole::Anywhere) * u32::from(p.amount);
            }
            _ => {}
        }
    }
    let state = &g.players[usize::from(owner) - 1];
    made.resize(state.produced.len(), 0);
    let new: Vec<String> = state.produced.iter().zip(made.iter()).enumerate().filter(|(_, (a, b))| a > b).map(|(n, (a, b))| format!("{} {}", short(GOODS, n), a - b)).collect();
    made.clone_from(&state.produced);
    let mut asked = BTreeMap::<usize, u32>::new();
    for (good, all) in g.requests.iter().enumerate() {
        let n = all.iter().filter(|id| g.entities.get(**id).is_some_and(|e| e.alive && e.owner == owner)).count();
        if n > 0 {
            asked.insert(good, n as u32);
        }
    }
    let list = |all: Vec<String>| all.join(", ");
    let house = |(t, h): (&u16, &Houses)| {
        let mut s = format!("{} {}", short(BUILDING_TYPES, usize::from(*t)), h.all);
        for (n, what) in [(h.still, "still"), (h.nobody, "empty")] {
            if n > 0 {
                s += &format!(" {n} {what}");
            }
        }
        if h.asked > 0 {
            s += &format!(" {}%", 100 * h.busy / h.asked);
        }
        s
    };
    let mind = g.ai.players.get(usize::from(owner) - 1).and_then(|p| p.eco.as_ref()).map_or(String::new(), |e| {
        let paused = e.entries.iter().filter(|(_, x)| matches!(x, Entry::Controller(c) if c.paused)).count();
        // (1: it waits for a permission, 2: for the ground, 4: it is there, 5: it was stopped)
        let site = |x: &Entry| if let Entry::Site(s) = x { Some(format!("{} {}", short(BUILDING_TYPES, usize::from(s.btype)), s.state)) } else { None };
        let sites: Vec<String> = e.entries.iter().filter_map(|(_, x)| site(x)).collect();
        let wants = e.requests.len();
        let job = e.job.as_ref().map(|j| (j.kind, j.steps.iter().map(|t| short(BUILDING_TYPES, usize::from(*t))).collect::<Vec<_>>()));
        let without: Vec<String> = e.no_place.iter().map(|(t, _)| short(BUILDING_TYPES, usize::from(*t))).collect();
        // what each manager waits for: goods and raw materials, and new land
        let waits = |x: &Entry| match x {
            Entry::Material { good, state, pending, exp, .. } if *state > 0 || pending.is_some() || *exp > 0 => {
                Some(format!("{} {state}{}{}", short(GOODS, usize::from(*good)), if pending.is_some() { " asks" } else { "" }, if *exp > 0 { " land" } else { "" }))
            }
            Entry::Expand(x) => Some(format!("land for {}{}", x.code, if x.pending.is_some() { " asks" } else { "" })),
            _ => None,
        };
        let waits: Vec<String> = e.entries.iter().filter_map(|(_, x)| waits(x)).collect();
        format!("alert {} since {}, {paused} controllers paused, sites {sites:?}, {wants} requests, wanted {:?}, job {job:?}, no place for {without:?}, managers {waits:?}", e.alert, e.alert_since, e.wanted.map(|w| short(BUILDING_TYPES, usize::from(w.0))))
    });
    let land = g.world.owner.iter().filter(|o| **o == owner).count();
    [
        format!("player {owner} tribe {} land {land} beds {} least carriers {}", state.tribe, state.beds, state.min_carriers),
        format!("people: {idle} idle; {}", list(people.iter().map(|(t, n)| format!("{} {n}", short(SETTLER_TYPES, usize::from(*t)))).collect())),
        format!("houses: {}", list(houses.iter().map(house).collect())),
        format!("sites (all/stopped): {}; still to bring {lacks:?}", list(sites.iter().map(|(t, n)| format!("{} {}/{}", short(BUILDING_TYPES, usize::from(*t)), n.0, n.1)).collect())),
        format!("stock: {}; {lies} of it lie about", list(stock.iter().map(|(t, n)| format!("{} {n}", short(GOODS, usize::from(*t)))).collect())),
        format!("asked for: {}", list(asked.iter().map(|(t, n)| format!("{} {n}", short(GOODS, *t))).collect())),
        format!("made: {}", list(new)),
        format!("mind: {mind}"),
    ]
    .join("\n      ")
}

/// Why nobody brings what is asked for although somebody has nothing to do: the parts of the land,
/// and for some of those who wait which goods and which carrier would be the next, and what is wrong
/// with the way.
fn waiting(g: &Game, owner: u8) -> Vec<String> {
    const BOARD_STONE_GOLD: [usize; 3] = [0, 1, 2];
    #[derive(Default)]
    struct Part {
        idle: u32,
        strike: u32,
        carry: u32,
        goods: u32,
        houses: u32,
        sites: u32,
    }
    let (w, t) = (&g.world, g.tiling());
    let mut parts = BTreeMap::<u32, Part>::new();
    let mut open: Vec<(u32, u8)> = Vec::new();
    let materials = {
        use wusel_formats::defines::GOODS;
        let find = |n: &str| GOODS.iter().find(|(_, name)| *name == n).map_or(0, |x| x.0 as u8);
        [find("GOOD_BOARD"), find("GOOD_STONE"), find("GOOD_GOLDBAR")]
    };
    for e in g.entities.iter().filter(|e| e.alive && e.owner == owner) {
        let part = parts.entry(if matches!(e.kind, Kind::Building(_)) { g.entity_eco(e.id) } else { g.eco_of(e.pos) }).or_default();
        match &e.kind {
            Kind::Settler(s) if s.stype == 1 => {
                part.strike += u32::from(s.strike);
                part.idle += u32::from(s.is_idle() && !s.strike && s.carrying == 0 && s.home == 0);
                part.carry += u32::from(!s.is_idle());
            }
            Kind::Pile(p) if matches!(p.role, PileRole::Anywhere | PileRole::Production | PileRole::Storage) => part.goods += u32::from(p.available()),
            Kind::Building(b) => match &b.site {
                Some(x) => {
                    part.sites += 1;
                    for k in BOARD_STONE_GOLD {
                        let there = g.entities.pile(x.piles[k]).map_or(0, |p| p.amount + p.coming);
                        if x.cost[k] > x.consumed[k].saturating_add(there) {
                            open.push((e.id, materials[k]));
                        }
                    }
                }
                None => {
                    part.houses += 1;
                    open.extend(b.piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| p.role == PileRole::Deliver && p.amount + p.coming < 2).map(|p| (e.id, p.good)));
                }
            },
            _ => {}
        }
    }
    let mut out: Vec<String> = parts.iter().map(|(n, p)| format!("part {n}: {} idle, {} at work, {} on strike, {} goods, {} houses, {} sites", p.idle, p.carry, p.strike, p.goods, p.houses, p.sites)).collect();
    // goods a pile waits for or keeps for somebody although nobody is on his way for it
    let (mut to, mut out_of) = (BTreeMap::<u32, u8>::new(), BTreeMap::<u32, u8>::new());
    for s in g.entities.iter().filter(|e| e.alive).filter_map(|e| if let Kind::Settler(s) = &e.kind { Some(s) } else { None }) {
        match &s.activity {
            Activity::Job(run) => {
                *to.entry(run.dest).or_default() += 1;
                *out_of.entry(run.source).or_default() += u8::from(s.carrying == 0);
            }
            Activity::Convert { tool_pile, .. } => *out_of.entry(*tool_pile).or_default() += 1,
            _ => {}
        }
    }
    let of = |all: &BTreeMap<u32, u8>, id: u32| all.get(&id).copied().unwrap_or(0);
    let ghosts: Vec<String> = g.entities.iter().filter(|e| e.alive && e.owner == owner).filter_map(|e| {
        let p = g.entities.pile(e.id)?;
        let house = g.entities.building(p.building).map_or(0, |b| b.btype);
        (p.coming > of(&to, e.id) || p.leaving > of(&out_of, e.id))
            .then(|| format!("{} at {},{} ({:?} of {house}) has {}, coming {} of {}, leaving {} of {}", p.good, e.pos.x, e.pos.y, p.role, p.amount, of(&to, e.id), p.coming, of(&out_of, e.id), p.leaving))
    }).collect();
    if !ghosts.is_empty() {
        out.push(format!("{} piles wait for nobody: {}", ghosts.len(), ghosts[..ghosts.len().min(6)].join("; ")));
    }
    let mut shown = 0;
    for (b, good) in open {
        let (Some(e), Some(x)) = (g.entities.get(b), g.entities.building(b)) else { continue };
        let part = g.entity_eco(b);
        let Some(pile) = g.nearest_offered_pile(owner, part, good, e.pos, 0) else { continue };
        let from = g.entities.get(pile).unwrap().pos;
        let asks = g.requests[usize::from(good)].contains(&b);
        let Some(c) = g.nearest_free(owner, part, 1, from) else { continue };
        let who = g.entities.get(c).unwrap().pos;
        let kind = WalkerKind::Worker { owner };
        let way = |a: Pos, z: Pos| {
            let Some(way) = coarse_path(w, t, kind, a, z, false) else { return "no way" };
            let nobody = |_: Pos| None;
            match way.first() {
                Some(p) if a != *p && a.dist(*p) <= 40 && fine_path(w, t, kind, &nobody, a, *p).is_none() => "no first step",
                _ => "a way",
            }
        };
        // (to where it is put down: the middle of a house that stands is never free)
        let input = x.piles.iter().chain(x.site.iter().flat_map(|s| &s.piles)).find(|p| g.entities.pile(**p).is_some_and(|p| p.good == good && p.role == PileRole::Deliver));
        let to = input.and_then(|p| g.entities.get(*p)).map_or(e.pos, |p| p.pos);
        let stage = x.site.as_ref().map_or(-1, |s| i32::from(s.stage));
        out.push(format!(
            "good {good} for {} ({b} at {},{} part {part}, works {}, stage {stage}, asks {asks}): lies at {},{} ({pile}, building {}), carrier {c} at {},{}: {} to it, {} from there",
            short(wusel_formats::defines::BUILDING_TYPES, usize::from(x.btype)), e.pos.x, e.pos.y, x.working, from.x, from.y,
            g.entities.pile(pile).map_or(0, |p| p.building), who.x, who.y, way(who, from), way(from, to)
        ));
        shown += 1;
        if shown == 8 {
            break;
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |n: usize, usual: &str| args.get(n).cloned().unwrap_or_else(|| usual.to_owned());
    let number = |n: usize, usual: &str| word(n, usual).parse::<u32>().expect("a number");
    let (size, players, minutes, level, preset) = (number(1, "512"), number(2, "8"), number(3, "60"), number(4, "3"), number(5, "2"));
    let Some(folder) = files::folder(GameId::S4) else { return println!("needs Settlers IV") };
    let mut recipe = wusel_mapgen::Recipe::new(wusel_map::doc::Game::S4, &word(0, "tananaol72"));
    recipe.set("size", size as i32).unwrap();
    recipe.set("players", players as i32).unwrap();
    recipe.set("style", word(6, "continent").as_str()).unwrap();
    let map = wusel_mapgen::generate(&recipe).unwrap();
    let path = std::env::temp_dir().join(format!("wusel-dropped-{}", std::process::id()));
    std::fs::write(&path, wusel_map::formats::for_playing(&map.doc).unwrap()).unwrap();
    let map = MapData::open(GameId::S4, &path).unwrap();
    let _ = std::fs::remove_file(&path);

    let mut setup = Setup::for_map(&map, "Dropped", "Host", vec![GameId::S4]).unwrap();
    setup.set_options(wusel_options::Preset::builtin(preset as usize).rules(&[wusel_options::Game::S4]));
    let tribes = GameId::S4.tribes();
    for n in 0..setup.places.len() {
        setup.places[n].tribe = Some(Tribe { game: GameId::S4, number: tribes[n % tribes.len()] });
        setup.places[n].computer = Some(Computer::new(S4_OWN, level as u8));
    }
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let mut m = setup.begin(&map, None, &book, 1).unwrap();
    let mut crew = Crew::default();

    let ticks = minutes * 60_000 / m.tick_ms();
    let part = (ticks / 12).max(1);
    let mut reasons: BTreeMap<&str, u32> = BTreeMap::new();
    let mut places: BTreeMap<(i32, i32), (u32, BTreeMap<&str, u32>, Pos, Pos)> = BTreeMap::new();
    let (mut shown, mut arrived) = (0, 0u32);
    let mut before = carriers(m.s4().unwrap());
    let mut made = vec![Vec::new(); players as usize];
    for tick in 1..=ticks {
        let orders = crew.think(&m);
        m.step(&orders);
        let g = m.s4().unwrap();
        let now = carriers(g);
        for (id, c) in &before {
            if now.contains_key(id) {
                continue;
            }
            let Some(e) = g.entities.get(*id).filter(|e| e.alive) else { continue };
            if e.pos.dist(c.target) <= 3 && g.entities.pile(c.dest).is_some() {
                arrived += 1;
                continue;
            }
            let why = reason(g, c);
            *reasons.entry(why).or_default() += 1;
            let place = places.entry((c.pos.x / 12, c.pos.y / 12)).or_insert((0, BTreeMap::new(), c.pos, c.target));
            place.0 += 1;
            *place.1.entry(why).or_default() += 1;
            if shown < 60 && matches!(why, "fine" | "other" | "coarse") {
                shown += 1;
                let whose = g.entities.building(c.building).map_or((0, false), |b| (b.btype, b.site.is_some()));
                println!("  t{tick} player {} good {} put down at {},{} for {},{} (building {} site {}): {why}", c.owner, c.good, c.pos.x, c.pos.y, c.target.x, c.target.y, whose.0, whose.1);
            }
        }
        before = now;
        if tick % part == 0 {
            let (all, most, at) = lying(g);
            println!("tick {tick}: {arrived} arrived, put down {reasons:?}; lying about {all}, at most {most} near {},{}", at.x, at.y);
            if word(7, "") == "towns" {
                for (n, made) in made.iter_mut().enumerate() {
                    println!("  {}", town(g, n as u8 + 1, made));
                    waiting(g, n as u8 + 1).iter().for_each(|s| println!("      {s}"));
                }
            }
        }
    }
    let mut worst: Vec<_> = places.into_values().collect();
    worst.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (n, why, at, to) in worst.into_iter().take(15) {
        println!("  {n} times about {},{} (first for {},{}): {why:?}", at.x, at.y, to.x, to.y);
    }
}
