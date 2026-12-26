// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers: what they can do, how they attack, defend and fight.

use crate::arena::Id;
use crate::bob::{Force, Signal, Task};
use crate::building::Use;
use crate::ground::{Dir, Kind, Pt, Steps, caps};
use crate::scripted::Deed;
use crate::state::{Note, State, What};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{self, ByLevel, Levels, WorkerId};
use wusel_formats_wl::program::{AnimationId, Skill};
use wusel_s2::rng::Rng;

/// Milliseconds between two looks for a better soldier.
pub const SWAP: u32 = 20_000;
/// Percent of the full health.
const RETREAT: u32 = 50;
/// So many times in the way: go through them.
const STUCK: u8 = 10;
/// Buildings so near may send somebody against an attacker.
const PROTECTED: u32 = 25;
const NEXT: u32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preference {
    #[default]
    Any,
    Rookies,
    Heroes,
}

/// Which soldiers will do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wanted {
    #[default]
    Anybody,
    /// All levels together, from … to …
    Total(u32, u32),
    /// Exactly this level in one of these skills.
    Levels(Vec<(Skill, u32)>),
}

impl Wanted {
    pub fn fits(&self, s: &Soldier) -> bool {
        match self {
            Wanted::Anybody => true,
            Wanted::Total(least, most) => (*least..=*most).contains(&s.total()),
            Wanted::Levels(all) => all.iter().any(|(skill, level)| s.level(*skill) == *level),
        }
    }

    /// Somebody without any training would do.
    pub fn recruit(&self) -> bool {
        match self {
            Wanted::Anybody => true,
            Wanted::Total(least, _) => *least == 0,
            Wanted::Levels(all) => all.iter().any(|l| l.1 == 0),
        }
    }
}

/// Which side of the node a fighter is on, or on the way to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    #[default]
    Middle,
    ToWest,
    ToEast,
    FromWest,
    FromEast,
    West,
    East,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Soldier {
    pub health: u32,
    /// Goes home below that.
    retreat: u32,
    /// Health, attack, defense, evade.
    pub levels: [u8; 4],
    pub battle: Option<Id>,
    pub side: Side,
    /// From when to when it goes to that side.
    pub side_walk: (u32, u32),
}

impl Soldier {
    pub fn level(&self, skill: Skill) -> u32 {
        self.levels[skill as usize].into()
    }

    pub fn total(&self) -> u32 {
        self.levels.iter().map(|l| u32::from(*l)).sum()
    }

    fn in_range(&self, l: &Levels) -> bool {
        [l.health, l.attack, l.defense, l.evade].iter().zip(self.levels).all(|(l, n)| (l.0..=l.1).contains(&u32::from(n)))
    }

    fn looks<'a>(&'a self, all: &'a ByLevel) -> impl Iterator<Item = AnimationId> + 'a {
        all.iter().filter(|a| self.in_range(&a.1)).map(|a| a.0)
    }
}

/// A blow with these strengths (least and most), against somebody with so many percent of defense
/// and evade: the damage, or nothing if it misses.
fn blow(rng: &mut Rng, (least, most): (u32, u32), defense: u32, evade: u32) -> Option<u32> {
    if rng.rand(100) < evade {
        return None;
    }
    let attack = least + rng.rand(1 + most.saturating_sub(least));
    Some(attack - attack * defense.min(100) / 100)
}

/// Somebody who fights only to see who would win ([`try_fight`]).
#[derive(Clone, Copy, Debug)]
pub struct Champion<'a> {
    pub data: &'a model::Soldier,
    /// Health, attack, defense, evade.
    pub levels: [u8; 4],
    pub health: u32,
}

impl<'a> Champion<'a> {
    pub fn new(data: &'a model::Soldier, levels: [u8; 4]) -> Champion<'a> {
        Champion { data, levels, health: data.health.base + u32::from(levels[0]) * data.health.increase }
    }

    fn blow(&self, rng: &mut Rng, other: &Champion) -> Option<u32> {
        let with = |s: &model::SkillLevels, level: u8| s.base + u32::from(level) * s.increase;
        let attack = &self.data.attack;
        let more = u32::from(self.levels[1]) * attack.increase;
        let [defense, evade] = [with(&other.data.defense, other.levels[2]), with(&other.data.evade, other.levels[3])];
        blow(rng, (attack.base + more, attack.maximum + more), defense, evade)
    }
}

/// Two soldiers fight until one is dead, as they would do on a map; the first one strikes first. Who
/// is left, and with how much health.
pub fn try_fight(rng: &mut Rng, men: [Champion; 2]) -> (usize, u32) {
    /// Somebody can be so good that nobody ever hits.
    const LONG: u32 = 100_000;
    let mut left = men.map(|m| m.health);
    for round in 0..LONG {
        let (me, other) = if round % 2 == 0 { (0, 1) } else { (1, 0) };
        let damage = men[me].blow(rng, &men[other]).unwrap_or(0);
        left[other] = left[other].saturating_sub(damage);
        if left[other] == 0 {
            return (me, left[me]);
        }
    }
    (0, left[0])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Way {
    There,
    Back,
    /// It has no house any more.
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attack {
    pub target: Option<Id>,
    at: Option<Pt>,
    way: Way,
    blocked: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Defense {
    /// Waits at the door for the one who attacks.
    pub at_door: bool,
    been: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Battle {
    pub pair: [Option<Id>; 2],
    since: u32,
    /// Bits: who is ready for the next round.
    ready: u8,
    /// Dealt when the round is over.
    damage: u32,
    first_strikes: bool,
    hit: bool,
}

impl Battle {
    pub fn opponent(&self, soldier: Id) -> Option<Id> {
        if self.pair[0] == Some(soldier) { self.pair[1] } else { self.pair[0] }
    }
}

enum Look {
    Hits,
    Misses,
    Evades,
    IsHit,
    Dies,
}

impl State {
    pub(crate) fn new_soldier(&self, kind: WorkerId) -> Soldier {
        let health = self.soldier_data(kind).health.base;
        Soldier { health, retreat: 0, levels: [0; 4], battle: None, side: Side::Middle, side_walk: (0, 0) }
    }

    fn soldier_data(&self, kind: WorkerId) -> &model::Soldier {
        self.data.workers[kind.index()].soldier.as_deref().expect("a soldier")
    }

    fn skills(&self, id: Id) -> &model::Soldier {
        self.soldier_data(self.worker(id).kind)
    }

    pub fn as_soldier(&self, id: Id) -> Option<&Soldier> {
        self.as_worker(id)?.soldier.as_deref()
    }

    #[track_caller]
    pub(crate) fn soldier(&self, id: Id) -> &Soldier {
        self.as_soldier(id).expect("a soldier")
    }

    #[track_caller]
    pub(crate) fn soldier_mut(&mut self, id: Id) -> &mut Soldier {
        self.worker_mut(id).soldier.as_deref_mut().expect("a soldier")
    }

    pub fn max_health(&self, id: Id) -> u32 {
        let d = &self.skills(id).health;
        d.base + self.soldier(id).level(Skill::Health) * d.increase
    }

    /// Least and most.
    pub fn attack_strength(&self, id: Id) -> (u32, u32) {
        let d = &self.skills(id).attack;
        let more = self.soldier(id).level(Skill::Attack) * d.increase;
        (d.base + more, d.maximum + more)
    }

    /// Both in percent.
    pub fn defense(&self, id: Id) -> u32 {
        let d = &self.skills(id).defense;
        d.base + self.soldier(id).level(Skill::Defense) * d.increase
    }

    pub fn evade(&self, id: Id) -> u32 {
        let d = &self.skills(id).evade;
        d.base + self.soldier(id).level(Skill::Evade) * d.increase
    }

    /// The most that all levels together can be.
    pub(crate) fn max_total_level(&self, kind: WorkerId) -> u32 {
        let d = self.soldier_data(kind);
        d.health.max_level + d.attack.max_level + d.defense.max_level + d.evade.max_level
    }

    pub(crate) fn set_level(&mut self, id: Id, skill: Skill, level: u32) {
        let old = self.max_health(id);
        self.soldier_mut(id).levels[skill as usize] = level as u8;
        let new = self.max_health(id);
        let s = self.soldier_mut(id);
        s.health = s.health * new / old.max(1);
    }

    pub(crate) fn train_to(&mut self, id: Id, levels: [u32; 4]) {
        for (skill, level) in [Skill::Health, Skill::Attack, Skill::Defense, Skill::Evade].into_iter().zip(levels) {
            self.set_level(id, skill, level);
        }
    }

    pub(crate) fn heal(&mut self, id: Id, by: u32) {
        let most = self.max_health(id);
        let s = self.soldier_mut(id);
        s.health = (s.health + by).min(most);
    }

    pub(crate) fn fits(&self, worker: Id, wanted: &Wanted) -> bool {
        self.as_soldier(worker).is_none_or(|s| wanted.fits(s))
    }

    // ------------------------------------------------------------ looks

    pub(crate) fn soldier_stands(&self, kind: WorkerId, s: &Soldier) -> AnimationId {
        s.looks(&self.soldier_data(kind).idle).next().unwrap_or(crate::immovable::NO_ANIMATION)
    }

    /// Directions as in the files.
    pub(crate) fn soldier_walks(&self, kind: WorkerId, s: &Soldier, dir: usize) -> AnimationId {
        let all = &self.soldier_data(kind).walk;
        all.iter().find(|w| s.in_range(&w.1)).map_or(crate::immovable::NO_ANIMATION, |w| w.0[dir])
    }

    fn acts_out(&mut self, id: Id, look: Look, east: bool, time: i32) {
        let d = self.skills(id);
        let all = match look {
            Look::Hits => &d.attack_success,
            Look::Misses => &d.attack_failure,
            Look::Evades => &d.evade_success,
            Look::IsHit => &d.evade_failure,
            Look::Dies => &d.die,
        };
        let fit: Vec<AnimationId> = self.soldier(id).looks(&all[usize::from(east)]).collect();
        let a = if fit.is_empty() { self.soldier_stands(self.worker(id).kind, self.soldier(id)) } else { fit[self.rand(fit.len() as u32) as usize] };
        self.wait_there(id, a, time);
        // (the same picture again: from its beginning)
        self.bob_mut(id).since = self.time;
    }

    // ------------------------------------------------------------ who fights whom

    pub fn on_battlefield(&self, id: Id) -> bool {
        self.has_task(id, |t| matches!(t, Task::Attack(_) | Task::Defense(_)))
    }

    fn fights(&self, id: Id) -> bool {
        self.as_soldier(id).is_some_and(|s| s.health > 0) && self.on_battlefield(id)
    }

    /// Enemies of the player on these nodes who are out to fight.
    pub(crate) fn enemies(&self, player: u8, center: Pt, radius: u32) -> Vec<Id> {
        self.bobs(center, radius).filter(|b| self.fights(*b) && self.hostile(self.owner(*b), player)).collect()
    }

    fn attacks_player(&self, id: Id, player: u8) -> bool {
        let at = |t: &Task| matches!(t, Task::Attack(Attack { target: Some(b), .. }) if self.thing(*b).is_some_and(|t| t.owner == player));
        self.fights(id) && self.has_task(id, at) && self.hostile(self.owner(id), player)
    }

    fn opponent(&self, id: Id) -> Option<Id> {
        self.as_battle(self.soldier(id).battle?)?.opponent(id)
    }

    fn can_be_challenged(&self, id: Id) -> bool {
        if !self.fights(id) {
            return false;
        }
        let Some(b) = self.soldier(id).battle.and_then(|b| self.as_battle(b)) else { return true };
        let [Some(first), Some(second)] = b.pair else { return true };
        self.time - b.since >= 1000 && self.bob(first).at != self.bob(second).at
    }

    fn set_battle(&mut self, id: Id, battle: Option<Id>) {
        if self.as_soldier(id).is_some() && self.soldier(id).battle != battle {
            self.soldier_mut(id).battle = battle;
            self.signal(id, Signal::Battle);
        }
    }

    fn start_battle(&mut self, first: Id, second: Id) {
        let battle = Battle { pair: [Some(first), Some(second)], since: self.time, ready: 0, damage: 0, first_strikes: true, hit: false };
        let id = self.add(0, What::Battle(battle));
        for s in [first, second] {
            if let Some(old) = self.soldier(s).battle {
                self.cancel_battle(old, s);
            }
            self.set_battle(s, Some(id));
        }
    }

    fn cancel_battle(&mut self, battle: Id, soldier: Id) {
        let Some(b) = self.as_battle(battle) else { return };
        let Some(n) = b.pair.iter().position(|s| *s == Some(soldier)) else { return };
        self.battle_mut(battle).pair[n] = None;
        self.set_battle(soldier, None);
        self.destroy_soon(battle);
    }

    pub(crate) fn act_battle(&mut self, _: Id) {}

    pub(crate) fn clean_battle(&mut self, id: Id) {
        for s in std::mem::take(&mut self.battle_mut(id).pair).into_iter().flatten() {
            self.set_battle(s, None);
        }
    }

    /// One of the tasks for fighting is over.
    pub(crate) fn fight_ends(&mut self, id: Id, task: &Task) {
        if *task == Task::BattleMove {
            return;
        }
        if let Some(b) = self.soldier(id).battle {
            self.cancel_battle(b, id);
        }
    }

    /// Whether somebody is in the way. `commit`: it goes there now.
    pub(crate) fn blocked(&mut self, id: Id, p: Pt, commit: bool) -> bool {
        let Some(s) = self.as_soldier(id) else { return false };
        let flees = s.retreat > s.health;
        if flees || !self.on_battlefield(id) {
            return false;
        }
        let home = self.worker(id).location;
        if home.is_some() && self.standing(p).map(|s| s.0) == home {
            if commit {
                self.wake_neighbours(id);
            }
            return false;
        }
        let others: Vec<Id> = self.ground[p].bobs.iter().copied().filter(|b| *b != id && self.fights(*b)).collect();
        let mine = self.opponent(id);
        let near = |b: &Battle| match b.pair {
            [Some(a), Some(b)] => self.ground.distance(self.bob(a).at, self.bob(b).at) < 2,
            _ => false,
        };
        let fighting: Vec<Id> = others.iter().copied().filter(|o| self.soldier(*o).battle.and_then(|b| self.as_battle(b)).is_some_and(near)).collect();
        if !others.is_empty() && !fighting.iter().any(|o| Some(*o) == mine) {
            if commit
                && fighting.is_empty()
                && let [other] = others[..]
                && self.hostile(self.owner(other), self.owner(id))
                && self.can_be_challenged(other)
            {
                self.start_battle(id, other);
            }
            return true;
        }
        if commit {
            self.wake_neighbours(id);
        }
        false
    }

    /// There may be room now, and the enemy sees it coming.
    fn wake_neighbours(&mut self, id: Id) {
        let at = self.bob(id).at;
        let near: Vec<Id> = self.bobs(at, 1).filter(|b| *b != id && self.fights(*b)).collect();
        for b in near {
            self.signal(b, Signal::Wakeup);
        }
        let (land, owner) = (self.ground[at].owner, self.owner(id));
        if land == owner || !self.hostile(land, owner) {
            return;
        }
        // (first a cheap look whether anybody would come at all)
        let guards = |s: &State, b: Id| {
            s.owner(b) == land && s.as_building(b).is_some_and(|b| s.ground.distance(b.at, at) < s.data.buildings[b.kind.index()].conquers())
        };
        let standing = |s: &State, p: Pt| s.standing(p).filter(|t| t.1 == Kind::Building).map(|t| t.0);
        if !self.ground.region(at, PROTECTED).any(|p| standing(self, p).is_some_and(|b| guards(self, b))) {
            return;
        }
        let steps = Steps::Onto { caps: caps::WALK, last: false };
        let mut targets: Vec<Id> = Vec::new();
        for b in self.ground.visits(at, PROTECTED, steps).into_iter().filter_map(|p| standing(self, p)) {
            if guards(self, b) && !targets.contains(&b) {
                targets.push(b);
            }
        }
        for b in targets {
            self.enemy_approaches(b, id);
        }
    }

    // ------------------------------------------------------------ attack

    fn set_retreat(&mut self, id: Id) {
        let half = self.max_health(id) * RETREAT / 100;
        let s = self.soldier_mut(id);
        s.retreat = half.min(s.health);
    }

    pub(crate) fn start_attack(&mut self, id: Id, building: Id) {
        let at = self.building(building).at;
        self.push(id, Task::Attack(Attack { target: Some(building), at: Some(at), way: Way::There, blocked: 0 }));
        self.set_retreat(id);
    }

    fn walks_home(&mut self, id: Id, to: Pt) {
        // (not too persistent: the way may be gone)
        if !self.walk_to(id, to, 4, Force::No, None) {
            self.done(id);
        }
    }

    pub(crate) fn do_attack(&mut self, id: Id, mut a: Attack) {
        let heard = self.heard(id);
        a.blocked = if heard == Signal::Blocked { a.blocked.saturating_add(1) } else { 0 };
        match heard {
            Signal::None | Signal::Battle | Signal::Wakeup | Signal::Sleep | Signal::Blocked => {}
            Signal::Fail => {
                if a.target.is_none_or(|t| self.thing(t).is_none()) {
                    return self.done(id);
                }
                a.target = None;
            }
            Signal::Location => {
                if a.way == Way::There {
                    a.way = Way::Back;
                }
            }
            _ => {
                self.bob_mut(id).signal = heard;
                return self.done(id);
            }
        }
        *self.top(id) = Task::Attack(a);
        if heard == Signal::Sleep {
            return self.wait_idle(id, -1);
        }
        let at = self.bob(id).at;
        let owner = self.owner(id);
        let location = self.worker(id).location.filter(|l| self.as_building(*l).is_some());
        let enemy = a.target.filter(|t| self.as_building(*t).is_some());
        match a.way {
            Way::There => {}
            Way::Back => {
                let Some(house) = location.filter(|l| self.building(*l).military().is_some()) else {
                    a.way = Way::Home;
                    *self.top(id) = Task::Attack(a);
                    return self.bob_acts(id, NEXT);
                };
                let (door, flag) = (self.building(house).at, self.flag(self.building(house).flag).at);
                if at == flag {
                    return self.start_move(id, Dir::NW, true);
                }
                if at == door {
                    if enemy.is_none() {
                        return self.done_or_fight(id);
                    }
                    a.way = Way::There;
                    *self.top(id) = Task::Attack(a);
                    return self.start_leave(id, false);
                }
                let force = if a.blocked > STUCK { Force::All } else { Force::No };
                if !self.walk_to(id, flag, 4, force, None) {
                    self.done(id);
                }
                return;
            }
            Way::Home => {
                if self.ground.flag(at).is_some_and(|f| self.owner(f) == owner) {
                    return self.done(id);
                }
                if let Some(flag) = self.worker(id).location.and_then(|l| self.base_flag(l)) {
                    let to = self.flag(flag).at;
                    return self.walks_home(id, to);
                }
                if self.ground[at].owner == owner {
                    return self.done(id);
                }
                let far = self.vision(id) * 2;
                let home = self.ground.visits(at, far, Steps::Usual(caps::WALK)).into_iter().find(|p| self.ground[*p].owner == owner);
                return match home {
                    Some(p) => self.walks_home(id, p),
                    None => self.done(id),
                };
            }
        }
        if let Some(l) = location
            && self.building(l).at == at
        {
            return self.start_leave(id, false);
        }
        if self.soldier(id).battle.is_some() {
            return self.start_fight(id);
        }
        if heard == Signal::Blocked {
            return self.wait_idle(id, 5000);
        }
        let mut defenders = 0;
        if let Some(e) = enemy {
            if !self.hostile(owner, self.owner(e)) {
                self.soldier_mut(id).side = Side::Middle;
                return self.done(id);
            }
            defenders = match &self.building(e).part {
                Use::Warehouse(w) => w.soldiers.len(),
                Use::Training(_, t) => t.soldiers.len(),
                _ => self.present_soldiers(e).len(),
            };
            let flag = self.flag(self.building(e).flag).at;
            defenders += self.enemies(owner, flag, 0).len();
        }
        let s = self.soldier(id);
        let flees = defenders > 0 && s.retreat > s.health;
        let Some(enemy) = enemy.filter(|_| !flees) else {
            if flees {
                (a.at, a.target) = (None, None);
            }
            if let Some(p) = a.at
                && let Some((site, Kind::Building)) = self.standing(p)
                && self.owner(site) == owner
                && let Some(m) = self.building(site).military()
            {
                // taken: whoever comes first stays there
                a.target = None;
                if (self.stationed_soldiers(site).len() as u32) < m.capacity && location != Some(site) {
                    self.reset_tasks(id);
                    self.start_work(id);
                    self.set_location(id, Some(site));
                    self.update_soldier_request(site);
                    return self.bob_acts(id, NEXT);
                }
            }
            a.way = Way::Back;
            *self.top(id) = Task::Attack(a);
            return self.bob_acts(id, NEXT);
        };
        let flag = self.flag(self.building(enemy).flag).at;
        if at != flag {
            if !self.walk_to(id, flag, 3, Force::No, None) {
                (a.at, a.target, a.way) = (None, None, Way::Back);
                *self.top(id) = Task::Attack(a);
                self.bob_acts(id, NEXT);
            }
            return;
        }
        self.stand(id);
        let launched = self.attack_building(enemy, id);
        self.bob_acts(id, if launched { 1000 } else { NEXT });
    }

    fn done_or_fight(&mut self, id: Id) {
        if self.soldier(id).battle.is_some() { self.start_fight(id) } else { self.done(id) }
    }

    // ------------------------------------------------------------ defense

    pub(crate) fn start_defense(&mut self, id: Id, at_door: bool) {
        self.push(id, Task::Defense(Defense { at_door, been: false }));
        if at_door {
            self.soldier_mut(id).retreat = 0;
        } else {
            self.set_retreat(id);
        }
    }

    pub(crate) fn do_defense(&mut self, id: Id, mut d: Defense) {
        let heard = self.bob(id).signal;
        match heard {
            Signal::None => {}
            Signal::Blocked | Signal::Battle | Signal::Wakeup => {
                self.heard(id);
            }
            _ => return self.done(id),
        }
        let Some(location) = self.worker(id).location else { return self.done(id) };
        let Some(flag) = self.base_flag(location) else { return self.done(id) };
        let (owner, at) = (self.owner(id), self.bob(id).at);
        let here = self.standing(at).map(|s| s.0);
        if self.soldier(id).battle.is_some() {
            return self.start_fight(id);
        }
        if heard == Signal::Blocked {
            return self.wait_idle(id, 5000);
        }
        if d.at_door {
            if here == Some(location) && d.been {
                return self.done_or_fight(id);
            }
            if here == Some(flag) {
                d.been = true;
                *self.top(id) = Task::Defense(d);
                if let Some(enemy) = self.enemies(owner, at, 0).into_iter().find(|e| self.can_be_challenged(*e)) {
                    self.start_battle(id, enemy);
                    return self.start_fight(id);
                }
                return self.push(id, Task::Return { drop: false });
            }
            return self.start_leave(id, false);
        }
        let enemies: Vec<Id> = self.bobs(at, 10).filter(|b| self.attacks_player(*b, owner)).collect();
        let s = self.soldier(id);
        if enemies.is_empty() || s.health < s.retreat {
            if here == Some(location) {
                return self.done_or_fight(id);
            }
            if here == Some(flag) {
                return self.start_move(id, Dir::NW, true);
            }
            let to = self.flag(flag).at;
            return self.walks_home(id, to);
        }
        let mut targets: Vec<(u32, Id)> = enemies
            .into_iter()
            .filter(|e| self.can_be_challenged(*e) && self.ground[self.bob(*e).at].owner == owner)
            .map(|e| (self.ground.distance(at, self.bob(e).at), e))
            .collect();
        targets.sort_by_key(|t| std::cmp::Reverse(t.0));
        while let Some((far, enemy)) = targets.pop() {
            if here == Some(location) {
                return self.start_leave(id, false);
            }
            if far <= 1 {
                self.start_battle(id, enemy);
                return self.start_fight(id);
            }
            let to = self.bob(enemy).at;
            if self.walk_to(id, to, 3, Force::No, Some(1)) {
                return;
            }
        }
        self.wait_idle(id, 250);
    }

    // ------------------------------------------------------------ man against man

    fn start_fight(&mut self, id: Id) {
        self.soldier_mut(id).side = Side::Middle;
        self.push(id, Task::Fight);
    }

    fn to_side(&mut self, id: Id, side: Side) {
        let dir = if matches!(side, Side::ToWest | Side::FromEast) { Dir::W } else { Dir::E };
        let time = self.ground.cost(self.bob(id).at, dir) as u32 / 2;
        let now = self.time;
        let s = self.soldier_mut(id);
        (s.side, s.side_walk) = (side, (now, now + time));
        let kind = self.worker(id).kind;
        let a = self.soldier_walks(kind, self.soldier(id), (dir as usize + 4) % 6);
        self.show(id, a);
        self.push(id, Task::BattleMove);
    }

    pub(crate) fn do_battle_move(&mut self, id: Id) {
        let now = self.time;
        let s = self.soldier_mut(id);
        if now < s.side_walk.1 {
            let left = s.side_walk.1 - now;
            return self.bob_acts(id, left);
        }
        s.side = match s.side {
            Side::ToWest => Side::West,
            Side::ToEast => Side::East,
            _ => Side::Middle,
        };
        self.done(id);
    }

    fn waits_at_door(&self, id: Id) -> bool {
        self.has_task(id, |t| matches!(t, Task::Defense(Defense { at_door: true, .. })))
    }

    pub(crate) fn do_fight(&mut self, id: Id) {
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Blocked => {
                self.heard(id);
                return self.wait_idle(id, 5000);
            }
            Signal::Location | Signal::Battle | Signal::Wakeup => {
                self.heard(id);
            }
            _ => return self.done(id),
        }
        let side = self.soldier(id).side;
        let Some(other) = self.opponent(id) else {
            match side {
                Side::West => return self.to_side(id, Side::FromWest),
                Side::East => return self.to_side(id, Side::FromEast),
                _ => {}
            }
            self.wake_neighbours(id);
            return self.done(id);
        };
        let battle = self.soldier(id).battle.expect("a battle");
        let first = self.battle(battle).pair[0] == Some(id);
        let (me, them) = (self.owner(id), self.owner(other));
        if !self.hostile(me, them) && !self.hostile(them, me) {
            self.soldier_mut(id).side = Side::Middle;
            return self.done(id);
        }
        let (at, there) = (self.bob(id).at, self.bob(other).at);
        if there != at && self.standing(at).is_some_and(|s| s.1 == Kind::Building) {
            return self.start_move(id, Dir::SE, true);
        }
        if self.waits_at_door(id) {
            // who defends the door stands in the east
            if first {
                self.start_battle(other, id);
                return self.sleep(id);
            }
            if side != Side::East {
                self.signal(other, Signal::Wakeup);
                return self.to_side(id, Side::ToEast);
            }
        } else {
            if self.waits_at_door(other) && !first {
                self.start_battle(id, other);
                return self.bob_acts(id, NEXT);
            }
            if there != at {
                let to = match self.standing(there) {
                    Some((b, Kind::Building)) => self.flag(self.building(b).flag).at,
                    _ => there,
                };
                let far = self.ground.distance(at, to);
                if far >= 2 || first {
                    if !self.walk_to(id, to, 0, Force::No, Some(far.div_ceil(4) as u16)) {
                        // no way to the other one: there is nothing to fight for
                        self.done(id);
                    }
                    return;
                }
            } else {
                if self.bob(other).walking.is_some() {
                    return self.wait_idle(id, 5000);
                }
                let (want, to) = if first { (Side::West, Side::ToWest) } else { (Side::East, Side::ToEast) };
                if side != want {
                    self.signal(other, Signal::Wakeup);
                    return self.to_side(id, to);
                }
            }
        }
        self.battle_work(battle, id);
    }

    fn battle_work(&mut self, battle: Id, id: Id) {
        const ROUND: i32 = 1000;
        const KILLED: i32 = 850;
        const TOO_LONG: u32 = 90_000;
        let time = self.time;
        let b = self.battle(battle).clone();
        let first = b.pair[0] == Some(id);
        let me = if first { 1 } else { 2 };
        let begins = b.ready == 0;
        let over = b.ready == 3;
        let both = !over && (me | b.ready) == 3;
        if b.damage > 0 && begins {
            // the last round
            let hurt = b.pair[usize::from(!b.first_strikes)];
            if let Some(h) = hurt {
                let s = self.soldier_mut(h);
                s.health = s.health.saturating_sub(b.damage);
            }
            self.battle_mut(battle).damage = 0;
        }
        let other = b.opponent(id);
        if self.soldier(id).health == 0 {
            let owner = self.owner(id);
            self.players[usize::from(owner)].counts.lost += 1;
            if let Some(o) = other {
                let winner = self.owner(o);
                self.players[usize::from(winner)].counts.killed += 1;
            }
            self.start_dying(id);
            let (at, kind) = (self.bob(id).at, self.worker(id).kind);
            self.note_deed(Deed::Died { player: owner, at, kind, by: other.map_or(0, |o| self.owner(o)) });
            if let Some(o) = other {
                self.signal(o, Signal::Wakeup);
            }
            return self.destroy_soon(battle);
        }
        let Some(other) = other else { return self.sleep(id) };
        if !(begins || over || both) && time - b.since > TOO_LONG {
            self.cancel_battle(battle, id);
            return;
        }
        // the first one stands in the west and looks east
        if begins {
            self.battle_mut(battle).ready = me;
            return self.acts_out(id, Look::Evades, first, NEXT as i32);
        }
        if both {
            self.battle_mut(battle).ready = 3;
            self.fight_round(battle);
            self.signal(other, Signal::Wakeup);
        }
        if over {
            self.battle_mut(battle).ready = 0;
        }
        let b = self.battle(battle);
        let (hit, damage) = (b.hit, b.damage);
        // (it is already the turn of the other one)
        let strikes = first != b.first_strikes;
        let look = match (strikes, hit) {
            (true, true) => Look::Hits,
            (true, false) => Look::Misses,
            (false, true) => Look::IsHit,
            (false, false) => Look::Evades,
        };
        let killed = !strikes && hit && damage >= self.soldier(id).health;
        self.acts_out(id, look, first, if killed { KILLED } else { ROUND });
    }

    fn fight_round(&mut self, battle: Id) {
        let b = self.battle_mut(battle);
        let attacker = b.pair[usize::from(!b.first_strikes)];
        let defender = b.pair[usize::from(b.first_strikes)];
        b.first_strikes = !b.first_strikes;
        let (Some(attacker), Some(defender)) = (attacker, defender) else { return };
        let (strength, defense, evade) = (self.attack_strength(attacker), self.defense(defender), self.evade(defender));
        let blow = blow(&mut self.rng, strength, defense, evade);
        let (hit, damage) = (blow.is_some(), blow.unwrap_or(0));
        let b = self.battle_mut(battle);
        b.hit = hit;
        if hit {
            b.damage = damage;
        }
    }

    // ------------------------------------------------------------ death

    pub(crate) fn start_dying(&mut self, id: Id) {
        self.push(id, Task::Dying);
        self.set_location(id, None);
        let east = self.soldier(id).side != Side::West;
        self.acts_out(id, Look::Dies, east, 1000);
        self.heard(id);
        let at = self.bob(id).at;
        self.note(Note::Land { at, radius: 0 });
    }

    pub(crate) fn do_dying(&mut self, id: Id) {
        self.destroy_soon(id);
    }
}
