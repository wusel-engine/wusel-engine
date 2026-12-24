// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches of several games at once without a window: computer players of Settlers II, III and
//! IV on a map of Settlers III or IV.
//!
//! ```text
//! mixed <map> <seat,seat…> [--minutes 30] [--every 5] [--seed 1] [--check 100] [--goods 2]
//!       [--list 1] [--vanilla 1]
//! ```
//!
//! A seat is `s3:0:jsettlers:4` (game, tribe, computer player, level); without a computer
//! player it is `s4:1`, and the usual one of that game plays. `--check` looks every so many
//! ticks whether the games agree. `--list 1` also prints what the tribes of Settlers IV have, what
//! their sites wait for and what their computer players want, and in the end what the tribes of
//! Settlers III have ordered, and their buildings, people and goods. Rules that can be switched are as
//! in the recommended preset, with `--vanilla 1` as in the original games; any of them can be set
//! by its name, as in `--stone_mine 1`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_game::ai::eco::Entry;
use wusel_game::entity::{Kind, PileRole};
use wusel_game::game::Game;
use wusel_game::grid::{DIRS, Pos};
use wusel_game::path::WalkerKind;
use wusel_game::walk::{Ctx, WalkResult, Walker, wflag};
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Order, Rulebook, files};
use wusel_s2::statistics::Stat;
use wusel_s3::kinds::Good;

fn seat(text: &str) -> Result<(Tribe, Computer), String> {
    let mut parts = text.split(':');
    let (game, usual) = match parts.next() {
        Some("s2") => (GameId::S2, "aijh"),
        Some("s3") => (GameId::S3, "jsettlers"),
        Some("s4") => (GameId::S4, ""),
        _ => return Err(format!("{text} is no seat")),
    };
    let number = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let ai = parts.next().unwrap_or(usual);
    let level = parts.next().and_then(|n| n.parse().ok()).unwrap_or(4);
    let tribe = Tribe { game, number };
    let computer = if ai.is_empty() { wusel_match::ai::stand_in(tribe).ok_or("no computer player")? } else { Computer::new(ai, level) };
    if computer.is_possible() { Ok((tribe, computer)) } else { Err(format!("there is no computer player {text}")) }
}

fn show(m: &Match, players: &[u8], list: bool) {
    let minute = m.tick() * m.tick_ms() / 60_000;
    let Some(mixed) = m.mixed() else { return };
    for &n in players {
        let text = if let Some(g) = mixed.s2().filter(|_| mixed.plays_s2(n)) {
            of_s2(g, n)
        } else if let Some(g) = mixed.s3().filter(|_| mixed.plays_s3(n)) {
            of_s3(g, n)
        } else {
            of_s4(&mixed.s4, n)
        };
        println!("{minute:3} min  player {n}  {text}{}", if m.defeated(n) { ", out" } else { "" });
        if list && !mixed.plays_s2(n) && !mixed.plays_s3(n) {
            list_s4(&mixed.s4, n);
        }
    }
}

fn of_s2(g: &wusel_s2::State, n: u8) -> String {
    let p = &g.players[usize::from(n) - 1];
    let soldiers: u32 = wusel_s2::data::SOLDIERS.iter().map(|&j| p.stock.people[j]).sum();
    let country = p.statistics.current[Stat::Country];
    format!("II   land {country:6}  soldiers {soldiers:3}  towers {} beaten {}", p.military.len(), p.statistics.current[Stat::Vanquished])
}

fn of_s3(g: &wusel_s3::state::State, n: u8) -> String {
    let me = n - 1;
    let land: u32 = g.read().map_or(0, |r| r.partitions_of(me).map(|(_, p)| p.tiles as u32).sum());
    let own = || g.buildings.iter().filter(|b| b.player == me);
    let towers = own().filter(|b| b.is_finished() && b.kind.is_military() && b.is_occupied()).count();
    let soldiers = g.movables.iter().filter(|m| m.player == me && m.kind.is_soldier()).count();
    let done = own().filter(|b| b.is_finished()).count();
    let s = &g.players[usize::from(me)].statistics;
    format!("III  land {land:6}  soldiers {soldiers:3}  towers {towers} buildings {done}+{}  trained {} beaten {}", own().count() - done, s.soldiers, s.kills)
}

fn of_s4(g: &Game, n: u8) -> String {
    let land = g.world.owner.iter().filter(|&&o| o == n).count();
    let towers: Vec<_> = g.mil.towers.iter().filter(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.owner == n)).collect();
    let inside: u32 = towers.iter().map(|(id, _)| g.tower_troops(**id).iter().sum::<u32>()).sum();
    let own = || g.entities.iter().filter(|e| e.alive && e.owner == n);
    let buildings = own().filter(|e| matches!(e.kind, Kind::Building(_))).count();
    let soldiers = own().filter(|e| matches!(&e.kind, Kind::Settler(s) if (29..=43).contains(&s.stype))).count();
    format!("IV   land {land:6}  soldiers {soldiers:3}  towers {} with {inside}  buildings {buildings}", towers.len())
}

/// What the computer player of Settlers IV has, by the numbers of its buildings.
fn list_s4(g: &Game, n: u8) {
    let census = &g.ai.players[usize::from(n) - 1].census;
    let mut buildings = BTreeMap::<(u16, bool), u32>::new();
    census.buildings.iter().for_each(|b| *buildings.entry((b.btype, b.built)).or_default() += 1);
    let list = |built: bool| {
        let all = buildings.iter().filter(|b| b.0.1 == built);
        all.map(|(kind, count)| format!("{}:{count}", kind.0)).collect::<Vec<_>>().join(" ")
    };
    let goods: Vec<String> = (1..=42).map(|good| (good, census.stock(good))).filter(|s| s.1 > 0).map(|(good, count)| format!("{good}:{count}")).collect();
    println!("{n}: built {} | sites {} | goods {}", list(true), list(false), goods.join(" "));
    let people: Vec<String> = census.settlers.iter().enumerate().filter(|p| *p.1 > 0).map(|(kind, count)| format!("{kind}:{count}")).collect();
    println!("{n}: people {}", people.join(" "));
    // what the sites wait for
    for b in census.buildings.iter().filter(|b| !b.built) {
        let Some((building, s)) = g.entities.building(b.id).and_then(|x| Some((x, x.site.as_ref()?))) else { continue };
        let there = s.piles.map(|p| g.entities.pile(p).map_or((0, 0), |p| (p.amount, p.coming)));
        let at = |id| g.entities.get(id).map(|e| (e.pos.x, e.pos.y, g.entities.settler(id).map(|s| format!("{:?}", s.walker.state))));
        println!(
            "{n}: site {} at {},{} stage {} level {}/{} work {}/{} used {:?} of {:?} there {there:?} works {} first {} diggers {:?} builders {:?}",
            b.btype, b.pos.x, b.pos.y, s.stage, s.level_left, s.level_total, s.work_done, s.work_total, s.consumed, s.cost, building.working,
            building.priority, s.diggers.iter().map(|&d| at(d)).collect::<Vec<_>>(), s.builders.iter().map(|&(_, b)| at(b)).collect::<Vec<_>>(),
        );
    }
    // can what they lack be brought there?
    for b in census.buildings.iter().filter(|b| !b.built) {
        let Some(s) = g.entities.building(b.id).and_then(|x| x.site.as_ref()) else { continue };
        for (k, good) in [7u8, 32].into_iter().enumerate() {
            let Some((to, pile)) = g.entities.get(s.piles[k]).map(|e| e.pos).zip(g.entities.pile(s.piles[k])) else { continue };
            if s.consumed[k] + pile.amount >= s.cost[k] {
                continue;
            }
            let Some(from) = g.nearest_offered_pile(n, g.entity_eco(b.id), good, b.pos, s.piles[k]).and_then(|p| g.entities.get(p)) else { continue };
            println!("{n}: site {} at {},{} lacks {good}: {}", b.btype, b.pos.x, b.pos.y, try_way(g, n, from.pos, to));
        }
    }
    let lying = g.entities.of(n).filter_map(|e| match &e.kind {
        Kind::Pile(p) if e.alive && p.role == PileRole::Anywhere && p.amount > 0 => Some(format!("{}x{} {},{}", p.amount, p.good, e.pos.x, e.pos.y)),
        _ => None,
    });
    println!("{n}: lying about {}", lying.collect::<Vec<_>>().join(" | "));
    let Some(e) = &g.ai.players[usize::from(n) - 1].eco else { return };
    println!("{n}: alert {} job {:?} requests {:?}", e.alert, e.job.as_ref().map(|j| (&j.steps, j.step, j.kind)), e.requests);
    for (key, entry) in &e.entries {
        match entry {
            Entry::Controller(c) if !c.paused && c.pending.is_none() => {}
            Entry::Expand(x) => println!("{n}:   {key} expand code {} radius {} conc {} pending {:?} for {}", x.code, x.radius, x.conc.len(), x.pending, x.requester),
            other => println!("{n}:   {key} {other:?}"),
        }
    }
}

/// Walks from one pile to another as if nobody else were there, and tells where it ends; with
/// the land around if that is not at the pile.
fn try_way(g: &Game, player: u8, from: Pos, to: Pos) -> String {
    let (w, t) = (&g.world, g.tiling());
    let Some(mut at) = DIRS.iter().map(|d| from.offset(d.0, d.1)).find(|&p| w.inside(p) && !w.blocked(p) && t.eco(w, p) != 0) else {
        return format!("nobody gets to the pile at {},{}", from.x, from.y);
    };
    let ctx = Ctx { world: w, tiling: t, kind: WalkerKind::Worker { owner: player }, occ: &|_: Pos| None, next_of: &|_| None, swap: false };
    let mut walker = Walker::default();
    walker.go(to, wflag::TARGET_OBJECT);
    let mut steps = 0;
    let end = loop {
        match walker.walk(at, &ctx) {
            WalkResult::Step(d) if steps < 5000 => (at, steps) = (at.step(d), steps + 1),
            end => break end,
        }
    };
    let head = format!("from {},{} to {},{}: {end:?} at {},{} after {steps}, towards {:?}", from.x, from.y, to.x, to.y, at.x, at.y, walker.aim);
    if end == WalkResult::Arrived {
        return head;
    }
    let long = wusel_game::path::long_path(w, t, WalkerKind::Worker { owner: player }, at, walker.aim).map(|l| l.len());
    let eco = t.eco(w, at);
    let mark = |p: Pos| match () {
        _ if !w.inside(p) => ' ',
        _ if p == at => '@',
        _ if p == to => 'T',
        _ if p == from => 'S',
        _ if w.pile[w.idx(p)] != 0 => 'p',
        _ if t.eco(w, p) == eco => '.',
        _ if w.blocked(p) => '#',
        _ => '-',
    };
    let around = |c: Pos| (-14..=14).map(|y| (-22..=22).map(|x| mark(c.offset(x, y))).collect::<String>() + "\n").collect::<String>();
    format!("{head}, over the whole land {long:?} steps\naround him\n{}around the pile\n{}", around(at), around(to))
}

/// The buildings, people and goods of somebody who plays Settlers III.
fn list_s3(g: &wusel_s3::state::State, n: u8) {
    let me = n - 1;
    let mut buildings = BTreeMap::<String, u32>::new();
    for b in g.buildings.iter().filter(|b| b.player == me) {
        let why = g.read().and_then(|r| r.why_idle(b.id)).map(|why| format!(" {why:?}")).unwrap_or_default();
        let site = if b.is_finished() { String::new() } else { format!(" {:?}", b.phase) };
        *buildings.entry(format!("{:?}{site}{why}", b.kind)).or_default() += 1;
    }
    println!("{n}: {buildings:?}");
    let mut people = BTreeMap::<String, u32>::new();
    g.movables.iter().filter(|m| m.player == me).for_each(|m| *people.entry(format!("{:?}", m.kind)).or_default() += 1);
    println!("{n}: people {people:?}");
    let produced = g.players[usize::from(me)].statistics.produced.iter();
    let made: Vec<_> = Good::ALL.iter().zip(produced).filter(|m| *m.1 > 0).collect();
    println!("{n}: made {made:?}");
}

fn name(order: &Order) -> String {
    let text = match order {
        Order::S3(command) => format!("{command:?}"),
        other => format!("{other:?}"),
    };
    text.split([' ', '{', '(']).next().unwrap_or_default().to_owned()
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
    let mut games: Vec<GameId> = seats.iter().map(|(tribe, _)| tribe.game).chain([GameId::S4]).collect();
    games.sort();
    games.dedup();

    let folder = files::folder(GameId::S4).ok_or("no files of Settlers IV")?;
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).map_err(|e| e.to_string())?)), wl: None };
    let path = Path::new(map);
    let data = MapData::open(GameId::S4, path).or_else(|e| MapData::open(GameId::S3, path).map_err(|_| e))?;
    let mut setup = Setup::for_map(&data, map, "arena", games)?;
    setup.goods = number("goods", setup.goods.into()) as u8;
    if number("vanilla", 0) == 0 {
        // as people play it: whoever is stuck does something about it, see `Tweaks`
        let usual = ["make_way", "sturdy_computers"];
        let mut options = setup.options.clone();
        options.retain(|o| !usual.contains(&o.0.as_str()));
        options.extend(usual.map(|key| (key.to_owned(), 1)));
        setup.set_options(options);
    }
    // (`--stone_mine 1`: any other rule of the match by its name)
    const OWN: [&str; 9] = ["minutes", "every", "seed", "check", "goods", "list", "vanilla", "pace", "edge"];
    for (name, value) in ["pace", "edge"].iter().zip(&wusel_match::mixed::TRIAL) {
        value.store(number(name, 100), std::sync::atomic::Ordering::Relaxed);
    }
    let rules = options.iter().filter(|o| !OWN.contains(&o.0.as_str())).map(|(key, &value)| (key.clone(), value as i32));
    setup.set_options(setup.options.iter().cloned().chain(rules).collect());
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
    let players = setup.players();
    let begun = Instant::now();
    let mut m = setup.begin(&data, Some(path), &book, number("seed", 1).into())?;
    println!("begun after {:?}", begun.elapsed());
    let list = number("list", 0) > 0;
    show(&m, &players, list);
    let mut crew = Crew::default();
    let (mut worst, mut sum) = (Duration::ZERO, Duration::ZERO);
    let (mut faults, every) = (0, number("every", 5) * 60_000 / m.tick_ms());
    let mut owners = BTreeMap::new();
    let mut ordered = BTreeMap::<String, u32>::new();
    for tick in 0..number("minutes", 30) * 60_000 / m.tick_ms() {
        let orders = crew.think(&m);
        for (player, order) in orders.iter().filter(|(_, o)| matches!(o, Order::S3(_))) {
            *ordered.entry(format!("{player} {}", name(order))).or_default() += 1;
        }
        let begun = Instant::now();
        m.step(&orders);
        let took = begun.elapsed();
        for refusal in m.refused(tick) {
            *ordered.entry(format!("{} {} refused: {:?}", refusal.player, name(&refusal.order), refusal.why)).or_default() += 1;
        }
        (worst, sum) = (worst.max(took), sum + took);
        let Some(mixed) = m.mixed() else { return Err("only one game is played".into()) };
        for pair in mixed.s3_pairs() {
            if let Some(before) = owners.insert(pair.s4, pair.owner).filter(|before| *before != pair.owner) {
                println!("{:3}:{:02} player {} takes a tower of player {before}", tick / 1200, tick / 20 % 60, pair.owner);
            }
        }
        if tick % number("check", 100) == 0 {
            for fault in mixed.check() {
                println!("tick {tick}: {fault}");
                faults += 1;
            }
            if faults > 20 {
                return Err("too many faults".into());
            }
        }
        let over = players.iter().filter(|&&p| !m.defeated(p)).count() < 2 && players.len() > 1;
        if (tick + 1) % every == 0 || over {
            show(&m, &players, list);
            println!("{:?} a tick, at most {worst:?}, {} + {} pairs", sum / every, m.mixed().map_or(0, |m| m.pairs().len()), m.mixed().map_or(0, |m| m.s3_pairs().len()));
            (worst, sum) = (Duration::ZERO, Duration::ZERO);
        }
        if over {
            println!("decided after {} minutes", tick / 1200);
            break;
        }
    }
    if let Some(g) = m.mixed().filter(|_| list).and_then(|mixed| mixed.s3()) {
        println!("orders {ordered:?}");
        players.iter().filter(|&&p| m.mixed().is_some_and(|mixed| mixed.plays_s3(p))).for_each(|&p| list_s3(g, p));
    }
    println!("{:016x}", m.state_hash());
    Ok(())
}

fn main() -> ExitCode {
    wusel_ai_s2::register();
    wusel_ai_s3::register();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
