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
        let sites: Vec<u8> = e.entries.iter().filter_map(|(_, x)| if let Entry::Site(s) = x { Some(s.state) } else { None }).collect();
        let wants = e.requests.len();
        let job = e.job.as_ref().map(|j| (j.kind, j.steps.iter().map(|t| short(BUILDING_TYPES, usize::from(*t))).collect::<Vec<_>>()));
        let without: Vec<String> = e.no_place.iter().map(|(t, _)| short(BUILDING_TYPES, usize::from(*t))).collect();
        format!("alert {} since {}, {paused} controllers paused, sites {sites:?}, {wants} requests, job {job:?}, no place for {without:?}", e.alert, e.alert_since)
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
                made.iter_mut().enumerate().for_each(|(n, made)| println!("  {}", town(g, n as u8 + 1, made)));
            }
        }
    }
    let mut worst: Vec<_> = places.into_values().collect();
    worst.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (n, why, at, to) in worst.into_iter().take(15) {
        println!("  {n} times about {},{} (first for {},{}): {why:?}", at.x, at.y, to.x, to.y);
    }
}
