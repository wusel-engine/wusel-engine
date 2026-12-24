// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II against Settlers IV without a window: computer players of both games on a map
//! of Settlers IV.
//!
//! ```text
//! mixed <map> <seat,seat…> [--minutes 30] [--every 5] [--seed 1] [--check 100] [--sturdy 1]
//!       [--pace 1]
//! ```
//!
//! A seat is `s2:0:aijh:3` (game, tribe, computer player, level) or `s4:1`, which is played
//! by the game's own computer player; with `--sturdy 1` it goes on where the original's stands
//! still. `--pace 1` is the pace of Return to the Roots for Settlers II. `--check` looks every so
//! many ticks whether the two games agree.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_match::ai::{Computer, Crew};
use wusel_match::mixed::Mixed;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};
use wusel_s2::State;
use wusel_s2::statistics::Stat;

fn seat(text: &str) -> Result<(Tribe, Computer), String> {
    let mut parts = text.split(':');
    let game = match parts.next() {
        Some("s2") => GameId::S2,
        Some("s4") => GameId::S4,
        _ => return Err(format!("{text} is no seat")),
    };
    let number = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let usual = if game == GameId::S2 { "aijh" } else { "" };
    let ai = parts.next().unwrap_or(usual);
    let level = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let tribe = Tribe { game, number };
    let computer = if ai.is_empty() {
        wusel_match::ai::stand_in(tribe).ok_or("no computer player for Settlers IV")?
    } else {
        Computer::new(ai, level)
    };
    Ok((tribe, computer))
}

fn show(m: &Match, setup: &Setup) {
    let minute = m.tick() * m.tick_ms() / 60_000;
    for n in setup.players() {
        let of_s2_player = m.mixed().map_or(m.s4().is_none(), |mixed| mixed.plays_s2(n));
        let text = match (m.s2(), m.s4()) {
            (Some(g), _) if of_s2_player => format!("{}\n{}", of_s2(g, n), front(g, n)),
            (_, Some(g)) => of_s4(g, n),
            _ => String::new(),
        };
        let out = if m.defeated(n) { ", out" } else { "" };
        println!("{minute:3} min  player {n}  {text}{out}");
    }
}

fn of_s2(g: &State, n: u8) -> String {
    let p = &g.players[usize::from(n) - 1];
    let soldiers: u32 = wusel_s2::data::SOLDIERS.iter().map(|&j| p.stock.people[j]).sum();
    let mut kinds = BTreeMap::new();
    for typ in wusel_s2::data::BuildingType::ALL {
        let count = g.count_buildings(n - 1, typ).0;
        if count > 0 {
            kinds.insert(format!("{typ:?}"), count);
        }
    }
    format!("II  land {:5}  soldiers {soldiers:3}  beaten {:3}  {kinds:?}", p.statistics.current[Stat::Country], p.statistics.current[Stat::Vanquished])
}

/// How far apart the military buildings of Settlers II are from those of others.
fn front(g: &State, n: u8) -> String {
    let size = g.world.size();
    let own = &g.players[usize::from(n) - 1].military;
    let mut borders: BTreeMap<String, u32> = BTreeMap::new();
    for &id in own {
        *borders.entry(format!("{:?}", g.military(id).border)).or_default() += 1;
    }
    let others = g.players.iter().enumerate().filter(|(i, _)| *i + 1 != usize::from(n)).flat_map(|(_, p)| p.military.iter().chain(&p.warehouses));
    let nearest = others.filter_map(|&id| own.iter().map(|&o| (size.distance(g.pos(o), g.pos(id)), id)).min());
    let mut nearest: Vec<_> = nearest.collect();
    nearest.sort();
    let mut copy = g.clone();
    let mut finder = wusel_s2::path::Finder::default();
    let near: Vec<_> = nearest
        .iter()
        .take(6)
        .map(|&(d, id)| {
            let from = own.iter().copied().min_by_key(|&o| size.distance(g.pos(o), g.pos(id))).unwrap();
            let way = copy.land_connects(g.pos(from), g.pos(id), 100);
            let ally = !g.can_attack(n - 1, g.node(id).player);
            let force = g.attackers_for(&mut finder, n - 1, g.pos(id));
            let can = if g.is_attackable(id, n - 1) { format!("<{force}") } else { " no".into() };
            format!("{d}:{:?}{}{can}{}{}", g.building(id).typ, g.troops_by_rank(id).iter().sum::<u32>(), if way { "" } else { " no way" }, if ally { " ally" } else { "" })
        })
        .collect();
    format!("        borders {borders:?}, others at {}", near.join(", "))
}

fn of_s4(g: &Game, n: u8) -> String {
    let land = g.world.owner.iter().filter(|&&o| o == n).count();
    let towers: Vec<_> = g.mil.towers.iter().filter(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.owner == n)).collect();
    let inside: u32 = towers.iter().map(|(id, _)| g.tower_troops(**id).iter().sum::<u32>()).sum();
    let own = || g.entities.iter().filter(|e| e.alive && e.owner == n);
    let buildings = own().filter(|e| matches!(e.kind, Kind::Building(_))).count();
    let soldiers = own().filter(|e| matches!(&e.kind, Kind::Settler(s) if (29..=43).contains(&s.stype))).count();
    format!("IV  land {:5}  soldiers {soldiers:3}  towers {} with {inside}  buildings {buildings}", land / 9, towers.len())
}

fn run() -> Result<(), String> {
    let mut words = Vec::new();
    let mut options: BTreeMap<String, u32> = BTreeMap::new();
    let mut all = std::env::args().skip(1);
    while let Some(arg) = all.next() {
        match arg.strip_prefix("--") {
            Some(name) => drop(options.insert(name.to_owned(), all.next().and_then(|v| v.parse().ok()).unwrap_or_default())),
            None => words.push(arg),
        }
    }
    let number = |name: &str, usual: u32| options.get(name).copied().unwrap_or(usual);
    let [map, seats] = &words[..] else { return Err("mixed <map> <seat,seat…>".into()) };
    let seats: Vec<_> = seats.split(',').map(seat).collect::<Result<_, _>>()?;

    let folder = files::folder(GameId::S4).ok_or("no files of Settlers IV")?;
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).map_err(|e| e.to_string())?)), wl: None };
    let path = Path::new(map);
    let data = MapData::open(GameId::S4, path)?;
    let mut setup = Setup::for_map(&data, map, "arena", vec![GameId::S2, GameId::S4])?;
    let mut seats = seats.into_iter();
    for (n, place) in (1..).zip(&mut setup.places) {
        // (many maps would make them allies)
        place.team = n;
        match seats.next() {
            Some((tribe, computer)) => (place.tribe, place.computer, place.closed) = (Some(tribe), Some(computer), false),
            None => (place.computer, place.closed) = (None, true),
        }
    }
    if seats.next().is_some() {
        return Err("more seats than the map has places".into());
    }
    if number("sturdy", 0) != 0 {
        setup.options = ["make_way", "sturdy_computers"].map(|key| (key.to_owned(), 1)).to_vec();
    }
    setup.options.push(("pace".to_owned(), number("pace", 0) as i32));
    let begun = Instant::now();
    let mut m = setup.begin(&data, Some(path), &book, number("seed", 1).into())?;
    println!("begun after {:?}", begun.elapsed());
    let mut crew = Crew::default();
    let (mut worst, mut sum) = (Duration::ZERO, Duration::ZERO);
    let (mut faults, every) = (0, number("every", 5) * 60_000 / m.tick_ms());
    for tick in 0..number("minutes", 30) * 60_000 / m.tick_ms() {
        let orders = crew.think(&m);
        let begun = Instant::now();
        m.step(&orders);
        let took = begun.elapsed();
        (worst, sum) = (worst.max(took), sum + took);
        if tick % number("check", 100) == 0 {
            for fault in m.mixed().map(Mixed::check).unwrap_or_default() {
                println!("tick {tick}: {fault}");
                faults += 1;
            }
            if faults > 20 {
                return Err("too many faults".into());
            }
        }
        if (tick + 1) % every == 0 {
            show(&m, &setup);
            println!("{:?} a tick, at most {worst:?}, {} pairs", sum / every, m.mixed().map_or(0, |m| m.pairs().len()));
            (worst, sum) = (Duration::ZERO, Duration::ZERO);
        }
    }
    println!("{:016x}", m.state_hash());
    Ok(())
}

fn main() -> ExitCode {
    wusel_ai_s2::register();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
