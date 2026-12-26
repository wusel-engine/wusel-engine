// SPDX-License-Identifier: GPL-3.0-or-later

//! Many matches of two computer players of Settlers III, without a window: who wins, and how the
//! economy of the losers got stuck.
//!
//! ```text
//! tournament <map…> [--ai jsettlers] [--against no-first_iron] [--peoples roman,egypt,asian,amazon]
//!            [--only viking] [--seeds 1,2] [--minutes 90] [--level 4] [--jobs 4] [--diary 10]
//!            [--options quick_steps=1] [--numbers medicl1.heal=4,…] [--trace 5]
//! ```
//!
//! Every people plays every other one on both seats of every map with every seed; `--only` leaves
//! out the matches without one of these peoples. With `--against` two computer players are
//! compared: each people plays itself, and every match is played twice, with the seats swapped.
//! An id with `+sight` may see the whole map; the ids besides `jsettlers` are those of `arena`.
//!
//! Every match is a line of JSON: who has beaten the other wins, otherwise whoever leads in land
//! and soldiers; below 10 % it is a draw. `--diary` adds a line for each player every so many
//! minutes. `--trace` tells every so many minutes what each player has, what its buildings wait for,
//! what lies ready and what is planned.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use wusel_ai_s3::jsettlers::{Fixes, JSettlers, SWITCHES};
use wusel_match::ai::{self, Cheat, Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{Changes, GameId, Match, Rulebook};
use wusel_s3::building::status::Idle;
use wusel_s3::geo::at;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, MovableKind, Resource};
use wusel_s3::state::State;

const PEOPLES: [&str; 8] = ["roman", "egypt", "asian", "amazon", "viking", "mayan", "trojan", "roman4"];
/// What there was not before the first iron was looked after.
const NEW: [&str; 9] = [
    "right_food", "saves_iron", "ore_first", "holds_mines", "gets_stones", "gets_carriers", "finds_water", "grows_corn",
    "breaks_peace",
];
/// Whoever leads by less has not won, in percent.
const LEAD: f64 = 10.0;

struct Job {
    map: PathBuf,
    seed: u32,
    peoples: [usize; 2],
    ais: [String; 2],
}

struct Rules {
    level: u8,
    minutes: u32,
    diary: u32,
    trace: u32,
    options: Vec<(String, i32)>,
    numbers: Changes,
}

fn computer(id: &str, level: u8) -> Result<Computer, String> {
    let (id, sees_all) = id.strip_suffix("+sight").map_or((id, false), |id| (id, true));
    let mut computer = Computer::new(id, level);
    computer.set_cheat(Cheat::Sight, sees_all);
    if computer.is_possible() { Ok(computer) } else { Err(format!("there is no computer player {id}")) }
}

fn begin(job: &Job, rules: &Rules) -> Result<Match, String> {
    let data = MapData::open(GameId::S3, &job.map)?;
    let mut setup = Setup::for_map(&data, "tournament", "tournament", vec![GameId::S3])?;
    setup.set_options(vec![("more_tribes".into(), 1)]);
    setup.options.extend(rules.options.iter().cloned());
    setup.goods = 2;
    let mut seat = 0;
    for place in &mut setup.places {
        place.computer = None;
        if place.closed || seat > 1 {
            place.closed = true;
            continue;
        }
        place.tribe = Some(Tribe { game: GameId::S3, number: job.peoples[seat] as u8 });
        place.computer = Some(computer(&job.ais[seat], rules.level)?);
        place.team = seat as u8 + 1;
        seat += 1;
    }
    if seat < 2 {
        return Err(format!("{} is for one player only", job.map.display()));
    }
    setup.set_changes(GameId::S3, rules.numbers.clone());
    setup.begin(&data, Some(&job.map), &Rulebook::default(), job.seed.into())
}

/// What the matches are told apart by, and why somebody has no weapons.
struct Look {
    fields: Vec<(&'static str, u32)>,
}

impl Look {
    fn at(state: &State, me: u8) -> Look {
        let r = state.read().expect("a match with land");
        let land = state.land().expect("a match with land");
        let (width, height) = state.size();
        let mut ore = [0; 3];
        for p in (0..height).flat_map(|y| (0..width).map(move |x| at(x, y))).filter(|&p| r.owner(p) == Some(me)) {
            match land.resource(p) {
                (Resource::Coal, 1..) => ore[0] += 1,
                (Resource::IronOre, 1..) => ore[1] += 1,
                _ => {}
            }
            ore[2] += 1;
        }
        let own: Vec<_> = state.buildings.iter().filter(|b| b.player == me).collect();
        let done = |kind: BuildingKind| own.iter().filter(|b| b.kind == kind && b.is_finished()).count() as u32;
        let sites = |kind: BuildingKind| own.iter().filter(|b| b.kind == kind && !b.is_finished()).count() as u32;
        let idle = |kind: BuildingKind, fits: &dyn Fn(&Idle) -> bool| {
            own.iter().filter(|b| b.kind == kind && r.why_idle(b.id).is_some_and(|why| fits(&why))).count() as u32
        };
        let hungry = |why: &Idle| matches!(why, Idle::Hungry(_));
        let no_tool = |why: &Idle| matches!(why, Idle::NoWorker { tool: Some(_), .. });
        let statistics = &state.players[usize::from(me)].statistics;
        let made = |goods: &[Good]| goods.iter().map(|&g| statistics.produced[g.index()]).sum::<u32>();
        let stored = |good: Good| r.goods_stored(me, good);
        let soldiers = state.movables.iter().filter(|m| m.player == me && m.kind.is_soldier()).count() as u32;
        let bearers = state.movables.iter().filter(|m| m.player == me && m.kind == MovableKind::Bearer).count();
        let towers = own.iter().filter(|b| b.is_finished() && b.kind.is_military() && b.is_occupied()).count() as u32;
        let people = state.players[usize::from(me)].people;
        // where most buildings are
        let mut parts = BTreeMap::new();
        own.iter().for_each(|b| *parts.entry(r.partition_at(b.door())).or_insert(0) += 1);
        let base = parts.into_iter().max_by_key(|p| p.1).map_or(r.partition_at(at(0, 0)), |p| p.0);
        Look {
            fields: vec![
                ("land", ore[2]),
                ("soldiers", soldiers),
                ("new", statistics.soldiers),
                ("kills", statistics.kills),
                ("towers", towers),
                ("built", own.iter().filter(|b| b.is_finished()).count() as u32),
                ("sites", own.iter().filter(|b| !b.is_finished()).count() as u32),
                ("bearers", bearers as u32),
                ("pioneers", state.movables.iter().filter(|m| m.player == me && m.kind == MovableKind::Pioneer).count() as u32),
                ("cut_off", own.iter().filter(|b| b.is_finished() && r.partition_at(b.door()) != base).count() as u32),
                ("stones", stored(Good::Stone)),
                ("idle", r.partition(base).map_or(0, |p| p.idle_bearers()) as u32),
                ("houses", done(SmallResidence) + done(MediumResidence) + done(BigResidence)),
                ("coal_land", ore[0]),
                ("iron_land", ore[1]),
                ("coal_mines", done(CoalMine)),
                ("iron_mines", done(IronMine)),
                ("mine_sites", sites(CoalMine) + sites(IronMine)),
                ("coal_hungry", idle(CoalMine, &hungry)),
                ("iron_hungry", idle(IronMine, &hungry)),
                ("mines_no_pick", idle(CoalMine, &no_tool) + idle(IronMine, &no_tool)),
                ("fishers", done(Fisher)),
                ("fishers_no_rod", idle(Fisher, &no_tool)),
                ("fishers_vain", idle(Fisher, &|why| matches!(why, Idle::NothingFound))),
                ("farms", done(Farm)),
                ("farms_no_scythe", idle(Farm, &no_tool)),
                ("melts", done(IronMelt)),
                ("toolsmiths", done(Toolsmith)),
                ("smiths", done(Weaponsmith)),
                ("barracks", done(Barrack)),
                ("rods", stored(Good::FishingRod)),
                ("picks", stored(Good::Pick)),
                ("coal_there", stored(Good::Coal)),
                ("iron_there", stored(Good::Iron)),
                ("food", made(&[Good::Fish, Good::Bread, Good::Meat])),
                ("fish", made(&[Good::Fish])),
                ("coal", made(&[Good::Coal])),
                ("ore", made(&[Good::IronOre])),
                ("iron", made(&[Good::Iron])),
                ("blades", made(&[Good::Blade])),
                ("hammers", made(&[Good::Hammer])),
                ("tools", made(&[Good::Axe, Good::Saw, Good::Pick, Good::FishingRod, Good::Scythe])),
                ("weapons", made(&people.weapons())),
            ],
        }
    }

    fn of(&self, name: &str) -> f64 {
        self.fields.iter().find(|f| f.0 == name).map_or(0.0, |f| f.1.into())
    }

    fn json(&self) -> String {
        let fields: Vec<String> = self.fields.iter().map(|(name, value)| format!("\"{name}\":{value}")).collect();
        fields.join(",")
    }
}

/// Everything about one player, for people who read it.
fn trace(state: &State, me: u8, plans: &[String]) -> String {
    let r = state.read().expect("a match with land");
    let mut kinds: BTreeMap<String, (u32, u32, BTreeMap<String, u32>)> = BTreeMap::new();
    for b in state.buildings.iter().filter(|b| b.player == me) {
        let (all, done, waits) = kinds.entry(format!("{:?}", b.kind)).or_default();
        (*all, *done) = (*all + 1, *done + u32::from(b.is_finished()));
        if let Some(why) = r.why_idle(b.id).filter(|_| b.is_finished()) {
            *waits.entry(format!("{why:?}")).or_default() += 1;
        }
    }
    let kinds = kinds.iter().map(|(kind, (all, done, waits))| {
        let waits: Vec<String> = waits.iter().map(|(why, n)| format!("{n} {why}")).collect();
        format!("  {kind} {done}/{all} {}", waits.join(", "))
    });
    let goods = Good::droppable().iter().map(|&g| (g, r.goods_stored(me, g))).filter(|g| g.1 > 0);
    let goods: Vec<String> = goods.map(|(good, n)| format!("{n} {good:?}")).collect();
    let made = &state.players[usize::from(me)].statistics.produced;
    let made = Good::droppable().iter().filter(|g| made[g.index()] > 0).map(|g| format!("{} {g:?}", made[g.index()]));
    let lines = kinds.chain([
        format!("  there: {}", goods.join(", ")),
        format!("  made: {}", made.collect::<Vec<_>>().join(", ")),
        format!("  plans: {}", plans.join("; ")),
    ]);
    lines.collect::<Vec<_>>().join("\n")
}

/// Of the first player: 1 for a victory, ½ for a draw.
fn score(looks: &[Look; 2], out: [bool; 2]) -> f64 {
    if out[0] != out[1] {
        return if out[0] { 0.0 } else { 1.0 };
    }
    let share = |name: &str| {
        let [a, b] = [0, 1].map(|i| looks[i].of(name));
        a / (a + b).max(1.0)
    };
    let lead = 100.0 * (share("land") + share("soldiers") - 1.0);
    if lead.abs() < LEAD { 0.5 } else { f64::from(u8::from(lead > 0.0)) }
}

fn play(job: &Job, rules: &Rules) -> Result<String, String> {
    let mut m = begin(job, rules)?;
    let players: Vec<u8> = (1..=m.players()).filter(|&p| m.guest_computer(p).is_some()).collect();
    let [first, second] = players[..] else { return Err("not two players".into()) };
    let seats = [first, second];
    let ticks_a_minute = 60_000 / m.tick_ms();
    let look = |m: &Match| seats.map(|p| Look::at(m.s3().expect("Settlers III"), p - 1));
    let mut crew = Crew::default();
    let mut orders = Vec::new();
    let mut diary = Vec::new();
    let mut minute = 0;
    while minute < rules.minutes && seats.iter().all(|&p| !m.defeated(p)) {
        for _ in 0..ticks_a_minute {
            m.step(&orders);
            orders = crew.think(&m);
        }
        minute += 1;
        if rules.trace > 0 && minute % rules.trace == 0 {
            for (i, &p) in seats.iter().enumerate() {
                let (state, plans) = (m.s3().expect("Settlers III"), crew.plans(p, &m).unwrap_or_default());
                eprintln!("minute {minute}, {} in seat {}\n{}", job.ais[i], i + 1, trace(state, p - 1, &plans));
            }
        }
        if rules.diary > 0 && minute % rules.diary == 0 {
            let looks = look(&m);
            diary.extend([0, 1].map(|i| format!("{{\"minute\":{minute},\"seat\":{},{}}}", i + 1, looks[i].json())));
        }
    }
    let looks = look(&m);
    let out = seats.map(|p| m.defeated(p));
    let rows: Vec<String> = [0, 1]
        .map(|i| {
            let people = PEOPLES[job.peoples[i]];
            format!("{{\"people\":\"{people}\",\"ai\":\"{}\",\"out\":{},{}}}", job.ais[i], out[i], looks[i].json())
        })
        .into();
    Ok(format!(
        "{{\"map\":\"{}\",\"seed\":{},\"a\":\"{}\",\"b\":\"{}\",\"minute\":{minute},\"score\":{},\"rows\":[{}],\"diary\":[{}]}}",
        job.map.file_name().unwrap_or_default().to_string_lossy(),
        job.seed,
        PEOPLES[job.peoples[0]],
        PEOPLES[job.peoples[1]],
        score(&looks, out),
        rows.join(","),
        diary.join(",")
    ))
}

fn run() -> Result<(), String> {
    let (mut maps, mut options) = (Vec::new(), BTreeMap::new());
    let mut all = std::env::args().skip(1);
    while let Some(arg) = all.next() {
        match arg.strip_prefix("--") {
            Some(name) => drop(options.insert(name.to_owned(), all.next().unwrap_or_default())),
            None => maps.push(PathBuf::from(arg)),
        }
    }
    let text = |name: &str, usual: &'static str| options.get(name).map_or(usual.to_owned(), Clone::clone);
    let number = |name: &str, usual: u32| options.get(name).and_then(|v| v.parse().ok()).unwrap_or(usual);
    let peoples = |names: String| -> Result<Vec<usize>, String> {
        let find = |name: &str| PEOPLES.iter().position(|p| *p == name).ok_or(format!("there is no people {name}"));
        names.split(',').filter(|n| !n.is_empty()).map(find).collect()
    };
    let pairs = |names: String| -> Vec<(String, i32)> {
        names.split(',').filter_map(|c| c.split_once('=')).filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?))).collect()
    };
    let rules = Rules {
        level: number("level", 4) as u8,
        minutes: number("minutes", 90),
        diary: number("diary", 0),
        trace: number("trace", 0),
        options: pairs(text("options", "")),
        numbers: Changes(pairs(text("numbers", "")).into_iter().collect()),
    };
    let who = peoples(text("peoples", "roman,egypt,asian,amazon"))?;
    let only = peoples(text("only", ""))?;
    let seeds: Vec<u32> = text("seeds", "1").split(',').filter_map(|s| s.parse().ok()).collect();
    let ai = text("ai", "jsettlers");
    let against = options.get("against");
    let mut jobs = Vec::new();
    for &seed in &seeds {
        for map in &maps {
            for &a in &who {
                let job = |b: usize, ais: [&String; 2]| Job { map: map.clone(), seed, peoples: [a, b], ais: ais.map(Clone::clone) };
                if let Some(other) = against {
                    jobs.extend([job(a, [&ai, other]), job(a, [other, &ai])]);
                    continue;
                }
                let others = who.iter().filter(|&&b| b != a && (only.is_empty() || only.contains(&a) || only.contains(&b)));
                jobs.extend(others.map(|&b| job(b, [&ai, &ai])));
            }
        }
    }
    jobs.iter().flat_map(|job| &job.ais).try_for_each(|id| computer(id, rules.level).map(drop))?;
    eprintln!("{} matches", jobs.len());
    jobs.reverse();
    let queue = Mutex::new(jobs);
    std::thread::scope(|scope| {
        for _ in 0..number("jobs", 4).clamp(1, 6) {
            scope.spawn(|| {
                while let Some(job) = { queue.lock().unwrap().pop() } {
                    match play(&job, &rules) {
                        Ok(line) => println!("{line}"),
                        Err(why) => eprintln!("{}: {why}", Path::new(&job.map).display()),
                    }
                }
            });
        }
    });
    Ok(())
}

fn main() -> ExitCode {
    wusel_ai_s3::register();
    ai::register(JSettlers::variant("original", Fixes::NONE));
    ai::register(JSettlers::variant("before", Fixes::without(&NEW)));
    for (name, _) in SWITCHES {
        ai::register(JSettlers::variant(&format!("no-{name}"), Fixes::without(&[name])));
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
