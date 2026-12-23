// SPDX-License-Identifier: GPL-3.0-or-later

//! A war without thoughts, for tests and for measuring the speed: everybody
//! gets soldiers, and all of them go to the nearest tower of an enemy, again
//! and again.

use crate::arena::MovableId;
use crate::command::Command;
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Arm, MovableKind};
use crate::movable::{machine, units};
use crate::player::Player;
use crate::state::{State, World};

/// How far from the start soldiers may be placed.
const FARTHEST: i32 = 60;

/// Puts soldiers of all kinds and levels around the start of a player, as many
/// as there is room for, and returns how many.
pub fn muster(w: &mut World<'_>, player: u8, count: usize) -> usize {
    let Some(start) = w.s.players.get(player as usize).filter(|p| p.playing).map(|p| p.start) else { return 0 };
    let kinds = (0..).map(|i| {
        let arm = [Arm::Swordsman, Arm::Pikeman, Arm::Bowman, Arm::Swordsman][i % 4];
        MovableKind::soldier(arm, (i / 4 % 3) as u8)
    });
    // some way through, so that they do not stand shoulder to shoulder
    let is_free = |w: &World<'_>, p: Pos| {
        (p.x + 2 * p.y) % 4 != 0
            && w.g.inside(p)
            && !w.g.is_blocked(p)
            && w.g.standing(p) == Standing::Nobody
            && w.g.connected(start.plus((0, 8)), p, false)
    };
    let places: Vec<Pos> = rings(start, 8, FARTHEST).filter(|&p| is_free(w, p)).take(count).collect();
    for (&p, kind) in places.iter().zip(kinds) {
        w.add_movable(kind, player, p);
    }
    places.len()
}

/// Somebody stands there from now on, for matches between armies alone.
pub fn enlist(state: &mut State, player: u8, kind: MovableKind, p: Pos) -> Option<MovableId> {
    state.with(|w| w.add_movable(kind, player, p))
}

/// Every player gets so many machines of the own kind, with all they need, close enough to the
/// nearest tower of an enemy to shoot at it.
pub fn besiege(state: &mut State, count: usize) {
    for player in 0..state.players.len() as u8 {
        let Player { start, people, .. } = state.players[player as usize];
        let nearest = state.read().and_then(|r| r.enemy_towers(player, start).first().map(|b| b.door()));
        let Some(to) = nearest else { continue };
        let movables = state.with(|w| {
            let is_free = |w: &World<'_>, p: Pos| w.g.inside(p) && !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody;
            let places: Vec<Pos> = rings(to, 16, 24).filter(|&p| (p.x + p.y) % 4 == 0 && is_free(w, p)).take(count).collect();
            let all: Vec<MovableId> = places.iter().map(|&p| w.add_movable(MovableKind::machine_of(people), player, p)).collect();
            all.iter().for_each(|&id| machine::fill(w, id));
            all
        });
        state.players[player as usize].mana.add(1000);
        let _ = state.apply(player, &Command::Move { movables: movables.unwrap_or_default(), to });
    }
}

/// Sends all free soldiers of every player to the nearest tower of an enemy.
pub fn march(state: &mut State) {
    let mut orders: Vec<(u8, Command)> = Vec::new();
    for player in 0..state.players.len() as u8 {
        let soldiers = state.movables.iter().filter(|m| m.player == player && m.kind.is_soldier() && units::obeys(m));
        let movables: Vec<MovableId> = soldiers.map(|m| m.id).collect();
        let start = state.players[player as usize].start;
        let nearest = state.read().and_then(|r| r.enemy_towers(player, start).first().map(|b| b.door()));
        if let (Some(to), false) = (nearest, movables.is_empty()) {
            orders.push((player, Command::Move { movables, to }));
        }
    }
    for (player, order) in orders {
        // whoever has lost gives no orders
        let _ = state.apply(player, &order);
    }
}
