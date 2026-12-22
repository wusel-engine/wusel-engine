// SPDX-License-Identifier: GPL-3.0-or-later

//! Who wins and who loses.

use super::*;
use crate::goals::{Goal, Goals, MINUTE};

/// Three players in two teams, with a tower each: 0 against 1 and 2.
fn three(goals: Option<Goals>) -> (State, [BuildingId; 3]) {
    let land = S3Ground::new(SIZE, SIZE, 1, |_| Tile::default());
    let players = [0, 1, 1].map(|team| Player::new(People::Roman, team)).to_vec();
    let mut s = State::new(land, players, Options::default(), 7);
    s.goals = goals;
    let towers = s.with(|w| [(0, at(30, 30)), (1, at(120, 30)), (2, at(75, 120))].map(|(p, at)| settle(w, p, at)));
    run(&mut s, 6);
    assert!(s.players.iter().all(|p| !p.lost && !p.won));
    (s, towers.unwrap())
}

fn fall(s: &mut State, building: BuildingId) {
    s.with(|w| w.destroy_building(building, None));
    run(s, 6);
}

fn ends(s: &State) -> Vec<(bool, bool)> {
    s.players.iter().map(|p| (p.won, p.lost)).collect()
}

const WON: (bool, bool) = (true, false);
const LOST: (bool, bool) = (false, true);
const PLAYS: (bool, bool) = (false, false);

#[test]
fn the_last_team_wins() {
    let (mut s, towers) = three(None);
    fall(&mut s, towers[1]);
    assert_eq!(ends(&s), [PLAYS, LOST, PLAYS]);
    let build = Command::Build { kind: BuildingKind::Tower, at: at(75, 105) };
    assert_eq!(s.apply(1, &build), Err(crate::command::CommandError::NoPlayer));
    s.with(|w| assert!(!w.is_over() && w.view(0, at(150, 150)) == View::Unknown));
    fall(&mut s, towers[2]);
    assert_eq!(ends(&s), [WON, LOST, LOST]);
    s.with(|w| {
        assert!(w.is_over() && w.goals().is_empty());
        assert_eq!((w.view(0, at(150, 150)), w.view(1, at(150, 150))), (View::Visible, View::Unknown));
    });
    let notices = s.take_notices();
    let count = |f: &dyn Fn(&Notice) -> bool| notices.iter().filter(|n| f(n)).count();
    assert_eq!(count(&|n| matches!(n, Notice::PlayerWon { player: 0 })), 1);
    assert_eq!(count(&|n| matches!(n, Notice::PlayerLost { .. })), 2);
    // the winner may go on and even tear down the own tower
    fall(&mut s, towers[0]);
    assert_eq!(ends(&s), [WON, LOST, LOST]);
}

#[test]
fn a_team_wins_together() {
    let (mut s, towers) = three(None);
    fall(&mut s, towers[0]);
    assert_eq!(ends(&s), [LOST, WON, WON]);
    let notices = s.take_notices();
    let teams: Vec<_> = notices.iter().filter(|n| matches!(n, Notice::TeamWon { .. })).collect();
    assert_eq!(teams, [&Notice::TeamWon { team: 1 }]);
}

#[test]
fn nobody_wins_alone() {
    let mut s = village();
    s.options.players_lose = true;
    s.players[1].playing = false;
    run(&mut s, 20);
    assert_eq!(ends(&s), [PLAYS, PLAYS]);
}

#[test]
fn people_without_a_tower_may_build_one() {
    let land = S3Ground::new(SIZE, SIZE, 1, |_| Tile::default());
    let players = [0, 1].map(|team| Player::new(People::Roman, team)).to_vec();
    let mut s = State::new(land, players, Options::default(), 7);
    s.goals = Some(Goals::default());
    let settlers = s.with(|w| {
        settle(w, 1, at(120, 120));
        people(w, 0, MovableKind::Pioneer, 2, at(30, 30))
    });
    run(&mut s, 20);
    assert_eq!(ends(&s), [PLAYS, PLAYS]);
    for id in settlers.unwrap() {
        s.with(|w| w.kill(id));
    }
    run(&mut s, 6);
    assert_eq!(ends(&s), [LOST, WON]);
}

#[test]
fn a_mission_without_goals_means_all_enemies() {
    let (mut s, towers) = three(Some(Goals::default()));
    fall(&mut s, towers[1]);
    assert_eq!(ends(&s), [PLAYS, LOST, PLAYS]);
    let goals = s.with(|w| w.goals()).unwrap();
    assert_eq!(goals, [Goal::Defeat { player: 1, done: true }, Goal::Defeat { player: 2, done: false }]);
    fall(&mut s, towers[2]);
    assert_eq!(ends(&s), [WON, LOST, LOST]);
}

#[test]
fn all_goals_must_be_reached() {
    let goals = Goals {
        player: 0,
        defeat: vec![1],
        destroy: vec![(2, BuildingKind::Sawmill)],
        conquer: vec![at(75, 30)],
        survive: vec![(0, MINUTE)],
        store: vec![(Good::Gold, 20)],
    };
    let (mut s, towers) = three(Some(goals));
    let mill = s.with(|w| w.add_building(2, BuildingKind::Sawmill, at(75, 135), true).unwrap()).unwrap();
    let done = |s: &mut State| -> Vec<bool> { s.with(|w| w.goals().iter().map(Goal::is_done).collect()).unwrap() };
    assert_eq!(done(&mut s), [false; 5]);
    fall(&mut s, towers[1]);
    fall(&mut s, mill);
    assert_eq!(done(&mut s), [true, true, false, false, false]);
    s.with(|w| {
        w.claim(at(75, 30), 0);
        for i in 0..3 {
            goods(w, at(30 + 2 * i, 40), Good::Gold, 7);
        }
    });
    run(&mut s, 10);
    assert_eq!(done(&mut s), [true, true, true, false, true]);
    assert_eq!(ends(&s), [PLAYS, LOST, PLAYS]);
    let mut loaded = State::load(&s.save()).unwrap();
    for s in [&mut s, &mut loaded] {
        run(s, 60);
        assert_eq!(ends(s), [WON, LOST, LOST]);
    }
    assert_eq!(s.hash(), loaded.hash());
}

#[test]
fn a_mission_fails() {
    // the ally falls too early
    let goals = Goals { survive: vec![(1, MINUTE)], ..Default::default() };
    let (mut s, towers) = three(Some(goals.clone()));
    s.players[1].team = 0;
    fall(&mut s, towers[1]);
    assert_eq!(ends(&s), [LOST, LOST, WON]);
    // or after the time, when it does not matter any more
    let (mut s, towers) = three(Some(goals));
    s.players[1].team = 0;
    run(&mut s, 60);
    assert_eq!(ends(&s), [WON, WON, LOST]);
    fall(&mut s, towers[1]);
    assert_eq!(ends(&s), [WON, WON, LOST]);
    // or the player
    let (mut s, towers) = three(Some(Goals { store: vec![(Good::Gold, 1)], ..Default::default() }));
    fall(&mut s, towers[0]);
    assert_eq!(ends(&s), [LOST, WON, WON]);
}
