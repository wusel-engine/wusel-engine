// SPDX-License-Identifier: GPL-3.0-or-later

//! The chains of every tribe of every game. Settlers IV and Widelands need their files; without
//! them those parts are skipped.

use std::collections::{BTreeMap, BTreeSet};
use wusel_chains::{Economy, Fact, How, Item, Nature, Topic};
use wusel_match::setup::Tribe;
use wusel_match::{GameId, Rulebook, files};
use wusel_stats::Changes;

fn book() -> Rulebook {
    let s4 = files::folder(GameId::S4).map(|f| wusel_game::rules::Rules::load(&f, false).expect("the rules of Settlers IV"));
    if s4.is_none() {
        eprintln!("skipped: no files of Settlers IV");
    }
    Rulebook { s4: s4.map(Into::into), wl: files::widelands().ok().map(|w| w.data.clone()) }
}

fn all() -> Vec<(Tribe, Economy)> {
    let book = book();
    let economy = |t: Tribe| (t, wusel_chains::usual(&book, t).unwrap_or_else(|| panic!("{t:?} has no economy")));
    wusel_chains::tribes(&book).into_iter().map(economy).collect()
}

fn good(name: &str) -> Item {
    Item::good(name)
}

/// The houses of a strand by name.
fn names<'a>(e: &'a Economy, topic: Topic) -> Vec<Vec<&'a str>> {
    let chain = e.chains.iter().find(|c| c.topic == topic);
    let strands = chain.map_or(&[][..], |c| &c.strands);
    strands.iter().map(|s| s.iter().map(|s| e.houses[s.house].name.as_str()).collect()).collect()
}

#[test]
fn every_building_is_in_a_chain_and_in_full_once() {
    for (tribe, e) in all() {
        assert!(e.houses.len() > 5, "{tribe:?}");
        let steps = || e.chains.iter().flat_map(|c| c.strands.iter().flatten());
        for (i, h) in e.houses.iter().enumerate() {
            assert!(!h.name.is_empty(), "{tribe:?}: a building without a name");
            assert_eq!(steps().filter(|s| s.house == i && !s.short).count(), 1, "{tribe:?}: {}", h.name);
        }
        let names: BTreeSet<&str> = e.houses.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names.len(), e.houses.len(), "{tribe:?}: two buildings with one name");
    }
}

#[test]
fn what_a_step_hands_on_is_made_there_and_needed_next() {
    for (tribe, e) in all() {
        for strand in e.chains.iter().flat_map(|c| &c.strands) {
            for pair in strand.windows(2) {
                let (from, to) = (&e.houses[pair[0].house], &e.houses[pair[1].house]);
                let item = pair[0].hands.as_ref().unwrap_or_else(|| panic!("{tribe:?}: {} hands nothing on", from.name));
                assert!(from.makes_item(item) && to.needs_item(item), "{tribe:?}: {} -{item:?}> {}", from.name, to.name);
            }
            assert!(strand.last().unwrap().hands.is_none());
        }
    }
}

#[test]
fn nobody_needs_a_good_that_nobody_makes() {
    for (tribe, e) in all() {
        for h in &e.houses {
            for r in &h.recipes {
                for need in &r.needs {
                    // (bushes and ponds that somebody else plants; veins and wild animals are there)
                    let there = |i: &Item| matches!(i, Item::Nature(_)) || e.makers(i).next().is_some();
                    assert!(need.items().any(there), "{tribe:?}: {} needs {need:?}", h.name);
                }
            }
            for (cost, _) in &h.cost {
                assert!(e.makers(&good(cost)).next().is_some(), "{tribe:?}: {} is built of {cost}", h.name);
            }
        }
    }
}

#[test]
fn everybody_has_the_chains_a_tribe_lives_by() {
    let dark = wusel_match::setup::DARK_TRIBE;
    for (tribe, e) in all().into_iter().filter(|(t, _)| *t != dark) {
        for topic in [Topic::Building, Topic::Food, Topic::Mines, Topic::Tools, Topic::Soldiers, Topic::Land] {
            assert!(!names(&e, topic).is_empty(), "{tribe:?} has no chain for {topic:?}");
        }
    }
}

#[test]
fn work_takes_time() {
    for (tribe, e) in all() {
        for h in e.houses.iter().filter(|h| !h.crew.is_empty()) {
            for r in h.recipes.iter().filter(|r| r.how != How::Supplies && r.makes.iter().any(|y| y.item.as_good().is_some())) {
                assert!(r.time >= 1000 && r.time < 1_000_000, "{tribe:?}: {} takes {} ms", h.name, r.time);
            }
        }
    }
}

#[test]
fn wood_and_bread_go_the_way_everybody_knows() {
    for (tribe, e) in all() {
        let (wood, bread) = match tribe.game {
            GameId::S4 if tribe.number == 3 => continue,
            GameId::S4 => (
                ["BUILDING_FORESTERHUT", "BUILDING_WOODCUTTERHUT", "BUILDING_SAWMILL"],
                ["BUILDING_GRAINFARM", "BUILDING_MILL", "BUILDING_BAKERY"],
            ),
            GameId::S3 => (["FORESTER", "LUMBERJACK", "SAWMILL"], ["FARM", "MILL", "BAKER"]),
            GameId::S2 | GameId::S1 => (["Forester", "Woodcutter", "Sawmill"], ["Farm", "Mill", "Bakery"]),
            GameId::Wl => continue,
        };
        let found = |topic: Topic, way: [&str; 3]| names(&e, topic).iter().any(|s| s[..] == way);
        assert!(found(Topic::Building, wood), "{tribe:?}: {:?}", names(&e, Topic::Building));
        assert!(found(Topic::Food, bread), "{tribe:?}: {:?}", names(&e, Topic::Food));
    }
}

/// Settlers IV: a round as it was measured in the original (187 ticks for a Roman miller, 283 for a
/// smelter of iron, 14 a second), and the logs a Viking burns for one coal.
#[test]
fn some_facts_of_settlers_iv() {
    let of = |number: u8, house: &str| {
        let e = wusel_chains::usual(&book(), Tribe { game: GameId::S4, number })?;
        Some(e.house(house).unwrap_or_else(|| panic!("no {house}")).recipes[0].clone())
    };
    let Some(mill) = of(0, "BUILDING_MILL") else { return };
    assert_eq!(mill.time, 187 * 1000 / 14);
    assert_eq!(of(0, "BUILDING_SMELTIRON").unwrap().time, 283 * 1000 / 14);
    let coal = of(1, "BUILDING_CHARCOALMAKER").unwrap();
    assert_eq!((coal.needs[0].items().next().cloned(), coal.needs[0].count), (Some(good("GOOD_LOG")), 6));
    assert_eq!((coal.makes[0].item.clone(), coal.makes[0].count), (good("GOOD_COAL"), 1));
}

/// Widelands: a miner's meal belongs to what the miner digs, and soldiers eat while they learn.
#[test]
fn some_facts_of_widelands() {
    let Some(e) = wusel_chains::usual(&book(), Tribe { game: GameId::Wl, number: 0 }) else { return };
    let of = |name: &str| &e.house(name).unwrap_or_else(|| panic!("no {name}")).recipes;
    let [coal] = &of("barbarians_coalmine")[..] else { panic!("{:?}", of("barbarians_coalmine")) };
    assert_eq!((coal.needs[0].items().next().cloned(), coal.makes[0].count), (Some(good("ration")), 2));
    let [arena] = &of("barbarians_battlearena")[..] else { panic!("{:?}", of("barbarians_battlearena")) };
    assert!(arena.needs_item(&good("beer_strong")));
    let tools = &of("barbarians_metal_workshop")[0];
    assert!(tools.choice && tools.makes.len() > 5);
    assert!(of("barbarians_ferry_yard")[0].makes_item(&Item::unit("barbarians_ferry")));
    assert!(names(&e, Topic::Soldiers).iter().flatten().any(|h| *h == "barbarians_ax_workshop"));
    assert_eq!(names(&e, Topic::Tools), [["barbarians_smelting_works", "barbarians_metal_workshop"]]);
}

/// A preset that changes a number changes the page.
#[test]
fn changed_numbers_are_shown() {
    let book = book();
    let read = |tribe: Tribe, changes: &str| {
        let mut all = BTreeMap::new();
        let one = |c: &str| {
            let (name, value) = c.split_once('=').unwrap();
            (name.to_owned(), value.parse().unwrap())
        };
        all.insert(tribe.game, Changes(changes.split(' ').map(one).collect()));
        wusel_chains::economy(&book, &[], &all, tribe).unwrap()
    };
    let s3 = read(Tribe { game: GameId::S3, number: 0 }, "sawmill.output=3");
    assert_eq!(s3.house("SAWMILL").unwrap().recipes[0].makes[0].count, 3);
    if book.s4.is_some() {
        let s4 = read(Tribe { game: GameId::S4, number: 0 }, "sawmill.output=3 0/mill.cost.boards=9");
        assert_eq!(s4.house("BUILDING_SAWMILL").unwrap().recipes[0].makes[0].count, 3);
        assert_eq!(s4.house("BUILDING_MILL").unwrap().cost[0], ("GOOD_BOARD".to_owned(), 9));
    }
}

/// monoSettlers' balance is an option that gives Settlers III other usual numbers.
#[test]
fn options_are_in_force() {
    let book = Rulebook::default();
    let tribe = Tribe { game: GameId::S3, number: 1 };
    let with = |values: &[(String, i32)], t| wusel_chains::economy(&book, values, &BTreeMap::new(), t).unwrap();
    let mono = [("mono_economy".to_owned(), 1)];
    assert_ne!(with(&mono, tribe).houses, with(&[], tribe).houses);
    // the add-ons of Settlers II bring houses of their own
    let romans = Tribe { game: GameId::S2, number: 0 };
    let usual = with(&[], romans);
    assert!(usual.house("Charburner").is_none());
    let more = with(&[("charburner".to_owned(), 1), ("wine".to_owned(), 1), ("leather".to_owned(), 1)], romans);
    assert_eq!(more.houses.len(), usual.houses.len() + 7);
}

/// As a tribe of its own the Dark Tribe lives by farms, and its temple makes all five kinds of people.
#[test]
fn the_dark_tribe_has_a_temple_or_a_tower() {
    let book = book();
    if book.s4.is_none() {
        return;
    }
    let tribe = Tribe { game: GameId::S4, number: 3 };
    let with = |full: i32| wusel_chains::economy(&book, &[("dark_full".to_owned(), full)], &BTreeMap::new(), tribe).unwrap();
    let (before, full) = (with(0), with(1));
    assert!(before.house("BUILDING_DARKTEMPLE").is_none());
    assert!(full.house("BUILDING_CASTLE").is_none());
    assert_eq!(full.house("BUILDING_DARKTEMPLE").unwrap().recipes.len(), 5);
    assert!(full.houses.iter().flat_map(|h| &h.recipes).any(|r| r.makes_item(&Item::Mana)));
}

/// At the original's pace a miner of Settlers I is hungry before one round of eight.
#[test]
fn miners_of_settlers_i_eat_by_its_pace() {
    let tribe = Tribe { game: GameId::S1, number: 0 };
    let lasts = |pace: i32| {
        let e = wusel_chains::economy(&Rulebook::default(), &[("first_pace".into(), pace)], &Default::default(), tribe).unwrap();
        e.house("CoalMine").unwrap().recipes[0].needs[0].any.iter().map(|a| a.1).collect::<BTreeSet<_>>()
    };
    assert_eq!((lasts(0), lasts(1)), (BTreeSet::from([8]), BTreeSet::from([1])));
}

#[test]
fn some_facts_of_settlers_iii() {
    let e = wusel_chains::usual(&Rulebook::default(), Tribe { game: GameId::S3, number: 0 }).unwrap();
    let mine = e.house("COALMINE").unwrap();
    let foods: Vec<_> = mine.recipes[0].needs[0].any.clone();
    assert_eq!(foods, [(good("BREAD"), 10), (good("MEAT"), 2), (good("FISH"), 2)]);
    assert!(e.house("FORESTER").unwrap().makes_item(&Item::Nature(Nature::Tree)));
    assert!(e.house("SMALL_LIVINGHOUSE").unwrap().facts.contains(&Fact::Beds(10)));
    let smith = &e.house("TOOLSMITH").unwrap().recipes[0];
    assert!(smith.choice && smith.makes.len() == 7);
    // the page of a good: who makes it, who needs it
    let iron = good("IRON");
    assert_eq!(e.makers(&iron).map(|h| h.name.as_str()).collect::<Vec<_>>(), ["IRONMELT"]);
    let users: Vec<&str> = e.users(&iron).map(|h| h.name.as_str()).collect();
    assert_eq!(users, ["TOOLSMITH", "WEAPONSMITH", "DOCKYARD", "MACHINE_HALL"]);
    assert!(e.tool_of("AXE").any(|h| h.name == "LUMBERJACK"));
}
