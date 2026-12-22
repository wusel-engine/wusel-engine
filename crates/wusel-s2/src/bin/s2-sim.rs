// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs a map without a window: `s2-sim <map file> [frames] [--players n] [--check n]`.
//! Every player builds up an economy near his headquarters, building by building. Prints what
//! has become of it and what was produced, the hash of the state, and how long a game frame
//! takes.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Instant;
use wusel_s2::State;
use wusel_s2::data::{BuildingType, Good, Job, Nation};
use wusel_s2::notes::{Message, Note};
use wusel_s2::object::Kind;
use wusel_s2::opening::Economy;
use wusel_s2::settings::{PlayerSetup, Settings};

/// How often the players look whether they can order something.
const LOOK: u32 = 200;

struct Options {
    map: String,
    frames: u32,
    players: Option<usize>,
    /// Look for contradictions every so many frames.
    check: Option<u32>,
}

fn options() -> Option<Options> {
    let mut args = std::env::args().skip(1);
    let mut options = Options { map: args.next()?, frames: 20_000, players: None, check: None };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--players" => options.players = Some(args.next()?.parse().ok()?),
            "--check" => options.check = Some(args.next()?.parse().ok()?),
            frames => options.frames = frames.parse().ok()?,
        }
    }
    Some(options)
}

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("usage: s2-sim <map file> [frames] [--players n] [--check every n frames]");
        return ExitCode::FAILURE;
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let map = wusel_formats_s2::Map::open(options.map.as_ref())?;
    let players = options.players.unwrap_or(map.start_positions().len());
    let nations = [Nation::Romans, Nation::Vikings, Nation::Africans, Nation::Japanese];
    let players: Vec<_> = (0..players).map(|i| PlayerSetup::human(nations[i % nations.len()])).collect();
    let begin = Instant::now();
    let mut state = State::from_map(&map, &players, Settings::default())?;
    let size = state.world.size();
    println!(
        "{} ({} × {}), {} players, {} harbour places, loaded in {} ms",
        map.header.title,
        size.w,
        size.h,
        players.len(),
        state.world.seas.harbors.len(),
        begin.elapsed().as_millis()
    );
    let mut economies: Vec<Economy> = (0..players.len() as u8).map(Economy::new).collect();
    let mut produced = vec![BTreeMap::<Good, u32>::new(); players.len()];
    let mut news = vec![BTreeMap::<String, u32>::new(); players.len()];

    let begin = Instant::now();
    let mut slowest = 0;
    let mut checking = std::time::Duration::ZERO;
    for _ in 0..options.frames {
        let frame = Instant::now();
        state.step();
        slowest = slowest.max(frame.elapsed().as_micros());
        if state.now() % LOOK == 1 {
            for economy in &mut economies {
                economy.go_on(&mut state);
            }
        }
        for note in state.take_notes() {
            match note {
                Note::Produced { player, good, .. } => {
                    *produced[usize::from(player)].entry(good.counted()).or_default() += 1;
                }
                Note::Message { player, message, .. } if !matches!(message, Message::BuildingFinished(_)) => {
                    *news[usize::from(player)].entry(format!("{message:?}")).or_default() += 1;
                }
                _ => {}
            }
        }
        if options.check.is_some_and(|n| n > 0 && state.now().is_multiple_of(n)) {
            let check = Instant::now();
            let faults = state.check();
            if !faults.is_empty() {
                return Err(format!("frame {}:\n{}", state.now(), faults.join("\n")).into());
            }
            checking += check.elapsed();
        }
    }
    let time = (begin.elapsed() - checking).as_secs_f64();

    for (i, player) in state.players.iter().enumerate() {
        let buildings: Vec<String> = BuildingType::ALL
            .into_iter()
            .map(|typ| (typ, state.count_buildings(i as u8, typ)))
            .filter(|&(_, (done, sites))| done + sites > 0)
            .map(|(typ, (done, sites))| if sites == 0 { format!("{done} {typ:?}") } else { format!("{done} {typ:?} (+{sites})") })
            .collect();
        println!(
            "player {i}: {}; {} roads, {} wares on the way, {} boards, {} stones, {} helpers",
            buildings.join(", "),
            player.roads.len(),
            player.wares.len(),
            player.stock.goods[Good::Boards],
            player.stock.goods[Good::Stones],
            player.stock.people[Job::Helper],
        );
        let list = |counts: &BTreeMap<String, u32>| {
            counts.iter().map(|(what, n)| format!("{n} {what}")).collect::<Vec<_>>().join(", ")
        };
        let goods = produced[i].iter().map(|(good, &n)| (format!("{good:?}"), n)).collect();
        println!("    produced: {}", list(&goods));
        println!("    news: {}", list(&news[i]));
        if !economies[i].left_out.is_empty() {
            println!("    no place for {:?}", economies[i].left_out);
        }
    }
    let count = |test: fn(&Kind) -> bool| state.objects().filter(|(_, o)| test(&o.kind)).count();
    println!(
        "{} objects ({} trees, {} people, {} animals), {} events waiting",
        state.objects().count(),
        count(|k| matches!(k, Kind::Tree(_))),
        count(|k| matches!(k, Kind::Figure(_))),
        count(|k| matches!(k, Kind::Animal(_))),
        state.events.len()
    );
    println!(
        "{} frames in {time:.2} s: {:.4} ms per frame, slowest {:.2} ms; hash {:016x}, {} random numbers",
        options.frames,
        time * 1000.0 / f64::from(options.frames.max(1)),
        slowest as f64 / 1000.0,
        state.hash(),
        state.rng.calls
    );
    Ok(())
}
