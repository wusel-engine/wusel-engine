// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods and people for nothing: what a computer player may be allowed as a
//! cheat (`wusel_match::ai::Cheat`). The match gives them on every machine
//! alike. They appear beside the player's first building; what finds no room
//! is lost.

use crate::arena::{BuildingId, MovableId};
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{BuildingKind, Good, MovableKind, Passage};
use crate::state::{State, World};

/// What comes in turn: mostly what buildings are made of.
const GOODS: [Good; 12] = [
    Good::Plank,
    Good::Stone,
    Good::Plank,
    Good::Fish,
    Good::Stone,
    Good::Plank,
    Good::Iron,
    Good::Coal,
    Good::Bread,
    Good::Stone,
    Good::Plank,
    Good::Meat,
];
const SOLDIERS: [MovableKind; 4] = [MovableKind::Swordsman1, MovableKind::Swordsman1, MovableKind::Bowman1, MovableKind::Pikeman1];
/// As far as things are put.
const FAR: i32 = 24;

impl State {
    /// `player` counts from 0, as everywhere in these rules.
    pub fn gift_goods(&mut self, player: u8, amount: u16) {
        // different ones at different times, the same on every machine
        let turn = (self.now / 1000) as usize;
        self.with(|w| {
            let Some(at) = place(w, player) else { return };
            for n in 0..usize::from(amount) {
                w.drop_good_near(at, GOODS[(turn + n) % GOODS.len()]);
            }
        });
    }

    pub fn gift_soldiers(&mut self, player: u8, amount: u16) {
        let turn = (self.now / 1000) as usize;
        self.with(|w| people(w, player, (0..usize::from(amount)).map(|n| SOLDIERS[(turn + n) % SOLDIERS.len()])));
    }

    /// For tests: so many of a kind around a place.
    pub fn spawn_for_test(&mut self, player: u8, kind: MovableKind, amount: usize, at: Pos) -> Vec<MovableId> {
        self.with(|w| appear(w, player, std::iter::repeat_n(kind, amount), at)).unwrap_or_default()
    }

    /// For tests: a finished house on the first place in the player's land.
    pub fn build_for_test(&mut self, player: u8, kind: BuildingKind) -> Option<BuildingId> {
        self.with(|w| {
            let (width, height) = w.g.size();
            let all = (0..height).flat_map(|y| (0..width).map(move |x| crate::geo::at(x, y)));
            let r = w.read();
            let place = all.into_iter().find(|&p| r.can_build(player, kind, p))?;
            w.add_building(player, kind, place, true)
        })?
    }

    pub fn gift_settlers(&mut self, player: u8, amount: u16) {
        self.with(|w| people(w, player, (0..amount).map(|_| MovableKind::Bearer)));
    }
}

/// The door of the first building; `None`: the player has nothing left.
fn place(w: &World<'_>, player: u8) -> Option<Pos> {
    w.s.players.get(usize::from(player)).filter(|p| p.playing && !p.lost)?;
    w.s.buildings.iter().find(|b| b.player == player).map(|b| b.door())
}

fn people(w: &mut World<'_>, player: u8, kinds: impl Iterator<Item = MovableKind>) {
    if let Some(at) = place(w, player) {
        let people = w.s.players[usize::from(player)].people;
        appear(w, player, kinds.map(|kind| people.own(kind)), at);
    }
}

/// As many as there is room for.
pub(crate) fn appear(w: &mut World<'_>, player: u8, kinds: impl Iterator<Item = MovableKind>, at: Pos) -> Vec<MovableId> {
    let mut all = Vec::new();
    for kind in kinds {
        let free = |p: &Pos| w.g.inside(*p) && w.g.passage(*p) == Passage::Land && !w.g.is_blocked(*p) && w.g.standing(*p) == Standing::Nobody;
        let Some(p) = rings(at, 0, FAR).find(free) else { break };
        all.push(w.add_movable(kind, player, p));
    }
    all
}
