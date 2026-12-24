// SPDX-License-Identifier: GPL-3.0-or-later

//! The peace that players agree on before a match ([`Options::peace`]).

use super::troops::bombardment;
use super::war::{War, plus, world};
use super::*;
use crate::territory::Reason;

const MINUTE: u32 = 1200;

/// Two watchtowers with four soldiers each, the second one is the enemy's.
fn two_towers() -> (War, ObjId) {
    let mut war = world(20, 12, 2);
    let towers = [0, 1].map(|player| {
        let p = plus(&war.state, war.hq[usize::from(player)], 0, 6);
        let tower = war.build(player, BuildingType::Watchtower, p);
        war.station(tower, 4, 0);
        tower
    });
    (war, towers[1])
}

fn see(war: &mut War, goal: ObjId) {
    let at = war.state.pos(goal);
    war.state.make_visible_around(at, 1, 0);
}

#[test]
fn nobody_attacks_before_the_minute() {
    let (mut war, goal) = two_towers();
    assert!(war.state.is_attackable(goal, 0), "without peace they fight at once");
    war.state.settings.options.peace = 1;
    assert_eq!(war.state.now(), 0);
    let at = war.state.pos(goal);
    assert_eq!(war.can_send(0, at), 0);
    assert!(war.attack(0, goal, 1, false).is_err());
    run(&mut war.state, MINUTE / 2);
    // saved in the middle of the peace
    let mut other = State::load(&war.state.save().unwrap()).unwrap();
    run(&mut war.state, MINUTE / 2 - 1);
    see(&mut war, goal);
    assert!(war.state.is_peace() && !war.state.is_attackable(goal, 0));
    assert!(war.attack(0, goal, 1, false).is_err());
    run(&mut war.state, 1);
    see(&mut war, goal);
    assert!(!war.state.is_peace() && war.state.is_attackable(goal, 0));
    war.attack(0, goal, 1, false).unwrap();
    run(&mut other, MINUTE / 2);
    assert!(!other.is_peace() && other.now() == war.state.now());
}

#[test]
fn catapults_wait_for_the_end() {
    let (mut war, _, goal) = bombardment(3, false);
    war.state.settings.options.peace = 4;
    let end = 4 * MINUTE;
    while war.state.now() < end {
        see(&mut war, goal);
        run(&mut war.state, 1);
        assert_eq!(war.state.stones().count(), 0, "frame {}", war.state.now());
    }
    for _ in 0..12_000 {
        see(&mut war, goal);
        run(&mut war.state, 1);
        if war.state.stones().count() > 0 {
            return;
        }
    }
    panic!("it never shoots");
}

/// A new fortress next to the enemy takes land from them, but not in peace. Free land it gets.
#[test]
fn land_stays_whose_it_is() {
    for peace in [0, 10] {
        let mut state = meadow(40, 40, 2);
        state.settings.options.peace = peace;
        empty_headquarters(&mut state, 0, Pt::new(10, 20));
        empty_headquarters(&mut state, 1, Pt::new(23, 20));
        let owned = |state: &State, by: u8| state.world.size().points().filter(|&p| state.world.owner(p) == by).count();
        let before = [1, 2].map(|by| owned(&state, by));
        let tower = put(&mut state, 1, BuildingType::Fortress, Pt::new(18, 20));
        state.military_mut(tower).never_occupied = false;
        state.recalc_territory(tower, Reason::Built);
        assert_eq!(owned(&state, 1) < before[0], peace == 0);
        assert!(owned(&state, 2) > before[1]);
    }
}
