// SPDX-License-Identifier: GPL-3.0-or-later

//! Balances in play. What their makers' files say stands in `ubo.txt`, in the units of those files, so
//! that nothing is only as right as our own list of numbers. The tests need an installation
//! (`WUSEL_DATA`) and skip without one.

use crate::numbers::{changed, house, island, near, rules, site, spawn};
use std::sync::Arc;
use wusel_formats::cfg::Value;
use wusel_formats::defines::{BUILDING_TYPES, SETTLER_TYPES, VEHICLE_TYPES};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::good;
use wusel_game::rules::Rules;
use wusel_game::start_goods::{Kind as Gift, Starts};
use wusel_stats::Changes;

/// The version that `ubo.txt` is of.
const VERSION: &str = "4.0.6";

fn ubo() -> i32 {
    wusel_balance::all("s4").iter().rfind(|b| b.family == wusel_balance::Family::Ubo && b.version == VERSION).unwrap().number
}

fn with(rules: &Rules, number: i32) -> Arc<Rules> {
    Arc::new(rules.with_changes(&Changes([(wusel_balance::KEY.to_owned(), number)].into())))
}

fn id(names: &[(i32, &str)], name: &str) -> i32 {
    names.iter().find(|n| n.1 == name).unwrap_or_else(|| panic!("{name}")).0
}

/// What the rules have where the files say `what` of `thing`.
fn now(r: &Rules, tribe: &str, thing: &str, what: &str) -> Option<String> {
    let t: usize = tribe.parse().unwrap_or(0);
    let ticks = |steps: i32| steps.to_string();
    if thing.starts_with("BUILDING_") {
        let b = r.data.buildings[t].get(&id(BUILDING_TYPES, thing))?;
        // (kept twice or four times as big, see `max_hp`)
        let tower = wusel_game::military::bt::is_tower(b.id as u16);
        Some(match what {
            "boards" => b.boards.to_string(),
            "stone" => b.stone.to_string(),
            "gold" => b.gold.to_string(),
            "pause" => b.production_delay.to_string(),
            "radius" => b.working_area_radius.to_string(),
            "residents" => b.dummy.to_string(),
            "armor" => b.armor.to_string(),
            "health" => (if tower { b.hitpoints / 4 } else { b.hitpoints }).to_string(),
            "soldiers" => b.soldiers.len().to_string(),
            "door" => format!("{},{}", b.door.0, b.door.1),
            "flag" => format!("{},{}", b.flag.0, b.flag.1),
            _ => return None,
        })
    } else if thing.starts_with("SETTLER_") {
        let kind = id(SETTLER_TYPES, thing);
        let s = r.data.settlers[t].get(&kind)?;
        Some(match what {
            "health" => s.health.to_string(),
            "damage" => s.damage.to_string(),
            "armor" => s.armor.to_string(),
            "misc" if thing.contains("AXEWARRIOR") => r.numbers.siege[wusel_game::military::level(kind as u16) as usize - 1].to_string(),
            "misc" => s.misc.to_string(),
            "speed" => ticks(r.numbers.step[kind as usize]),
            "view" => r.numbers.view[kind as usize].to_string(),
            _ => return None,
        })
    } else if thing.starts_with("VEHICLE_") {
        let kind = id(VEHICLE_TYPES, thing);
        let v = r.data.vehicles[t].get(&kind)?;
        Some(match what {
            "boards" => v.boards.to_string(),
            "iron" => v.iron.to_string(),
            // (the files' readers double it)
            "health" => (v.hitpoints / 2).to_string(),
            "armor" => v.armor.to_string(),
            "damage" => v.damage.to_string(),
            "ammo" => v.max_ammo.to_string(),
            "reload" => v.fire_delay.to_string(),
            "range" => r.numbers.vehicle_range[kind as usize].to_string(),
            "shots" => Some(r.numbers.shots[t][kind as usize]).filter(|n| *n >= 0).unwrap_or(r.numbers.shots_per_good).to_string(),
            "view" => r.numbers.vehicle_view[kind as usize].to_string(),
            "speed" => ticks(r.numbers.vehicle_step[kind as usize]),
            _ => return None,
        })
    } else if let Some(k) = thing.strip_prefix("spell").and_then(|k| k.parse::<usize>().ok()) {
        let most = r.numbers.increase_max[t][k];
        let grows = r.numbers.increase[t][k];
        Some(match what {
            "SpellCostIncreaseArray" => grows.to_string(),
            "SpellCostMaxIncreaseArray" => most.to_string(),
            _ => match r.config.get("MAGIC", &format!("{what}{}", ["Roman", "Viking", "Maya", "", "Trojan"][t])) {
                Some(Value::Array(v)) => v.get(k)?.to_string(),
                _ => return None,
            },
        })
    } else if thing == "magic" {
        Some(match what {
            "SpellMayaMinIndividualStoneSize" => r.numbers.stone_heap[0].to_string(),
            "SpellMayaMaxIndividualStoneSize" => r.numbers.stone_heap[1].to_string(),
            "ThorsHammerDamage" => r.numbers.hammer_damage.to_string(),
            // (none and one are the same: at once)
            "FasterCropsDecrease256" => r.config.int("MAGIC", what, i32::MIN).max(1).to_string(),
            _ => r.config.int("MAGIC", what, i32::MIN).to_string(),
        })
    } else if thing == "logic" {
        Some(r.config.int("LOGIC", what, i32::MIN).to_string())
    } else {
        let (kind, name) = thing.split_once('.')?;
        let kind = if kind == "Goods" { Gift::Goods } else { Gift::Settlers };
        let amount = ["Few", "Medium", "Many"].iter().position(|a| *a == what)?;
        Some(Starts::read(r.start_resources_script.as_ref()?).sum((amount, t as u8), kind, name).to_string())
    }
}

/// Every number that the balance changes, where the match reads it.
#[test]
fn ubo_has_the_values_of_its_files() {
    let Some(rules) = rules() else { return };
    let r = with(&rules, ubo());
    let (mut wrong, mut n) = (Vec::new(), 0);
    for line in include_str!("ubo.txt").lines().filter(|l| !l.starts_with('#')) {
        let [tribe, thing, what, want] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        n += 1;
        match now(&r, tribe, thing, what) {
            Some(v) if v == want => {}
            v => wrong.push(format!("{line}: {}", v.unwrap_or("nothing".into()))),
        }
    }
    assert!(n > 500, "{n} values");
    assert!(wrong.is_empty(), "{} of {n}: {wrong:#?}", wrong.len());
}

/// The rules of its own are on with it, and off in the original.
#[test]
fn ubo_has_its_own_rules() {
    let Some(rules) = rules() else { return };
    let (n, old) = (&with(&rules, ubo()).numbers, &rules.numbers);
    let of = |n: &wusel_game::numbers::Numbers| {
        [n.sites_attacked, n.machines_all, n.shooters_machines, n.thief_drops, n.alarm_all, n.spells_allies, n.spells_priests, n.gifts_rock, n.land_cleared, n.convert_normal, n.ore_empty, n.trade_outside, n.work_anywhere]
    };
    assert_eq!(of(n), [1; 13]);
    assert_eq!(of(old), [0; 13]);
    assert_eq!((n.temple_loss, n.saboteur_reach, n.alarm_radius, n.young_donkeys), (50, 1, 45, 2));
    // what only the test version has is not in it
    assert_eq!((n.armor_share, n.lightning_soldiers, n.butterflies_special, n.peace_weapons, n.invisible_first, n.ferry_allies), (0, 0, 0, 0, 0, 0));
    assert_eq!((n.medics_strength, n.machines_strength), (1, 1));
    // the Romans' ore comes back wherever it can
    let most = |r: &Rules| match r.config.get("MAGIC", "SpellLimitsMaxRoman") {
        Some(Value::Array(v)) => v[7].to_string(),
        _ => String::new(),
    };
    assert_eq!((most(&with(&rules, ubo())), most(&rules) == "5000"), ("5000".into(), false));
}

/// On the first island with room for it.
fn on_island<T>(rules: &Arc<Rules>, tribes: &[u8], f: impl Fn(&mut Game) -> Option<T>) -> (Game, T) {
    let found = (1..30).find_map(|seed| {
        let mut g = island(rules.clone(), tribes, seed);
        f(&mut g).map(|x| (g, x))
    });
    found.expect("no island has room for it")
}

/// Somebody who can be hit, hidden and converted from now on.
fn soldier(g: &mut Game, player: u8, kind: u16, at: Pos) -> Id {
    let u = spawn(g, player, kind, at).unwrap();
    if wusel_game::military::is_unit(kind) {
        g.make_unit(u);
    }
    u
}

/// … and stays where he is.
fn statue(g: &mut Game, player: u8, kind: u16, at: Pos) -> Id {
    let u = soldier(g, player, kind, at);
    if let Some(x) = g.unit_mut(u) {
        x.frozen_until = u32::MAX;
    }
    u
}

/// A player's own changes lie on top; what is not known here changes nothing but the name.
#[test]
fn own_changes_lie_on_top() {
    let Some(rules) = rules() else { return };
    let number = ubo();
    let own = |list: &[(&str, i32)]| rules.with_changes(&Changes(list.iter().map(|&(k, v)| (k.to_owned(), v)).collect()));
    let costs = |r: &Rules| {
        let temple = &r.data.buildings[1][&43];
        (temple.boards, temple.stone)
    };
    let (old, new) = (costs(&rules), costs(&with(&rules, number)));
    assert_ne!(old, new, "nothing changed");
    let mine = own(&[("balance", number), ("1/smalltemple.cost.stone", 9)]);
    assert_eq!(costs(&mine), (new.0, 9));
    let back = own(&[("balance", number), ("1/smalltemple.cost.stone", old.1)]);
    assert_eq!(costs(&back).1, old.1);
    let hashes = [rules.hash, with(&rules, number).hash, mine.hash, back.hash];
    assert!((1..4).all(|i| !hashes[..i].contains(&hashes[i])), "{hashes:x?}");
    // and another version is another match
    let versions: std::collections::BTreeSet<u64> = wusel_balance::all("s4").iter().map(|b| with(&rules, b.number).hash).collect();
    assert_eq!(versions.len(), wusel_balance::all("s4").len());
    // from there to the original again
    assert_eq!(with(&rules, number).with_changes(&Changes::default()).hash, rules.hash);
}

/// Ticks until a building stands there, with everything it takes beside it; what it costs, and how much
/// work it is.
fn time_to_build(rules: &Arc<Rules>, tribe: u8, btype: u16, seed: u32, at: Pos) -> (u32, [u32; 3], u32) {
    let mut g = island(rules.clone(), &[tribe, 0], seed);
    // (first the site: whatever lies on its ground would be in its way)
    g.step(&[(1, Command::Build { player: 1, btype, at })]);
    let id = g.world.map_obj[g.world.idx(at)];
    let (cost, work) = (site(&g, id).cost.map(u32::from), site(&g, id).work_total);
    let start = g.players[0].start;
    for t in [2u16, 3] {
        for _ in 0..6 {
            spawn(&mut g, 1, t, start);
        }
    }
    for good in [good::BOARD, good::STONE] {
        g.drop_goods(at, good, 24);
    }
    for _ in 0..30_000 {
        g.step(&[]);
        if g.entities.building(id).is_some_and(|b| b.site.is_none()) {
            return (g.tick, cost, work);
        }
    }
    panic!("it is never built");
}

/// A small temple of the Vikings takes two boards and a stone less: less work, and it stands sooner. At the
/// same places, and at several: diggers and carriers have good and bad days.
#[test]
fn a_cheaper_house_stands_sooner() {
    const TEMPLE: u16 = 43;
    let Some(rules) = rules() else { return };
    let new_rules = with(&rules, ubo());
    let place = |seed: u32| {
        let [a, b] = [&rules, &new_rules].map(|r| island(r.clone(), &[1, 0], seed));
        near(&a, a.players[0].start, 30, |g, c| [g, &b].iter().all(|g| g.check_build(1, TEMPLE, c).is_some()))
    };
    let places: Vec<(u32, Pos)> = (1..60).filter_map(|seed| Some((seed, place(seed)?))).take(8).collect();
    assert_eq!(places.len(), 8, "no room");
    let mut ticks = [Vec::new(), Vec::new()];
    for &(seed, at) in &places {
        let (old, before, work) = time_to_build(&rules, 1, TEMPLE, seed, at);
        let (new, after, less) = time_to_build(&new_rules, 1, TEMPLE, seed, at);
        assert_eq!((before, after), ([6, 4, 0], [4, 3, 0]));
        assert_eq!(less * 10, work * 7, "by the material");
        ticks[0].push(old);
        ticks[1].push(new);
    }
    let [old, new] = ticks.each_ref().map(|t| t.iter().sum::<u32>());
    println!("{ticks:?}");
    assert!(new < old, "{new} instead of {old}: {ticks:?}");
}

/// There are more settlers in a small residence of the Romans, and they leave it twice as fast.
#[test]
fn a_house_is_empty_sooner() {
    let Some(rules) = rules() else { return };
    let time = |r: Arc<Rules>| {
        let (mut g, home) = on_island(&r, &[0, 1], |g| house(g, 1, 40));
        let (from, people) = (g.tick, u32::from(g.entities.building(home).unwrap().to_release));
        while g.entities.building(home).unwrap().to_release > 0 {
            g.step(&[]);
            assert!(g.tick < 5000, "nobody comes out");
        }
        (people, (g.tick - from) / people.max(1))
    };
    let (old, new) = (time(rules.clone()), time(with(&rules, ubo())));
    println!("{old:?}, now {new:?}");
    assert_eq!((old.0, new.0), (10, 13));
    assert!((45..=57).contains(&old.1) && (22..=29).contains(&new.1), "{old:?} {new:?}");
}

/// What a priest pays, and how far the price goes up.
#[test]
fn spells_cost_what_the_balance_says() {
    let Some(rules) = rules() else { return };
    let cast = |r: Arc<Rules>, times: u32| {
        let mut g = island(r, &[0, 1], 7);
        let start = g.players[0].start;
        g.players[0].mana = 10_000;
        let first = g.spell_cost(1, 5);
        for _ in 0..times {
            let priest = spawn(&mut g, 1, 45, start).unwrap();
            let enemy = statue(&mut g, 2, 29, start.offset(8, 0));
            let at = g.entities.get(enemy).unwrap().pos;
            g.step(&[(1, Command::CastSpell { priest, spell: 5, at })]);
            for _ in 0..200 {
                g.step(&[]);
            }
        }
        (first, 10_000 - g.players[0].mana as i32, g.spell_cost(1, 5))
    };
    let r = with(&rules, ubo());
    let (first, paid, _) = cast(r.clone(), 1);
    assert_eq!((first, paid), (25, 25));
    let (first, _, dear) = cast(r, 12);
    assert_eq!(dear, first * 250 / 100, "at most one and a half times more");
    let (first, _, dear) = cast(rules, 20);
    assert!(dear > first * 3, "in the original it goes on: {first} {dear}");
}

/// Two of a kind fight; ticks until one of them is dead.
fn duel(rules: Arc<Rules>, kind: u16) -> u32 {
    let mut g = island(rules, &[1, 1], 7);
    let at = Pos::new(g.world.w / 2, g.world.h / 2);
    let at = near(&g, at, 60, |g, c| g.world.free(c)).unwrap();
    let two = [soldier(&mut g, 1, kind, at), soldier(&mut g, 2, kind, at)];
    for t in 0..6000 {
        g.step(&[]);
        if two.iter().any(|&u| g.unit(u).is_none()) {
            return t;
        }
    }
    panic!("they do not fight");
}

#[test]
fn soldiers_are_as_strong_as_the_balance_says() {
    let Some(rules) = rules() else { return };
    let r = with(&rules, ubo());
    let g = island(r.clone(), &[1, 0], 7);
    // (a swordsman of the second level)
    assert_eq!((g.max_hp(1, 30), g.base_damage(1, 30)), (170, 13));
    let (old, new) = (duel(rules, 30), duel(r, 30));
    println!("{old} ticks, now {new}");
    assert!(new > old, "more health and weaker blows, but {new} instead of {old} ticks");
}

/// What the spells do beside, each by its own number.
#[test]
fn spells_by_the_numbers() {
    let Some(rules) = rules() else { return };
    let game = |list: &[(&str, i32)], tribes: &[u8]| {
        let mut g = island(changed(&rules, list), tribes, 7);
        g.step(&[]);
        g
    };
    let middle = |g: &Game| near(g, Pos::new(g.world.w / 2, g.world.h / 2), 60, |g, c| g.world.free(c)).unwrap();
    let kind = |g: &Game, u: Id| g.entities.settler(u).map(|s| s.stype);

    // the Romans convert: specialists as they are in the original, or in what a Roman has, too
    for on in [0, 1] {
        let mut g = game(&[("0/soldierspell.normal", on), ("spells.priests", on)], &[0, 1, 2]);
        let at = middle(&g);
        let them = [statue(&mut g, 2, 39, at), statue(&mut g, 3, 42, at), statue(&mut g, 2, 45, at)];
        g.cast_spell_free(1, 6, at);
        let owners = them.map(|u| g.entities.get(u).unwrap().owner);
        let kinds = them.map(|u| kind(&g, u));
        if on == 1 {
            assert_eq!((owners, kinds), ([1, 1, 1], [Some(30), Some(33), Some(45)]));
        } else {
            assert_eq!((owners, kinds), ([1, 1, 2], [Some(36), Some(36), Some(45)]));
        }
    }

    // strong gates, for allies as well
    for on in [0, 1] {
        let (mut g, tower) = on_island(&changed(&rules, &[("spells.allies", on)]), &[4, 1], |g| house(g, 2, 46));
        g.step(&[]);
        for p in &mut g.mil.players {
            p.alliance = 1;
        }
        let start = g.players[1].start;
        let at = g.entities.get(tower).unwrap().pos;
        g.ensure_tower(tower);
        g.cast_spell_free(1, 4, at);
        assert_eq!(g.mil.towers[&tower].fortified_until > g.tick, on == 1, "{on}");
        let friend = statue(&mut g, 2, 29, start);
        let at = g.entities.get(friend).unwrap().pos;
        g.cast_spell_free(1, 5, at);
        assert_eq!(g.unit(friend).unwrap().invisible_until > g.tick, on == 1, "{on}");
    }

    // butterflies
    for on in [0, 1] {
        let mut g = game(&[("2/attackspell.special", on)], &[2, 4]);
        let at = middle(&g);
        let them = [statue(&mut g, 2, 33, at), statue(&mut g, 2, 62, at), statue(&mut g, 2, 30, at)];
        let same = |g: &Game| them.map(|u| g.unit(u).is_some());
        assert_eq!(same(&g), [true; 3]);
        g.cast_spell_free(1, 5, at);
        assert_eq!(same(&g), [false, on == 0, true], "{on}");
    }

    // peace: what lies there afterwards
    for on in [0, 1] {
        let mut g = game(&[("4/soldierspell.weapons", on)], &[4, 1]);
        let start = g.players[0].start;
        let axe = statue(&mut g, 2, 38, start);
        let leader = statue(&mut g, 2, 44, start);
        let at = g.entities.get(axe).unwrap().pos;
        let lying = |g: &Game| -> Vec<u32> {
            let near = |good: u8| g.entities.iter().filter(|e| e.alive && e.pos.dist(at) <= 12).filter_map(|e| if let Kind::Pile(p) = &e.kind { (p.good == good).then_some(p.amount as u32) } else { None }).sum();
            [good::BATTLEAXE, good::BACKPACKCATAPULT, good::SWORD, good::ARMOR].map(near).to_vec()
        };
        let before = lying(&g);
        g.cast_spell_free(1, 6, at);
        assert!([axe, leader].iter().all(|u| g.unit(*u).is_none()), "still soldiers");
        let more: Vec<u32> = lying(&g).iter().zip(before).map(|(a, b)| a - b).collect();
        assert_eq!(more, if on == 1 { [0, 1, 1, 1] } else { [1, 0, 0, 0] }, "{on}");
    }

    // who is struck, and who is hidden, when there are too many of them
    let first = |list: &[(&str, i32)], tribe: u8, whose: u8, kinds: [u16; 2], done: &dyn Fn(&Game, Id) -> bool| {
        let mut g = game(list, &[tribe, 1]);
        let at = middle(&g);
        let near_: Vec<Id> = (0..3).map(|_| statue(&mut g, whose, kinds[0], at)).collect();
        let far: Vec<Id> = (0..3).map(|_| statue(&mut g, whose, kinds[1], at.offset(3, 0))).collect();
        g.cast_spell_free(1, 5, at);
        [near_, far].map(|l| l.iter().filter(|u| done(&g, **u)).count())
    };
    let hidden = |g: &Game, u: Id| g.unit(u).is_some_and(|u| u.invisible_until > g.tick);
    let three = [("4/attackspell.amount.min", 3), ("4/attackspell.amount.max", 3)];
    assert_eq!(first(&three, 4, 1, [32, 29], &hidden), [3, 0]);
    assert_eq!(first(&[three[0], three[1], ("4/attackspell.swordsmen.first", 1)], 4, 1, [32, 29], &hidden), [0, 3]);
    let struck = |g: &Game, u: Id| g.settler_hp(u).is_none_or(|(now, most)| now < most);
    let three = [("0/attackspell.amount.min", 3), ("0/attackspell.amount.max", 3), ("0/attackspell.damage", 5)];
    assert_eq!(first(&three, 0, 2, [47, 31], &struck), [3, 0]);
    assert_eq!(first(&[three[0], three[1], three[2], ("0/attackspell.soldiers.first", 1)], 0, 2, [47, 31], &struck), [0, 3]);
}

/// The spell that changes land, as it is and as the balances have it: with what grows and stands there,
/// and with the paths.
#[test]
fn the_land_spell_clears_the_land() {
    const TREE: u16 = 1;
    const SIGN: u16 = 195;
    const FLOWERS: std::ops::RangeInclusive<u16> = 184..=188;
    let Some(rules) = rules() else { return };
    // a meadow in the middle, with a path, a tree and a sign; mud beside it
    let cast = |on: i32, tribe: u8, all: u8| {
        let mut g = island(changed(&rules, &[("spells.land.cleared", on)]), &[tribe, 0], 7);
        g.step(&[]);
        let c = Pos::new(g.world.w / 2, g.world.h / 2);
        for q in Spiral::get().up_to(14).iter().map(|e| c.offset(e.dx as i32, e.dy as i32)) {
            let i = g.world.idx(q);
            (g.world.ground[i], g.world.deco[i], g.world.flags[i], g.world.map_obj[i]) = (all, 0, 0, 0);
        }
        let (path, tree, sign) = (c.offset(3, 0), c.offset(0, 3), c.offset(-3, 0));
        if all == 16 {
            let i = g.world.idx(path);
            g.world.ground[i] = 28;
        }
        for (at, what) in [(tree, TREE), (sign, SIGN)] {
            let i = g.world.idx(at);
            (g.world.deco[i], g.world.deco_stage[i]) = (what, 3);
        }
        g.cast_spell_free(1, 3, c);
        for _ in 0..40 {
            g.step(&[]);
        }
        let near: Vec<Pos> = Spiral::get().up_to(6).iter().map(|e| c.offset(e.dx as i32, e.dy as i32)).collect();
        let ground = |family: u8| near.iter().filter(|q| g.world.ground[g.world.idx(**q)] >> 4 == family).count();
        let object = |q: Pos| g.world.deco[g.world.idx(q)];
        let flowers = near.iter().filter(|q| FLOWERS.contains(&object(**q))).count();
        (ground(4), ground(1), object(tree), object(sign), g.world.ground[g.world.idx(path)], flowers)
    };
    // the Mayas' desert keeps away from a path, or takes it
    let (desert, _, tree, sign, path, _) = cast(0, 2, 16);
    assert!(desert > 30);
    assert_eq!((tree, sign, path), (TREE, SIGN, 28));
    let (more, grass, tree, sign, path, _) = cast(1, 2, 16);
    assert_eq!((more, grass), (Spiral::get().up_to(6).len(), 0), "{desert}");
    assert_eq!((tree, sign, path), (0, SIGN, 64));
    // the Vikings' grass, from mud as well
    let (_, grass, tree, _, _, flowers) = cast(0, 1, 0x90);
    assert_eq!((grass, tree, flowers), (0, TREE, 0));
    let (_, grass, tree, sign, _, flowers) = cast(1, 1, 0x90);
    assert_eq!((grass, tree, sign), (Spiral::get().up_to(6).len(), 0, SIGN));
    assert!(flowers > 0);
}

/// A working area far away or on foreign land.
#[test]
fn working_areas_may_lie_anywhere() {
    let Some(rules) = rules() else { return };
    let set = |anywhere: i32| {
        let mut g = island(changed(&rules, &[("work.anywhere", anywhere)]), &[0, 0], 7);
        let id = house(&mut g, 1, 1).expect("a hut");
        let (at, far) = (g.entities.get(id).unwrap().pos, g.players[1].start);
        assert!(at.dist(far) >= 60, "{} away", at.dist(far));
        let before = g.entities.building(id).unwrap().work_center;
        let asked = g.work_center(id, far);
        g.step(&[(1, Command::SetWorkArea { id, at: far })]);
        let now = g.entities.building(id).unwrap().work_center;
        (asked == Some(far), now != before && now == (far.x - at.x, far.y - at.y))
    };
    assert_eq!((set(0), set(1)), ((false, false), (true, true)));
}
