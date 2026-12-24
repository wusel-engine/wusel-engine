// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers full of soldiers, and attacks on groups of enemies: at home on whoever comes, abroad
//! on those who are weak enough (`AiPlayer.Military`).

use super::Mind;
use super::characters::Habit;
use super::field::{Field, Group, center_of, is_infantry, without};
use super::formation::Formation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::Building;
use wusel_s3::command::Command;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::kinds::{BuildingKind, SoldierClass};
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

/// Enemies so close to an own tower are a threat.
pub(super) const THREAT: i32 = 70;
/// At home it is enough to be nearly as strong as they are, for those in the tower help.
const DEFENCE: u32 = 75;
/// If there are more, so many come along, against those who are on the own land and others: the
/// stronger ones are, the fewer of them die.
const EVERYBODY: i64 = 400;
const PLENTY: i64 = 200;
/// An enemy whom nobody could beat is left alone for so long.
const LEFT_ALONE: u32 = 30_000;
/// The same enemies, when none of those known before is seen any more.
const SAME: i32 = 8;
/// No raid on those who stand below so many bowmen, in percent of their own strength.
const FIRE: i64 = 50;
/// With an enemy tower so close a garrison is full, and stays so up to the second distance.
const FRONT: (i32, i32) = (45, 55);
/// With fewer on foot outside of the towers those are not filled where no enemy is close.
const FEW_SOLDIERS: usize = 10;
const MANY_SOLDIERS: usize = 30;
/// From so far away others come along to a fight.
const HELPERS: i32 = 100;
/// How often a tower is told the same.
const AGAIN: u32 = 10_000;
/// A soldier so close is at the place already.
const CLOSE: i32 = 5;

/// Some soldiers on their way to a group of enemies.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Strike {
    pub members: Vec<MovableId>,
    pub targets: Vec<MovableId>,
    pub at: Pos,
    pub formation: Option<Formation>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Strikes {
    pub(super) list: Vec<Strike>,
    /// Places of enemies who are left alone, and until when.
    spared: Vec<(Pos, u32)>,
    /// Towers with few soldiers because no enemy is close, and when they were told so.
    small: BTreeMap<BuildingId, u32>,
}

/// Own soldiers by their numbers, as far as they still take orders.
pub(super) fn those<'a>(free: &[&'a Movable], ids: &[MovableId]) -> Vec<&'a Movable> {
    free.iter().copied().filter(|m| ids.contains(&m.id)).collect()
}

pub(super) fn ids(members: &[&Movable]) -> Vec<MovableId> {
    members.iter().map(|m| m.id).collect()
}

impl Mind {
    /// A ratio as this level sees it.
    pub(super) fn careful(&self, ratio: u32) -> u32 {
        ratio * self.level().caution / 100
    }

    /// Soldiers go into the towers. Those far from any enemy need no more than one while there are
    /// few soldiers, or nobody could go into the next tower. In the original they are always full.
    pub(super) fn staff(&mut self, f: &Field, free: &mut Vec<&Movable>, commands: &mut Vec<Command>) {
        let (r, now) = (f.s.v.reader(), f.s.v.now());
        let infantry = free.iter().filter(|m| is_infantry(m)).count();
        let mut has_few = infantry < FEW_SOLDIERS;
        let mut saves = (self.has(Habit::FrontGarrison) || self.needs_soldiers) && !super::tried(8);
        if super::tried(512) {
            saves = self.has(Habit::FrontGarrison) || has_few;
            has_few = self.has(Habit::FrontGarrison) || infantry < MANY_SOLDIERS;
        }
        self.strikes.small.retain(|id, _| f.towers.iter().any(|b| b.id == *id));
        for b in &f.towers {
            let count = |class| {
                let g = r.garrison(b.id, class);
                (g.inside + g.coming + g.wanted, g.places)
            };
            let [(infantry, places), (bowmen, more)] = [SoldierClass::Infantry, SoldierClass::Bowman].map(count);
            let (wanted, places) = (infantry + bowmen, places + more);
            let told = self.strikes.small.get(&b.id).copied();
            let reach = if told.is_none() { FRONT.1 } else { FRONT.0 };
            let is_near = |p: Pos| p.distance(b.pos) <= reach;
            let is_front = f.forts.iter().any(|fort| is_near(fort.b.pos))
                || f.groups.iter().any(|g| g.is_armed() && is_near(g.center));
            if saves && !is_front {
                if wanted > 1 && b.is_occupied() && told.is_none_or(|at| now >= at + AGAIN) {
                    commands.push(Command::EmptyTower { building: b.id });
                    self.strikes.small.insert(b.id, now);
                } else if told.is_none() {
                    self.strikes.small.insert(b.id, now);
                }
            } else if is_front || !has_few {
                self.strikes.small.remove(&b.id);
                if wanted < places {
                    commands.push(Command::FillTower { building: b.id });
                }
            }
            if !b.is_occupied() {
                self.send_far(f, b, free);
            }
        }
    }

    /// A tower calls only those who are not too far away.
    fn send_far(&mut self, f: &Field, b: &Building, free: &mut Vec<&Movable>) {
        let door = b.door();
        let can_go = |m: &&&Movable| is_infantry(m) && f.can_go(m.pos, door);
        let nearest = free.iter().filter(can_go).min_by_key(|m| (m.pos.distance(door), m.id)).copied();
        if let Some(m) = nearest.filter(|m| m.pos.distance(door) > f.s.v.numbers().call_radius) {
            self.post.send(f, m, door, Mode::Walk, CLOSE);
            without(free, &[m]);
        }
    }

    fn is_spared(&self, p: Pos) -> bool {
        self.strikes.spared.iter().any(|s| s.0.distance(p) <= SAME)
    }

    /// Goes on with the fights there are. Those who take part are no longer free.
    pub(super) fn follow_strikes(&mut self, f: &Field, free: &mut Vec<&Movable>) {
        let now = f.s.v.now();
        self.strikes.spared.retain(|s| s.1 > now);
        let mut strikes = std::mem::take(&mut self.strikes.list);
        let beatable = if strikes.is_empty() { Vec::new() } else { self.beatable(f) };
        strikes.retain_mut(|strike| self.follow(f, strike, free, &beatable));
        self.strikes.list = strikes;
    }

    /// False when it is over.
    fn follow(&mut self, f: &Field, strike: &mut Strike, free: &mut Vec<&Movable>, beatable: &[u8]) -> bool {
        let mut members = those(free, &strike.members);
        let is_target = |g: &&Group| g.members.iter().any(|m| strike.targets.contains(&m.id));
        let group = f.groups.iter().filter(is_target).min_by_key(|g| (g.center.distance(strike.at), g.center));
        let group = group.or_else(|| f.groups.iter().find(|g| g.is_armed() && g.center.distance(strike.at) <= SAME));
        // they have won, or nobody is left
        let Some(group) = group.filter(|_| !members.is_empty()) else { return false };
        let range = self.character.strikes.range;
        let is_too_strong = group.is_armed()
            && !group.invades
            && (!are_all_in(group, beatable)
                || super::tried(8192) && !f.s.v.sees_all() && is_at_home(f, group));
        if is_too_strong || f.to_tower(group.center) > range + range / 2 {
            // whoever fights goes on with it
            let refuge = f.refuge(center_of(&members), group.center);
            self.post.send_all(f, &members, refuge, Mode::Attack, CLOSE);
            without(free, &members);
            return false;
        }
        strike.at = group.center;
        strike.targets = ids(&group.members);
        if group.is_armed() {
            let center = center_of(&members);
            let need = f.opposition(center, group.center, None) * i64::from(self.character.strikes.retreat) / 100;
            let mut strength = f.sum(&members, group.center);
            if strength < need {
                let mut helpers: Vec<&Movable> = free.iter().copied().filter(|m| !strike.members.contains(&m.id)).collect();
                helpers.retain(|m| m.pos.distance(group.center) <= range && f.can_go(m.pos, group.center));
                helpers.sort_unstable_by_key(|m| (m.pos.distance(group.center), m.id));
                for m in helpers {
                    if strength >= need {
                        break;
                    }
                    strength += f.strength(m, group.center);
                    members.push(m);
                }
            }
            if strength < need && !(super::tried(4) && group.invades) && !self.can_turn(f, group, strength, need) {
                // nobody runs away from those who are at home already
                if !group.invades || group.members.iter().all(|m| !f.is_home(m.pos)) {
                    let refuge = f.refuge(center, group.center);
                    let mode = if super::tried(1) { Mode::Attack } else { Mode::Walk };
                    self.post.send_all(f, &members, refuge, mode, CLOSE);
                    without(free, &members);
                }
                self.strikes.spared.push((group.center, f.s.v.now() + LEFT_ALONE));
                return false;
            }
        }
        strike.members = ids(&members);
        without(free, &members);
        self.lead(f, strike, group, &members);
        true
    }

    /// Everybody goes for them, unless they know a better way.
    pub(super) fn lead(&mut self, f: &Field, strike: &mut Strike, group: &Group, members: &[&Movable]) {
        let is_led = match &mut strike.formation {
            Some(formation) => formation.follow(f, &mut self.post, group, members),
            None => false,
        };
        if !is_led && super::tried(2) && group.is_armed() {
            // whoever comes alone dies alone
            let (near, far): (Vec<&Movable>, Vec<&Movable>) =
                members.iter().copied().partition(|m| m.pos.distance(group.center) <= 20);
            let is_ready = f.sum(&near, group.center) >= group.strength || far.is_empty();
            let place = f.refuge(center_of(members), group.center);
            if !is_ready && far.iter().any(|m| m.pos.distance(place) > 8) {
                self.post.send_all(f, members, place, Mode::Attack, 8);
                return;
            }
        }
        if !is_led {
            self.post.send_all(f, members, group.center, Mode::Attack, CLOSE);
        }
    }

    fn strike<'a>(&mut self, f: &Field<'a>, group: &Group, ratio: u32, free: &mut Vec<&'a Movable>) -> bool {
        // against somebody without a weapon one is enough
        let is_near = |m: &&&Movable| m.pos.distance(group.center) <= 2 * self.character.strikes.range;
        let near: Vec<&Movable> = free.iter().filter(is_near).copied().collect();
        let ratio = if group.is_armed() { ratio } else { 100 };
        let chosen = f.muster(&near, group.center, ratio, 1, |from| f.opposition(from, group.center, None));
        let Some(mut chosen) = chosen else { return false };
        if group.is_armed() {
            let plenty = if group.invades { EVERYBODY } else { PLENTY };
            let need = f.opposition(center_of(&chosen), group.center, None) * plenty / 100;
            let mut others = near;
            without(&mut others, &chosen);
            others.retain(|m| m.pos.distance(group.center) <= HELPERS && f.can_go(m.pos, group.center));
            others.sort_unstable_by_key(|m| (m.pos.distance(group.center), m.id));
            let mut strength = f.sum(&chosen, group.center);
            for m in others {
                if strength >= need {
                    break;
                }
                strength += f.strength(m, group.center);
                chosen.push(m);
            }
        }
        let mut strike = Strike {
            members: ids(&chosen),
            targets: ids(&group.members),
            at: group.center,
            formation: (self.has(Habit::Formation) && !(super::tried(128) && group.invades)).then(|| Formation::new(f, group, &chosen)).flatten(),
        };
        without(free, &chosen);
        self.lead(f, &mut strike, group, &chosen);
        self.strikes.list.push(strike);
        true
    }

    /// Nobody goes for them yet.
    fn is_open(&self, group: &Group) -> bool {
        !self.strikes.list.iter().any(|s| s.at.distance(group.center) <= SAME)
    }

    /// Against everybody on the own land, the strongest first.
    pub(super) fn defend<'a>(&mut self, f: &Field<'a>, free: &mut Vec<&'a Movable>) {
        let mut groups: Vec<&Group> = f.groups.iter().filter(|g| g.invades && self.is_open(g)).collect();
        groups.sort_by_key(|g| (std::cmp::Reverse(g.strength), g.center));
        let ratio = if super::tried(4) { 1 } else { DEFENCE.min(self.careful(self.character.strikes.ratio)) };
        for group in groups {
            self.strike(f, group, ratio, free);
        }
    }

    /// Armed enemies close to the own towers whom nobody fights, the nearest first.
    fn threats<'f, 'a>(&self, f: &'f Field<'a>) -> Vec<&'f Group<'a>> {
        let is_threat = |g: &&Group| g.is_armed() && f.to_tower(g.center) <= THREAT && self.is_open(g);
        let mut threats: Vec<&Group> = f.groups.iter().filter(is_threat).collect();
        threats.sort_by_key(|g| (f.to_tower(g.center), g.center));
        threats
    }

    /// Keeps soldiers at home against those who may come, without those at `except`.
    pub(super) fn reserve(&self, f: &Field, free: &mut Vec<&Movable>, except: Option<Pos>) {
        let ratio = i64::from(self.careful(self.character.strikes.ratio));
        for threat in self.threats(f).into_iter().filter(|g| Some(g.center) != except) {
            let need = threat.strength * ratio / 100;
            free.sort_unstable_by_key(|m| (m.pos.distance(threat.center), m.id));
            let mut strength = 0;
            let is_enough = |m: &&Movable| {
                strength += f.strength(m, m.pos);
                strength >= need
            };
            let count = free.iter().position(is_enough).map_or(free.len(), |i| i + 1);
            free.drain(..count);
        }
    }

    /// Against one group outside of the own land, the weakest first.
    pub(super) fn raid<'a>(&mut self, f: &Field<'a>, free: &mut Vec<&'a Movable>) {
        if super::tried(16) {
            return;
        }
        /// More are not looked at in one turn.
        const MOST: usize = 6;
        let mut strikes = self.character.strikes;
        // while nobody comes for those who die they stay closer to home
        if f.s.census.finished[BuildingKind::Barrack] == 0 {
            strikes.range /= 2;
        }
        let is_target = |g: &&Group| {
            !g.invades
                && f.to_tower(g.center) <= strikes.range
                && self.is_open(g)
                && !self.is_spared(g.center)
                && !(strikes.depth > 0 && is_deep_at_home(f, g, strikes.depth))
                && f.fire(g.center) * 100 <= g.strength * FIRE
        };
        let mut targets: Vec<&Group> = f.groups.iter().filter(is_target).collect();
        if targets.iter().any(|g| g.is_armed()) {
            let beatable = self.beatable(f);
            targets.retain(|g| !g.is_armed() || are_all_in(g, &beatable));
        }
        // Whoever does not see everything meets there many more than those at the border, and arrows.
        // That is a matter for a whole army.
        if super::tried(8192) && !f.s.v.sees_all() {
            targets.retain(|g| !g.is_armed() || !is_at_home(f, g));
        }
        // on their own land all of them come to help
        if targets.iter().any(|g| is_at_home(f, g)) {
            let inferior = self.inferior(f);
            targets.retain(|g| !is_at_home(f, g) || are_all_in(g, &inferior));
        }
        targets.sort_by_key(|g| (g.strength, f.to_tower(g.center), g.center));
        for group in targets.into_iter().take(MOST) {
            let mut ready = free.clone();
            self.reserve(f, &mut ready, Some(group.center));
            if self.strike(f, group, self.careful(strikes.ratio), &mut ready) {
                if let Some(strike) = self.strikes.list.last() {
                    free.retain(|m| !strike.members.contains(&m.id));
                }
                return;
            }
        }
    }
}

fn are_all_in(group: &Group, players: &[u8]) -> bool {
    group.members.iter().all(|m| players.contains(&m.player))
}

fn is_at_home(f: &Field, group: &Group) -> bool {
    let owner = f.s.v.reader().owner(group.center);
    group.members.iter().any(|m| owner == Some(m.player))
}

/// They stand around where all land belongs to them.
fn is_deep_at_home(f: &Field, group: &Group, depth: i32) -> bool {
    let r = f.s.v.reader();
    let Some(player) = group.members.first().map(|m| m.player) else { return false };
    let stands = group.members.iter().all(|m| m.target().is_none());
    stands && Dir::ALL.iter().all(|&d| r.owner(group.center.steps(d, depth)) == Some(player))
}
