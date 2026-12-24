// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches between computer players of Widelands, without a window: to see how one does.
//!
//! ```text
//! arena <map> <seat,seat…> [--minutes 60] [--seed 1] [--every 20] [--list 1] [--show <player>]
//!       [--save <file>] [--goods 2]
//! ```
//!
//! A seat is `wl-steward:3`: the computer player's id and its level; `wl-steward:3::empire`
//! plays that tribe (else the tribes take turns), `wl-steward:3:sight` may see the whole map.
//! `--wishes 1` tells what the players want to build in the end, `--houses 1` what each house of the first player does, `--list` prints buildings and goods in the end, `--show 2` every order of the second player,
//! `--save` writes the state for the example `wl-table` of `wusel-play-wl`.
//!
//! The map can also be one of Settlers II (`.SWD`, `.WLD`); `--stone 0`: without more stone in its
//! mountains. `--never 1` tells which goods nobody of a tribe has made in the end, and what lay in
//! the ground of the map.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use wusel_match::ai::{Cheat, Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe, WL_TRIBES};
use wusel_formats_wl::model::{Item, WareId, WorkerId};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_wl::state::What;

const MINUTE: u32 = 60_000 / wusel_wl::STEP_MS;

/// The words that are no options, and the options.
fn args() -> (Vec<String>, BTreeMap<String, String>) {
    let (mut words, mut options) = (Vec::new(), BTreeMap::new());
    let mut all = std::env::args().skip(1);
    while let Some(arg) = all.next() {
        match arg.strip_prefix("--") {
            Some(name) => drop(options.insert(name.to_owned(), all.next().unwrap_or_default())),
            None => words.push(arg),
        }
    }
    (words, options)
}

fn seat(text: &str, number: usize) -> Result<(Computer, u8), String> {
    let mut parts = text.split(':');
    let (ai, level) = (parts.next().unwrap_or_default(), parts.next().and_then(|l| l.parse().ok()).unwrap_or(3));
    let mut computer = Computer::new(ai, level);
    if parts.next() == Some("sight") {
        computer.set_cheat(Cheat::Sight, true);
    }
    let tribe = parts.next().and_then(|name| WL_TRIBES.iter().position(|p| *p == name)).unwrap_or(number % WL_TRIBES.len());
    if computer.is_possible() { Ok((computer, tribe as u8)) } else { Err(format!("there is no computer player {text}")) }
}

fn begin(map: &str, seats: Vec<(Computer, u8)>, goods: u8, seed: u32, stone: bool) -> Result<Match, String> {
    let path = Path::new(map);
    let second = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("swd") || e.eq_ignore_ascii_case("wld"));
    let data = MapData::open(if second { GameId::S2 } else { GameId::Wl }, path)?;
    let mut setup = Setup::for_map(&data, map, "arena", vec![GameId::Wl])?;
    setup.set_options(vec![("mountain_stone".into(), stone.into())]);
    let count = seats.len();
    let mut seats = seats.into_iter();
    for place in &mut setup.places {
        place.computer = None;
        match seats.next().filter(|_| !place.closed) {
            Some((computer, number)) => {
                place.tribe = Some(Tribe { game: GameId::Wl, number });
                place.computer = Some(computer);
            }
            None => place.closed = true,
        }
    }
    if setup.places.iter().filter(|p| p.computer.is_some()).count() < count {
        return Err(format!("{map} has room for {} players only", setup.places.len()));
    }
    setup.goods = goods;
    setup.begin(&data, Some(path), &Rulebook::default(), seed.into())
}

fn standing(m: &Match, minute: u32) {
    let Some(s) = m.wl() else { return };
    for player in (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()) {
        let land = s.ground.size.points().filter(|p| s.ground[*p].owner == player).count();
        let own = s.things().filter(|t| t.1.owner == player);
        let (mut done, mut sites, mut watches, mut flags, mut waiting, mut lone, mut work) = (0, 0, 0, 0, 0, 0, Vec::new());
        for (id, t) in own {
            match &t.what {
                What::Building(b) if b.site().is_some() => sites += 1,
                What::Building(b) => {
                    done += 1;
                    watches += u32::from(b.military().is_some());
                    work.extend(b.production().map(|p| p.productivity()));
                }
                What::Flag(f) => {
                    flags += 1;
                    waiting += f.wares.len();
                    lone += u32::from(s.economy_of(id, wusel_wl::state::Class::Wares).and_then(|e| s.economy(e)).is_none_or(|e| e.warehouses.is_empty()));
                }
                _ => {}
            }
        }
        let p = &s.players[usize::from(player)];
        let made: u32 = p.produced.iter().sum();
        println!(
            "{minute:4} {player:3} {:10} {land:6} {done:4}+{sites:<3} {watches:3} | flags {flags:4} ({lone} alone, {waiting} goods wait) | made {made:6} | work {:3} % | soldiers {:3}{}",
            s.tribe(player).name,
            work.iter().sum::<u32>() / work.len().max(1) as u32,
            m.samples()[usize::from(player) - 1][3],
            if m.defeated(player) { " defeated" } else { "" },
        );
    }
}

fn play() -> Result<(), String> {
    let (words, options) = args();
    let number = |name: &str, usual: u32| options.get(name).and_then(|v| v.parse().ok()).unwrap_or(usual);
    let [map, seats] = &words[..] else { return Err("arena <map> <seat,seat…>".into()) };
    let seats: Vec<_> = seats.split(',').enumerate().map(|(i, s)| seat(s, i)).collect::<Result<_, _>>()?;
    let every = number("every", 20).max(1);
    let mut m = begin(map, seats, number("goods", 2) as u8, number("seed", 1), number("stone", 1) > 0)?;
    let lies = options.contains_key("never").then(|| in_the_ground(&m));
    let players: Vec<u8> = (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()).collect();
    let mut crew = Crew::default();
    let mut orders: Vec<(u8, Order)> = Vec::new();
    let (mut ordered, mut refused) = (BTreeMap::<String, u32>::new(), BTreeMap::<String, u32>::new());
    let (mut thinking, mut playing) = (Duration::ZERO, Duration::ZERO);
    let mut times = Vec::new();
    let show = number("show", 0) as u8;
    for tick in 0..number("minutes", 60) * MINUTE {
        for (player, order) in &orders {
            *ordered.entry(name(order)).or_default() += 1;
            if *player == show {
                println!("{:3}:{:02} {}", tick / MINUTE, tick % MINUTE * wusel_wl::STEP_MS / 1000, told(&m, order));
            }
        }
        let start = Instant::now();
        m.step(&orders);
        playing += start.elapsed();
        for r in m.refused(tick) {
            *refused.entry(name(&r.order)).or_default() += 1;
        }
        let start = Instant::now();
        orders = crew.think(&m);
        thinking += start.elapsed();
        times.push(start.elapsed());
        let over = players.len() > 1 && players.iter().filter(|&&p| !m.defeated(p)).count() < 2;
        if (tick + 1) % (every * MINUTE) == 0 || over {
            standing(&m, (tick + 1) / MINUTE);
        }
        if over {
            println!("defeat after {} minutes", tick / MINUTE);
            break;
        }
    }
    println!("orders {ordered:?}");
    println!("refused {refused:?}");
    let s = m.wl().ok_or("no match of Widelands")?;
    if options.contains_key("list") {
        for &p in &players {
            let mut all = BTreeMap::<&str, (u32, u32, u32)>::new();
            for (id, _) in s.things().filter(|t| t.1.owner == p) {
                if let Some(b) = s.as_building(id) {
                    let e = all.entry(&s.data.buildings[b.meant().index()].object.name).or_default();
                    if b.site().is_some() { e.1 += 1 } else { e.0 += 1 }
                    e.2 += b.production().map_or(0, |p| p.productivity());
                }
            }
            let list: Vec<String> = all.iter().map(|(n, c)| format!("{n} {}+{} {}%", c.0, c.1, c.2 / c.0.max(1))).collect();
            println!("{p}: {}", list.join(", "));
            let made = |list: &[u32]| -> Vec<String> { list.iter().enumerate().filter(|n| *n.1 > 0).map(|(n, a)| format!("{} {a}", s.data.wares[n].object.name)).collect() };
            println!("   made {}", made(&s.players[usize::from(p)].produced).join(", "));
            println!("   used {}", made(&s.players[usize::from(p)].consumed).join(", "));
            for (_, e) in s.economies(p).filter(|e| !e.1.warehouses.is_empty()) {
                let wares = e.class == wusel_wl::state::Class::Wares;
                let houses = || e.warehouses.iter().filter_map(|w| s.as_building(*w)?.warehouse());
                let stock: Vec<String> = (0..e.stock.len())
                    .map(|n| (n, houses().map(|h| h.stock(if wares { Item::Ware(WareId(n as u16)) } else { Item::Worker(WorkerId(n as u16)) })).sum::<u32>()))
                    .filter(|(n, a)| *a > 0 || wares && s.tribe(p).wares.iter().flatten().any(|w| w.ware.index() == *n))
                    .map(|(n, a)| {
                        let name = if wares { &s.data.wares[n].object.name } else { &s.data.workers[n].object.name };
                        let target = e.targets[n].amount;
                        if target == wusel_wl::economy::NEVER_ENOUGH { format!("{name} {a}") } else { format!("{name} {a}/{target}") }
                    })
                    .collect();
                println!("   {}", stock.join(", "));
            }
        }
    }
    if let Some(before) = &lies {
        println!("in the ground at first: {before}");
        println!("in the ground now:      {}", in_the_ground(&m));
        for &p in &players {
            let made = |n: &usize| s.players[usize::from(p)].produced[*n] > 0;
            let own = s.tribe(p).wares.iter().flatten().map(|w| w.ware.index());
            let never: Vec<&str> = own.filter(|n| !made(n)).map(|n| s.data.wares[n].object.name.as_str()).collect();
            println!("{p} {} never made: {}", s.tribe(p).name, never.join(", "));
        }
    }
    if options.contains_key("wishes") {
        for &p in &players {
            let all = wusel_ai_wl::steward::wishes(&m, p, 3);
            println!("{p} wants {}", all.iter().map(|(n, u, place)| format!("{n} {u}{}", if *place { "" } else { " (no place)" })).collect::<Vec<_>>().join(", "));
        }
    }
    let near = number("houses", 0) as u8;
    for (_, b) in s.things().filter(|t| t.1.owner == near && near > 0).filter_map(|t| Some((t.0, s.as_building(t.0)?))) {
        let item = |i: Item| match i {
            Item::Ware(w) => &s.data.wares[w.index()].object.name,
            Item::Worker(w) => &s.data.workers[w.index()].object.name,
        };
        let queues: Vec<String> = b.queues.iter().map(|q| format!("{} {}/{}", item(q.item), q.filled(), q.wanted)).collect();
        let state = match (b.site(), b.production()) {
            (Some(x), _) => format!("site {}/{} builder {}", x.done, x.steps, x.builder.is_some()),
            (_, Some(p)) => format!("{} % {:?} complete {}", p.productivity(), p.report, p.complete()),
            _ => String::new(),
        };
        println!("{},{} {} {state} [{}]", b.at.x, b.at.y, s.data.buildings[b.meant().index()].object.name, queues.join(", "));
    }
    if let Some(file) = options.get("save") {
        std::fs::write(file, s.save()).map_err(|e| e.to_string())?;
    }
    let ticks = f64::from(m.tick().max(1));
    times.sort_unstable();
    println!(
        "a tick: rules {:.3} ms, thinking of all {:.3} ms, 99 of 100 below {:.3} ms, at most {:.3} ms; hash {:016x}",
        playing.as_secs_f64() * 1e3 / ticks,
        thinking.as_secs_f64() * 1e3 / ticks,
        times[times.len() * 99 / 100].as_secs_f64() * 1e3,
        times[times.len() - 1].as_secs_f64() * 1e3,
        m.state_hash()
    );
    Ok(())
}

/// How much of everything lies in the ground.
fn in_the_ground(m: &Match) -> String {
    let Some(s) = m.wl() else { return String::new() };
    let mut all = BTreeMap::<&str, u32>::new();
    for n in s.ground.size.points().map(|p| &s.ground[p]) {
        if let Some(r) = n.resource {
            *all.entry(&s.data.resources[r.index()].name).or_default() += u32::from(n.amount);
        }
    }
    all.iter().map(|(name, n)| format!("{} {n}", name.trim_start_matches("resource_"))).collect::<Vec<_>>().join(", ")
}

fn name(order: &Order) -> String {
    let text = if let Order::Wl(o) = order { format!("{o:?}") } else { format!("{order:?}") };
    text.split([' ', '{', '(']).next().unwrap_or_default().to_owned()
}

fn told(m: &Match, order: &Order) -> String {
    let Order::Wl(o) = order else { return format!("{order:?}") };
    let named = |k: wusel_formats_wl::model::BuildingId| m.wl().map(|s| s.data.buildings[k.index()].object.name.clone()).unwrap_or_default();
    match o {
        wusel_wl::Order::Build { at, kind } => format!("build {} at {},{}", named(*kind), at.x, at.y),
        wusel_wl::Order::Enhance { into, .. } => format!("enhance to {}", named(*into)),
        other => format!("{other:?}").chars().take(150).collect(),
    }
}

fn main() -> ExitCode {
    wusel_ai_wl::register();
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
