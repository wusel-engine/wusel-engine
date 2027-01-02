// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player of Settlers IV begins like a person, but for those that play as in the original: they have more. The
//! host can turn that on and off for each place. Skipped without the game's files.

use crate::gifts::wealth;
use std::sync::Arc;
use wusel_game::entity::Kind;
use wusel_game::script::Slot;
use wusel_match::ai::{self, Computer};
use wusel_match::setup::{Device, GOODS, MINIMAL, MINIMAL_PLUS, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Rulebook, files};

fn begun() -> Option<(MapData, Setup, Rulebook)> {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no files of Settlers IV");
        return None;
    };
    crate::common::computers();
    let map = MapData::open(GameId::S4, &folder.join("Map/Multiplayer/Rush Puppy.map")).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    s.set_options(vec![("more_tribes".into(), 1), ("dark_tribe".into(), 1), ("sturdy_computers".into(), 1)]);
    for machine in [0, 1] {
        if machine > 0 {
            s.add_machine(machine, "Guest");
            s.apply(machine, Wish::Files { games: files::installed() });
        }
        assert!(s.apply(machine, Wish::Join { local: 0, name: format!("P{machine}"), device: Device::Mouse }));
    }
    let rules = Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap());
    Some((map, s, Rulebook { s4: Some(rules), wl: None }))
}

/// All that player 2 has and where it is, without what belongs to who plays there.
fn things(m: &Match) -> Vec<String> {
    let g = m.s4().unwrap();
    let mine = |e: &&wusel_game::entity::Entity| e.alive && (e.owner == 2 || g.world.owner_at(e.pos) == 2);
    let what = |k: &Kind| match k {
        Kind::Settler(s) => format!("settler {}", s.stype),
        Kind::Pile(p) => format!("{} of {}", p.amount, p.good),
        Kind::Building(b) => format!("building {}", b.btype),
        _ => String::new(),
    };
    let mut all: Vec<String> = g.entities.iter().filter(mine).map(|e| format!("{:?} {}", e.pos, what(&e.kind))).collect();
    all.sort();
    all
}

/// At the first moment, and what there is after the rules have given their computer players the rest.
fn first(m: Match) -> (Vec<String>, [u32; 3]) {
    let mut m = m;
    let things = things(&m);
    m.step(&[]);
    m.step(&[]);
    (things, wealth(&m))
}

#[test]
fn without_it_a_computer_player_begins_like_a_person() {
    let Some((map, s, book)) = begun() else { return };
    for tribe in GameId::S4.all_tribes().map(|number| Tribe { game: GameId::S4, number }) {
        let mut person = s.clone();
        assert!(person.apply(1, Wish::Tribe { local: 0, tribe: Some(tribe) }), "{tribe:?}");
        assert_eq!(person.has_start_goods(2), None, "people have no choice");
        for goods in GOODS {
            person.goods = goods;
            let as_person = first(person.begin(&map, None, &book, 5).unwrap());
            for level in 1..=3 {
                let name = format!("{tribe:?}, goods {goods}, level {level}");
                let mut s = person.clone();
                assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, level))), "{name}");
                // (the tribe stays that of the place)
                s.places[1].tribe = Some(tribe);
                assert_eq!(s.has_start_goods(2), Some(level < 3), "{name}: usual");
                assert!(s.set_start_goods(2, true));
                let usual = s.begin(&map, None, &book, 5).unwrap();
                assert!(matches!(usual.s4().unwrap().script.setup.slots[1].kind, 2 | 3), "{name}");
                assert!(s.set_start_goods(2, false) && s.has_start_goods(2) == Some(false), "{name}");
                let plain = s.begin(&map, None, &book, 5).unwrap();
                assert_eq!([usual.tribe(2), plain.tribe(2)], [tribe; 2], "{name}");
                assert_eq!(plain.s4().unwrap().script.setup.slots[1].kind, Slot::PLAIN, "{name}");
                assert_eq!(plain.ai_level(2), usual.ai_level(2), "{name}: it plays as well as ever");
                assert!(plain.s4().unwrap().script.is_computer(2), "{name}");
                let (usual, plain) = (first(usual), first(plain));
                assert_eq!(plain, as_person, "{name}");
                // (the Dark Tribe has only soldiers more)
                let more = usual.1.iter().sum::<u32>() > plain.1.iter().sum();
                assert!(more || tribe.number == 3 && level == 1, "{name}: {usual:?} {plain:?}", usual = usual.1, plain = plain.1);
            }
        }
    }
    assert!(GOODS.contains(&MINIMAL) && GOODS.contains(&MINIMAL_PLUS));
}

/// It is said by the place alone: a savegame of the first moment and whoever gets the match go on the same way.
#[test]
fn it_belongs_to_the_match() {
    let Some((map, mut s, book)) = begun() else { return };
    s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3)));
    let begin = |s: &Setup| s.begin(&map, None, &book, 5).unwrap();
    for on in [true, false] {
        assert!(s.set_start_goods(2, on));
        let mut m = begin(&s);
        let mut there = Match::from_bytes(&m.to_bytes(), &book).unwrap();
        for _ in 0..200 {
            m.step(&[]);
            there.step(&[]);
        }
        assert_eq!(m.state_hash(), there.state_hash(), "{on}");
    }
    // one of the original's begins as those do, and another of them leaves what the host has chosen; so does the next match
    s.set_computer(2, Some(Computer::new(ai::S4_OWN, 1)));
    assert_eq!(s.has_start_goods(2), Some(true));
    assert!(s.set_start_goods(2, false));
    s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2)));
    assert_eq!(s.has_start_goods(2), Some(false));
    let mut next = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    next.arrange_like(&s, s.options.clone());
    assert_eq!(next.has_start_goods(2), Some(false));
    s.set_computer(2, None);
    assert!(s.has_start_goods(2).is_none() && !s.set_start_goods(2, true));
    s.set_computer(2, Some(Computer::new(ai::S4_CLASSIC, 1)));
    assert_eq!(s.has_start_goods(2), Some(true), "another one begins as usual");
}

/// Only those that play as in the original begin with more: easy, normal and the classic one, whatever the rules say of the
/// improved ones. What the host has chosen stays.
#[test]
fn only_the_original_ones_have_them() {
    let Some((map, mut s, _)) = begun() else { return };
    let improved = |on: i32| vec![("sturdy_computers".to_string(), on)];
    for level in 1..=3 {
        for on in [1, 0] {
            s.set_computer(2, None);
            s.set_options(improved(on));
            s.set_computer(2, Some(Computer::new(ai::S4_OWN, level)));
            assert_eq!(s.has_start_goods(2), Some(level < 3), "{level}, improved {on}");
        }
    }
    // the next match with other rules
    let mut next = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    next.arrange_like(&s, improved(1));
    assert_eq!(next.has_start_goods(2), Some(false));
    // all at once
    s.set_computer(2, None);
    s.fill(&Computer::new(ai::S4_OWN, 3));
    assert!(s.computer_places().iter().all(|n| s.has_start_goods(*n) == Some(false)));
    s.set_computers(&Computer::new(ai::S4_CLASSIC, 1));
    assert!(s.computer_places().iter().all(|n| s.has_start_goods(*n) == Some(true)));
    // the host wants it so, whatever the rules are
    s.set_computers(&Computer::new(ai::S4_OWN, 3));
    assert!(s.set_start_goods(2, true));
    s.set_options([improved(1), vec![("make_way".to_string(), 1)]].concat());
    assert_eq!(s.has_start_goods(2), Some(true), "the host has chosen it");
}

/// What the host says at a place about its soldiers reaches the match, and only who plays there.
#[test]
fn a_limit_of_soldiers_reaches_the_match() {
    use wusel_game::ai::var::SOLDIER_LIMIT_IN_PEACE;
    let Some((map, mut s, book)) = begun() else { return };
    let limit = |s: &Setup| s.begin(&map, None, &book, 5).unwrap().s4().unwrap().ai.players.get(1).map_or(0, |p| p.var(SOLDIER_LIMIT_IN_PEACE));
    s.options.push(("peace_time".into(), 1));
    assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3))));
    assert_eq!(limit(&s), 0);
    assert!(s.set_most_soldiers(2, 80));
    assert_eq!(limit(&s), 80);
    s.options.pop();
    assert_eq!(limit(&s), 0, "without a peace there is none");
}

/// A setup from before says nothing about it: then everything is as it was.
#[test]
fn an_older_setup_has_them() {
    let Some((map, mut s, book)) = begun() else { return };
    s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2)));
    let mut old = serde_json::to_value(&s).unwrap();
    for p in old["places"].as_array_mut().unwrap() {
        assert!(p.as_object_mut().unwrap().remove("plain_start").is_some());
    }
    let old: Setup = serde_json::from_value(old).unwrap();
    assert_eq!(old.has_start_goods(2), Some(true));
    assert!(s.set_start_goods(2, true));
    // (the switch for the Dark Tribe is one of the tribes of the match now, and means the same)
    assert!(s.offered().len() > 5 && old.offered() == s.offered());
    wusel_options::renew_rules(&mut s.options);
    assert_eq!(old, s);
    let hash = |s: &Setup| s.begin(&map, None, &book, 5).unwrap().state_hash();
    assert_eq!(hash(&old), hash(&s));
}

/// The player of a script has nothing to do with what the host chose for a computer player there before.
#[test]
fn the_player_of_a_script_begins_as_usual() {
    use wusel_match::modes::Mode;
    use wusel_match::script::state::Kind;
    let Some((_, s, _)) = begun() else { return };
    // it takes the last computer player's place, or one that is free again
    for leaves in [false, true] {
        let mut s = s.clone();
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3))) && s.set_start_goods(2, false));
        if leaves {
            s.set_computer(2, None);
        }
        assert!(s.add_mode(Mode::read(Kind::Mode, "m", "mode{ name = \"M\", seat = \"bandits\" }").unwrap()));
        assert_eq!(s.seat_of(2), Some("bandits"), "{leaves}");
        assert_eq!(s.has_start_goods(2), Some(true), "{leaves}");
    }
}
