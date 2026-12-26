// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players and tribes of Settlers IV against each other on the game's own maps, for
//! the balance of the tribes and to see who uses what a tribe has:
//!
//!     cup <who/tribes> <who/tribes, or same> [maps] [first map] [minutes] [level] [goods 1-3] [at once]
//!
//! `who` is a style (`allrounder`), `own` (the computer player of the rules) or a recipe's file,
//! with `:1` to `:3` behind it at that level and not at the one of the match (`own:3/all own:2/same`:
//! who is better, and by how much); `tribes` are numbers (`0,1,2`) or `all`. Everybody of the first list plays everybody of the
//! second one with another tribe, each map twice with changed sides; `own/same` is the same tribe
//! with the other computer player. `each/…` is one style after the other, by the map. The maps
//! are those for two players that come with the game; from number 100 on they are random mirrored
//! ones. Whoever has more land and soldiers when the time is up wins.
//!
//! `WUSEL_NUMBERS`: a file with numbers to try, a line for each: `5/sawmill.cost.stone 3` (tribe,
//! name as in `numbers.txt`, value). `WUSEL_TRACE`: tells every so many
//! minutes what each has (1: every ten).
//! `WUSEL_STURDY=0`: they stand still where the original's do.
//! `WUSEL_TEMPER=aggressive,usual`: how quick the two are to go to war.
//! `WUSEL_PEACE=40`: nobody attacks before that minute.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use wusel_formats::{install, map::MapFile};
use wusel_game::ai::eco::Entry;
use wusel_game::ai::mil::weight;
use wusel_game::entity::{Activity, Kind};
use wusel_game::folk;
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::{good, settler};
use wusel_game::military::{PRIEST, level, warrior_type, wt};
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};
use wusel_game::vehicle::vt;
use wusel_match::ai::{self, Ai, Brain, Computer, S4_OWN, Seat, Temper};
use wusel_match::{Changes, Match, Order, changed_rules};
use wusel_mind::play::{self, Made, seconds};
use wusel_mind::recipe::Recipe;
use wusel_mind::styles;

/// Two players, no islands, and everybody chooses his tribe.
const MAPS: [&str; 6] = ["Rush Puppy", "Borderline", "Keep Smiling", "Barretar", "Omega", "Countdown"];
const NAMES: [&str; 9] = ["Romans", "Vikings", "Mayans", "Dark", "Trojans", "Egyptians", "Asians", "Amazons", "Romans3"];
const COLUMNS: [&str; 12] = ["drink", "gold", "iron", "mana", "goods sp", "war sp", "machines", "special", "level 2", "level 3", "soldiers", "strength"];

struct Terms {
    minutes: u32,
    level: u8,
    goods: u8,
    /// Minutes between two looks at what they have; 0: none.
    trace: u32,
}

type Side = (String, u8);

struct End {
    winner: usize,
    /// If it was won before the time was up.
    minute: Option<u32>,
    /// Of all that both have at the end, in percent.
    parts: [i64; 2],
    done: [[i64; COLUMNS.len()]; 2],
}

fn map_of(number: u32) -> MapFile {
    if let Some(name) = MAPS.get(number as usize) {
        let file = install::find().expect("no files of Settlers IV").join("Map").join("Multiplayer").join(format!("{name}.map"));
        return MapFile::open(&install::resolve(&file)).expect("a map of the game");
    }
    let p = Params { seed: number, size: 256, players: 2, mirror: 1, ..Params::default() };
    map_for_path(Path::new(&name_of(&p))).expect("a random map")
}

/// Who it is, and at which level.
fn level_of(who: &str, usual: u8) -> (&str, u8) {
    match who.rsplit_once(':').map(|(name, level)| (name, level.parse())) {
        Some((name, Ok(level @ 1..=3))) => (name, level),
        _ => (who, usual),
    }
}

/// `None`: the computer player of the rules.
fn made(name: &str, number: u32) -> Option<Made> {
    let all = styles::of(wusel_match::GameId::S4);
    let one = match name {
        "own" => return None,
        "each" => Some(all[number as usize % all.len()]),
        _ => all.iter().copied().find(|s| s.id == format!("style-{name}")),
    };
    let recipe = one.map(|s| s.recipe()).unwrap_or_else(|| {
        let text = std::fs::read_to_string(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        Recipe::read(&text).unwrap_or_else(|e| panic!("{name}: {e}")).0
    });
    Made::built_in(recipe)
}

fn play(rules: &Arc<Rules>, t: &Terms, sides: [&Side; 2], number: u32) -> End {
    let map = map_of(number);
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = t.goods;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = sides.iter().map(|s| s.1).collect();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules.clone(), setup).expect("a match");
    g.tweaks = wusel_match::options::s4(&wusel_options::Preset::builtin(2).rules(&[wusel_options::Game::S4]));
    g.tweaks.sturdy_computers &= std::env::var("WUSEL_STURDY").map_or(true, |s| s != "0");
    g.tweaks.agreed.peace = std::env::var("WUSEL_PEACE").map_or(0, |s| s.parse().expect("minutes"));
    assert_eq!([1, 2].map(|p| g.tribe_of(p)), sides.map(|s| s.1), "map {number} has tribes of its own");
    let levels = sides.map(|s| level_of(&s.0, t.level).1);
    let who = sides.map(|s| made(level_of(&s.0, t.level).0, number));
    for ((p, _), level) in (1..).zip(&who).zip(levels).filter(|((_, w), _)| w.is_none()) {
        g.set_ai(p, level);
    }
    let mut m = Match::from(g);
    let tempers = std::env::var("WUSEL_TEMPER").unwrap_or_default();
    m.set_tempers(tempers.split(',').map(|t| Temper::from_name(t).unwrap_or_default()).collect());
    let mut minds: Vec<(u8, Box<dyn Brain>)> = Vec::new();
    for ((p, who), level) in (1..).zip(&who).zip(levels) {
        let c = who.as_ref().map_or(Computer::new(S4_OWN, level), |w| Computer::of(w, level));
        m.set_computer(p, Some(c.clone()));
        if let Some(w) = who {
            let seat = Seat { temper: m.temper(p), ..Seat::of(p, &c, number.into()) };
            minds.push((p, w.begin(seat, &m, None)));
        }
    }
    let mut orders: Vec<(u8, Order)> = Vec::new();
    let mut minute = None;
    let mut told = 0;
    // (soldiers trained, by level and special ones: whoever is there every ten seconds is counted once)
    let mut seen: [BTreeMap<u32, u16>; 2] = Default::default();
    while seconds(&m) < t.minutes * 60 {
        m.step(&orders);
        orders.clear();
        for (p, mind) in &mut minds {
            orders.extend(mind.think(&m).into_iter().map(|o| (ai::issuer(*p, &o), o)));
        }
        if m.tick() % 140 != 0 {
            continue;
        }
        let g = m.s4().expect("Settlers IV");
        for e in g.entities.iter().filter(|e| e.alive && (1..=2).contains(&e.owner)) {
            if let Kind::Settler(s) = &e.kind
                && (wt::SWORD..=wt::LEADER).contains(&warrior_type(s.stype))
            {
                seen[usize::from(e.owner) - 1].insert(e.uid, s.stype);
            }
        }
        let now = seconds(&m) / 60;
        if t.trace > 0 && now >= told + t.trace {
            told = now;
            for p in 1..=2u8 {
                let c = &g.ai.players[usize::from(p) - 1].census;
                let mut houses: BTreeMap<u16, u32> = BTreeMap::new();
                c.buildings.iter().filter(|b| b.built).for_each(|b| *houses.entry(b.btype).or_default() += 1);
                let houses: Vec<String> = houses.iter().map(|(t, n)| format!("{t}:{n}")).collect();
                let stock = [("log", good::LOG), ("board", good::BOARD), ("stone", good::STONE), ("coal", good::COAL), ("ore", good::IRONORE), ("iron", good::IRONBAR), ("fish", good::FISH), ("meat", good::MEAT), ("bread", good::BREAD), ("grain", good::GRAIN), ("gold", good::GOLDBAR), ("sword", good::SWORD), ("bow", good::BOW)];
                let stock: Vec<String> = stock.iter().map(|(name, good)| format!("{name} {}/{}", c.stock(*good), g.players[usize::from(p) - 1].produced[usize::from(*good)])).collect();
                let home = g.ai.players[usize::from(p) - 1].base;
                let elsewhere = |id: u32| g.entity_eco(id) != g.eco_of(home);
                // (what a site waits for: `off`, it was told to rest, the ground, boards or stones and
                // how many are on their way; `!`, it comes first; `x`, nobody gets there from home)
                let waits = |id: u32| {
                    let Some(b) = g.entities.building(id) else { return String::new() };
                    let Some(s) = &b.site else { return String::new() };
                    let lacks = |k: usize| s.cost[k] > s.consumed[k].saturating_add(g.entities.pile(s.piles[k]).map_or(0, |p| p.amount));
                    let coming: u32 = s.piles.iter().filter_map(|p| g.entities.pile(*p)).map(|p| u32::from(p.coming)).sum();
                    let what = [(!b.working, "off"), (s.level_left > 0, "d"), (lacks(0), "b"), (lacks(1), "s"), (b.priority, "!"), (elsewhere(id), "x")];
                    let what: String = what.iter().filter(|w| w.0).map(|w| w.1).collect();
                    if coming > 0 { format!("{what}+{coming}") } else { what }
                };
                let sites: Vec<String> = c.buildings.iter().filter(|b| !b.built).map(|b| format!("{}:{}{}", b.btype, b.progress, waits(b.id))).collect();
                // coal, iron, gold and stones in its own ground, and in what it knows of nobody's
                let ores = [1usize, 2, 3, 5].map(|k| {
                    let sum = |own: bool| -> u32 {
                        let squares = (0i32..).zip(&g.ai.res.sq).filter(|(i, s)| match s.owned_by(usize::from(p)) > 0 {
                            true => own,
                            false => !own && s.owners().next().is_none() && g.ai.players[usize::from(p) - 1].has_seen(g, (i % g.ai.res.w, i / g.ai.res.w)),
                        });
                        squares.map(|(_, s)| u32::from(s.res[k])).sum()
                    };
                    format!("{}/{}", sum(true), sum(false))
                });
                // (who has nothing to do, and all of them)
                let people = [("carriers", settler::CARRIER), ("diggers", settler::DIGGER), ("builders", settler::BUILDER)].map(|(name, t)| {
                    let all = || g.entities.iter().filter(|e| e.alive && e.owner == p).filter_map(|e| if let Kind::Settler(s) = &e.kind { Some(s) } else { None }).filter(|s| s.stype == t);
                    format!("{name} {}/{}", all().filter(|s| s.is_idle()).count(), all().count())
                });
                // (of a hundred digs so many bring something, and the food that is there)
                let mines: Vec<String> = c.buildings.iter().filter(|b| b.built && (14..=18).contains(&b.btype)).filter_map(|b| {
                    let piles = &g.entities.building(b.id)?.piles;
                    let food: u32 = piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| [good::FISH, good::MEAT, good::BREAD].contains(&p.good)).map(|p| u32::from(p.amount)).sum();
                    Some(format!("{}:{}%{food}", b.btype, g.mine_productivity(b.id)))
                }).collect();
                let priests = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if s.stype == PRIEST)).count();
                // people at work who have not moved for a minute, and goods nobody from home gets to
                let still: Vec<String> = g.entities.iter().filter(|e| e.alive && e.owner == p).filter_map(|e| match &e.kind {
                    Kind::Settler(s) if matches!(&s.activity, Activity::Job(j) if j.walking) && s.step_start + 14 * 60 < g.tick => Some(format!("{}@{},{}", s.stype, e.pos.x, e.pos.y)),
                    _ => None,
                }).collect();
                let lost: u32 = g.entities.iter().filter(|e| e.alive && e.owner == p && elsewhere(e.id)).filter_map(|e| if let Kind::Pile(x) = &e.kind { Some(u32::from(x.amount)) } else { None }).sum();
                let plans = g.ai.players[usize::from(p) - 1].eco.as_ref().map(|eco| {
                    let planned: Vec<String> = eco.entries.iter().filter_map(|(_, e)| match e {
                        Entry::Site(s) if s.state <= 2 => Some(s.btype.to_string()),
                        _ => None,
                    }).collect();
                    // (and how many there are in truth, near by or not)
                    let mut none: Vec<u16> = eco.no_place.iter().map(|n| n.0).collect();
                    none.sort_unstable();
                    none.dedup();
                    let there = |t: u16| {
                        let w = &g.world;
                        let own = (0..w.owner.len()).filter(|&i| w.owner[i] == p).map(|i| w.pos(i));
                        own.filter(|&c| g.eco_of(c) == g.eco_of(home) && g.check_build(p, t, c).is_some()).count()
                    };
                    let no: Vec<String> = none.into_iter().map(|t| format!("{t}={}", there(t))).collect();
                    format!("planned [{}] no place [{}] alarm {} wanted {:?}", planned.join(" "), no.join(" "), eco.alert, eco.wanted.map(|w| w.0))
                });
                // for each kind of mine: places in its own land, those people get to, and the most of
                // it that lies around one of them
                let could: Vec<String> = [(14u16, 5u8), (15, 2), (16, 3), (17, 1)].iter().map(|&(btype, kind)| {
                    let w = &g.world;
                    let around = |c: Pos| -> u32 { Spiral::get().entries.iter().take(64).map(|e| c.offset(e.dx.into(), e.dy.into())).filter(|c| w.inside(*c)).map(|c| w.resource[w.idx(c)]).filter(|r| r >> 4 == kind).map(|r| u32::from(r & 15)).sum() };
                    let own = (0..w.owner.len()).filter(|&i| w.owner[i] == p).map(|i| w.pos(i));
                    let places: Vec<Pos> = own.filter(|&c| w.ground[w.idx(c)] >> 4 == 2 && g.check_build(p, btype, c).is_some()).collect();
                    let flag = g.building_info(g.tribe_of(p), btype).map_or((0, 0), |i| i.flag);
                    let near: Vec<u32> = places.iter().filter(|c| g.eco_of(c.offset(flag.0, flag.1)) == g.eco_of(home)).map(|c| around(*c)).collect();
                    format!("{btype}:{}/{}/{}", places.len(), near.len(), near.iter().max().unwrap_or(&0))
                }).collect();
                // what those who bring wood and stones find: grown and young trees, rocks (s: does not work)
                let nature: Vec<String> = c.buildings.iter().filter(|b| b.built && [1, 2, 4].contains(&b.btype)).filter_map(|b| {
                    let x = g.entities.building(b.id)?;
                    let radius = g.building_info(g.tribe_of(p), b.btype)?.working_area_radius.clamp(4, 30);
                    let w = &g.world;
                    let around = Spiral::get().up_to(radius as usize).iter().map(|e| b.pos.offset(x.work_center.0 + i32::from(e.dx), x.work_center.1 + i32::from(e.dy))).filter(|c| w.inside(*c)).map(|c| w.idx(c));
                    let (mut grown, mut young, mut rocks) = (0, 0, 0);
                    around.for_each(|i| match w.deco[i] {
                        d if wusel_game::nature::is_tree(d) && w.deco_stage[i] < 3 => young += 1,
                        d if wusel_game::nature::is_tree(d) => grown += 1,
                        d if wusel_game::nature::stone_size(d).is_some() => rocks += 1,
                        _ => {}
                    });
                    Some(match b.btype { 4 => format!("4:{rocks}"), t => format!("{t}:{grown}+{young}") } + if x.working { "" } else { "s" })
                }).collect();
                println!("  {now} min {} {} nature {}", sides[usize::from(p) - 1].0, NAMES[usize::from(g.tribe_of(p))], nature.join(" "));
                let strike = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if s.strike)).count();
                // what became of the iron, besides swords and bows
                let made = |goods: &[u8]| -> u32 { goods.iter().map(|k| u32::from(g.players[usize::from(p) - 1].produced[usize::from(*k)])).sum() };
                let tools = made(&[good::AXE, good::HAMMER, good::PICKAXE, good::ROD, good::SAW, good::SCYTHE, good::SHOVEL]);
                let special = made(&[good::BATTLEAXE, good::BLOWGUN, good::BACKPACKCATAPULT, good::SLING, good::FIRELANCE, good::NET]);
                let attacks = g.ai.players[usize::from(p) - 1].mil.as_ref().map_or(0, |m| m.attacks);
                let of = |types: std::ops::RangeInclusive<u16>| g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if types.contains(&s.stype))).count();
                println!("  {now} min {} {} medics {} leaders {}", sides[usize::from(p) - 1].0, NAMES[usize::from(g.tribe_of(p))], of(35..=37), of(wusel_game::military::SQUAD_LEADER..=wusel_game::military::SQUAD_LEADER));
                println!("  {now} min {} {} iron: tools {tools} special {special} attacks {attacks} armour {} land {}", sides[usize::from(p) - 1].0, NAMES[usize::from(g.tribe_of(p))], made(&[good::ARMOR]), g.world.owner.iter().filter(|o| **o == p).count() / 40);
                let folk = format!("could [{}] {} on strike {strike} still [{}] lost {lost} {} mines {} priests {priests} mana {}", could.join(" "), people.join(" "), still.join(" "), plans.unwrap_or_default(), mines.join(" "), g.players[usize::from(p) - 1].mana);
                println!("  {now} min {} {}: {:?} {} | {} | {} sites {} | {} | ores {}", sides[usize::from(p) - 1].0, NAMES[usize::from(g.tribe_of(p))], done(g, p, &seen), houses.join(" "), stock.join(" "), sites.len(), sites.join(" "), folk, ores.join(" "));
            }
        }
        if g.loss_rule(1) != g.loss_rule(2) {
            minute = Some(now);
            break;
        }
    }
    let g = m.s4().expect("Settlers IV");
    let [a, b] = [1, 2].map(|p| worth(g, p));
    let first = match minute {
        Some(_) => if g.loss_rule(1) { 0 } else { 100 },
        None => a * 100 / (a + b).max(1),
    };
    End { winner: usize::from(first < 50), minute, parts: [first, 100 - first], done: [1, 2].map(|p| done(g, p, &seen)) }
}

fn done(g: &Game, p: u8, seen: &[BTreeMap<u32, u16>; 2]) -> [i64; COLUMNS.len()] {
    let i = usize::from(p) - 1;
    let ps = &g.players[i];
    let drink = match g.tribe_of(p) {
        0 => 37,
        1 => 23,
        2 => 35,
        4 => 41,
        t => folk::get(t).map_or(0, |f| f.drink),
    };
    let made = |good: u8| i64::from(ps.produced[usize::from(good)]);
    let mil = g.mil.players.get(i);
    let casts = |of: &[usize]| of.iter().filter_map(|&k| mil?.spell_casts.get(k)).map(|n| i64::from(*n)).sum::<i64>();
    let count = |f: &dyn Fn(u16) -> bool| seen[i].values().filter(|t| f(**t)).count() as i64;
    [
        made(drink),
        made(good::GOLDBAR),
        made(good::IRONBAR),
        ps.mana_total.into(),
        casts(&[0, 1, 2, 3, 7]),
        casts(&[4, 5, 6]),
        g.vehicle_stats(p).produced[usize::from(vt::WARMACHINE)].into(),
        count(&|t| warrior_type(t) == wt::SPECIAL),
        count(&|t| level(t) == 2),
        count(&|t| level(t) == 3),
        mil.map_or(0, |m| m.soldiers_produced).into(),
        mil.map_or(0, |m| i64::from(m.offence) * 100 / 256),
    ]
}

fn worth(g: &Game, p: u8) -> i64 {
    let land = g.world.owner.iter().filter(|&&o| o == p).count() as i64;
    let soldiers = g.entities.iter().filter(|e| e.alive && e.owner == p).map(|e| match &e.kind {
        Kind::Settler(s) => i64::from(weight(s.stype)),
        _ => 0,
    });
    land / 40 + soldiers.sum::<i64>()
}

fn numbers_to_try(rules: Rules) -> Arc<Rules> {
    let Ok(file) = std::env::var("WUSEL_NUMBERS") else { return Arc::new(rules) };
    let known = wusel_game::numbers::stats(&rules);
    let mut changes = Changes::default();
    for line in std::fs::read_to_string(file).expect("the numbers").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let (key, value) = line.split_once(' ').expect("a name and a number");
        let (tribe, name) = key.split_once('/').expect("tribe/name");
        assert!(known.iter().any(|s| s.name == name && s.tribe.map(|t| t.to_string()).as_deref() == Some(tribe)), "no number {key}");
        changes.0.insert(key.into(), value.trim().parse().expect("a number"));
    }
    changed_rules(&Arc::new(rules), &changes)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize, usual: u32| args.get(i).map_or(usual, |s| s.parse().expect("a number"));
    let side = |text: &str| -> Vec<Side> {
        let (who, tribes) = text.rsplit_once('/').expect("who/tribes");
        let tribes = if tribes == "all" { "0,1,2,4,5,6,7,8" } else { tribes };
        tribes.split(',').map(|t| (who.to_owned(), t.parse().expect("a tribe"))).collect()
    };
    let (Some(first), Some(second)) = (args.get(1), args.get(2)) else {
        return eprintln!("cup <who/tribes> <who/tribes, or who/same> [maps] [first map] [minutes] [level] [goods 1-3] [at once]");
    };
    let mut pairs: Vec<[Side; 2]> = Vec::new();
    for a in side(first) {
        match second.strip_suffix("/same") {
            Some(who) => pairs.push([a.clone(), (who.to_owned(), a.1)]),
            None => pairs.extend(side(second).into_iter().filter(|b| b.1 != a.1).map(|b| [a.clone(), b])),
        }
    }
    // (the same two only once)
    let mut known: Vec<[Side; 2]> = Vec::new();
    pairs.retain(|[a, b]| {
        let new = !known.contains(&[b.clone(), a.clone()]);
        known.push([a.clone(), b.clone()]);
        new
    });
    let (maps, from) = (number(3, MAPS.len() as u32), number(4, 0));
    let terms = Terms { minutes: number(5, 75), level: number(6, 3) as u8, goods: number(7, 3) as u8, trace: std::env::var("WUSEL_TRACE").map_or(0, |t| t.parse().ok().filter(|t| *t > 1).unwrap_or(10)) };
    let rules = numbers_to_try(Rules::load(&install::find().expect("no files of Settlers IV"), false).expect("the rules"));
    play::install();
    let matches: Vec<([&Side; 2], u32)> =
        (from..from + maps).flat_map(|seed| pairs.iter().flat_map(move |[a, b]| [([a, b], seed), ([b, a], seed)])).collect();
    let next = AtomicUsize::new(0);
    #[derive(Default)]
    struct Row {
        matches: i64,
        won: i64,
        part: i64,
        done: [i64; COLUMNS.len()],
        /// By map: matches, and what it had of all.
        maps: BTreeMap<u32, (i64, i64)>,
    }
    let table: Mutex<BTreeMap<Side, Row>> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..number(8, 3) {
            s.spawn(|| {
                while let Some(&(sides, seed)) = matches.get(next.fetch_add(1, Relaxed)) {
                    let e = play(&rules, &terms, sides, seed);
                    let names = sides.map(|s| format!("{} {}", s.0, NAMES[usize::from(s.1)]));
                    let how = e.minute.map_or(format!("has more, {}:{}", e.parts[0], e.parts[1]), |m| format!("after {m} min"));
                    println!("map {seed}, {} : {}: {} {how}  {:?} {:?}", names[0], names[1], names[e.winner], e.done[0], e.done[1]);
                    let mut table = table.lock().expect("nobody fails");
                    for (i, side) in sides.into_iter().enumerate() {
                        let row = table.entry(side.clone()).or_default();
                        row.matches += 1;
                        row.won += i64::from(e.winner == i);
                        row.part += e.parts[i];
                        row.done.iter_mut().zip(e.done[i]).for_each(|(sum, n)| *sum += n);
                        let map = row.maps.entry(seed).or_default();
                        *map = (map.0 + 1, map.1 + i64::from(e.winner == i));
                    }
                }
            });
        }
    });
    println!("{:22}{:>8}{:>6}{:>7}{}  won by map", "", "matches", "won %", "part %", COLUMNS.map(|c| format!("{c:>9}")).concat());
    for ((who, tribe), r) in table.into_inner().expect("nobody fails") {
        let done = r.done.map(|d| format!("{:>9}", d / r.matches)).concat();
        let maps: Vec<String> = r.maps.values().map(|(n, won)| (won * 100 / n).to_string()).collect();
        println!("{:22}{:>8}{:>6}{:>7}{done}  {}", format!("{who} {}", NAMES[usize::from(tribe)]), r.matches, r.won * 100 / r.matches, r.part / r.matches, maps.join(" "));
    }
}
