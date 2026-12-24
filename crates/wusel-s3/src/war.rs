// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What soldiers share with everybody else who can be hit: who sees whom,
//! hits, arrows, how strong somebody is, and healing. What soldiers do with it
//! is in [`crate::movable::soldier`], what towers do in
//! [`crate::building::tower`].
//!
//! Nobody looks for enemies all the time. Whoever moves tells those who can
//! see it, and they become `alert`; alert soldiers look around until they find
//! nobody any more.

use crate::arena::{BuildingId, Key, MovableId, Slots};
use crate::building::tower;
use crate::geo::{Dir, Pos, rings};
use crate::kinds::{Good, HEALTH_UNIT, MovableKind, People};
use crate::magic::{Influence, Spell};
use crate::movable::route::Route;
use crate::movable::{Movable, cargo, soldier, units};
use crate::numbers::Person;
use crate::objects::Effect;
use crate::read::Reader;
use crate::siege::{DUST_TIME, Shot};
use crate::state::World;
use crate::timer::Task;
use serde::{Deserialize, Serialize};

/// An arrow that hit nobody lies around for one to two of these.
const ARROW_REST: u32 = 60_000;

/// Somebody or something a soldier can attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Movable(MovableId),
    /// The door of a tower, or whoever defends it.
    Tower(BuildingId),
}

/// One hit on its way to somebody.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// In [`HEALTH_UNIT`]s.
    pub strength: i32,
    pub player: u8,
    pub from: Pos,
    /// Who hits, if it is no arrow.
    pub by: Option<MovableId>,
}

/// An arrow in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrow {
    pub player: u8,
    pub from: Pos,
    pub to: Pos,
    /// Milliseconds since the start of the game.
    pub since: u32,
    pub lands: u32,
    strength: i32,
    /// Who shot, if it is no arrow but the dart of a blowgun or the stone of a
    /// backpack catapult.
    pub by: Option<MovableKind>,
}

impl Arrow {
    /// How far it has flown, in thousandths.
    pub fn progress(&self, now: u32) -> u32 {
        let time = self.lands.saturating_sub(self.since).max(1);
        (now.saturating_sub(self.since) as u64 * 1000 / time as u64).min(1000) as u32
    }
}

/// What the war needs besides the soldiers and the towers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct War {
    pub arrows: Slots<Arrow>,
    /// Finished towers and castles with their doors.
    pub(crate) towers: Vec<(Pos, BuildingId)>,
    /// Bowmen on towers and the places they look out from.
    pub(crate) lookouts: Vec<(Pos, MovableId)>,
    /// Long ways of armies.
    pub(crate) routes: Slots<Route>,
    /// Those of machines of war.
    pub shots: Slots<Shot>,
}

/// Where to look for enemies.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub player: u8,
    pub from: Pos,
    pub min: i32,
    pub max: i32,
    /// Bowmen do not attack towers and do not see thieves.
    pub bowman: bool,
    /// Doors of towers, too.
    pub towers: bool,
    /// Soldiers of guests, too: not from inside a tower. The guests' game has this tower as
    /// well and shoots from there.
    pub guests: bool,
}

/// log2(n / 100) in 4096ths.
fn log2_of_hundredths(n: u32) -> i32 {
    const BITS: u32 = 20;
    let x = ((n as u64) << BITS) / 100;
    if x < 1 << BITS {
        return 0;
    }
    let whole = x.ilog2() - BITS;
    let mut rest = x >> whole;
    let mut result = whole as i32;
    for _ in 0..12 {
        rest = (rest * rest) >> BITS;
        result *= 2;
        if rest >= 2 << BITS {
            rest >>= 1;
            result += 1;
        }
    }
    result
}

impl<'a> Reader<'a> {
    /// Whether this is somebody soldiers attack.
    pub fn is_target(self, m: &Movable) -> bool {
        m.visible && m.is_attackable() && !m.influences.has(Influence::Invisible, self.s.now)
    }

    /// How strong the soldiers of a player are, in thousandths: the more gold
    /// lies on the player's land, the stronger they are abroad. For the
    /// Egyptians gold is worth half, but gems count twice.
    pub fn combat_strength(self, player: u8, on_own_land: bool) -> i32 {
        /// By number of players, in hundredths.
        const START: [u32; 20] =
            [2900, 2200, 1400, 1025, 800, 600, 500, 470, 420, 380, 330, 310, 290, 270, 260, 240, 230, 220, 210, 200];
        let players = self.s.players.iter().filter(|p| p.takes_part()).count().clamp(1, START.len());
        let people = self.s.players.get(player as usize).map_or(People::Roman, |p| p.people);
        let gold = self.goods_stored(player, Good::Gold);
        let moral = if people == People::Egyptian { gold / 2 + 2 * self.goods_stored(player, Good::Gems) } else { gold };
        // log2(moral + start) / 9
        let sum = moral.min(1_000_000) * 100 + START[players - 1];
        let abroad = log2_of_hundredths(sum) * 1000 / (9 * 4096);
        if on_own_land { abroad.max(10 * self.s.numbers.home_strength) } else { abroad }
    }

    /// The strength of one hit of a soldier here and now, in [`HEALTH_UNIT`]s.
    pub fn hit_strength(self, m: &Movable) -> i32 {
        let now = self.s.now;
        let owner = self.g.owner(m.pos);
        let friendly = owner.is_some_and(|o| self.same_team(o, m.player));
        let numbers = &self.s.numbers;
        let percent = |spell: Spell| numbers.spell(spell).percent as i64;
        let strength = numbers.person(m.kind).damage as i64;
        let mut strength = strength * self.combat_strength(m.player, owner == Some(m.player)) as i64;
        // both work only away from the land of friends: one protects the land
        // of those who cast it, the other makes up for being far from home
        if !friendly && m.influences.has(Influence::Defeatism, now) {
            strength = strength * percent(Spell::Defeatism) / 100;
        }
        if !friendly && m.influences.has(Influence::Morale, now) {
            strength = strength * percent(Spell::IncreaseMorale) / 100;
        }
        if m.influences.has(Influence::Motivated, now) {
            strength = strength * percent(Spell::MotivateSwordsman) / 100;
        }
        if !m.kind.shoots() && m.influences.has(Influence::Bloodlust, now) {
            strength = strength * percent(Spell::Bloodlust) / 100;
        }
        strength.min(i32::MAX as i64) as i32
    }
}

impl World<'_> {
    // --- seeing ---

    fn enemy_at(&self, p: Pos, player: u8) -> Option<&Movable> {
        self.movable_at(p).filter(|m| self.is_target(m) && !self.same_team(m.player, player))
    }

    /// Somebody made a step or `appears`: enemies who can see each other
    /// become alert.
    pub(crate) fn seen(&mut self, id: MovableId, appears: bool) {
        let Some(m) = self.s.movables.get(id).filter(|m| m.visible && m.is_attackable()) else { return };
        let (at, player, kind) = (m.pos, m.player, m.kind);
        // whoever is invisible sees, but is not seen
        let is_seen = self.is_target(m);
        // whoever walks comes into view at the edge
        let ring = |sight: i32| if appears { (1, sight) } else { (sight - 1, sight - 1) };
        let (min, max) = ring(self.s.numbers.soldier_sight);
        let mut found = false;
        for p in rings(at, min, max) {
            let Some(enemy) = self.enemy_at(p, player).map(|m| m.id) else { continue };
            if is_seen {
                soldier::alert(self, enemy);
            }
            if !std::mem::replace(&mut found, true) {
                soldier::alert(self, id);
            }
        }
        let (min, max) = ring(self.s.numbers.tower_sight);
        let in_view = |p: Pos| (min..=max).contains(&p.distance(at));
        let is_enemy_tower = |&(door, tower): &(Pos, BuildingId)| {
            in_view(door) && self.s.buildings.get(tower).is_some_and(|b| !self.same_team(b.player, player))
        };
        if !kind.shoots() && self.s.war.towers.iter().any(is_enemy_tower) {
            soldier::alert(self, id);
        }
        let lookouts = if is_seen { self.s.war.lookouts.len() } else { 0 };
        for i in 0..lookouts {
            let (place, bowman) = self.s.war.lookouts[i];
            if in_view(place) && self.s.movables.get(bowman).is_some_and(|b| !self.same_team(b.player, player)) {
                soldier::alert(self, bowman);
            }
        }
    }

    /// The nearest one to attack.
    pub(crate) fn nearest_enemy(&self, look: Look) -> Option<Target> {
        let Look { player, from, min, max, bowman, towers, guests } = look;
        let door = |&(door, id): &(Pos, BuildingId)| {
            let distance = door.distance(from);
            let b = self.s.buildings.get(id)?;
            let fits = distance > 0
                && (min..=max).contains(&distance)
                && !self.same_team(b.player, player)
                && self.movable_at(door).is_none();
            fits.then_some((distance, id))
        };
        let tower = if towers && !bowman { self.s.war.towers.iter().filter_map(door).min() } else { None };
        let max = tower.map_or(max, |t| t.0);
        let team = self.s.players.get(player as usize).map_or(0, |p| p.team);
        let hidden = |m: &Movable| {
            bowman && m.kind == MovableKind::Thief && !units::is_uncovered(m, team) || !guests && self.s.is_guest(m.player)
        };
        rings(from, min.max(1), max)
            .find_map(|p| self.enemy_at(p, player).filter(|m| !hidden(m)))
            .map(|m| Target::Movable(m.id))
            .or(tower.map(|t| Target::Tower(t.1)))
    }

    /// Where a target of `player` is; `None` if it is gone or no enemy any
    /// more.
    pub(crate) fn place_of(&self, target: Target, player: u8) -> Option<Pos> {
        match target {
            Target::Movable(id) => {
                let m = self.s.movables.get(id)?;
                (self.is_target(m) && !self.same_team(m.player, player)).then_some(m.pos)
            }
            Target::Tower(id) => {
                let b = self.s.buildings.get(id)?;
                (tower::can_be_hit(b) && !self.same_team(b.player, player)).then(|| b.door())
            }
        }
    }

    // --- hits ---

    pub(crate) fn hit(&mut self, target: Target, hit: Hit) {
        match target {
            // there may be peace since the arm went up
            Target::Movable(id) if self.s.movables.get(id).is_some_and(|m| self.same_team(m.player, hit.player)) => {}
            Target::Movable(id) => self.hit_movable(id, hit),
            Target::Tower(id) => tower::hit(self, id, hit),
        }
    }

    pub(crate) fn hit_movable(&mut self, id: MovableId, hit: Hit) {
        if self.s.movables.get(id).is_some_and(|m| m.transport().is_some()) {
            cargo::rob(self, id);
            return;
        }
        let now = self.s.now;
        let team = self.s.players.get(hit.player as usize).map_or(0, |p| p.team);
        let shield = self.s.numbers.spell(Spell::Shield).percent as i32;
        let Some(m) = self.s.movables.get_mut(id) else { return };
        let shielded = m.influences.has(Influence::Shielded, now);
        let strength = if shielded { hit.strength / 100 * shield } else { hit.strength };
        let strength = strength - strength / 100 * self.s.numbers.person(m.kind).armour;
        m.health = m.health.saturating_sub(strength);
        let (player, dead) = (m.player, m.health <= 0);
        units::was_hit(m, team);
        self.notify_hit(player, hit.player, hit.from);
        if dead {
            self.kill_by(id, Some(hit.player));
            if let Some(p) = self.s.players.get_mut(hit.player as usize) {
                p.statistics.kills += 1;
            }
        }
    }

    // --- arrows ---

    /// Shoots an arrow at a place. Whoever stands there when it arrives is
    /// hit, whether friend or enemy.
    pub(crate) fn shoot(&mut self, to: Pos, hit: Hit, shooter: MovableKind) {
        // the root of the square of the time for a tile times the square of the
        // distance
        let tile = self.s.numbers.arrow_time as i64;
        let time = crate::geo::isqrt(tile * tile * hit.from.square(to) as i64) as u32;
        let now = self.s.now;
        let arrow = Arrow {
            player: hit.player,
            from: hit.from,
            to,
            since: now,
            lands: now + time,
            strength: hit.strength,
            by: Some(shooter).filter(|k| k.is_special_fighter()),
        };
        let key = self.s.war.arrows.add(arrow);
        self.s.timer.add(Task::Arrow(key), time);
    }

    pub(crate) fn arrow_lands(&mut self, key: Key) {
        let Some(arrow) = self.s.war.arrows.remove(key) else { return };
        let Arrow { player, from, to, strength, by, .. } = arrow;
        if let Some(shooter) = by {
            return self.special_shot_lands(shooter, to, Hit { strength, player, from, by: None });
        }
        if let Some(id) = self.movable_at(to).filter(|m| self.is_target(m)).map(|m| m.id) {
            self.hit_movable(id, Hit { strength, player, from, by: None });
        } else {
            let rest = ARROW_REST + self.s.rng.below(ARROW_REST);
            self.put_effect(to, Effect::Arrow(Dir::towards(from, to)), player, rest);
        }
    }

    /// A dart hits one enemy, who may be unable to move for a while; a stone hurts
    /// those around it, too.
    fn special_shot_lands(&mut self, shooter: MovableKind, to: Pos, hit: Hit) {
        let &Person { stun, stun_time, splash, .. } = self.s.numbers.person(shooter);
        for p in rings(to, 0, i32::from(splash > 0)) {
            let Some(id) = self.enemy_at(p, hit.player).map(|m| m.id) else { continue };
            let strength = if p == to { hit.strength } else { hit.strength / 100 * splash };
            self.hit_movable(id, Hit { strength, ..hit });
            let now = self.s.now;
            if p == to
                && stun > 0
                && self.s.rng.chance(stun, 100)
                && let Some(m) = self.s.movables.get_mut(id)
                && m.influences.left(Influence::Frozen, now) < stun_time
            {
                m.influences.begin(Influence::Frozen, now, stun_time);
            }
        }
        if splash > 0 {
            self.put_effect(to, Effect::Puff, hit.player, DUST_TIME);
        }
    }

    /// Gives somebody back some health, but not more than there was.
    pub(crate) fn treat(&mut self, id: MovableId, points: i32) {
        let Some(most) = self.s.movables.get(id).map(|m| self.s.numbers.person(m.kind).health) else { return };
        if let Some(m) = self.s.movables.get_mut(id) {
            m.health = (m.health + points * HEALTH_UNIT).min(most.max(m.health));
        }
    }

    /// Makes somebody healthy again.
    pub(crate) fn heal(&mut self, id: MovableId) {
        let Some(health) = self.s.movables.get(id).map(|m| self.s.numbers.person(m.kind).health) else { return };
        if let Some(m) = self.s.movables.get_mut(id) {
            m.health = health;
            units::was_healed(m);
        }
    }
}

const _: () = assert!(HEALTH_UNIT == 1000, "strength is points times thousandths");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithms() {
        assert_eq!(log2_of_hundredths(100), 0);
        assert_eq!(log2_of_hundredths(200), 4096);
        assert_eq!(log2_of_hundredths(51_200), 9 * 4096);
        for n in [110, 1025, 2900, 3333, 98_765, 100_000_000] {
            let exact = (n as f64 / 100.0).log2() * 4096.0;
            assert!((log2_of_hundredths(n) as f64 - exact).abs() < 2.0, "{n}");
        }
        assert!((100..60_000).all(|n| log2_of_hundredths(n) <= log2_of_hundredths(n + 1)));
    }
}
