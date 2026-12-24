// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches between computer players, without a window: to see how one does, and to compare.
//!
//! ```text
//! arena <map> <seat,seat…> [--minutes 60] [--seed 1] [--every 20] [--goods 2] [--list 1]
//!       [--show <player>] [--options mono_economy=1,no_defeat=1] [--numbers medicl1.heal=4,…]
//!       [--fights 1]
//! ```
//!
//! A seat is `jsettlers:4`: the computer player's id and its level; `jsettlers:4:sight` may see
//! the whole map, and `jsettlers:4::egypt` plays the Egyptians (else the peoples take turns).
//! Besides the real ones there are `original` (without any of the [`Fixes`]) and one for each
//! of the fixes that has all others: `no-mixed_army` and so on.
//!
//! It prints how everybody does every few minutes, which orders the rules refused, and how
//! long thinking took. `--list 1` also prints the buildings, people and goods of everybody in
//! the end, `--list 2` every time, `--show 2` every order of the second player. `--fights 1`
//! prints with every table how the soldiers died since the last one. `--numbers` changes the
//! balance: the names are those of `crates/wusel-s3/numbers.txt`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use wusel_ai_s3::jsettlers::{Fixes, JSettlers};
use wusel_match::ai::{self, Cheat, Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{Changes, GameId, Match, Order, Rulebook};
use wusel_s3::arena::MovableId;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{Good, MovableKind};
use wusel_s3::movable::Job;
use wusel_s3::movable::soldier::Duty;
use wusel_s3::movable::units::Mode;

/// Ticks of a minute.
const MINUTE: u32 = 20 * 60;
const PEOPLES: [&str; 8] = ["roman", "egypt", "asian", "amazon", "viking", "mayan", "trojan", "roman4"];

type Switch = fn(&mut Fixes);
const SWITCHES: [(&str, Switch); 9] = [
    ("no-mixed_army", |f| f.mixed_army = false),
    ("no-dry_marches", |f| f.dry_marches = false),
    ("no-keep_work_areas", |f| f.keep_work_areas = false),
    ("no-early_towers", |f| f.early_towers = false),
    ("no-measured_building", |f| f.measured_building = false),
    ("no-quick_start", |f| f.quick_start = false),
    ("no-nearest_first", |f| f.nearest_first = false),
    ("no-right_counts", |f| f.right_counts = false),
    ("no-clear_used_up", |f| f.clear_used_up = false),
];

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

/// A computer player and its people.
fn seat(text: &str, number: usize) -> Result<(Computer, u8), String> {
    let mut parts = text.split(':');
    let (ai, level) = (parts.next().unwrap_or_default(), parts.next().and_then(|l| l.parse().ok()).unwrap_or(4));
    let mut computer = Computer::new(ai, level);
    if parts.next() == Some("sight") {
        computer.set_cheat(Cheat::Sight, true);
    }
    let people = parts.next().and_then(|name| PEOPLES.iter().position(|p| *p == name)).unwrap_or(number % 4);
    if computer.is_possible() { Ok((computer, people as u8)) } else { Err(format!("there is no computer player {text}")) }
}

fn begin(map: &str, seats: Vec<(Computer, u8)>, goods: u8, rules: &str, seed: u32, numbers: Changes) -> Result<Match, String> {
    let path = Path::new(map);
    let data = MapData::open(GameId::S3, path)?;
    let mut setup = Setup::for_map(&data, map, "arena", vec![GameId::S3])?;
    setup.set_options(vec![("more_tribes".into(), 1)]);
    let count = seats.len();
    let mut seats = seats.into_iter();
    for place in &mut setup.places {
        place.computer = None;
        match seats.next().filter(|_| !place.closed) {
            Some((computer, number)) => {
                place.tribe = Some(Tribe { game: GameId::S3, number });
                place.computer = Some(computer);
            }
            None => place.closed = true,
        }
    }
    if setup.places.iter().filter(|p| p.computer.is_some()).count() < count {
        return Err(format!("{map} has room for {} players only", setup.places.len()));
    }
    setup.goods = goods;
    for (key, value) in rules.split(',').filter_map(|o| o.split_once('=')) {
        setup.options.push((key.to_owned(), value.parse().map_err(|_| format!("{key}={value}"))?));
    }
    setup.set_changes(GameId::S3, numbers);
    setup.begin(&data, Some(path), &Rulebook::default(), seed.into())
}

fn print_standing(m: &Match, minute: u32) {
    let Some(state) = m.s3() else { return };
    let Some(r) = state.read() else { return };
    for player in (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()) {
        let me = player - 1;
        let land: u32 = r.partitions_of(me).map(|(_, p)| p.tiles as u32).sum();
        let own = state.buildings.iter().filter(|b| b.player == me);
        let (done, sites): (Vec<_>, Vec<_>) = own.partition(|b| b.is_finished());
        let towers = done.iter().filter(|b| b.kind.is_military() && b.is_occupied()).count();
        let stats = &state.players[usize::from(me)].statistics;
        let made = |goods: &[Good]| goods.iter().map(|g| stats.produced[g.index()]).sum::<u32>();
        let count = |fits: &dyn Fn(MovableKind) -> bool| {
            state.movables.iter().filter(|m| m.player == me && fits(m.kind)).count()
        };
        println!(
            "{minute:4} {player:3} {:7} {land:6} {:4}+{:<3} {towers:3} {:5} {:5} | {:5} {:5} {:5} {:4} {:4} {:4} {:4} | {:4} {:4} {:5}{}",
            PEOPLES[state.players[usize::from(me)].people.index()],
            done.len(),
            sites.len(),
            count(&|k| k == MovableKind::Bearer),
            count(&|k| k.is_soldier()),
            made(&[Good::Trunk]),
            made(&[Good::Plank]),
            made(&[Good::Stone]),
            made(&[Good::Fish, Good::Bread, Good::Meat]),
            made(&[Good::Coal]),
            made(&[Good::Iron]),
            made(&state.players[usize::from(me)].people.weapons()),
            stats.soldiers,
            stats.kills,
            state.players[usize::from(me)].mana.made,
            if m.defeated(player) { " defeated" } else { "" },
        );
    }
}

/// How somebody stood in a fight.
#[derive(Clone, Copy)]
struct Stance {
    player: u8,
    pos: Pos,
    kind: MovableKind,
    how: &'static str,
}

/// How the soldiers of each player died.
#[derive(Default)]
struct Losses {
    alive: BTreeMap<MovableId, Stance>,
    /// By player, place and stance: how many, and how many own and other soldiers were near.
    dead: BTreeMap<(u8, &'static str, &'static str), [usize; 3]>,
    kinds: BTreeMap<(u8, String), u32>,
}

impl Losses {
    fn look(&mut self, m: &Match) {
        /// Whoever is so close takes part.
        const NEAR: i32 = 12;
        let Some(state) = m.s3() else { return };
        let Some(r) = state.read() else { return };
        let mut alive = BTreeMap::new();
        for m in state.movables.iter().filter(|m| m.kind.is_soldier()) {
            let Job::Unit(u) = &m.job else { continue };
            let how = match (u.soldier.duty, u.soldier.enemy, u.mode) {
                (Duty::AtDoor(_), ..) => "at the door",
                (Duty::Inside(_), ..) => "in a tower",
                (Duty::Called(_), ..) => "on the way to a tower",
                (_, Some(_), _) => "in a fight",
                (.., Mode::Walk) if u.goes_to.is_some() => "walking",
                _ if u.goes_to.is_some() => "coming",
                _ => "waiting",
            };
            alive.insert(m.id, Stance { player: m.player, pos: m.pos, kind: m.kind, how });
        }
        for (_, gone) in self.alive.iter().filter(|a| !alive.contains_key(a.0)) {
            let place = match r.owner(gone.pos) {
                Some(owner) if owner == gone.player => "at home",
                Some(_) => "at the enemy's",
                None => "outside",
            };
            let near = alive.values().filter(|s| s.how != "in a tower" && s.pos.distance(gone.pos) <= NEAR);
            let (own, others): (Vec<&Stance>, Vec<&Stance>) = near.partition(|s| s.player == gone.player);
            let sum = self.dead.entry((gone.player, place, gone.how)).or_default();
            for (sum, more) in sum.iter_mut().zip([1, own.len(), others.len()]) {
                *sum += more;
            }
            *self.kinds.entry((gone.player, format!("{:?}", gone.kind))).or_default() += 1;
        }
        self.alive = alive;
    }

    fn print(&mut self) {
        for ((player, place, how), [count, own, others]) in std::mem::take(&mut self.dead) {
            let of = |sum: usize| sum as f64 / count as f64;
            println!("{}: {count:3} died {place} {how}, near {:.1} own and {:.1} others", player + 1, of(own), of(others));
        }
        println!("dead by kind {:?}", std::mem::take(&mut self.kinds));
    }
}

/// The time this thread has had a processor, where the system tells: others may want it, too.
fn clock() -> Duration {
    static BEGIN: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    let own = text.and_then(|t| t.split_whitespace().next()?.parse().ok());
    own.map_or_else(|| BEGIN.elapsed(), Duration::from_nanos)
}

fn play() -> Result<(), String> {
    let (words, options) = args();
    let number = |name: &str, usual: u32| options.get(name).and_then(|v| v.parse().ok()).unwrap_or(usual);
    let [map, seats] = &words[..] else { return Err("arena <map> <seat,seat…>".into()) };
    let seats: Vec<_> = seats.split(',').enumerate().map(|(i, s)| seat(s, i)).collect::<Result<_, _>>()?;
    let every = number("every", 20).max(1);
    let list = |name: &str| options.get(name).map_or("", String::as_str);
    let numbers = list("numbers").split(',').filter_map(|c| c.split_once('='));
    let numbers = numbers.filter_map(|(name, value)| Some((name.to_owned(), value.parse().ok()?))).collect();
    let mut m = begin(map, seats, number("goods", 2) as u8, list("options"), number("seed", 1), Changes(numbers))?;
    let players: Vec<u8> = (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()).collect();
    wusel_ai_s3::mono::TRY.store(number("try", 0), std::sync::atomic::Ordering::Relaxed);
    let mut crew = Crew::default();
    let mut orders: Vec<(u8, Order)> = Vec::new();
    let (mut ordered, mut refused) = (BTreeMap::<String, u32>::new(), BTreeMap::<String, u32>::new());
    let mut first_attack = BTreeMap::new();
    let (mut thinking, mut playing, mut longest) = (Duration::ZERO, Duration::ZERO, (Duration::ZERO, 0));
    let mut times = Vec::new();
    let show = number("show", 0) as u8;
    let mut losses = (number("fights", 0) > 0).then(Losses::default);
    println!(" min   # people    land  built     towers bear. sold. | trunk plank stone food coal iron weap | new  kill  mana");
    for tick in 0..number("minutes", 60) * MINUTE {
        for (player, order) in &orders {
            *ordered.entry(name(order)).or_default() += 1;
            if *player == show {
                println!("{:3}:{:02} {}", tick / MINUTE, tick % MINUTE / 20, short(order));
            }
        }
        let start = Instant::now();
        m.step(&orders);
        playing += start.elapsed();
        for refusal in m.refused(tick) {
            *refused.entry(format!("{}: {:?}", name(&refusal.order), refusal.why)).or_default() += 1;
        }
        let start = clock();
        orders = crew.think(&m);
        let thought = clock() - start;
        thinking += thought;
        times.push(thought);
        // the first one sets everything up, so it is told apart
        if tick > 0 && thought > longest.0 {
            longest = (thought, tick);
        }
        if let Some(state) = m.s3() {
            for (p, i) in state.players.iter().zip(1u8..).filter(|(p, _)| p.statistics.kills > 0) {
                first_attack.entry(i).or_insert((tick / MINUTE, p.statistics.soldiers));
            }
        }
        if let Some(losses) = &mut losses {
            losses.look(&m);
        }
        let over = players.len() > 1 && players.iter().filter(|&&p| !m.defeated(p)).count() < 2;
        if (tick + 1) % (every * MINUTE) == 0 || over {
            print_standing(&m, (tick + 1) / MINUTE);
            losses.iter_mut().for_each(Losses::print);
            if number("list", 0) > 1 {
                players.iter().for_each(|&p| print_list(&m, p));
            }
        }
        if over {
            println!("defeat after {} minutes", tick / MINUTE);
            break;
        }
    }
    println!("orders {ordered:?}");
    println!("refused {refused:?}");
    println!("first kill of each player (minute, soldiers trained until then) {first_attack:?}");
    if number("list", 0) == 1 {
        players.iter().for_each(|&p| print_list(&m, p));
    }
    let ticks = f64::from(m.tick().max(1));
    let first = times.first().copied().unwrap_or_default();
    times.sort_unstable();
    println!(
        "a tick: rules {:.3} ms, thinking of all {:.3} ms, 99 of 100 below {:.3} ms, first {:.3} ms, later at most {:.3} ms (tick {}); memory {} KB; hash {:016x}",
        playing.as_secs_f64() * 1e3 / ticks,
        thinking.as_secs_f64() * 1e3 / ticks,
        times[times.len() * 99 / 100].as_secs_f64() * 1e3,
        first.as_secs_f64() * 1e3,
        longest.0.as_secs_f64() * 1e3,
        longest.1,
        crew.to_bytes().len() / 1024,
        m.state_hash()
    );
    Ok(())
}

/// Buildings and what they wait for, people, and goods made so far and still there.
fn print_list(m: &Match, p: u8) {
    let Some(state) = m.s3() else { return };
    let Some(r) = state.read() else { return };
    let mut all = BTreeMap::<String, u32>::new();
    for b in state.buildings.iter().filter(|b| b.player == p - 1) {
        let why = r.why_idle(b.id).map(|why| format!(" {why:?}")).unwrap_or_default();
        let mut site = if b.is_finished() { String::new() } else { format!(" {:?}", b.phase) };
        use wusel_s3::ground::Ground;
        for (name, o) in [("oven", b.data().oven.at), ("anvil", b.data().anvil.at), ("drop", b.data().smith_drop)] {
            let p = b.pos.plus(o);
            if o != (0, 0) && state.land().is_some_and(|g| g.is_blocked(p)) {
                site += &format!(" DEBUG {name} blocked");
            }
        }
        *all.entry(format!("{:?}{site}{why}", b.kind)).or_default() += 1;
    }
    println!("{p}: {all:?}");
    let mut people = BTreeMap::<String, u32>::new();
    let own = state.movables.iter().filter(|m| m.player == p - 1);
    own.for_each(|m| *people.entry(format!("{:?}", m.kind)).or_default() += 1);
    println!("{p}: people {people:?}");
    let produced = state.players[usize::from(p - 1)].statistics.produced.iter();
    let made: Vec<_> = Good::ALL.iter().zip(produced).filter(|m| *m.1 > 0).collect();
    println!("{p}: made {made:?}");
    let there = Good::ALL.iter().map(|&good| (good, r.goods_stored(p - 1, good)));
    println!("{p}: there {:?}", there.filter(|t| t.1 > 0).collect::<Vec<_>>());
}

fn name(order: &Order) -> String {
    let text = match order {
        Order::S3(command) => format!("{command:?}"),
        other => format!("{other:?}"),
    };
    text.split([' ', '{', '(']).next().unwrap_or_default().to_owned()
}

/// An order without its whole list of movables.
fn short(order: &Order) -> String {
    let text = if let Order::S3(command) = order { format!("{command:?}") } else { format!("{order:?}") };
    let count = text.matches("MovableId").count();
    match (text.find('['), text.rfind(']')) {
        (Some(from), Some(to)) => format!("{}{count} of them{}", &text[..from], &text[to + 1..]),
        _ => text,
    }
}

fn main() -> ExitCode {
    wusel_ai_s3::register();
    ai::register(JSettlers::variant("original", Fixes::NONE));
    for (id, switch) in SWITCHES {
        let mut fixes = Fixes::ALL;
        switch(&mut fixes);
        ai::register(JSettlers::variant(id, fixes));
    }
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
