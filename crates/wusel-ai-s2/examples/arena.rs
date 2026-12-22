// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches between computer players, without a window: to see how one does, and to compare.
//!
//! ```text
//! arena play <map> <seat,seat…> [--minutes 30] [--seed 1] [--every 5] [--csv file]
//! arena tournament <map…> --seats <seat,seat…> [--minutes 60] [--seeds 2] [--jobs 2]
//! ```
//!
//! A seat is `aijh:4`: the computer player's id and its level; `aijh:4:sight` may see the
//! whole map. `play` prints how everybody does every few minutes. A tournament lets every
//! two of the seats meet on every map with every seed, twice, so that both have each start
//! position; each match is a process of its own.
//!
//! The end is defeat or the time limit. Then somebody has won who has half as much land
//! again as the other one; everything else is a draw.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wusel_match::ai::{Cheat, Computer, Crew};
use wusel_match::setup::{MapData, Setup};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_s2::commands::Refused;
use wusel_s2::data::BuildingType;
use wusel_s2::statistics::Stat;

const FRAMES: u32 = 20 * 60;

/// The words that are no options, and the options.
struct Args {
    words: Vec<String>,
    options: BTreeMap<String, String>,
}

impl Args {
    fn new() -> Self {
        let mut args = Self { words: Vec::new(), options: BTreeMap::new() };
        let mut all = std::env::args().skip(1);
        while let Some(arg) = all.next() {
            match arg.strip_prefix("--") {
                Some(name) => drop(args.options.insert(name.to_owned(), all.next().unwrap_or_default())),
                None => args.words.push(arg),
            }
        }
        args
    }

    fn number(&self, name: &str, usual: u32) -> u32 {
        self.options.get(name).and_then(|v| v.parse().ok()).unwrap_or(usual)
    }
}

fn computer(text: &str) -> Result<Computer, String> {
    let mut parts = text.split(':');
    let (ai, level) = (parts.next().unwrap_or_default(), parts.next().and_then(|l| l.parse().ok()).unwrap_or(1));
    let mut computer = Computer::new(ai, level);
    if parts.next() == Some("sight") {
        computer.set_cheat(Cheat::Sight, true);
    }
    if computer.is_possible() { Ok(computer) } else { Err(format!("there is no computer player {text}")) }
}

fn begin(map: &str, seats: &[Computer], seed: u32) -> Result<Match, String> {
    let path = Path::new(map);
    let data = MapData::open(GameId::S2, path)?;
    let mut setup = Setup::for_map(&data, map, "arena", vec![GameId::S2])?;
    let mut free = 0;
    for (i, place) in setup.places.iter_mut().enumerate() {
        place.computer = None;
        if !place.closed && free < seats.len() {
            place.tribe = Some(wusel_match::setup::Tribe { game: GameId::S2, number: (i % 4) as u8 });
            place.computer = Some(seats[free].clone());
            free += 1;
        } else {
            place.closed = true;
        }
    }
    if free < seats.len() {
        return Err(format!("{map} has room for {free} players only"));
    }
    setup.begin(&data, Some(path), &Rulebook::default(), seed.into())
}

/// How often the rules said no, by reason and order. The orders are tried on a copy, for a
/// match does not tell.
#[derive(Default)]
struct Refusals {
    orders: BTreeMap<u8, u32>,
    refused: BTreeMap<u8, u32>,
    kinds: BTreeMap<String, u32>,
}

impl Refusals {
    fn count(&mut self, m: &Match, orders: &[(u8, Order)]) {
        let Some(mut state) = m.s2().filter(|_| !orders.is_empty()).cloned() else { return };
        for (player, order) in orders {
            let Order::S2(command) = order else { continue };
            *self.orders.entry(*player).or_default() += 1;
            if let Err(why) = state.command(player - 1, command) {
                self.add(*player, command, why);
            }
        }
    }

    fn add(&mut self, player: u8, command: &wusel_s2::commands::Command, why: Refused) {
        *self.refused.entry(player).or_default() += 1;
        let text = format!("{command:?}");
        let name = text.split([' ', '{', '(']).next().unwrap_or_default();
        *self.kinds.entry(format!("{name}: {why}")).or_default() += 1;
    }
}

/// How a player does.
#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    land: i32,
    buildings: usize,
    military: usize,
    sites: usize,
    soldiers: u32,
    defeated: bool,
}

fn standing(m: &Match, player: u8) -> Standing {
    let Some(state) = m.s2() else { return Standing::default() };
    let p = &state.players[usize::from(player) - 1];
    Standing {
        land: p.statistics.current[Stat::Country],
        buildings: BuildingType::ALL.into_iter().map(|b| state.count_buildings(player - 1, b).0).sum(),
        military: p.military.len(),
        sites: p.sites.len(),
        soldiers: wusel_s2::data::SOLDIERS.iter().map(|&j| p.stock.people[j]).sum(),
        defeated: p.defeated,
    }
}

fn play(args: &Args) -> Result<(), String> {
    let [_, map, seats] = &args.words[..] else { return Err("arena play <map> <seat,seat…>".into()) };
    let seats: Vec<_> = seats.split(',').map(computer).collect::<Result<_, _>>()?;
    let minutes = args.number("minutes", 30);
    let every = args.number("every", 5).max(1);
    let check = args.number("check", 1) != 0;
    let mut m = begin(map, &seats, args.number("seed", 1))?;
    let players: Vec<u8> = (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()).collect();
    let mut crew = Crew::default();
    let mut orders = Vec::new();
    let mut refusals = Refusals::default();
    let (mut thinking, mut longest, mut playing) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut csv = String::from("minute,player,land,buildings,military,sites,soldiers\n");
    println!("minute player   land buildings military sites soldiers");
    let mut end = "time";
    for tick in 0..minutes * FRAMES {
        if check {
            refusals.count(&m, &orders);
        }
        let start = Instant::now();
        m.step(&orders);
        let stepped = Instant::now();
        orders = crew.think(&m);
        let thought = stepped.elapsed();
        playing += stepped - start;
        thinking += thought;
        longest = longest.max(thought);
        let over = players.len() > 1 && players.iter().filter(|&&p| !m.defeated(p)).count() < 2;
        if (tick + 1) % (every * FRAMES) == 0 || over {
            for &p in &players {
                let s = standing(&m, p);
                let minute = (tick + 1) / FRAMES;
                println!(
                    "{minute:6} {p:6} {:6} {:9} {:8} {:5} {:8}",
                    s.land, s.buildings, s.military, s.sites, s.soldiers
                );
                let _ = writeln!(csv, "{minute},{p},{},{},{},{},{}", s.land, s.buildings, s.military, s.sites, s.soldiers);
            }
        }
        if over {
            end = "defeat";
            break;
        }
    }
    if let Some(file) = args.options.get("csv") {
        std::fs::write(file, csv).map_err(|e| format!("{file}: {e}"))?;
    }
    for (kind, n) in &refusals.kinds {
        println!("{n:6} × {kind}");
    }
    if args.options.contains_key("list")
        && let Some(state) = m.s2()
    {
        for &p in &players {
            let count = |b| (b, state.count_buildings(p - 1, b));
            let all: Vec<_> = BuildingType::ALL.into_iter().map(count).filter(|(_, n)| *n != (0, 0)).collect();
            println!("{p}: {all:?}");
        }
    }
    let ticks = m.tick().max(1);
    println!(
        "rules {:.1} µs, thinking {:.1} µs a tick for all, {:.1} ms at most; hash {:016x}",
        playing.as_secs_f64() * 1e6 / f64::from(ticks),
        thinking.as_secs_f64() * 1e6 / f64::from(ticks),
        longest.as_secs_f64() * 1e3,
        m.state_hash()
    );
    // For the tournament.
    let mut line = format!("RESULT {end} {}", ticks / FRAMES);
    for &p in &players {
        let s = standing(&m, p);
        let of = |map: &BTreeMap<u8, u32>| map.get(&p).copied().unwrap_or(0);
        let land = if s.defeated { 0 } else { s.land };
        let _ = write!(line, " {land}:{}:{}:{}:{}", s.buildings, s.soldiers, of(&refusals.refused), of(&refusals.orders));
    }
    println!("{line}");
    Ok(())
}

/// Land at the end by seat, 0 for the defeated, and whether time ran out.
fn run(map: &str, seats: [&str; 2], minutes: u32, seed: u32) -> Result<([f64; 2], bool), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = Command::new(me)
        .args(["play", map, &seats.join(","), "--check", "0"])
        .args(["--minutes", &minutes.to_string(), "--seed", &seed.to_string(), "--every", "1000"])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().find_map(|l| l.strip_prefix("RESULT ")) else {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    };
    let words: Vec<&str> = line.split(' ').collect();
    let land = |i: usize| words.get(i)?.split(':').next()?.parse().ok();
    match (land(2), land(3)) {
        (Some(a), Some(b)) => Ok(([a, b], words[0] == "time")),
        _ => Err(format!("cannot read {line}")),
    }
}

/// Points of the first against the second: 1, 0 or a half.
fn points([a, b]: [f64; 2]) -> f64 {
    const CLEAR: f64 = 1.5;
    if a > b * CLEAR {
        1.0
    } else if b > a * CLEAR {
        0.0
    } else {
        0.5
    }
}

/// How strong each is, as an Elo number around 0, and how sure that is (95 %). Every two
/// have an imagined draw behind them, so that nobody who won everything is infinitely good.
fn ratings(players: usize, games: &[(usize, usize, f64)]) -> Vec<(f64, f64)> {
    const ELO: f64 = 173.717_792_8;
    let mut all: Vec<(usize, usize, f64)> = games.to_vec();
    for a in 0..players {
        all.extend((a + 1..players).map(|b| (a, b, 0.5)));
    }
    let expected = |a: f64, b: f64| 1.0 / (1.0 + (b - a).exp());
    let mut strength = vec![0.0; players];
    let mut information = vec![0.0; players];
    for _ in 0..200 {
        for p in 0..players {
            let (mut slope, mut curve) = (0.0, 1e-9);
            for &(a, b, won) in &all {
                let e = expected(strength[a], strength[b]);
                if a == p {
                    slope += won - e;
                } else if b == p {
                    slope += e - won;
                } else {
                    continue;
                }
                curve += e * (1.0 - e);
            }
            strength[p] += (slope / curve).clamp(-1.0, 1.0);
            information[p] = curve;
        }
        let middle = strength.iter().sum::<f64>() / players as f64;
        strength.iter_mut().for_each(|s| *s -= middle);
    }
    strength.iter().zip(&information).map(|(s, i)| (s * ELO, 1.96 * ELO / f64::sqrt(*i))).collect()
}

fn tournament(args: &Args) -> Result<(), String> {
    let maps = &args.words[1..];
    let seats: Vec<&str> = args.options.get("seats").map(|s| s.split(',').collect()).unwrap_or_default();
    if maps.is_empty() || seats.len() < 2 {
        return Err("arena tournament <map…> --seats <seat,seat…>".into());
    }
    for seat in &seats {
        computer(seat)?;
    }
    let minutes = args.number("minutes", 60);
    let mut todo = Vec::new();
    for map in maps {
        for seed in 1..=args.number("seeds", 2) {
            for a in 0..seats.len() {
                for b in a + 1..seats.len() {
                    todo.extend([(map, seed, a, b), (map, seed, b, a)]);
                }
            }
        }
    }
    todo.reverse();
    let todo = Mutex::new(todo);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..args.number("jobs", 2).max(1) {
            scope.spawn(|| {
                loop {
                    let Some((map, seed, a, b)) = todo.lock().unwrap_or_else(|e| e.into_inner()).pop() else { break };
                    let result = run(map, [seats[a], seats[b]], minutes, seed);
                    let name = Path::new(map).file_stem().unwrap_or_default().to_string_lossy();
                    match result {
                        Ok((land, timeout)) => {
                            println!("{name} seed {seed}: {} {:.0} : {:.0} {}{}", seats[a], land[0], land[1], seats[b], if timeout { "" } else { " (defeat)" });
                            done.lock().unwrap_or_else(|e| e.into_inner()).push((a, b, points(land), timeout));
                        }
                        Err(why) => println!("{name} seed {seed}: {} against {} failed: {why}", seats[a], seats[b]),
                    }
                }
            });
        }
    });
    let done = done.into_inner().unwrap_or_default();
    let games: Vec<_> = done.iter().map(|&(a, b, won, _)| (a, b, won)).collect();
    let rated = ratings(seats.len(), &games);
    let mut order: Vec<usize> = (0..seats.len()).collect();
    order.sort_by(|&a, &b| rated[b].0.total_cmp(&rated[a].0));
    println!("\n{:20} {:>5} {:>5} {:>6} {:>13}", "", "won", "drawn", "lost", "Elo (95 %)");
    for p in order {
        let of = |won: f64| {
            games.iter().filter(|&&(a, b, w)| (a == p && w == won) || (b == p && w == 1.0 - won)).count()
        };
        println!("{:20} {:5} {:5} {:6} {:+6.0} ± {:4.0}", seats[p], of(1.0), of(0.5), of(0.0), rated[p].0, rated[p].1);
    }
    println!("{} matches, {} ended by the clock. Ranges that overlap say nothing about who is better.", done.len(), done.iter().filter(|d| d.3).count());
    Ok(())
}

fn main() -> ExitCode {
    wusel_ai_s2::register();
    let args = Args::new();
    let result = match args.words.first().map(String::as_str) {
        Some("play") => play(&args),
        Some("tournament") => tournament(&args),
        _ => Err("arena play … or arena tournament …, see the top of examples/arena.rs".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
