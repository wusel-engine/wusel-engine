// SPDX-License-Identifier: GPL-3.0-or-later

//! Why goods lie about in a town of Settlers IV: every good that somebody puts down on his way is
//! counted, with the reason and the place.
//!
//! `dropped <seed of the land> <size> <players> <minutes> [level of the computer players] [preset 0 to 2] [style]`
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
        }
    }
    let mut worst: Vec<_> = places.into_values().collect();
    worst.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (n, why, at, to) in worst.into_iter().take(15) {
        println!("  {n} times about {},{} (first for {},{}): {why:?}", at.x, at.y, to.x, to.y);
    }
}
