// SPDX-License-Identifier: GPL-3.0-or-later

//! What the machines of war shoot, and what it does: it hurts whoever stands
//! where it lands, friend or enemy, and breaks buildings of enemies. What the
//! machines do themselves is in [`crate::movable::machine`], how they are made
//! in [`crate::building::machine_hall`]. JSettlers has none of this.

use crate::arena::{BuildingId, Key, MovableId};
use crate::building::Building;
use crate::geo::{Dir, Pos, rings};
use crate::kinds::{Good, HEALTH_UNIT, MovableKind};
use crate::notify::{Notice, Sound};
use crate::numbers::Numbers;
use crate::objects::Effect;
use crate::state::World;
use crate::timer::Task;
use crate::war::Hit;
use serde::{Deserialize, Serialize};

/// How long the dust of a hit is seen.
pub(crate) const DUST_TIME: u32 = 600;

/// A stone, a bolt or a ball in the air, or the sound of a gong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    pub machine: MovableKind,
    pub player: u8,
    pub from: Pos,
    pub to: Pos,
    /// Milliseconds since the start of the game.
    pub since: u32,
    pub lands: u32,
}

impl Shot {
    /// How far it has flown, in thousandths.
    pub fn progress(&self, now: u32) -> u32 {
        let time = self.lands.saturating_sub(self.since).max(1);
        (now.saturating_sub(self.since) as u64 * 1000 / time as u64).min(1000) as u32
    }

    /// What flies; nothing is seen of a gong's sound.
    pub fn good(&self) -> Option<Good> {
        ammunition(self.machine)
    }
}

/// The picture of a machine's ammunition.
pub fn ammunition(machine: MovableKind) -> Option<Good> {
    Some(match machine {
        MovableKind::Catapult => Good::CatapultAmmo,
        MovableKind::Ballista => Good::BallistaAmmo,
        MovableKind::Cannon | MovableKind::PowderThrower => Good::CannonAmmo,
        MovableKind::ArrowThrower => Good::BallistaAmmo,
        MovableKind::StoneThrower => Good::CatapultAmmo,
        _ => return None,
    })
}

impl Building {
    /// How much of it still stands, in thousandths.
    pub fn soundness(&self, numbers: &Numbers) -> u32 {
        let whole = numbers.house(self.kind).health.max(1) as i64;
        ((whole - self.damage as i64) * 1000 / whole).clamp(0, 1000) as u32
    }
}

impl World<'_> {
    /// A machine shoots at a place. It may go wrong, the more the farther it
    /// is.
    pub(crate) fn launch(&mut self, id: MovableId, at: Pos) {
        let Some(m) = self.s.movables.get(id) else { return };
        let (machine, player, from) = (m.kind, m.player, m.pos);
        let Some(&numbers) = self.s.numbers.machine_kind(machine) else { return };
        let (distance, range) = (from.distance(at), self.s.numbers.person(machine).range.max(1));
        let wrong = (numbers.scatter * distance + range / 2) / range;
        let aside = (self.s.rng.range(-wrong, wrong), self.s.rng.range(-wrong, wrong));
        let to = Some(at.plus(aside)).filter(|&p| self.g.inside(p)).unwrap_or(at);
        let hits = numbers.hit_chance >= 100 || self.s.rng.chance(numbers.hit_chance, 100);
        let to = if hits { to } else { self.beside(to) };
        let (now, time) = (self.s.now, numbers.flight * from.distance(to) as u32);
        let key = self.s.war.shots.add(Shot { machine, player, from, to, since: now, lands: now + time });
        self.s.timer.add(Task::Shot(key), time);
        self.notify(Notice::Sound { sound: Sound::Fires(machine), at: from });
    }

    /// A place close to `p`, but beside the building that stands there.
    fn beside(&mut self, p: Pos) -> Pos {
        const FARTHEST: i32 = 20;
        let dir = Dir::ALL[self.s.rng.below(6) as usize];
        let least = self.s.rng.range(2, 3);
        let building = self.building_at(p);
        let is_beside = |q: &Pos| self.g.inside(*q) && (building.is_none() || self.building_at(*q) != building);
        (least..FARTHEST).map(|steps| p.steps(dir, steps)).find(is_beside).unwrap_or(p)
    }

    /// Mends what is broken a little, if the numbers say so. `period`: the time
    /// since the last call.
    pub(crate) fn mend_buildings(&mut self, period: u32) {
        let time = self.s.numbers.building_mend;
        if time == 0 {
            return;
        }
        let mended = (HEALTH_UNIT as u32 * period / time).max(1) as i32;
        for id in self.s.buildings.ids::<BuildingId>() {
            if let Some(b) = self.s.buildings.get_mut(id).filter(|b| b.damage > 0) {
                b.damage = (b.damage - mended).max(0);
            }
        }
    }

    pub(crate) fn shot_lands(&mut self, key: Key) {
        let Some(shot) = self.s.war.shots.remove(key) else { return };
        let Shot { machine, player, from, to, .. } = shot;
        let Some(&numbers) = self.s.numbers.machine_kind(machine) else { return };
        self.put_effect(to, Effect::Dust, player, DUST_TIME);
        let hurt = rings(to, 0, numbers.radius).filter_map(|p| self.movable_at(p)).filter(|m| self.is_target(m));
        let hurt: Vec<MovableId> = hurt.map(|m| m.id).collect();
        for id in hurt {
            self.hit_movable(id, Hit { strength: numbers.damage_people * HEALTH_UNIT, magic: 100, player, from, by: None });
        }
        if let Some(building) = self.building_at(to) {
            let strength = self.s.numbers.person(machine).damage * HEALTH_UNIT;
            self.break_building(building, Hit { strength, magic: 100, player, from, by: None });
        }
    }

    /// Breaks a part of a building, unless it belongs to a friend. In the end
    /// it falls down, and whoever is inside has to go.
    pub(crate) fn break_building(&mut self, id: BuildingId, hit: Hit) {
        let Some(b) = self.s.buildings.get(id) else { return };
        let (owner, kind) = (b.player, b.kind);
        if self.same_team(owner, hit.player) {
            return;
        }
        self.notify_hit(owner, hit.player, hit.from);
        let whole = self.s.numbers.house(kind).health;
        let Some(b) = self.s.buildings.get_mut(id) else { return };
        b.damage = b.damage.saturating_add(hit.strength);
        if b.damage >= whole {
            self.destroy_building(id, Some(hit.player));
        }
    }
}
