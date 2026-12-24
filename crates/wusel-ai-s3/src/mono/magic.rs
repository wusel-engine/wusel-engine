// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Better soldiers, and the spell of each people in a fight (`AiPlayer.Magic`,
//! `SummonerTrait`).

use super::Mind;
use super::characters::Habit;
use super::field::{Field, Group, center_of, fights, unit};
use serde::{Deserialize, Serialize};
use wusel_s3::command::Command;
use wusel_s3::geo::{Dir, Pos, at, rings};
use wusel_s3::kinds::{Arm, MovableKind, People};
use wusel_s3::magic::{Influence, MAX_LEVEL, Spell};
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

/// A spell must reach so many.
const FEWEST: usize = 3;
/// Own soldiers so close to enemies are in a fight.
const ENGAGED: i32 = 12;
/// Priests stay so far behind the soldiers.
const BEHIND: i32 = 6;
/// With a spell a fight can be won if the soldiers are so strong already, in percent.
const TURN: i64 = 60;
/// Priests so close can still come.
const WAY: i32 = 40;
/// Nobody casts a spell again where one was cast in this time.
const PAUSE: u32 = 15_000;
/// Mana for so many spells is kept in case of a fight.
const KEPT: u32 = 2;
/// How often a priest thinks of gifts, how far from soldiers of others, and the room they need.
const GIFT_PAUSE: u32 = 5_000;
const SAFE: i32 = 20;
const FREE_TILES: usize = 30;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Magic {
    casts: Vec<(Pos, u32)>,
    next_gift: u32,
}

fn spell_of(people: People) -> Spell {
    match people {
        People::Roman => Spell::Defect,
        People::Egyptian => Spell::IncreaseMorale,
        People::Asian => Spell::MotivateSwordsman,
        People::Amazon => Spell::FreezeFoes,
        // the original does not have these
        People::Viking => Spell::FreezeFoes,
        People::Mayan => Spell::RaiseRank,
        People::Trojan => Spell::Pacify,
        People::RomanFour => Spell::Lightning,
    }
}

/// It works on enemies, not on the own soldiers.
fn is_curse(spell: Spell) -> bool {
    matches!(spell, Spell::Defect | Spell::FreezeFoes | Spell::Pacify | Spell::Lightning)
}

fn is_free(m: &Movable) -> bool {
    unit(m).is_some_and(|u| u.order.is_none() && u.mage.spell.is_none())
}

fn mages<'a>(f: &Field<'a>) -> Vec<&'a Movable> {
    let v = f.s.v;
    v.state().movables.iter().filter(|m| m.player == v.me() && m.kind == MovableKind::Mage && m.visible).collect()
}

impl Mind {
    pub(super) fn command_mages(&mut self, f: &Field, commands: &mut Vec<Command>) {
        let (v, now) = (f.s.v, f.s.v.now());
        let (mana, numbers) = (&v.own().mana, v.numbers());
        // these cost nothing, only enough mana must have been made
        let mut arms = [Arm::Swordsman, Arm::Bowman, Arm::Pikeman].into_iter();
        commands.extend(arms.find(|&arm| mana.can_promote(arm, numbers)).map(|arm| Command::Promote { arm }));
        let mages = mages(f);
        self.magic.casts.retain(|c| c.1 + PAUSE > now);
        let mut free: Vec<&Movable> = mages.iter().copied().filter(|m| is_free(m)).collect();
        let spell = spell_of(v.people());
        let mut left = mana.amount;
        if !free.is_empty() {
            let price = mana.price(spell, numbers);
            for to in self.targets(f, spell).into_iter().filter(|&to| !v.reader().breaks_peace(v.me(), spell, to)) {
                let apart = 2 * numbers.spell(spell).radius;
                if left < price || self.magic.casts.iter().any(|c| c.0.distance(to) <= apart) {
                    continue;
                }
                let near = free.iter().filter(|m| m.pos.distance(to) <= WAY && f.can_go(m.pos, to));
                let Some(mage) = near.min_by_key(|m| (m.pos.distance(to), m.id)).copied() else { continue };
                free.retain(|m| m.id != mage.id);
                left -= price;
                self.magic.casts.push((to, now));
                commands.push(Command::Cast { mage: mage.id, spell, at: to });
            }
        }
        if left == mana.amount {
            self.make_gifts(f, &mut free, commands);
        }
        // behind the soldiers, or at home
        let place = self.front(f).map(|(own, enemy)| behind(own, enemy));
        for m in free {
            let to = place.filter(|&p| f.can_go(m.pos, p)).unwrap_or_else(|| f.refuge(m.pos, m.pos));
            self.post.send(f, m, to, Mode::Walk, BEHIND);
        }
    }

    /// Where a spell would reach enough people in a fight.
    fn targets(&self, f: &Field, spell: Spell) -> Vec<Pos> {
        let (now, magic) = (f.s.v.now(), f.s.v.numbers().spell(spell));
        let mut targets: Vec<(usize, Pos)> = Vec::new();
        for group in f.groups.iter().filter(|g| g.is_armed()) {
            let own = f.soldiers.iter().copied().filter(|m| m.pos.distance(group.center) <= ENGAGED);
            let own: Vec<&Movable> = own.collect();
            if own.is_empty() {
                continue;
            }
            let hits = |influence: Influence, m: &&Movable| !m.influences.has(influence, now);
            let (people, at): (Vec<&Movable>, Pos) = match spell {
                Spell::Defect | Spell::Pacify | Spell::Lightning => {
                    (group.members.iter().copied().filter(|m| m.kind.is_soldier()).collect(), group.center)
                }
                Spell::FreezeFoes => {
                    let hit = |m: &&Movable| hits(Influence::Frozen, m) && m.kind.is_soldier();
                    (group.members.iter().copied().filter(hit).collect(), group.center)
                }
                Spell::MotivateSwordsman => {
                    let hit = |m: &&Movable| {
                        hits(Influence::Motivated, m) && m.kind.arm() == Some(Arm::Swordsman) && fights(m)
                    };
                    let people: Vec<&Movable> = own.into_iter().filter(hit).collect();
                    let at = center_of(&people);
                    (people, at)
                }
                Spell::RaiseRank => {
                    let people: Vec<&Movable> = own.into_iter().filter(|m| m.kind.level() < MAX_LEVEL).collect();
                    let at = center_of(&people);
                    (people, at)
                }
                _ => {
                    let hit = |m: &&Movable| hits(Influence::Morale, m) && !f.is_home(m.pos);
                    let people: Vec<&Movable> = own.into_iter().filter(hit).collect();
                    let at = center_of(&people);
                    (people, at)
                }
            };
            let count = people.iter().filter(|m| m.pos.distance(at) <= magic.radius).count();
            if count >= FEWEST {
                targets.push((count, at));
            }
        }
        targets.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        targets.into_iter().map(|t| t.1).collect()
    }

    /// Too weak, but a priest is close who can change that.
    pub(super) fn can_turn(&self, f: &Field, group: &Group, strength: i64, need: i64) -> bool {
        let v = f.s.v;
        let spell = spell_of(v.people());
        is_curse(spell)
            && group.members.len() >= FEWEST
            && strength * 100 >= need * TURN
            && v.own().mana.can_pay(spell, v.numbers())
            && mages(f).iter().any(|m| m.pos.distance(group.center) <= WAY)
    }

    /// What mana is good for when there is more than the fights need.
    fn make_gifts(&mut self, f: &Field, free: &mut Vec<&Movable>, commands: &mut Vec<Command>) {
        let (v, r, now) = (f.s.v, f.s.v.reader(), f.s.v.now());
        let (mana, numbers) = (&v.own().mana, v.numbers());
        let need = mana.price(Spell::Gifts, numbers) + KEPT * mana.price(spell_of(v.people()), numbers);
        if !self.has(Habit::Summoner) || mana.amount < need || now < self.magic.next_gift {
            return;
        }
        self.magic.next_gift = now + GIFT_PAUSE;
        let radius = numbers.spell(Spell::Gifts).radius;
        let is_safe = |p: Pos| {
            f.groups.iter().filter(|g| g.is_armed()).all(|g| g.center.distance(p) > SAFE)
                && rings(p, 0, radius).filter(|&q| f.is_home(q) && r.has_room(q)).count() >= FREE_TILES
        };
        let found = free.iter().enumerate().find_map(|(i, m)| {
            let around = Dir::ALL.iter().flat_map(|&d| [4, 8, 12].map(|n| m.pos.steps(d, n)));
            let mut places = [m.pos].into_iter().chain(around);
            Some((i, m.id, places.find(|&p| is_safe(p) && f.can_go(m.pos, p))?))
        });
        if let Some((i, mage, at)) = found {
            free.remove(i);
            commands.push(Command::Cast { mage, spell: Spell::Gifts, at });
        }
    }
}

/// A few steps farther away from the enemy than the own soldiers.
fn behind(own: Pos, enemy: Pos) -> Pos {
    let ((x, y), (ex, ey)) = (own.xy(), enemy.xy());
    let distance = own.distance(enemy).max(1);
    at(x + (x - ex) * BEHIND / distance, y + (y - ey) * BEHIND / distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_knows_its_spell_and_the_priest_stays_behind() {
        for people in People::ALL {
            assert!(spell_of(*people).is_known_to(*people), "{people:?}");
        }
        assert_eq!(behind(at(50, 50), at(80, 50)), at(44, 50));
        assert_eq!(behind(at(50, 50), at(50, 50)), at(50, 50));
    }
}
