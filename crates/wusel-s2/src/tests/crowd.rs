// SPDX-License-Identifier: GPL-3.0-or-later

//! Far more players than the original games have. More than 64 of them, since sets of players
//! once were words with a bit for each.

use super::*;
use crate::first::Level;
use crate::settings::Objective;
use crate::statistics::STATISTICS_INTERVAL;

const ACROSS: u16 = 12;
const DOWN: u16 = 10;
const COUNT: usize = ACROSS as usize * DOWN as usize;
const FAR: u16 = 24;

fn home(player: usize) -> Pt {
    let player = player as u16;
    Pt::new(player % ACROSS * FAR + FAR / 2, player / ACROSS * FAR + FAR / 2)
}

/// Everybody has a headquarters of their own. The first and the last are a team.
fn crowd(setup: PlayerSetup, objective: Objective) -> State {
    let mut players = vec![setup; COUNT];
    for ally in [0, COUNT - 1] {
        players[ally].team = Some(200);
    }
    let land = Land::S2(S2Ground::flat(Size::new(ACROSS * FAR, DOWN * FAR), Surface::MEADOW));
    let settings = Settings { objective, locked_teams: true, ..Settings::default() };
    let mut state = State::new(land, &players, settings).unwrap();
    let places: Vec<_> = (0..COUNT).map(|p| Some(home(p))).collect();
    state.start(&places).unwrap();
    state
}

#[test]
fn a_hundred_and_twenty_players() {
    let mut state = crowd(PlayerSetup::human(Nation::Romans), Objective::TotalDomination);
    for _ in 0..=STATISTICS_INTERVAL {
        state.step();
    }
    assert_eq!(state.check(), Vec::<String>::new());
    let last = COUNT as u8 - 1;
    for player in 0..=last {
        assert_eq!(state.world.owner(home(player.into())), player + 1);
        assert!(state.sees(home(player.into()), player));
        assert_eq!(state.is_ally(0, player), player == 0 || player == last, "{player}");
        assert_eq!(state.can_attack(last, player), player != 0 && player != last, "{player}");
        assert!(state.players[usize::from(player)].statistics.current[crate::statistics::Stat::Country] > 0);
    }
    // everybody but the team falls, and both of the team have won
    assert!(!state.decided);
    for player in 1..last {
        state.destroy_at(home(player.into()));
    }
    for _ in 0..=STATISTICS_INTERVAL {
        state.step();
    }
    assert_eq!((state.decided, state.winners.iter().collect::<Vec<_>>()), (true, vec![0, usize::from(last)]));
    let saved = state.save().unwrap();
    let mut copy = State::load(&saved).unwrap();
    assert_eq!(copy.winners, state.winners);
    assert!(copy.save().unwrap() == saved);
    for _ in 0..50 {
        state.step();
        copy.step();
    }
    assert!(copy.save().unwrap() == state.save().unwrap());
}

/// Teams count together what they have, whoever is in them.
#[test]
fn many_teams_collect() {
    let mut state = crowd(PlayerSetup::human(Nation::Vikings), Objective::Economy { minutes: 0 });
    let teams = &state.contest.as_ref().unwrap().teams;
    assert_eq!(teams.len(), COUNT - 1);
    assert_eq!(teams[0].players.iter().collect::<Vec<_>>(), [0, COUNT - 1]);
    assert_eq!(teams[COUNT - 2].players.iter().collect::<Vec<_>>(), [COUNT - 2]);
    state.step();
    let amounts = state.contest_amounts();
    // (all have the same at the beginning)
    assert!(amounts[0].iter().zip(&amounts[1]).all(|(two, one)| *two == 2 * one));
}

/// With as much gold as everybody else, knights are as brave among many as among four. (Of this gold 14 of 22 pieces are
/// bars, the rest is still ore.)
#[test]
fn knights_among_many() {
    let party = PlayerSetup { first: Some(Level { supplies: 30, growth: 20 }), ..PlayerSetup::human(Nation::Romans) };
    let mut state = crowd(party, Objective::None);
    for player in 0..COUNT {
        let castle = state.players[player].hq.and_then(|at| state.building_at(at)).unwrap();
        state.add_to_stock(castle, &[(crate::data::Good::Coins, 10)], &[]);
    }
    let gold = |state: &State, player| state.morale(player);
    let usual = gold(&state, 0);
    assert!((170..=200).contains(&usual), "{usual}");
    assert!((0..COUNT as u8).all(|p| gold(&state, p) == usual));
}
