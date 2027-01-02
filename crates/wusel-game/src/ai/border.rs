// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the groups of soldiers stand that hold its own land: not beside its oldest towers in the middle of it but
//! all around, each at its own piece of the border. As soon as enemies are near a tower, its group goes there.

use super::PlayerAi;
use super::mil::{MilAi, Squad, sk, territory_scores};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::entity::Id;
use std::cmp::Reverse;

// What `Skill::border` is made of. In a war groups all around the border fall one after the other, so the hard ones only
// stand there while there is peace.
/// Its groups stand at the border while there is peace,
const IN_PEACE: i32 = 1;
/// or always.
const ALWAYS: i32 = 2;
/// Some of them stay when the army goes, and together they meet whoever comes.
const HOLDS_HOME: i32 = 4;
/// The whole army gathers at one place before it attacks.
const ONE_PLACE: i32 = 8;

/// So far inside its border a group stands (steps).
const INSIDE: i32 = 5;
/// So far from an enemy's land it stays, and twice as far from his towers.
const APART: i32 = 18;
/// So far from the tower its piece of the border may be.
const REACH: usize = 48;
/// So near to a tower enemies are its business (as in `defence_eval`).
const AROUND: i32 = 32;
/// So strong its groups want to be when they meet enemies, in percent of these.
const TOGETHER: i32 = 140;
/// Enemies so far from the goal of an attack are others than those it is about.
const ELSEWHERE: i32 = 64;
/// A goal of `squad_agent`: the tower, how near enemies and their land are, how strong the enemies.
type Goal = (Id, i64, i64, i32);

impl MilAi {
    /// Its groups stand at the border.
    pub(super) fn at_the_border(g: &Game, pa: &PlayerAi) -> bool {
        let b = pa.skill_if_sturdy(g).border;
        b & ALWAYS != 0 || b & IN_PEACE != 0 && g.peace()
    }

    fn holds_home(g: &Game, pa: &PlayerAi) -> bool {
        pa.skill_if_sturdy(g).border & HOLDS_HOME != 0
    }

    pub(super) fn has_one_place(g: &Game, pa: &PlayerAi) -> bool {
        pa.skill_if_sturdy(g).border & ONE_PLACE != 0
    }

    /// `p` is its own land, near land on foot that is nobody's or a little further from an enemy's: whoever stands in
    /// sight of enemies or of their towers begins a war of his own.
    fn at_border(g: &Game, player: u8, p: Pos, sector: u32) -> bool {
        let w = &g.world;
        let on_foot = |c: Pos| w.inside(c) && !w.blocked(c) && g.tiling().sector(w, c) == sector;
        let theirs = |c: Pos| w.inside(c) && matches!(w.owner_at(c), o if o != 0 && g.enemies(player, o));
        let round = |far: i32| crate::grid::DIRS.iter().map(move |(x, y)| p.offset(x * far, y * far));
        on_foot(p)
            && w.owner_at(p) == player
            && (round(INSIDE).any(|c| on_foot(c) && w.owner_at(c) == 0) || round(APART + INSIDE).any(|c| on_foot(c) && theirs(c)))
            && !(1..=3).any(|k| round(APART * k / 3).any(theirs))
            && !g.mil.towers.keys().filter_map(|id| g.entities.get(*id)).any(|e| e.alive && e.pos.dist(p) < 2 * APART && g.enemies(player, e.owner))
    }

    /// The piece of the border nearest to a tower.
    fn post(g: &Game, player: u8, tower: Id) -> Option<Pos> {
        let flag = Self::ensign(g, tower)?;
        let sector = g.tiling().sector(&g.world, flag);
        let near = Spiral::get().up_to(REACH).iter().step_by(3).map(|s| flag.offset(s.dx.into(), s.dy.into()));
        near.into_iter().find(|&c| Self::at_border(g, player, c, sector))
    }

    /// Where the group of a tower stands.
    pub(super) fn stands_at(&self, g: &Game, player: u8, pa: &PlayerAi, s: &Squad) -> Option<Pos> {
        let flag = Self::ensign(g, s.tower)?;
        if !Self::at_the_border(g, pa) || self.goals.get(&s.tower).is_none_or(|x| x.enemy > 0 && Self::intruders(g, player, x.pos) > 0) {
            return Some(flag);
        }
        let sector = g.tiling().sector(&g.world, flag);
        let here = s.dest.filter(|d| d.dist(flag) <= REACH as i32 && Self::at_border(g, player, *d, sector));
        here.or_else(|| Self::post(g, player, s.tower)).or(Some(flag))
    }

    /// While no enemy is near: the tower furthest from those that have a group (without the one of `but`), and how far
    /// that is. Where an enemy's land begins it counts twice.
    pub(super) fn next_to_guard(&self, g: &Game, player: u8, pa: &PlayerAi, goals: &[Goal], but: Option<usize>) -> Option<(Id, i32)> {
        if !Self::at_the_border(g, pa) {
            return None;
        }
        let others = self.squads.iter().enumerate().filter(|(i, s)| s.kind == sk::DEFENCE && Some(*i) != but);
        let has: Vec<Id> = self.squads.iter().filter(|s| s.kind == sk::DEFENCE).map(|s| s.tower).collect();
        let held: Vec<Pos> = others.filter_map(|(_, s)| self.goals.get(&s.tower)).map(|x| x.pos).collect();
        let mut free: Vec<(i32, Id)> = goals
            .iter()
            .filter(|x| !has.contains(&x.0))
            .filter_map(|x| {
                let at = self.goals.get(&x.0)?.pos;
                let far = held.iter().map(|p| p.dist(at)).min().unwrap_or_else(|| at.dist(pa.base));
                Some((if territory_scores(g, player, at).0 > 0 { 2 * far } else { far }, x.0))
            })
            .collect();
        free.sort_by_key(|x| (Reverse(x.0), x.1));
        free.into_iter().find(|x| Self::post(g, player, x.1).is_some()).map(|x| (x.1, x.0))
    }

    /// How strong the enemies around a place are that have left their own land, when there is no peace.
    fn intruders(g: &Game, player: u8, at: Pos) -> i32 {
        if g.peace() {
            return 0;
        }
        let comes = |p: Pos, owner: u8| g.enemies(player, owner) && g.world.owner_at(p) != owner;
        Self::units(g).near(at, AROUND).filter(|u| comes(u.0, u.1)).map(|u| super::mil::weight(u.3)).sum()
    }

    /// Enemies are in its land: so many groups go where they are strongest that they can stop them together, the
    /// nearest first. Each at its own tower would fall one after the other. True if it holds its home.
    pub(super) fn meet_them(&mut self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        if !Self::holds_home(g, pa) {
            return false;
        }
        let beset = self.goals.iter().filter(|(_, x)| x.enemy > 0).map(|(id, x)| (Self::intruders(g, player, x.pos), Reverse(*id), x.pos));
        let Some((foes, Reverse(tower), at)) = beset.max_by_key(|x| (x.0, x.1)).filter(|x| x.0 > 0) else { return true };
        let strength = |s: &Squad| s.members.iter().filter_map(|m| g.entities.settler(m.0)).map(|s| super::mil::weight(s.stype)).sum::<i32>();
        let (mut there, mut others) = (0, Vec::new());
        for (i, s) in self.squads.iter().enumerate().filter(|(_, s)| s.kind == sk::DEFENCE) {
            if self.goals.get(&s.tower).is_some_and(|x| x.pos.dist(at) <= AROUND) {
                there += strength(s);
            } else if let Some(c) = Self::squad_center(g, s) {
                others.push((c.dist(at), i));
            }
        }
        others.sort_unstable();
        let uid = g.entities.get(tower).map_or(0, |e| e.uid);
        for (_, i) in others {
            if there * 100 >= foes * TOGETHER {
                break;
            }
            there += strength(&self.squads[i]);
            let s = &mut self.squads[i];
            (s.tower, s.tower_uid, s.dest, s.next_visit) = (tower, uid, None, g.tick);
        }
        true
    }

    /// Which groups stay at home while the army goes to `target`: those with enemies near them who are not the ones it
    /// goes to (no more than half of all), or else the one nearest to an enemy. They go wherever one comes
    /// ([`Self::meet_them`]). `None`: it doesn't hold its home.
    pub(super) fn stay_at_home(&self, g: &Game, player: u8, pa: &PlayerAi, target: Pos) -> Option<Vec<usize>> {
        if !Self::holds_home(g, pa) {
            return None;
        }
        let groups = || self.squads.iter().enumerate().filter(|(_, s)| s.kind == sk::DEFENCE);
        let post = |s: &Squad| self.goals.get(&s.tower).map(|x| (x.enemy, x.pos)).or_else(|| Some((0, g.entities.get(s.tower)?.pos))).unwrap_or((0, pa.base));
        let held: Vec<(usize, i32, Pos)> = groups().map(|(i, s)| (i, post(s).0, post(s).1)).collect();
        let mut near: Vec<(i32, usize)> = held.iter().filter(|x| x.1 > 0 && x.2.dist(target) > ELSEWHERE).map(|x| (-x.1, x.0)).collect();
        near.sort_unstable();
        near.truncate((held.len() / 2).max(1));
        if near.is_empty() {
            let towers: Vec<Pos> = g.mil.towers.keys().filter_map(|id| g.entities.get(*id)).filter(|e| e.alive && g.enemies(player, e.owner) && pa.has_seen(g, super::sq_of(e.pos))).map(|e| e.pos).collect();
            let far = |p: Pos| towers.iter().chain([&target]).map(|t| t.dist(p)).min();
            near.extend(held.iter().filter_map(|x| Some((far(x.2)?, x.0))).min());
        }
        Some(near.into_iter().map(|x| x.1).collect())
    }

    /// While no enemy is near: the group that stands closest to another one, and where it is needed more.
    pub(super) fn spread_out(&self, g: &Game, player: u8, pa: &PlayerAi, goals: &[Goal]) -> Option<(usize, Id)> {
        let held: Vec<(usize, Pos)> = (0..self.squads.len())
            .filter(|&i| self.squads[i].kind == sk::DEFENCE)
            .filter_map(|i| Some((i, self.goals.get(&self.squads[i].tower)?.pos)))
            .collect();
        let rests = |i: usize| self.squads[i].status == 4 && g.tick > self.squads[i].guard_since + 75;
        let near = |&(i, p): &(usize, Pos)| held.iter().filter(|o| o.0 != i).map(|o| o.1.dist(p)).min();
        let (near, i) = held.iter().filter(|x| rests(x.0)).filter_map(|x| Some((near(x)?, x.0))).min()?;
        let (tower, far) = self.next_to_guard(g, player, pa, goals, Some(i))?;
        (far > near * 3 / 2 + 10).then_some((i, tower))
    }
}
