// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players and tribes of Settlers IV against each other on the game's own maps, for
//! the balance of the tribes and to see who uses what a tribe has:
//!
//!     cup <who/tribes> <who/tribes, or same> [maps] [first map] [minutes] [level] [goods 1-5] [at once]
//!
//! `who` is a style (`allrounder`), `layers`, `own` (the computer player of the rules) or a recipe's file,
//! with `:1` to `:3` behind it at that level and not at the one of the match (`own:3/all own:2/same`:
//! who is better, and by how much); `tribes` are numbers (`0,1,2`) or `all`. Everybody of the first list plays everybody of the
//! second one with another tribe, each map twice with changed sides; `own/same` is the same tribe
//! with the other computer player; `plan:FILE` a recipe's file as one of the building orders. `each/…` is one style after the other, by the map. The maps
//! are those for two players that come with the game; from number 100 on they are random mirrored
//! ones. Whoever has more land and soldiers when the time is up wins.
//!
//! `WUSEL_NUMBERS`: a file with numbers to try, a line for each: `5/sawmill.cost.stone 3` (tribe,
//! name as in `numbers.txt`, value). `WUSEL_TRACE`: tells every so many
//! minutes what each has (1: every ten).
//! `WUSEL_STURDY=0`: they stand still where the original's do.
//! `WUSEL_TEMPER=aggressive,usual`: how quick the two are to go to war.
//! `WUSEL_PEACE=40`: nobody attacks before that minute.
//! `WUSEL_KEYS=JSHPIIH0,…`: number 100 is the original's random map with the first of these keys, and
//! so on, for as many players as the key says, in two teams. `WUSEL_TEAMS=1,2`: the players of the
//! first side, `WUSEL_SAME_TRIBE=1`: all of a side have its tribe, not only the first one. `WUSEL_RANDOM=8,768,70,15`: without keys, the random maps have so many players, this
//! size, so much land and so rich mountains (5, 10, 15). `WUSEL_SEED=7`: the same with other luck.
//!
//! `own:3~wood=150,homes=4` plays with other values than those of its level; their names are in
//! `crates/wusel-game/src/ai/skill.rs`. `goods=40` and `folk=10` are so many more to begin with,
//! `notower=1` is without the large tower of the start, `plain=1` without all that a computer player begins with above a person. So `own:3~wood=150/0 own:3/same`
//! says what one value does. Goods 4 and 5 are the two smallest starts.
//!
//! `fair=3` is without the advantages the original gives its computer players from the normal one on (1: mines that never run dry and
//! miners who do not eat, 2: stronger soldiers): `own:2~fair=3,plain=1/0,1,2,4 own:2/same 6 0 90` says what all of them are worth, and
//! `own:2~fair=3,plain=1/0,1,2,4 own:1~plain=1/same 6 0 90` whether the normal one stays ahead of the easy one without them.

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
use wusel_game::randmap::{Params, map_for_path, name_of, start_positions};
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
    if let Some(key) = key_of(number) {
        return wusel_match::setup::random::settlers_iv(Path::new(&format!("RD_{key}.s4world"))).expect("a random map of the original");
    }
    map_for_path(Path::new(&name_of(&random(number)))).expect("a random map")
}

/// The random maps of the original by their keys, if there are any.
fn key_of(number: u32) -> Option<String> {
    let keys = std::env::var("WUSEL_KEYS").ok()?;
    let keys: Vec<&str> = keys.split(',').collect();
    Some(keys[(number - 100) as usize % keys.len()].to_owned())
}

fn random(number: u32) -> Params {
    if let Some(key) = key_of(number) {
        return Params::from_key(&key).expect("no such random map");
    }
    let mut p = Params { seed: number, size: 256, players: 2, mirror: 1, ..Params::default() };
    if let Ok(text) = std::env::var("WUSEL_RANDOM") {
        let n: Vec<u32> = text.split(',').map(|n| n.parse().expect("a number")).collect();
        (p.players, p.size, p.land, p.minerals) = (n[0], n[1], n[2], n[3]);
    }
    assert!(p.valid(), "no such random map: {p:?}");
    p
}

/// The side of every player: two against each other, or the halves of a mirrored map.
fn seats(number: u32) -> Vec<usize> {
    if number < MAPS.len() as u32 || random(number).players == 2 {
        return vec![0, 1];
    }
    let all: Vec<usize> = match std::env::var("WUSEL_TEAMS") {
        Ok(first) => {
            let first: Vec<u32> = first.split(',').map(|n| n.parse().expect("a player")).collect();
            (1..=random(number).players).map(|p| usize::from(!first.contains(&p))).collect()
        }
        _ => start_positions(&random(number)).into_iter().map(|(x, y)| usize::from(x < y)).collect(),
    };
    assert_eq!(2 * all.iter().sum::<usize>(), all.len(), "the teams are not of the same size");
    all
}

/// The tribe of the `nth` player of a side: its own, then the others in turn.
fn tribe_in_team(first: u8, nth: usize) -> u8 {
    const ALL: [u8; 7] = [0, 1, 2, 4, 5, 6, 7];
    let nth = if std::env::var("WUSEL_SAME_TRIBE").is_ok() { 0 } else { nth };
    ALL.iter().position(|t| *t == first).map_or(first, |i| ALL[(i + nth) % ALL.len()])
}

/// Who it is, and at which level (without the numbers it tries out).
fn level_of(who: &str, usual: u8) -> (&str, u8) {
    let who = who.split('~').next().unwrap_or(who);
    match who.rsplit_once(':').map(|(name, level)| (name, level.parse())) {
        Some((name, Ok(level @ 1..=3))) => (name, level),
        _ => (who, usual),
    }
}

/// `None`: the computer player of the rules.
fn made(name: &str, number: u32) -> Option<Arc<dyn Ai>> {
    // (its level's folk and goods at the beginning belong to a building order that is known by its name)
    if let Some(plan) = styles::plans().find(|p| p.about().id == name) {
        play::install();
        return Some(Arc::new(plan));
    }
    if name == "layers" {
        play::install();
        return ai::get(name);
    }
    let read = |file: &str| {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        Recipe::read(&text).unwrap_or_else(|e| panic!("{file}: {e}")).0
    };
    // (`plan:FILE`: played like a building order that is part of the program, with the goods and people such a one begins with)
    if let Some(file) = name.strip_prefix("plan:") {
        play::install();
        let plan = Made::plan(Recipe { id: "plan-romans".into(), name: name.into(), ..read(file) }, &[])?;
        return Some(Arc::new(plan));
    }
    let all = styles::of(wusel_match::GameId::S4);
    let one = match name {
        "own" => return None,
        "each" => Some(all[number as usize % all.len()]),
        _ => all.iter().copied().find(|s| s.id == format!("style-{name}")),
    };
    let recipe = one.map(|s| s.recipe()).unwrap_or_else(|| read(name));
    Some(Arc::new(Made::built_in(recipe)?))
}

fn play(rules: &Arc<Rules>, t: &Terms, sides: [&Side; 2], number: u32) -> End {
    let map = map_of(number);
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = t.goods;
    let of = seats(number);
    let plain = sides.map(|s| s.0.split_once('~').is_some_and(|(_, text)| text.split(',').any(|x| x == "plain=1")));
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = of.get(n).map_or(Slot { team: 0, kind: 0 }, |side| Slot { team: *side as u8 + 1, kind: if plain[*side] { Slot::PLAIN } else { 3 } });
    }
    let tribes: Vec<u8> = (0..of.len()).map(|n| tribe_in_team(sides[of[n]].1, of[..n].iter().filter(|s| **s == of[n]).count())).collect();
    let everybody = || (1u8..).zip(of.iter().copied());
    setup.tribes = tribes.clone();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules.clone(), setup).expect("a match");
    g.tweaks = wusel_match::options::s4(&wusel_options::Preset::builtin(2).rules(&[wusel_options::Game::S4]));
    g.tweaks.sturdy_computers &= std::env::var("WUSEL_STURDY").map_or(true, |s| s != "0");
    // (the same map once more, with other luck)
    if let Ok(seed) = std::env::var("WUSEL_SEED") {
        g.rng = wusel_game::rng::Rand16::new(seed.parse().expect("a number"));
    }
    g.tweaks.agreed.peace = std::env::var("WUSEL_PEACE").map_or(0, |s| s.parse().expect("minutes"));
    assert!(everybody().all(|(p, _)| g.tribe_of(p) == tribes[usize::from(p) - 1]), "map {number} has tribes of its own");
    let levels = sides.map(|s| level_of(&s.0, t.level).1);
    let who = sides.map(|s| made(level_of(&s.0, t.level).0, number));
    for (p, side) in everybody().filter(|(_, side)| who[*side].is_none()) {
        g.set_ai(p, levels[side]);
    }
    let mut m = Match::from(g);
    let tempers = std::env::var("WUSEL_TEMPER").unwrap_or_default();
    m.set_tempers(tempers.split(',').map(|t| Temper::from_name(t).unwrap_or_default()).collect());
    let mut minds: Vec<(u8, Box<dyn Brain>)> = Vec::new();
    for (p, side) in everybody() {
        let (who, level) = (&who[side], levels[side]);
        let c = who.as_ref().map_or(Computer::new(S4_OWN, level), |w| Computer::of(&**w, level));
        m.set_computer(p, Some(c.clone()));
        if let Some(w) = who {
            let seat = Seat { temper: m.temper(p), ..Seat::of(p, &c, number.into()) };
            minds.push((p, w.begin(seat, &m, None)));
        }
    }
    let mut without: Vec<u8> = Vec::new();
    let mut later: Vec<(usize, String)> = Vec::new();
    // (`own:3~hands=1,spare=80`: with other numbers)
    for (n, side) in of.iter().enumerate() {
        if let Some((_, text)) = sides[*side].0.split_once('~') {
            // (`goods=40`, `folk=10`: so many more to begin with; `notower=1`: without the large tower of the start; `plain=1`: see above)
            let (more, text): (Vec<&str>, Vec<&str>) = text.split(',').partition(|x| ["goods=", "folk=", "notower=", "plain="].iter().any(|k| x.starts_with(k)));
            let g = m.s4_mut().expect("Settlers IV");
            // (whoever is no part of the game says its level only when it begins, and the other numbers are that level's)
            if who[*side].is_none() {
                g.ai.players[n].try_out(&text.join(",")).unwrap();
            }
            later.push((n, text.join(",")));
            let given = |what: &str| more.iter().find_map(|x| x.strip_prefix(what)).map_or(0, |v| v.parse().expect("so many"));
            if given("goods=") + given("folk=") > 0 {
                g.gift_start(n as u8 + 1, given("goods="), given("folk="), 0);
            }
            if given("notower=") > 0 {
                without.push(n as u8 + 1);
            }
        }
    }
    let mut orders: Vec<(u8, Order)> = Vec::new();
    if !without.is_empty() {
        m.step(&orders);
        let g = m.s4().expect("Settlers IV");
        let large = |e: &&wusel_game::entity::Entity| e.alive && without.contains(&e.owner) && matches!(&e.kind, Kind::Building(b) if b.btype == 47);
        orders.extend(g.entities.iter().filter(large).map(|e| (e.owner, Order::S4(wusel_game::game::Command::Demolish { id: e.id }))));
    }
    let mut minute = None;
    let mut told = 0;
    // (soldiers trained, by level and special ones: whoever is there every ten seconds is counted once)
    let mut seen: Vec<BTreeMap<u32, u16>> = vec![BTreeMap::new(); of.len()];
    // (buildings that stood, and of each kind how many are gone again: nobody but themselves tears any down in peace)
    let mut stood: BTreeMap<u32, (u8, u16)> = BTreeMap::new();
    let mut gone: Vec<BTreeMap<u16, u32>> = vec![BTreeMap::new(); of.len()];
    // barracks: looks at them since the last table, and in how many of them one could train at once,
    // had no weapon, no gold for what is ordered, no room for a weapon that lies outside; who walks there
    let mut busy: Vec<[u32; 6]> = vec![[0; 6]; of.len()];
    while seconds(&m) < t.minutes * 60 {
        m.step(&orders);
        orders.clear();
        for (p, mind) in &mut minds {
            orders.extend(mind.think(&m).into_iter().map(|o| (ai::issuer(*p, &o), o)));
        }
        if !later.is_empty() {
            let begins = m.tick() < 280;
            let all = &mut m.s4_mut().expect("Settlers IV").ai.players;
            // (with a plan it calls fewer people than its level alone would, and it has one only after a moment)
            later.retain(|(n, text)| all[*n].level == 0 || all[*n].try_out(text).map(|_| begins).unwrap());
        }
        if m.tick() % 140 != 0 {
            continue;
        }
        let g = m.s4().expect("Settlers IV");
        for e in g.entities.iter().filter(|e| e.alive && (1..=of.len()).contains(&usize::from(e.owner))) {
            if let Kind::Settler(s) = &e.kind
                && (wt::SWORD..=wt::LEADER).contains(&warrior_type(s.stype))
            {
                seen[usize::from(e.owner) - 1].insert(e.uid, s.stype);
            }
        }
        let now_there: BTreeMap<u32, (u8, u16)> = g.entities.iter().filter(|e| e.alive && (1..=of.len()).contains(&usize::from(e.owner))).filter_map(|e| match &e.kind {
            Kind::Building(x) if x.site.is_none() => Some((e.uid, (e.owner, x.btype))),
            _ => None,
        }).collect();
        for (owner, btype) in stood.iter().filter(|x| !now_there.contains_key(x.0)).map(|x| x.1) {
            *gone[usize::from(*owner) - 1].entry(*btype).or_default() += 1;
        }
        stood = now_there;
        for e in g.entities.iter().filter(|e| e.alive && (1..=of.len()).contains(&usize::from(e.owner))) {
            let Kind::Building(x) = &e.kind else { continue };
            if x.site.is_some() || x.btype != 24 {
                continue;
            }
            let pile = |good: u8| x.piles.iter().filter_map(|p| g.entities.pile(*p)).find(|p| p.good == good);
            let has = |good: u8| pile(good).map_or(0, |p| i32::from(p.available()));
            let orders = g.mil.players[usize::from(e.owner) - 1].recruit;
            let needs: Vec<_> = (0..10).filter(|k| orders[*k] > 0).filter_map(|k| wusel_game::barracks::recruit_need(e.tribe, k)).collect();
            let armed: Vec<_> = needs.iter().filter(|n| has(n.weapon) >= g.numbers().recruit(n.stype).weapon).collect();
            let ready = armed.iter().any(|n| has(good::GOLDBAR) >= g.numbers().recruit(n.stype).gold);
            let c = &g.ai.players[usize::from(e.owner) - 1].census;
            let full = [good::SWORD, good::BOW].iter().any(|k| pile(*k).is_some_and(|p| !p.has_space(8)) && c.stock(*k) > 0);
            let walk = g.mil.units.values().filter(|u| u.recruit.as_ref().is_some_and(|r| r.barracks == e.id)).count() as u32;
            let more = [1, u32::from(ready), u32::from(armed.is_empty()), u32::from(!armed.is_empty() && !ready), u32::from(full), walk];
            busy[usize::from(e.owner) - 1].iter_mut().zip(more).for_each(|(n, k)| *n += k);
        }
        let now = seconds(&m) / 60;
        if t.trace > 0 && now >= told + t.trace {
            told = now;
            for (p, side) in everybody() {
                let n = std::mem::take(&mut busy[usize::from(p) - 1]);
                if n[0] > 0 {
                    println!("  BARRACKS {now} min {} {} player {p}: looks {} ready {} unarmed {} no gold {} full {} walking {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], n[0], n[1], n[2], n[3], n[4], n[5]);
                }
            }
            for (p, side) in everybody() {
                let down: Vec<String> = gone[usize::from(p) - 1].iter().map(|(t, n)| format!("{t}:{n}")).collect();
                println!("  {now} min {} {} torn down {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], down.join(" "));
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
                    // (`_4/120`: diggers there and steps to go)
                    let what = if s.level_left > 0 { format!("{what}_{}/{}", s.diggers.len(), s.level_left) } else { what };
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
                // (living soldiers by level, those of the third it has trained; weapons and gold that wait)
                let living = |n: u8| g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if (wt::SWORD..=wt::LEADER).contains(&warrior_type(s.stype)) && level(s.stype) == n)).count();
                let trained = seen[usize::from(p) - 1].values().filter(|t| level(**t) == 3).count();
                // (small and large towers, also those being built, with another one within 20 fields, and within 27: then it covers half)
                let close = |p: u8| {
                    let at: Vec<Pos> = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Building(b) if matches!(b.btype, 46 | 47))).map(|e| e.pos).collect();
                    let n = |d: i32| at.iter().enumerate().filter(|(i, a)| at.iter().enumerate().any(|(j, b)| *i != j && a.dist(*b) < d)).count();
                    format!("{}/{}/{}", n(20), n(27), at.len())
                };
                let strikers = |p: u8| g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if s.strike)).count();
                let kinds = |t: &[u16]| t.iter().map(|t| c.built(*t)).sum::<usize>();
                println!("  {now} min {} {} army: living {}/{}/{} trained3 {trained} weapons {} gold {} beds {}/{} barracks {} homes {} smiths {} smelters {} goldsmelters {} mines {}/{}/{} strike {} close {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], living(1), living(2), living(3), c.stock(good::SWORD) + c.stock(good::BOW), c.stock(good::GOLDBAR), g.players[usize::from(p) - 1].beds, c.settlers(settler::CARRIER), kinds(&[24]), kinds(&[40, 41, 42]), kinds(&[22]), kinds(&[20]), kinds(&[19]), kinds(&[17]), kinds(&[15]), kinds(&[16]), strikers(p), close(p));
                // (farms and foresters: how many of a hundred cells within 14 are mountain, how many other houses stand
                // within 9 and what grows there, for each on average)
                let own = |t: &[u16]| c.buildings.iter().filter(|b| b.built && t.contains(&b.btype)).map(|b| b.pos).collect::<Vec<Pos>>();
                let rock = |at: Pos| {
                    let cells: Vec<Pos> = (-14..=14).flat_map(|dy| (-14..=14).map(move |dx| at.offset(dx, dy))).filter(|c| g.world.inside(*c) && c.dist(at) <= 14).collect();
                    100 * cells.iter().filter(|c| g.world.ground[g.world.idx(**c)] >> 4 == 2).count() / cells.len().max(1)
                };
                let grounds = [("farms", 11u16), ("foresters", 2), ("woodcutters", 1), ("smelters", 20)].map(|(name, t)| {
                    let (at, n) = (own(&[t]), own(&[t]).len().max(1));
                    let near = |a: &Pos| c.buildings.iter().filter(|b| b.btype != t && !matches!(b.btype, 46..=48) && b.pos.dist(*a) <= 9).count();
                    format!("{name} {} rock {} near {:.1}", at.len(), at.iter().map(|a| rock(*a)).sum::<usize>() / n, at.iter().map(near).sum::<usize>() as f32 / n as f32)
                });
                println!("  {now} min {} {} ground: {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], grounds.join(" | "));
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
                println!("  {now} min {} {} nature {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], nature.join(" "));
                // what its carriers have in their hands, and how many are on the way to fetch something
                let mut loads: BTreeMap<u8, u32> = BTreeMap::new();
                for e in g.entities.iter().filter(|e| e.alive && e.owner == p) {
                    if let Kind::Settler(s) = &e.kind && s.is_carrier() && !s.is_idle() {
                        *loads.entry(s.carrying).or_default() += 1;
                    }
                }
                let mut loads: Vec<(u8, u32)> = loads.into_iter().collect();
                loads.sort_by_key(|x| std::cmp::Reverse(x.1));
                println!("  {now} min {} {} loads {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], loads.iter().take(9).map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" "));
                println!("  {now} min {} {} alone {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], alone(g, p));
                let strike = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if s.strike)).count();
                // what became of the iron, besides swords and bows
                let made = |goods: &[u8]| -> u32 { goods.iter().map(|k| u32::from(g.players[usize::from(p) - 1].produced[usize::from(*k)])).sum() };
                let tools = made(&[good::AXE, good::HAMMER, good::PICKAXE, good::ROD, good::SAW, good::SCYTHE, good::SHOVEL]);
                let special = made(&[good::BATTLEAXE, good::BLOWGUN, good::BACKPACKCATAPULT, good::SLING, good::FIRELANCE, good::NET]);
                let attacks = g.ai.players[usize::from(p) - 1].mil.as_ref().map_or(0, |m| m.attacks);
                let of = |types: std::ops::RangeInclusive<u16>| g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if types.contains(&s.stype))).count();
                println!("  {now} min {} {} medics {} leaders {} tools {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], of(35..=37), of(wusel_game::military::SQUAD_LEADER..=wusel_game::military::SQUAD_LEADER), [good::AXE, good::SAW, good::PICKAXE, good::SHOVEL, good::HAMMER, good::ROD, good::SCYTHE].map(|t| c.stock(t).to_string()).join("/"));
                let each = [good::AXE, good::SAW, good::PICKAXE, good::SHOVEL, good::HAMMER, good::ROD, good::SCYTHE].map(|k| made(&[k]).to_string()).join("/");
                println!("  {now} min {} {} tools made {each}", sides[side].0, NAMES[usize::from(g.tribe_of(p))]);
                println!("  {now} min {} {} guards: {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], guards(g, p));
                println!("  {now} min {} {} woods: {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], woods(g, p));
                println!("  {now} min {} {} iron: tools {tools} special {special} attacks {attacks} armour {} land {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], made(&[good::ARMOR]), g.world.owner.iter().filter(|o| **o == p).count() / 40);
                let folk = format!("could [{}] {} on strike {strike} still [{}] lost {lost} {} mines {} priests {priests} mana {}", could.join(" "), people.join(" "), still.join(" "), plans.unwrap_or_default(), mines.join(" "), g.players[usize::from(p) - 1].mana);
                println!("  {now} min {} {}: {:?} {} | {} | {} sites {} | {} | ores {}", sides[side].0, NAMES[usize::from(g.tribe_of(p))], done(g, p, &seen), houses.join(" "), stock.join(" "), sites.len(), sites.join(" "), folk, ores.join(" "));
            }
        }
        let [a, b] = [0, 1].map(|side| everybody().filter(|x| x.1 == side).all(|x| g.loss_rule(x.0.into())));
        if a != b {
            minute = Some(now);
            break;
        }
    }
    let g = m.s4().expect("Settlers IV");
    let [a, b] = [0, 1].map(|side| everybody().filter(|x| x.1 == side).map(|x| worth(g, x.0)).sum::<i64>());
    let first = match minute {
        Some(_) => if everybody().filter(|x| x.1 == 0).all(|x| g.loss_rule(x.0.into())) { 0 } else { 100 },
        None => a * 100 / (a + b).max(1),
    };
    End { winner: usize::from(first < 50), minute, parts: [first, 100 - first], done: [0, 1].map(|side| {
        let mut sum = [0; COLUMNS.len()];
        everybody().filter(|x| x.1 == side).for_each(|x| sum.iter_mut().zip(done(g, x.0, &seen)).for_each(|(s, n)| *s += n));
        sum
    }) }
}

/// How much of its border on land somebody guards: at least six fighters within 24 cells. Then the same where an enemy
/// lives within 60 cells, and how many of all fighters stand with five others.
fn guards(g: &Game, p: u8) -> String {
    let w = &g.world;
    let men: Vec<Pos> = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if matches!(warrior_type(s.stype), wt::SWORD | wt::BOW))).map(|e| e.pos).collect();
    let all = |i: usize| Pos::new(i as i32 % w.w, i as i32 / w.w);
    let theirs: Vec<Pos> = (0..w.owner.len()).step_by(97).filter(|i| w.owner[*i] != 0 && g.enemies(p, w.owner[*i])).map(all).collect();
    let (mut n, mut near) = ([0; 2], [0; 2]);
    for i in (0..w.owner.len()).step_by(3).filter(|i| w.owner[*i] == p) {
        let at = all(i);
        if w.blocked(at) || !(0..6).any(|d| w.inside(at.step(d)) && w.owner_at(at.step(d)) != p) {
            continue;
        }
        let guarded = men.iter().filter(|m| m.dist(at) <= 24).count() >= 6;
        let kinds = 1 + usize::from(theirs.iter().any(|t| t.dist(at) <= 60));
        for k in 0..kinds {
            n[k] += 1;
            near[k] += usize::from(guarded);
        }
    }
    let part = |k: usize| near[k] * 100 / n[k].max(1);
    let together = men.iter().filter(|m| men.iter().filter(|o| o.dist(**m) <= 12).count() >= 6).count();
    format!("border {} guarded {} %, towards enemies {} guarded {} %, fighters {} in groups {}", n[0], part(0), n[1], part(1), men.len(), together)
}

/// Of the land around the foresters: where a tree could be planted now, and where only a paved path forbids it.
fn woods(g: &Game, p: u8) -> String {
    let w = &g.world;
    let huts: Vec<_> = g.entities.iter().filter(|e| e.alive && e.owner == p).filter_map(|e| match &e.kind {
        Kind::Building(b) if b.btype == 2 && b.site.is_none() => Some((e.id, e.pos.offset(b.work_center.0, b.work_center.1), b.btype)),
        _ => None,
    }).collect();
    let mut seen = std::collections::BTreeSet::new();
    let (mut free, mut paved, mut full) = (0, 0, 0);
    for (id, at, kind) in &huts {
        let Some(radius) = g.building_info(g.tribe_of(p), *kind).map(|i| i.working_area_radius.clamp(1, 60)) else { continue };
        let mine = (free, paved);
        for c in wusel_game::grid::Spiral::get().up_to(radius as usize).iter().map(|s| at.offset(s.dx.into(), s.dy.into())) {
            if !w.inside(c) || !seen.insert(w.idx(c)) || w.owner_at(c) != p {
                continue;
            }
            free += usize::from(g.search_target_ok(wusel_game::nature::Search::TreeSeedPos, c, g.entity_eco(*id)));
            let round = || std::iter::once(c).chain((0..6).map(|d| c.step(d))).filter(|c| w.inside(*c)).map(|c| w.ground[w.idx(c)]);
            let grass = round().all(wusel_game::world::ground::grass_family) && !w.blocked(c);
            paved += usize::from(grass && round().any(|x| x == wusel_game::world::ground::PAVED_PATH));
        }
        full += usize::from(free - mine.0 < 12);
    }
    format!("{} foresters, {full} with hardly any room, {free} places free, {paved} only paved", huts.len())
}

/// Fields of a player that do not touch most of the land.
fn alone(g: &Game, p: u8) -> usize {
    let w = &g.world;
    let (mut seen, mut parts) = (vec![false; w.cells()], Vec::new());
    for i in 0..w.cells() {
        let (mut todo, mut n) = (vec![i], 0);
        while let Some(i) = todo.pop() {
            if w.owner[i] != p || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            n += 1;
            let at = w.pos(i);
            todo.extend(wusel_game::grid::DIRS.iter().map(|d| at.offset(d.0, d.1)).filter(|c| w.inside(*c)).map(|c| w.idx(c)));
        }
        parts.push(n);
    }
    parts.iter().sum::<usize>() - parts.iter().max().unwrap_or(&0)
}

fn done(g: &Game, p: u8, seen: &[BTreeMap<u32, u16>]) -> [i64; COLUMNS.len()] {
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
        // (`balance 230` is a whole balance, see `wusel-balance`)
        let (tribe, name) = key.split_once('/').map_or((None, key), |(t, n)| (Some(t), n));
        assert!(known.iter().any(|s| s.name == name && s.tribe.map(|t| t.to_string()).as_deref() == tribe), "no number {key}");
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
        return eprintln!("cup <who/tribes> <who/tribes, or who/same> [maps] [first map] [minutes] [level] [goods 1-5] [at once]");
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
        (from..from + maps).flat_map(|seed| pairs.iter().flat_map(move |[a, b]| [([a, b], seed), ([b, a], seed)])).filter(|(s, _)| s[0] != s[1]).collect();
    let matches = if matches.is_empty() { pairs.iter().map(|[a, b]| ([a, b], from)).collect() } else { matches };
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
