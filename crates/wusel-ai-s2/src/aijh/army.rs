// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
// `strongest_target`: by JelteVrijhoef, https://github.com/JelteVrijhoef/s25client, commit
// 812047ba28c3
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers: whom to attack, where they are promoted, and which buildings give them away.

use super::Mind;
use wusel_ai::s2::View;
use wusel_s2::ObjId;
use wusel_s2::buildings::military::Border;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, RANKS};
use wusel_s2::geometry::Pt;

use BuildingType as B;

/// So near an enemy building has to be to one of its own. Soldiers go farther, but fewer.
const REACH: u32 = 20;
/// It looks at about so many of its own buildings each time.
const LOOKS: usize = 40;

/// An enemy building that can be attacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub building: ObjId,
    pub at: Pt,
}

/// An attack: where, and how many soldiers.
pub type Attack = (Pt, u32);

impl Mind {
    /// Looks around its buildings at the border for something to attack.
    pub(crate) fn try_to_attack(&mut self, v: View) {
        let own = &v.own().military;
        let some = own.iter().copied().filter(|_| self.chance.is(LOOKS, own.len())).collect();
        let (mut targets, empty) = self.targets_around(v, some);
        self.chance.shuffle(&mut targets[empty..]);
        let attack = (self.style.target)(self, v, &targets);
        if let Some((at, soldiers)) = attack.filter(|a| a.1 >= self.steer.least_attackers) {
            self.order(Command::Attack { at, soldiers, strong: true });
        }
    }

    /// What it could attack from these buildings of its own. First those with nobody inside,
    /// and how many these are.
    fn targets_around(&mut self, v: View, own: Vec<ObjId>) -> (Vec<Target>, usize) {
        let mut targets: Vec<Target> = Vec::new();
        let mut empty = 0;
        for id in own.into_iter().filter(|&id| v.is_front(id)) {
            self.budget.spend(200);
            for building in v.enemies_near(v.state().pos(id), REACH) {
                if targets.iter().any(|t| t.building == building) || !v.is_attackable(building) {
                    continue;
                }
                let target = Target { building, at: v.state().pos(building) };
                if v.is_empty_warehouse(building) {
                    targets.insert(0, target);
                    empty += 1;
                } else {
                    targets.push(target);
                }
            }
        }
        (targets, empty)
    }

    /// All that it could attack by land now.
    pub fn targets(&mut self, v: View) -> Vec<Target> {
        self.targets_around(v, v.own().military.clone()).0
    }

    /// Attacks with a share of those who can go, in percent. Answers how many.
    pub fn attack(&mut self, v: View, target: Target, share: u32) -> u32 {
        let all = self.attackers(v, target).0;
        let soldiers = (all * share.min(100)).div_ceil(100);
        if soldiers > 0 {
            self.order(Command::Attack { at: target.at, soldiers, strong: true });
        }
        soldiers
    }

    /// The soldiers it could send against a building, and their strength. Buildings that are
    /// attacked themselves send nobody.
    pub fn attackers(&mut self, v: View, target: Target) -> (u32, u32) {
        let state = v.state();
        let (mut soldiers, mut strength) = (0, 0);
        for id in state.world.military_near(target.at, 3) {
            let own = state.node(id).player == self.me && state.building(id).typ.is_military();
            if own && !state.is_under_attack(id) {
                let force = state.attack_force(&mut self.finder, id, target.at);
                self.budget.spend(300);
                soldiers += force.soldiers;
                strength += force.strength;
            }
        }
        (soldiers, strength)
    }

    /// Everything about promotions. Soldiers get their coins in one building far from the
    /// border. The other inland buildings send their soldiers away until one is left, and
    /// then need no road any more.
    pub(crate) fn look_after_promotions(&mut self, v: View) {
        let state = v.state();
        let upgrade = self.find_upgrade(v);
        let max_rank = usize::from(state.settings.options.max_rank).min(RANKS - 1);
        let all = &v.own().military;
        for (i, &id) in all.iter().enumerate() {
            let military = state.military(id);
            let (at, flag) = (state.pos(id), v.flag_place(id));
            if military.border != Border::Far && upgrade != Some(at) {
                self.limit_troops(v, id, |_| state.max_troops(id));
            }
            if upgrade.is_none() {
                if !military.coins_allowed && v.is_front(id) {
                    self.order(Command::CoinsAllowed { at, on: true });
                }
                continue;
            }
            if upgrade == Some(at) {
                if !military.coins_allowed {
                    self.order(Command::CoinsAllowed { at, on: true });
                }
                // One of each rank that can still rise, everybody else a private.
                self.limit_troops(v, id, |rank| match rank {
                    0 => state.max_troops(id),
                    _ => u32::from(rank < max_rank),
                });
                continue;
            }
            if military.coins_allowed {
                self.order(Command::CoinsAllowed { at, on: false });
            }
            if military.border != Border::Far {
                if !state.is_connected(id) {
                    self.want_connection(flag);
                }
            } else if i + self.joined_inland(v) < all.len() {
                // Everybody but one private goes.
                self.limit_troops(v, id, |rank| u32::from(rank == 0));
                if military.troops.len() <= 1
                    && !military.never_occupied
                    && state.is_connected(id)
                    && let Some(flag) = v.own_flag(flag)
                {
                    self.give_up_road(v, flag);
                }
            }
        }
    }

    /// At most so many soldiers of each rank in a building.
    fn limit_troops(&mut self, v: View, id: ObjId, count: impl Fn(usize) -> u32) {
        let (at, limits) = (v.state().pos(id), v.state().military(id).limits);
        for (rank, now) in limits.into_iter().enumerate() {
            if now != count(rank) {
                self.order(Command::TroopLimit { at, rank: rank as u8, count: count(rank) });
            }
        }
    }

    /// A new building: does it get coins?
    pub(crate) fn allow_coins(&mut self, v: View, id: ObjId) {
        let state = v.state();
        let largest = super::build::military_kinds(v).next_back();
        let typ = state.building(id).typ;
        let small = matches!(typ, B::Barracks | B::Guardhouse) && Some(typ) != largest;
        let on = state.military(id).coins_allowed;
        let wanted = if v.is_front(id) { true } else { on && !small };
        if on != wanted {
            self.order(Command::CoinsAllowed { at: state.pos(id), on: wanted });
        }
    }

    /// An inland building whose land would stay its own without it goes.
    pub(crate) fn tear_down_useless(&mut self, v: View, id: ObjId) {
        let state = v.state();
        let at = state.pos(id);
        self.budget.spend(500);
        if state.is_useless(id) && state.may_be_demolished(id) && self.find_upgrade(v) != Some(at) && !self.is_going(at) {
            self.tear_down(v, at);
        }
    }
}

/// The usual [`Style::target`](super::Style::target): the first one that it can attack at
/// all. The highest level goes only where it is stronger.
pub fn first_target(mind: &mut Mind, v: View, targets: &[Target]) -> Option<Attack> {
    targets.iter().find_map(|&target| {
        let (soldiers, strength) = mind.attackers(v, target);
        let is_military = v.state().building(target.building).typ.is_military();
        let too_strong = || strength <= v.strength_of(target.building);
        (soldiers > 0 && !(mind.pace.careful && is_military && too_strong())).then_some((target.at, soldiers))
    })
}

/// Another [`Style::target`](super::Style::target): looks at all of them and attacks where it
/// is stronger than the enemy by the most, and by a margin that depends on the level.
pub fn strongest_target(mind: &mut Mind, v: View, targets: &[Target]) -> Option<Attack> {
    let mut best: Option<(i64, Attack)> = None;
    for &target in targets {
        let (soldiers, strength) = mind.attackers(v, target);
        let is_military = v.state().building(target.building).typ.is_military();
        let theirs = if is_military { v.strength_of(target.building) } else { 0 };
        if soldiers == 0 || (is_military && theirs == 0 && mind.pace.careful) {
            continue;
        }
        if u64::from(strength) * 100 < u64::from(theirs) * u64::from(mind.pace.margin) {
            continue;
        }
        let more = i64::from(strength) - i64::from(theirs);
        if best.is_none_or(|(most, _)| more > most) {
            best = Some((more, (target.at, soldiers)));
        }
    }
    best.map(|(_, attack)| attack)
}
