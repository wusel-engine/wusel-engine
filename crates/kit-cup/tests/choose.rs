// SPDX-License-Identifier: MIT OR Apache-2.0

//! Picks and bans.

use crate::play::{Dice, cup};
use kit_cup::{choose::*, *};

fn maps(n: usize) -> Vec<String> {
    (1..=n).map(|n| format!("M{n}")).collect()
}

fn won(side: u8) -> Game {
    Game { winner: Some(side), ..Game::default() }
}

/// Whoever has to say something takes anything.
fn choose_all(c: &mut Cup, no: No, dice: &mut Dice) -> Vec<Open> {
    let mut all = Vec::new();
    while let Some(o) = c.open(no) {
        assert!(!o.from.is_empty(), "nothing to choose from: {o:?}");
        let side = if o.sides[0] && (!o.sides[1] || dice.below(2) == 0) { 0 } else { 1 };
        if !o.sides[1 - usize::from(side)] {
            assert_eq!(c.choose(no, 1 - side, &o.from[0], 1), Err(Refused::Choice), "it is not their turn");
        }
        assert_eq!(c.choose(no, side, "nothing like that", 1), Err(Refused::Choice));
        let name = o.from[dice.below(o.from.len() as u64) as usize].clone();
        c.choose(no, side, &name, 1).unwrap();
        all.push(o);
        assert!(all.len() < 100);
    }
    all
}

#[test]
fn there_is_a_map_for_every_game_whatever_the_way() {
    for way in [Way::Chance, Way::ByTurns, Way::LoserPicks] {
        for best in [1, 3, 5, 7] {
            for n in 1..=12 {
                let mut c = cup(Rules { way, maps: maps(n), best: Best::of(best), ..Rules::default() }, 2, 5);
                let mut dice = Dice(n as u64 + 3);
                c.call(0, 1).unwrap();
                let mut played = Vec::new();
                while !c.is_over() {
                    choose_all(&mut c, 0, &mut dice);
                    let map = c.deal(0).map.unwrap_or_else(|| panic!("{way:?}, best of {best}, {n} maps: none for game {}", played.len() + 1));
                    played.push(map);
                    c.report(0, won((played.len() % 2) as u8), 1).unwrap();
                }
                assert_eq!(played.len(), usize::from(best), "every game was needed");
                let mut different = played.clone();
                different.sort();
                different.dedup();
                assert_eq!(different.len(), n.min(played.len()), "{way:?}, best of {best}, {n} maps: {played:?}");
                assert_eq!(c.duel(0).unwrap().games.iter().map(|g| g.map.clone()).collect::<Vec<_>>(), played);
            }
        }
    }
}

#[test]
fn maps_are_taken_out_by_turns() {
    let mut c = cup(Rules { way: Way::ByTurns, maps: maps(7), best: Best::of(3), ..Rules::default() }, 2, 5);
    c.call(0, 1).unwrap();
    let mut dice = Dice(3);
    let all = choose_all(&mut c, 0, &mut dice);
    let acts: Vec<(Act, [bool; 2])> = all.iter().map(|o| (o.act, o.sides)).collect();
    let (a, b) = ([true, false], [false, true]);
    assert_eq!(acts, vec![(Act::Ban, a), (Act::Ban, b), (Act::Pick, a), (Act::Pick, b), (Act::Ban, a), (Act::Ban, b)]);
    let d = c.duel(0).unwrap();
    assert_eq!(d.picks.len(), 7, "chance had the last one");
    assert_eq!((d.picks[6].side, d.picks[6].act), (None, Act::Pick));
    let banned: Vec<_> = d.picks.iter().filter(|p| p.act == Act::Ban).map(|p| p.name.clone()).collect();
    assert!(!banned.contains(&c.deal(0).map.unwrap()));
    // the second one begins where the lot said so
    let mut c = c;
    (c.duels[0].picks, c.duels[0].called, c.duels[0].step) = (Vec::new(), 0, None);
    c.duels[0].turned = true;
    c.call(0, 1).unwrap();
    assert_eq!(c.open(0).unwrap().sides, b);
}

#[test]
fn all_duels_of_a_round_have_the_same_map_and_the_next_round_another_one() {
    let mut c = cup(Rules { maps: maps(5), best: Best::of(1), ..Rules::default() }, 16, 5);
    let mut before = None;
    while !c.is_over() {
        let ready = c.ready();
        ready.iter().for_each(|no| c.call(*no, 1).unwrap());
        let all: Vec<_> = ready.iter().map(|no| c.deal(*no).map.unwrap()).collect();
        if !ready.iter().any(|no| c.duel(*no).unwrap().part == Part::Third) {
            assert!(all.iter().all(|m| *m == all[0]), "{all:?}");
            assert_ne!(Some(&all[0]), before.as_ref());
            before = Some(all[0].clone());
        }
        ready.iter().for_each(|no| c.report(*no, won(0), 1).unwrap());
    }
}

#[test]
fn factions_and_places() {
    let step = Step::new;
    let rules = Rules {
        factions: ["Red", "Green", "Blue"].map(String::from).to_vec(),
        maps: maps(4),
        best: Best::of(3),
        before: vec![step(Turn::First, Act::Ban, What::Faction)],
        each: vec![step(Turn::Both, Act::Pick, What::Faction), step(Turn::Loser, Act::Pick, What::Place)],
        ..Rules::default()
    };
    let mut c = cup(rules, 2, 5);
    c.call(0, 1).unwrap();
    c.choose(0, 0, "Green", 1).unwrap();
    let o = c.open(0).unwrap();
    assert_eq!((o.sides, o.from.len()), ([true; 2], 2), "nobody has the Green any more");
    c.choose(0, 1, "Blue", 1).unwrap();
    // the other one does not know it yet, and whoever took it does
    let seen = |c: &Cup, who| c.hidden(who).duels[0].picks.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert!(!seen(&c, Some(0)).contains(&"Blue".to_string()) && !seen(&c, None).contains(&"Blue".to_string()));
    assert!(seen(&c, Some(1)).contains(&"Blue".to_string()));
    c.choose(0, 0, "Blue", 1).unwrap();
    assert!(seen(&c, Some(0)).iter().filter(|m| *m == "Blue").count() == 2);
    // before the first game the second one is asked
    assert_eq!(c.open(0).unwrap().sides, [false, true]);
    c.choose(0, 1, "2", 1).unwrap();
    assert_eq!(c.open(0), None);
    let d = c.deal(0);
    assert_eq!((d.places, d.banned), ([Some(1), Some(2)], vec!["Green".to_string()]));
    assert_eq!(d.factions, [Some("Blue".to_string()), Some("Blue".to_string())]);
    // then whoever has lost
    c.report(0, won(1), 1).unwrap();
    assert_eq!(c.deal(0).factions, [None, None], "of the game before");
    c.choose_for(0, 1);
    assert!(c.duel(0).unwrap().picks.iter().any(|p| p.late));
    assert_eq!(c.open(0).unwrap().sides, [true, false]);
}

#[test]
fn chance_is_the_same_everywhere_and_steps_that_lead_nowhere_are_refused() {
    let play = || {
        let mut c = cup(Rules { way: Way::ByTurns, maps: maps(9), best: Best::of(5), ..Rules::default() }, 2, 11);
        c.call(0, 1).unwrap();
        while c.open(0).is_some() {
            c.choose_for(0, 1);
        }
        c
    };
    assert_eq!(play(), play());
    let step = |act, what| Step::new(Turn::First, act, what);
    let some = |way, n, before: Vec<Step>, each: Vec<Step>| Rules { way, maps: maps(n), before, each, ..Rules::default() };
    let cannot = |r: Rules| r.problem(2) == Some(Problem::Choosing);
    assert!(cannot(some(Way::Own, 2, vec![step(Act::Ban, What::Map); 2], vec![])), "all maps are taken out");
    assert!(!cannot(some(Way::Own, 3, vec![step(Act::Ban, What::Map); 2], vec![])));
    assert!(cannot(some(Way::ByTurns, 0, vec![], vec![])), "by turns without maps");
    assert!(cannot(some(Way::Chance, 3, vec![step(Act::Pick, What::Faction)], vec![])), "factions without any");
    assert!(cannot(some(Way::Chance, 3, vec![step(Act::Pick, What::Place)], vec![])), "a place before the map is known");
    assert!(!cannot(some(Way::Chance, 0, vec![], vec![step(Act::Pick, What::Place)])));
}
