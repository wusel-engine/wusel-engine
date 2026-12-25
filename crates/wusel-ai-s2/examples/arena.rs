// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches between computer players, without a window: to see how one does, and to compare.
//!
//! ```text
//! arena play <map> <seat,seat…> [--minutes 30] [--seed 1] [--every 5] [--csv file] [--list 1]
//! arena maps <map…>
//! arena tournament <map…> --seats <seat,seat…> [--minutes 60] [--seeds 2] [--jobs 2]
//! ```
//!
//! A seat is `aijh:4`: the computer player's id and its level; `aijh:4:sight` may see the
//! whole map. `play` prints how everybody does every few minutes, with `--list` also all
//! buildings and orders. `maps` tells how many can play there and whether there are places
//! for harbours. A tournament lets every two of the seats meet on every map with every seed,
//! twice, so that both have each start position; each match is a process of its own. Another
//! seed means other start positions too, if the map has more than two. `--options
//! sea_attacks=1,highest_rank=4` changes options of the match, for `play` and `tournament`.
//! The same words play the same match again. `all=1` sets all options to their first other
//! value, `all=2` to the second and so on; what follows counts more.
//!
//! `--verify 1` saves the match half way and at the end goes on from there with the same
//! orders, and also plays them from the beginning: everything has to come out the same.
//!
//! `--full 1` plays on to the time limit when only one is left.
//!
//! Besides those of the game there are variants of `aijh` to compare: `aijh-targets` attacks
//! where it is stronger by the most, `aijh-roads` relieves crowded roads.
//!
//! The end is defeat or the time limit. Then somebody has won who has half as much land
//! again as the other one; everything else is a draw. The start position often decides more
//! than the player. So the table shows a second number that needs fewer matches: the share
//! of the land that a player had, both matches of a pair taken together.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wusel_ai_s2::aijh::{Aijh, Options, Style, army};
use wusel_match::ai::{self, Ai, Cheat, Computer, Crew};
use wusel_match::setup::{MapData, Setup};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_s2::commands::{Command as S2Command, Refused};
use wusel_s2::data::{BuildingType, Good};
use wusel_s2::statistics::Stat;

const FRAMES: u32 = 20 * 60;
/// It looks closer at times longer than this.
const SLOW: Duration = Duration::from_millis(2);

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

    fn text(&self, name: &str) -> &str {
        self.options.get(name).map_or("", String::as_str)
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

/// `--options key=1,key=2`: options of the match.
fn options(text: &str) -> Result<Vec<(String, i32)>, String> {
    let one = |part: &str| {
        let (key, value) = part.split_once('=')?;
        Some((key.to_owned(), value.parse().ok()?))
    };
    let mut set: Vec<(String, i32)> = Vec::new();
    for part in text.split(',').filter(|p| !p.is_empty()) {
        let (key, value) = one(part).ok_or_else(|| format!("{part} is no option=number"))?;
        if key == "all" {
            set = all_options(value);
        } else {
            set.retain(|(old, _)| *old != key);
            set.push((key, value));
        }
    }
    Ok(set)
}

/// Every option of the rules, set to its `n`th other value.
fn all_options(n: i32) -> Vec<(String, i32)> {
    // of the lobby, not of the rules
    let elsewhere = ["shared_tribes", "match_speed", "coop_campaign"];
    let ours = wusel_options::OPTIONS.iter().filter(|o| {
        o.scope == wusel_options::Scope::Rule && o.fits(&[wusel_options::Game::S2]) && !elsewhere.contains(&o.key)
    });
    let value = |o: &wusel_options::Opt| match o.kind {
        wusel_options::Kind::Switch => 1,
        wusel_options::Kind::Choice(words) => 1 + (n - 1).rem_euclid(words.len() as i32 - 1),
        _ => (0..n).fold(0, |v, _| o.step(v, 1)),
    };
    ours.map(|o| (o.key.to_owned(), value(o))).collect()
}

/// Half a match kept in bytes, and everything that was ordered since the beginning.
struct Verify {
    begun: Match,
    orders: Vec<Vec<(u8, Order)>>,
    saved: Option<(usize, Vec<u8>)>,
}

impl Verify {
    fn check(&self, m: &Match) -> Result<(), String> {
        let play = |mut m: Match, orders: &[Vec<(u8, Order)>]| {
            orders.iter().for_each(|o| m.step(o));
            m.state_hash()
        };
        if play(self.begun.clone(), &self.orders) != m.state_hash() {
            return Err("the same orders lead to another end".into());
        }
        let Some((tick, bytes)) = &self.saved else { return Ok(()) };
        let loaded = Match::from_bytes(bytes, &Rulebook::default())?;
        if play(loaded, &self.orders[*tick..]) != m.state_hash() {
            return Err(format!("the match saved at {tick} goes on in another way"));
        }
        println!("verified: replayed from the start and from {} bytes saved at {tick}", bytes.len());
        Ok(())
    }
}

fn begin(map: &str, seats: &[Computer], seed: u32, options: &[(String, i32)]) -> Result<Match, String> {
    let path = Path::new(map);
    let game = if map.ends_with("s1world") { GameId::S1 } else { GameId::S2 };
    let data = MapData::open(game, path)?;
    let mut setup = Setup::for_map(&data, map, "arena", vec![game])?;
    let free: Vec<usize> = (0..setup.places.len()).filter(|&i| !setup.places[i].closed).collect();
    if free.len() < seats.len() {
        return Err(format!("{map} has room for {} players only", free.len()));
    }
    for place in &mut setup.places {
        (place.computer, place.closed) = (None, true);
    }
    let first = seed.wrapping_sub(1) as usize % free.len();
    let mut taken: Vec<usize> = free.iter().cycle().skip(first).take(seats.len()).copied().collect();
    taken.sort_unstable();
    for (&i, seat) in taken.iter().zip(seats) {
        let place = &mut setup.places[i];
        place.closed = false;
        place.tribe = Some(wusel_match::setup::Tribe { game, number: if game == GameId::S1 { 0 } else { (i % 4) as u8 } });
        place.computer = Some(seat.clone());
    }
    setup.options.retain(|(key, _)| options.iter().all(|o| o.0 != *key));
    setup.options.extend_from_slice(options);
    let m = setup.begin(&data, Some(path), &Rulebook::default(), seed.into())?;
    let set = wusel_match::options::of(&m);
    match options.iter().find(|o| !set.contains(o)) {
        Some((key, value)) => Err(format!("Settlers II has no option {key} with the value {value}")),
        None => Ok(m),
    }
}

/// How often the rules said no, by reason and order. The orders are tried on a copy, for a
/// match does not tell.
#[derive(Default)]
struct Refusals {
    orders: BTreeMap<u8, u32>,
    refused: BTreeMap<u8, u32>,
    kinds: BTreeMap<String, u32>,
    /// All orders by name.
    names: BTreeMap<String, u32>,
    /// Attacks by land and sea.
    attacks: BTreeMap<u8, u32>,
}

impl Refusals {
    fn count(&mut self, m: &Match, orders: &[(u8, Order)]) {
        let Some(mut state) = m.s2().filter(|_| !orders.is_empty()).cloned() else { return };
        for (player, order) in orders {
            let Order::S2(command) = order else { continue };
            if matches!(command, S2Command::Attack { .. } | S2Command::SeaAttack { .. }) {
                *self.attacks.entry(*player).or_default() += 1;
            }
            *self.orders.entry(*player).or_default() += 1;
            *self.names.entry(name(command)).or_default() += 1;
            if let Err(why) = state.command(player - 1, command) {
                self.add(*player, command, why);
            }
        }
    }

    fn add(&mut self, player: u8, command: &S2Command, why: Refused) {
        *self.refused.entry(player).or_default() += 1;
        *self.kinds.entry(format!("{}: {why}", name(command))).or_default() += 1;
    }
}

/// Time this thread has had the processor, where the system tells. The clock also counts the
/// time that other programs took.
fn processor_time() -> Option<Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    text.split(' ').next()?.parse().ok().map(Duration::from_nanos)
}

fn name(command: &S2Command) -> String {
    let text = format!("{command:?}");
    text.split([' ', '{', '(']).next().unwrap_or_default().to_owned()
}

/// How a player does.
#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    land: i32,
    buildings: usize,
    military: usize,
    sites: usize,
    soldiers: u32,
    /// Soldiers of others.
    beaten: i32,
    goods: i32,
    /// Everything that was ever made.
    made: u32,
    /// Productivity in percent.
    busy: i32,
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
        beaten: p.statistics.current[Stat::Vanquished],
        goods: p.statistics.current[Stat::Merchandise],
        made: Good::ALL.iter().map(|&g| p.statistics.made_of[g]).sum(),
        busy: p.statistics.current[Stat::Productivity],
        defeated: p.defeated,
    }
}

fn maps(maps: &[String]) -> Result<(), String> {
    println!("players  width height harbour places, joined by sea");
    for map in maps {
        let m = begin(map, &[], 1, &[])?;
        let Some(world) = m.s2().map(|s| &s.world) else { continue };
        let (size, places) = (world.size(), &world.seas.harbors);
        let joined = places.iter().filter(|p| p.routes.iter().any(|r| !r.is_empty())).count();
        println!("{:7} {:6} {:6} {:14} {joined:14}  {map}", m.players(), size.w, size.h, places.len());
    }
    Ok(())
}

fn play(args: &Args) -> Result<(), String> {
    let [_, map, seats] = &args.words[..] else { return Err("arena play <map> <seat,seat…>".into()) };
    let seats: Vec<_> = seats.split(',').map(computer).collect::<Result<_, _>>()?;
    let minutes = args.number("minutes", 30);
    let every = args.number("every", 5).max(1);
    let check = args.number("check", 1) != 0;
    let full = args.number("full", 0) != 0;
    let options = options(args.text("options"))?;
    let mut m = begin(map, &seats, args.number("seed", 1), &options)?;
    let players: Vec<u8> = (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()).collect();
    let mut crew = Crew::default();
    let mut orders = Vec::new();
    let mut refusals = Refusals::default();
    let (mut thinking, mut longest, mut playing) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut csv = String::from("minute,player,land,buildings,military,sites,soldiers,attacks,beaten,goods,made,busy\n");
    let mut verify = (args.number("verify", 0) != 0).then(|| Verify { begun: m.clone(), orders: Vec::new(), saved: None });
    println!("minute player   land buildings military sites soldiers attacks beaten  goods   made busy");
    let mut end = "time";
    for tick in 0..minutes * FRAMES {
        if check {
            refusals.count(&m, &orders);
        }
        if let Some(v) = &mut verify {
            if tick == minutes * FRAMES / 2 {
                v.saved = Some((v.orders.len(), m.to_bytes()));
            }
            v.orders.push(orders.clone());
        }
        let start = Instant::now();
        m.step(&orders);
        let processor = processor_time().filter(|_| check);
        let stepped = Instant::now();
        orders = crew.think(&m);
        let mut thought = stepped.elapsed();
        if thought > SLOW
            && let (Some(before), Some(after)) = (processor, processor_time())
        {
            thought = thought.min(after - before);
        }
        playing += stepped - start;
        thinking += thought;
        longest = longest.max(thought);
        let over = !full && players.len() > 1 && players.iter().filter(|&&p| !m.defeated(p)).count() < 2;
        if (tick + 1) % (every * FRAMES) == 0 || over {
            for &p in &players {
                let s = standing(&m, p);
                let minute = (tick + 1) / FRAMES;
                let attacks = refusals.attacks.get(&p).copied().unwrap_or(0);
                println!(
                    "{minute:6} {p:6} {:6} {:9} {:8} {:5} {:8} {attacks:7} {:6} {:6} {:6} {:4}",
                    s.land, s.buildings, s.military, s.sites, s.soldiers, s.beaten, s.goods, s.made, s.busy
                );
                let _ = writeln!(
                    csv,
                    "{minute},{p},{},{},{},{},{},{attacks},{},{},{},{}",
                    s.land, s.buildings, s.military, s.sites, s.soldiers, s.beaten, s.goods, s.made, s.busy
                );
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
        println!("orders: {:?}", refusals.names);
        for &p in &players {
            let count = |b| (b, state.count_buildings(p - 1, b));
            let all: Vec<_> = BuildingType::ALL.into_iter().map(count).filter(|(_, n)| *n != (0, 0)).collect();
            println!("{p}: {all:?}");
            let made = |g: wusel_s2::data::Good| (g, state.players[usize::from(p) - 1].statistics.made_of[g]);
            println!("{p} made {:?}", wusel_s2::data::Good::ALL.into_iter().map(made).filter(|g| g.1 > 0).collect::<Vec<_>>());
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
    if let Some(verify) = verify {
        verify.check(&m)?;
    }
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
fn run(map: &str, seats: [&str; 2], minutes: u32, seed: u32, options: &str) -> Result<([f64; 2], bool), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = Command::new(me)
        .args(["play", map, &seats.join(","), "--check", "0", "--options", options])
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

/// Part of the land that somebody has.
fn share([a, b]: [f64; 2]) -> f64 {
    if a + b > 0.0 { a / (a + b) } else { 0.5 }
}

/// Mean and how sure that is (95 %).
fn mean(values: &[f64]) -> (f64, f64) {
    let n = values.len().max(1) as f64;
    let mean = values.iter().sum::<f64>() / n;
    let spread = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, 1.96 * (spread / n).sqrt())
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

struct Played<'a> {
    of: (&'a String, u32),
    a: usize,
    b: usize,
    land: [f64; 2],
    timeout: bool,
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
    options(args.text("options"))?;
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
                    let result = run(map, [seats[a], seats[b]], minutes, seed, args.text("options"));
                    let name = Path::new(map).file_stem().unwrap_or_default().to_string_lossy();
                    match result {
                        Ok((land, timeout)) => {
                            let end = if timeout { "" } else { " (defeat)" };
                            let [first, second] = [seats[a], seats[b]];
                            println!("{name} seed {seed}: {first} {:.0} : {:.0} {second}{end}", land[0], land[1]);
                            done.lock().unwrap_or_else(|e| e.into_inner()).push(Played { of: (map, seed), a, b, land, timeout });
                        }
                        Err(why) => println!("{name} seed {seed}: {} against {} failed: {why}", seats[a], seats[b]),
                    }
                }
            });
        }
    });
    let done = done.into_inner().unwrap_or_default();
    let games: Vec<_> = done.iter().map(|g| (g.a, g.b, points(g.land))).collect();
    // Land of the first in both matches of a pair.
    let mut pairs: BTreeMap<(&String, u32, usize, usize), Vec<f64>> = BTreeMap::new();
    for g in &done {
        let (first, second) = (g.a.min(g.b), g.a.max(g.b));
        let of_first = if g.a == first { share(g.land) } else { 1.0 - share(g.land) };
        pairs.entry((g.of.0, g.of.1, first, second)).or_default().push(of_first);
    }
    let pairs: Vec<_> = pairs.iter().filter(|(_, v)| v.len() == 2).map(|(k, v)| (k.2, k.3, (v[0] + v[1]) / 2.0)).collect();
    let rated = ratings(seats.len(), &games);
    let mut order: Vec<usize> = (0..seats.len()).collect();
    order.sort_by(|&a, &b| rated[b].0.total_cmp(&rated[a].0));
    println!("\n{:20} {:>5} {:>5} {:>6} {:>13} {:>16}", "", "won", "drawn", "lost", "Elo (95 %)", "land (95 %)");
    for p in order {
        let of = |won: f64| {
            games.iter().filter(|&&(a, b, w)| (a == p && w == won) || (b == p && w == 1.0 - won)).count()
        };
        let land = |&(a, b, share): &(usize, usize, f64)| match p {
            _ if a == p => Some(100.0 * share),
            _ if b == p => Some(100.0 - 100.0 * share),
            _ => None,
        };
        let (land, sure) = mean(&pairs.iter().filter_map(land).collect::<Vec<_>>());
        println!(
            "{:20} {:5} {:5} {:6} {:+6.0} ± {:4.0} {land:6.1} ± {sure:4.1} %",
            seats[p], of(1.0), of(0.5), of(0.0), rated[p].0, rated[p].1
        );
    }
    println!("{} matches, {} ended by the clock. Ranges that overlap say nothing about who is better.", done.len(), done.iter().filter(|g| g.timeout).count());
    Ok(())
}

fn register() {
    wusel_ai_s2::register();
    let variant = |id: &str, style| {
        let about = ai::About { id: id.into(), ..Aijh::new().about().clone() };
        ai::register(Aijh::variant(about, style));
    };
    variant("aijh-targets", Style { target: army::strongest_target, ..Style::default() });
    variant("aijh-roads", Style { options: Options { relieve_roads: true }, ..Style::default() });
}

fn main() -> ExitCode {
    register();
    let args = Args::new();
    let result = match args.words.first().map(String::as_str) {
        Some("play") => play(&args),
        Some("tournament") => tournament(&args),
        Some("maps") => maps(&args.words[1..]),
        _ => Err("arena play …, maps … or tournament …, see the top of examples/arena.rs".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
