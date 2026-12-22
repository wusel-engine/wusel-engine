// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Priests: they go close to the place and cast a spell there. What the
//! spells do is in [`crate::spells`].

use super::common::*;
use super::me;
use super::tree::*;
use super::units::{self, state, state_mut};
use crate::arena::MovableId;
use crate::geo::{Pos, rings};
use crate::kinds::Action;
use crate::magic::Spell;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mage {
    /// The spell of a new order.
    pub(super) order: Option<Spell>,
    /// To be cast at [`units::Unit::goes_to`].
    pub spell: Option<Spell>,
}

impl Mage {
    pub(super) fn has_order(&self) -> bool {
        self.order.is_some() || self.spell.is_some()
    }
}

pub(super) fn tree() -> Node {
    guards(vec![
        units::frozen(),
        units::take_order(),
        cast_spell(),
        units::carry_out_order(),
        nothing_to_do(),
    ])
}

/// Orders a priest to cast a spell on a place.
pub(crate) fn send_to_cast(w: &mut World<'_>, id: MovableId, spell: Spell, at: Pos) {
    units::send(w, id, at);
    if let Some(unit) = units::unit(w, id) {
        unit.mage.order = Some(spell);
    }
}

fn is_too_far(w: &World, id: MovableId) -> bool {
    let unit = state(w, id);
    let needs_presence = unit.mage.spell.is_some_and(|s| s.needs_presence());
    needs_presence && unit.goes_to.is_some_and(|to| to.distance(me(w, id).pos) > w.s.numbers.mage_range)
}

fn can_pay(w: &World, id: MovableId) -> bool {
    let mana = &w.s.players[me(w, id).player as usize].mana;
    state(w, id).mage.spell.is_some_and(|s| mana.can_pay(s, &w.s.numbers))
}

/// The nearest place to the target where a priest can stand: moor, snow and
/// water are targets, too.
fn place_to_cast(w: &World, id: MovableId) -> Option<Pos> {
    let who = me(w, id).walker();
    let can_stand = |p: &Pos| !who.is_blocked(&*w.g, *p) && w.g.connected(who.pos, *p, false);
    rings(state(w, id).goes_to?, 0, w.s.numbers.mage_range).find(can_stand)
}

fn cast_spell() -> Guard {
    guard(
        |w, id| state(w, id).mage.spell.is_some(),
        seq(vec![
            anyway(seq(vec![
                test(|w, id| is_too_far(w, id)),
                go_to_while(place_to_cast, |w, id| is_too_far(w, id) && can_pay(w, id)),
            ])),
            anyway(seq(vec![test(cast), play_for(Action::Action1, |w, _| w.s.numbers.mage_time)])),
            act(|w, id| {
                state_mut(w, id).mage.spell = None;
                units::next_waypoint(w, id);
            }),
        ]),
    )
}

fn cast(w: &mut World, id: MovableId) -> bool {
    let unit = state(w, id);
    let (Some(spell), Some(at)) = (unit.mage.spell, unit.goes_to) else { return false };
    w.cast(id, spell, at)
}
