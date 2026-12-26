// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs a map of The Settlers III without a window.
//!
//! ```text
//! s3-sim MAP [--ticks N] [--seed N] [--opening | --economy] [--mixed] [--battle N [--peace N]] [--every N]
//! ```
//!
//! A tick has 25 ms. `--opening` lets every player build the first houses,
//! `--economy` a complete economy: an hour has 144000 ticks. `--mixed` gives
//! the players different peoples. `--battle` gives everybody N soldiers who
//! attack each other all the time, after `--peace` N minutes. `--every` prints a line and a hash every N
//! ticks, for comparing two runs.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use wusel_formats_s3::map::MapFile;
use wusel_s3::arena::BuildingId;
use wusel_s3::ground::Crop;
use wusel_s3::kinds::{Good, People};
use wusel_s3::load::{Setup, start};
use wusel_s3::battle;
use wusel_s3::opening::{self, Settlement};
use wusel_s3::state::State;
use wusel_s3::timer::SLICE;

/// Ticks between two orders in a battle.
const MARCH: u32 = 1200;

struct Arguments {
    map: PathBuf,
    ticks: u32,
    seed: u64,
    opening: bool,
    battle: usize,
    /// Ticks until the battle begins.
    peace: u32,
    economy: bool,
    mixed: bool,
    every: Option<u32>,
}

fn arguments() -> Result<Arguments, String> {
    let mut result = Arguments {
        map: PathBuf::new(),
        ticks: 2400,
        seed: 1,
        opening: false,
        battle: 0,
        peace: 0,
        economy: false,
        mixed: false,
        every: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || -> Result<u64, String> {
            let value = args.next().ok_or(format!("{arg} needs a number"))?;
            value.parse().map_err(|_| format!("{value} is not a number"))
        };
        match arg.as_str() {
            "--ticks" => result.ticks = number()?.min(u32::MAX as u64 / SLICE as u64) as u32,
            "--seed" => result.seed = number()?,
            "--every" => result.every = Some(number()?.clamp(1, u32::MAX as u64) as u32),
            "--opening" => result.opening = true,
            "--battle" => result.battle = number()?.min(10_000) as usize,
            "--peace" => result.peace = number()?.min(1000) as u32 * 60_000 / SLICE,
            "--economy" => result.economy = true,
            "--mixed" => result.mixed = true,
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}")),
            _ => result.map = arg.into(),
        }
    }
    if result.map.as_os_str().is_empty() {
        return Err("usage: s3-sim MAP [--ticks N] [--seed N] [--opening | --economy] [--mixed] [--battle N [--peace N]] [--every N]".into());
    }
    Ok(result)
}

fn run(args: Arguments) -> Result<(), String> {
    let map = MapFile::open(&args.map).map_err(|e| e.to_string())?;
    let mut setup = Setup::of_map(&map).map_err(|e| e.to_string())?;
    setup.seed = args.seed;
    if args.mixed {
        for (i, seat) in setup.seats.iter_mut().enumerate() {
            if let Some(seat) = seat {
                seat.people = People::ALL[i % People::COUNT];
            }
        }
    }
    let before = Instant::now();
    let (mut state, left_out) = start(&map, &setup).map_err(|e| e.to_string())?;
    let (width, height) = state.size();
    println!("{width}×{height}, {} players, loaded in {:?}", state.players.len(), before.elapsed());
    if !left_out.is_empty() {
        let mut kinds: BTreeMap<_, usize> = BTreeMap::new();
        for (name, _) in &left_out {
            *kinds.entry(*name).or_default() += 1;
        }
        println!("no room for: {kinds:?}");
    }
    if args.opening {
        for player in 0..state.players.len() as u8 {
            let places = opening::play(&mut state, player, &opening::FIRST);
            println!("player {player} builds {} of {}", places.iter().flatten().count(), places.len());
        }
    }
    let players = if args.economy { state.players.len() } else { 0 };
    let mut settlements: Vec<Settlement> =
        (0..players).map(|i| Settlement::new(i as u8, state.players[i].people)).collect();
    let mut planning = Duration::ZERO;
    let before = Instant::now();
    let mut slowest = (0, before.elapsed());
    let mut told: BTreeMap<String, u32> = BTreeMap::new();
    for tick in 1..=args.ticks {
        let begin = Instant::now();
        if args.battle > 0 && tick == args.peace + 1 {
            muster(&mut state, args.battle);
        }
        if args.battle > 0 && tick > args.peace && tick % MARCH == 1 {
            battle::march(&mut state);
        }
        if (tick * SLICE).is_multiple_of(Settlement::PERIOD) {
            settlements.iter_mut().for_each(|s| s.turn(&mut state));
            planning += begin.elapsed();
        }
        let begin = Instant::now();
        state.step();
        slowest = slowest.max((begin.elapsed().as_micros() as u64, before.elapsed()));
        if args.every.is_some_and(|n| tick % n == 0) {
            let soldiers = |p| state.movables.iter().filter(|m| m.player == p && m.kind.is_soldier()).count();
            let soldiers: Vec<usize> = (0..state.players.len() as u8).map(soldiers).collect();
            let mana: Vec<u32> = state.players.iter().map(|p| p.mana.made).collect();
            let cargo = state.movables.iter().filter_map(|m| m.transport()).flat_map(|t| &t.cargo);
            println!(
                "{tick:>7} {:016x} {} movables, soldiers {soldiers:?}, mana made {mana:?}, {} goods with donkeys",
                state.quick_hash(),
                state.movables.len(),
                cargo.map(|c| c.1 as u32).sum::<u32>(),
            );
        }
        for notice in state.take_notices() {
            let name = format!("{notice:?}");
            let name = name.split([' ', '{']).next().unwrap_or_default();
            *told.entry(name.to_string()).or_default() += 1;
        }
    }
    // looking for places to build is no part of the rules
    let time = (before.elapsed() - planning).as_secs_f64();
    let game = args.ticks as f64 * SLICE as f64 / 1000.0;
    summary(&mut state);
    for (player, s) in settlements.iter().enumerate().filter(|(_, s)| !s.left_out.is_empty()) {
        println!("player {player} found no place for {:?}", s.left_out);
    }
    println!("told: {told:?}");
    println!("hash {:016x}", state.hash());
    println!("{game:.0} s of the game in {time:.2} s: {:.0} times as fast", game / time.max(1e-9));
    println!("slowest tick: {:.1} ms", slowest.0 as f64 / 1000.0);
    Ok(())
}

fn muster(state: &mut State, soldiers: usize) {
    for player in 0..state.players.len() as u8 {
        let count = state.with(|w| battle::muster(w, player, soldiers)).unwrap_or(0);
        println!("player {player} has {count} soldiers more");
    }
}

fn summary(state: &mut State) {
    for player in 0..state.players.len() as u8 {
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for m in state.movables.iter().filter(|m| m.player == player) {
            *kinds.entry(m.kind.name()).or_default() += 1;
        }
        let own = || state.buildings.iter().filter(|b| b.player == player);
        let (finished, all) = (own().filter(|b| b.is_finished()).count(), own().count());
        let p = &state.players[player as usize];
        println!("player {player}, {}: {finished} of {all} buildings finished", p.people.name());
        println!("  {kinds:?}");
        let made: Vec<String> = Good::ALL
            .iter()
            .zip(&p.statistics.produced)
            .filter(|(_, n)| **n > 0)
            .map(|(g, n)| format!("{n} {}", g.name()))
            .collect();
        println!("  {} enemies killed{}", p.statistics.kills, if p.lost { ", has lost" } else { "" });
        println!("  made: {}", if made.is_empty() { "nothing".into() } else { made.join(", ") });
        let ids: Vec<BuildingId> = own().map(|b| b.id).collect();
        let idle: Vec<String> = state
            .with(|w| {
                let why = |id| Some(format!("{}: {:?}", w.s.buildings.get(id)?.kind.name(), w.why_idle(id)?));
                ids.into_iter().filter_map(why).collect()
            })
            .unwrap_or_default();
        let sites = state.buildings.iter().filter(|b| b.player == player && !b.is_finished());
        for b in sites {
            let requests = b.requests().filter_map(|key| state.economy.requests.get(key));
            let missing = requests.filter(|r| r.missing.is_some_and(|m| m > 0));
            let missing: Vec<_> = missing.map(|r| (r.missing.unwrap_or(0), r.good.name())).collect();
            let (kind, at) = (b.kind.name(), b.pos.xy());
            println!("  site: {kind} at {at:?}, {:?}, priority {:?}, missing {missing:?}", b.phase, b.priority);
        }
        // (they do not grow: with none left, every site stands still)
        let stones = state.with(|w| {
            let places = (0..w.g.size().0 * w.g.size().1).map(|tile| w.place(tile as usize));
            places.filter(|&p| w.g.can_harvest(p, Crop::Stone) && w.owner(p) == Some(player)).count()
        });
        println!("  stones on its land: {}", stones.unwrap_or(0));
        println!("  idle: {}", if idle.is_empty() { "nobody".into() } else { idle.join(", ") });
    }
}

fn main() -> ExitCode {
    match arguments().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
