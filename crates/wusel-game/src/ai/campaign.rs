// SPDX-License-Identifier: GPL-3.0-or-later

//! One large attack instead of many small ones (`Skill::whole`): it sets out only when it is strong enough, then with
//! all but its smallest guard. The army has one goal at a time. When that is taken it goes on to the next tower from
//! there, as long as it is stronger than whoever stands around it; who has been trained in the meantime comes after
//! it in a group. It turns round as a whole, when it is clearly weaker.

use super::PlayerAi;
use super::desk::Desk;
use super::mil::{MilAi, Squad, sk};
use super::seats::worth;
use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;

/// So near to a tower count those who defend it.
const AROUND: i32 = 32;
/// It gives up what it has begun when it has fewer than so many percent of what stands there.
const GIVES_UP: i64 = 50;
/// Ticks between two looks for somebody who can follow, and the fewest of them.
const FOLLOWS: u32 = 840;
const GROUP: usize = 10;
/// Ticks after which it is content with one percent less, down to four fifths.
const LOSES_PATIENCE: u32 = 1700;
/// An order is given again after so many ticks, as in every attack.
const AGAIN: u32 = 1000;

impl MilAi {
    /// How well this player's fighters fight abroad and those of `owner` at home. Nobody fights well abroad in the
    /// first hour: against whoever has provoked it only their numbers count.
    fn abroad_and_at_home(g: &Game, player: u8, pa: &PlayerAi, owner: u8) -> [i64; 2] {
        if pa.provoked_by(g) == Some(owner) { [1, 1] } else { [g.offence(player).into(), g.defence(owner).into()] }
    }

    /// How strong the army is: each by his kind.
    fn army(&self, g: &Game) -> i64 {
        let of = |s: &Squad| s.members.iter().filter_map(|m| Some((g.entities.get(m.0)?.owner, g.entities.settler(m.0)?))).map(|(o, s)| i64::from(worth(g, o, s.stype))).sum::<i64>();
        self.squads.iter().filter(|s| s.kind == sk::ATTACK).map(of).sum::<i64>()
    }

    /// The same of those who defend a place, in towers and beside them.
    fn defenders(g: &Game, player: u8, pa: &PlayerAi, at: Pos) -> i64 {
        let near = |p: Pos| p.dist(at) <= AROUND;
        let one = |owner: u8, stype: u16| i64::from(worth(g, owner, stype)) * Self::abroad_and_at_home(g, player, pa, owner)[1];
        let outside: i64 = Self::units(g).near(at, AROUND).filter(|u| g.enemies(player, u.1)).map(|u| one(u.1, u.3)).sum();
        let towers = g.mil.towers.iter().filter_map(|(&id, t)| g.entities.get(id).filter(|e| e.alive && e.uid == t.uid && near(e.pos) && g.enemies(player, e.owner)).map(|e| (e.owner, t)));
        let inside: i64 = towers.flat_map(|(owner, t)| t.slots.iter().filter_map(move |&u| g.entities.settler(u).map(|s| one(owner, s.stype)))).sum();
        let fire: i64 = Self::fire(g, player, at, AROUND).into_iter().map(|(owner, s, _)| s * Self::abroad_and_at_home(g, player, pa, owner)[1]).sum();
        outside + inside + fire
    }

    fn army_centre(&self, g: &Game) -> Option<Pos> {
        let at: Vec<Pos> = self.squads.iter().filter(|s| s.kind == sk::ATTACK).flat_map(|s| &s.members).filter_map(|m| g.entities.get(m.0)).map(|e| e.pos).collect();
        let n = at.len() as i32;
        (n > 0).then(|| Pos::new(at.iter().map(|p| p.x).sum::<i32>() / n, at.iter().map(|p| p.y).sum::<i32>() / n))
    }

    /// The nearest tower of an enemy that can be reached from there.
    fn next_tower(&self, g: &Game, player: u8, pa: &PlayerAi, from: Pos) -> Option<(Id, u32, Pos)> {
        let sector = g.tiling().sector(&g.world, from);
        let all = g.mil.towers.iter().map(|(&id, t)| (id, t.uid)).chain(Self::enemy_seats(g, player, pa));
        let there = all.filter_map(|(id, uid)| g.entities.get(id).filter(|e| e.alive && e.uid == uid).map(|e| (id, e)));
        there
            .filter(|(_, e)| g.enemies(player, e.owner) && pa.has_seen(g, super::sq_of(e.pos)))
            .filter(|(id, _)| Self::ensign(g, *id).is_some_and(|f| g.tiling().sector(&g.world, f) == sector))
            .min_by_key(|(id, e)| (e.pos.dist(from), *id))
            .map(|(id, e)| (id, e.uid, e.pos))
    }

    /// So many percent of its enemy's strength it wants before it sets out: less and less when it has been at home for
    /// long, or two that are equally strong would stand opposite each other for ever.
    pub(super) fn enough(g: &Game, pa: &PlayerAi) -> i32 {
        let since = g.tick.saturating_sub(pa.waits(g).max(g.peace_ends())) / LOSES_PATIENCE;
        let whole = pa.skill_if_sturdy(g).whole;
        whole - (since as i32).min(whole / 5)
    }

    /// Whether the army that would go is strong enough for one that wants so many percent: against all of them that
    /// are outside, wherever they are, and those in the towers there.
    pub(super) fn is_enough(&self, g: &Game, player: u8, pa: &PlayerAi, (owner, at): (u8, Pos), percent: i32) -> bool {
        let strength = |s: &Squad| s.members.iter().filter_map(|m| g.entities.settler(m.0)).map(|s| i64::from(worth(g, player, s.stype))).sum::<i64>();
        let at_home = self.stay_at_home(g, player, pa, at);
        let goes = |i: usize| at_home.as_ref().is_none_or(|x| !x.contains(&i));
        let mut squads: Vec<i64> = (0..self.squads.len()).filter(|&i| goes(i)).map(|i| &self.squads[i]).filter(|s| s.kind == sk::DEFENCE && Self::squad_counts(g, s).0 > 0).map(strength).collect();
        squads.sort_unstable();
        let stay = usize::from(at_home.is_none());
        let [abroad, home] = Self::abroad_and_at_home(g, player, pa, owner);
        let mine: i64 = squads.iter().skip(stay).sum::<i64>() * abroad;
        let outside: i64 = Self::units(g).iter().filter(|u| u.1 == owner && u.0.dist(at) > AROUND).map(|u| i64::from(worth(g, owner, u.3)) * home).sum();
        let theirs = Self::defenders(g, player, pa, at) + outside;
        mine * 100 >= theirs * i64::from(percent) && mine > 0
    }

    /// The army is on its way.
    pub(super) fn campaign(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let swordsmen: usize = self.squads.iter().filter(|s| s.kind == sk::ATTACK).map(|s| Self::squad_counts(g, s).0).sum();
        let Some(centre) = self.army_centre(g).filter(|_| swordsmen > 0) else {
            return self.all_home(g, player);
        };
        let begun = Self::tower_valid(g, self.attack.target, self.attack.target_uid) && g.entities.get(self.attack.target).is_some_and(|e| g.enemies(player, e.owner));
        let mut percent = GIVES_UP;
        if !begun {
            let Some((id, uid, pos)) = self.next_tower(g, player, pa, centre) else {
                return self.all_home(g, player);
            };
            (self.attack.target, self.attack.target_uid, self.attack.target_pos) = (id, uid, pos);
            percent = 100;
        }
        let owner = g.entities.get(self.attack.target).map_or(0, |e| e.owner);
        let mine = self.army(g) * Self::abroad_and_at_home(g, player, pa, owner)[0];
        let theirs = Self::defenders(g, player, pa, self.attack.target_pos);
        if mine * 100 < theirs * percent {
            return self.all_home(g, player);
        }
        self.call_the_others(g, player, pa);
        let (now, target, uid) = (g.tick, self.attack.target, self.attack.target_uid);
        let Some(door) = Self::way_to(g, player, target) else { return };
        for i in 0..self.squads.len() {
            let s = &self.squads[i];
            if s.kind != sk::ATTACK || s.members.is_empty() {
                continue;
            }
            let away = !Self::walking(g, s) && Self::squad_center(g, s).is_some_and(|c| c.dist(door) > 6);
            if (s.target, s.target_uid) != (target, uid) || away || now.saturating_sub(s.order_tick) > AGAIN {
                let s = &mut self.squads[i];
                (s.target, s.target_uid, s.sneaking) = (target, uid, false);
                Self::order(g, player, s, door);
                s.status = 3;
            }
        }
    }

    /// Those who are at home follow when they are a group that counts; the guard stays.
    fn call_the_others(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        if g.tick < self.attack.next_check {
            return;
        }
        self.attack.next_check = g.tick + FOLLOWS;
        let size = |s: &Squad| Self::squad_counts(g, s);
        let mut home: Vec<(usize, usize)> = (0..self.squads.len()).filter(|&i| self.squads[i].kind == sk::DEFENCE).map(|i| (size(&self.squads[i]), i)).map(|(c, i)| (c.0 + c.1, i)).collect();
        home.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        if let Some(stay) = self.stay_at_home(g, player, pa, self.attack.target_pos) {
            home.retain(|x| !stay.contains(&x.1));
        } else {
            home.pop();
        }
        if home.iter().map(|x| x.0).sum::<usize>() < GROUP {
            return;
        }
        for (_, i) in home {
            let s = &mut self.squads[i];
            (s.kind, s.sneaking, s.status, s.next_visit) = (sk::ATTACK, false, 1, g.tick);
            // (the order comes with that of all others)
            (s.target, s.target_uid) = (0, 0);
        }
    }
}
