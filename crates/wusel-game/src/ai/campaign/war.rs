// SPDX-License-Identifier: GPL-3.0-or-later

//! How the computer players from the middle level on wage war where the rules let them (`Tweaks::computer_tactics`).
//! The army gathers at one place, all of it sets out together, and for as long as the fight lasts it compares itself with
//! whoever stands against it. Bowmen go first and clear the surroundings of a tower; swordsmen wait behind them,
//! where its archers don't reach them, and then take it. An army that is clearly losing goes home, rests, and wants to be
//! stronger the next time.
//!
//! It decides with what these players have always known, and everything about it is here: `mil.rs` only asks
//! ([`MilAi::wages_war`], [`MilAi::can_win`]). Without the rule nobody gets here.

use super::super::PlayerAi;
use super::super::desk::Desk;
use super::super::mil::{MilAi, Squad, sk, weight};
use crate::entity::Id;
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::military::{Class, class_of};
use crate::orders::mv;
use serde::{Deserialize, Serialize};

/// What the army is about ([`War::step`]).
mod step {
    /// Nothing, or what an attack has always been about.
    pub const NONE: u8 = 0;
    /// It gathers,
    pub const GATHERS: u8 = 1;
    /// and at least half of it is there.
    pub const WAITS: u8 = 2;
    /// The bowmen clear the surroundings of the tower.
    pub const CLEARS: u8 = 3;
    /// All go for the tower.
    pub const STORMS: u8 = 4;
    /// Somebody else has ordered this attack: it goes on as it always did.
    pub const ORDERED: u8 = 5;
}

/// What a player knows about its war beside [`super::super::mil::Attack`]. All of it is zero where the rule is off.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct War {
    pub step: u8,
    /// The tick this step began at.
    pub since: u32,
    /// Nobody sets out before this tick,
    pub rests: u32,
    /// for at this one the army was beaten (0: never).
    pub beaten: u32,
    /// Where the enemy is that its places were chosen for,
    pub mark: Pos,
    /// where the bowmen stand, and where the swordsmen.
    pub front: Pos,
    pub rear: Pos,
    /// When they were sent there (0: not yet).
    pub sent: u32,
}

/// What [`super::super::skill::Skill::war`] says, in percent of the enemy's strength.
#[derive(Debug, Clone, Copy)]
struct Plan {
    /// So strong it wants to be to begin,
    sets_out: i64,
    /// and with less than this it turns round.
    gives_up: i64,
    /// So strong its bowmen have to be to clear a place alone (0: all go together).
    bows: i64,
}

/// Ticks between two looks at a fight.
const LOOKS: u32 = 30;
/// Who stands further from his place than the group is wide and this is not there yet.
const ABOUT: i32 = 7;
/// Who stands about elsewhere is sent again after so many ticks.
const AGAIN: u32 = 200;
/// So long it waits for the last ones when half of it is there, and for that half.
const LAST_ONES: u32 = 1200;
const FIRST_ONES: u32 = 6000;
/// It sets out from there with so many percent more than it gives up with: nobody goes only to turn round.
const MORE: i64 = 10;
/// Enemies so near to the tower or to the army are to be cleared first. (The archers of a tower shoot as far.)
const SURROUNDINGS: i32 = 20;
/// The bowmen stand so far from the nearest of them: within their reach.
const SHOOTS: i32 = 11;
/// The swordsmen so far from him, and so far from the tower: out of everybody's.
const BEHIND: i32 = 20;
const OUT_OF_REACH: i32 = 25;
/// Bowmen stand so far from a tower that is stormed.
const COVERS: i32 = 10;
/// Who doesn't stand nearer to the door than this is sent there again.
const DOOR: i32 = 6;
/// The place is clear when those left are worth so many percent of the swordsmen.
const CLEAR: i64 = 15;
/// After so many ticks the swordsmen go all the same,
const CLEARS_FOR: u32 = 1700;
/// and after so many at the same tower all go home.
const STORMS_FOR: u32 = 6000;
/// The enemy has to move so far before they get other places.
const MOVES: i32 = 6;
/// A tower so far away is the goal of a new march, for which they gather again.
const MARCH: i32 = 60;
/// Without one army that goes on from tower to tower (`Skill::whole`) the next one has to be as near as this.
const NEXT: i32 = 40;
/// Those who come after the army belong to it when they are so near.
const JOINS: i32 = 24;
/// After a defeat it rests for so many ticks (three minutes),
const RESTS: u32 = 2520;
/// and the next time it wants so many percent more, one less after each of so many ticks.
const WARY: u32 = 30;
const FORGETS: u32 = 252;

/// Who can take a tower; everybody else shoots or heals.
fn storms(stype: u16) -> bool {
    matches!(class_of(stype), Some(Class::Sw | Class::SL | Class::A))
}

impl PlayerAi {
    /// The numbers it wages war with, if it does it this way.
    fn war(&self, g: &Game) -> Option<Plan> {
        let may = g.tweaks.computer_tactics && self.level >= 2 && !self.classic && !self.is_led() && !g.script.setup.campaign;
        let [sets_out, gives_up, bows] = self.skill().war.map(i64::from);
        (may && sets_out > 0).then_some(Plan { sets_out, gives_up, bows })
    }
}

impl MilAi {
    /// Its turn to look after the attack: ticks until the next one (0: as usual), `None` if it goes on as it always did.
    pub(in crate::ai) fn wages_war(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<u32> {
        let plan = pa.war(g).filter(|_| self.war.step != step::ORDERED)?;
        match self.attack.state {
            0 => (g.tick < self.war.rests).then_some(0),
            1 => {
                self.gather(g, player, pa, plan);
                Some(0)
            }
            _ => {
                self.fight(g, player, pa, plan);
                Some(LOOKS)
            }
        }
    }

    /// The whole army gathers at one place, for a raid, too: one group alone would be beaten.
    pub(in crate::ai) fn goes_as_one(g: &Game, pa: &PlayerAi) -> bool {
        pa.war(g).is_some()
    }

    /// Somebody else has ordered the attack that begins.
    pub(in crate::ai) fn was_ordered(&mut self, g: &Game, pa: &PlayerAi) {
        if pa.war(g).is_some() {
            self.war.step = step::ORDERED;
        }
    }

    /// So many percent more than usual it wants before it sets out: it has been beaten not long ago.
    pub(in crate::ai) fn wary(&self, g: &Game, pa: &PlayerAi) -> i32 {
        let since = g.tick.saturating_sub(self.war.beaten) / FORGETS;
        if self.war.beaten == 0 || pa.war(g).is_none() { 0 } else { WARY.saturating_sub(since) as i32 }
    }

    /// Whether those who would go (at most `limit` groups, 0: all but the guard) are strong enough for what stands at this
    /// place of `owner`. Always true for whoever doesn't ask.
    pub(in crate::ai) fn can_win(&self, g: &Game, player: u8, pa: &PlayerAi, (owner, at): (u8, Pos), limit: i32) -> bool {
        let Some(plan) = pa.war(g) else { return true };
        let whole = pa.skill_if_sturdy(g).whole > 0;
        let stay = if whole { self.stay_at_home(g, player, pa, at) } else { None };
        let groups: Vec<(usize, &Squad)> = self.squads.iter().enumerate().filter(|(_, s)| s.kind == sk::DEFENCE).collect();
        let n = groups.len() as i32;
        let home = pa.dial(super::super::steer::dial::HOME).unwrap_or(if whole { 0 } else { 20 });
        let goes = if stay.is_some() { n } else { n - n * home / 100 - 1 };
        let goes = if limit > 0 && stay.is_none() { goes.min(limit) } else { goes };
        // (as in `send_squads`: those with the most swordsmen)
        let mut groups: Vec<(usize, i64)> = groups.into_iter().filter(|(i, _)| stay.as_ref().is_none_or(|x| !x.contains(i))).map(|(_, s)| (Self::squad_counts(g, s).0, strength(g, s, |_| true))).collect();
        groups.retain(|x| x.0 > 0);
        groups.sort_unstable_by(|a, b| b.cmp(a));
        let mine: i64 = groups.iter().take(goes.max(0) as usize).map(|x| x.1).sum();
        let mine = mine * Self::abroad_and_at_home(g, player, pa, owner)[0];
        mine > 0 && mine * 100 >= Self::defenders(g, player, pa, at) * (plan.sets_out + i64::from(self.wary(g, pa)))
    }

    /// They come to one place near the enemy and set out when nearly all of them are there.
    fn gather(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, plan: Plan) {
        let goal = self.has_target(g, player) || self.find_target(g, player, pa, false);
        if !goal {
            return self.all_home(g, player);
        }
        let Some(middle) = self.middle(g, true) else { return self.turns_round(g, player, pa) };
        if self.war.step == step::NONE {
            (self.war.step, self.war.since) = (step::GATHERS, g.tick);
        }
        let place = self.squads.iter().filter(|s| s.kind == sk::ATTACK).find_map(|s| s.dest).unwrap_or(middle);
        let men: Vec<Pos> = self.squads.iter().filter(|s| s.kind == sk::ATTACK).flat_map(|s| &s.members).filter_map(|m| g.entities.get(m.0)).map(|e| e.pos).collect();
        let near = crate::squad::radius(men.len()) + ABOUT;
        let there = men.iter().filter(|p| p.dist(place) <= near).count();
        if self.war.step == step::GATHERS && there * 2 >= men.len() {
            (self.war.step, self.war.since) = (step::WAITS, g.tick);
        }
        let now = g.tick;
        for s in self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK && now >= s.order_tick + AGAIN) {
            Self::send(g, player, s, place, |_| true, Some(near));
        }
        // (in an agreed peace nobody fights, and nobody goes before it ends)
        if g.peace() {
            return;
        }
        if !self.holds(g, player, pa, middle, plan.gives_up) {
            return self.turns_round(g, player, pa);
        }
        let waits = if self.war.step == step::WAITS { LAST_ONES } else { FIRST_ONES };
        if there * 10 < men.len() * 9 && g.tick < self.war.since + waits {
            return;
        }
        // (they may have got help in the meantime)
        if !self.holds(g, player, pa, self.attack.target_pos, plan.gives_up + MORE) {
            return self.turns_round(g, player, pa);
        }
        self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK).for_each(|s| s.sneaking = false);
        self.attack.state = 3;
        self.goes_for(g);
        self.fight(g, player, pa, plan);
    }

    /// The army has another goal.
    fn goes_for(&mut self, g: &Game) {
        (self.war.step, self.war.since, self.war.sent) = (step::CLEARS, g.tick, 0);
    }

    /// The army is on its way or at the tower.
    fn fight(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, plan: Plan) {
        let Some(middle) = self.middle(g, false) else { return self.turns_round(g, player, pa) };
        if !self.has_target(g, player) {
            let whole = pa.skill_if_sturdy(g).whole > 0;
            let next = self.next_tower(g, player, pa, middle).filter(|x| whole || x.2.dist(middle) <= NEXT);
            let Some((id, uid, at)) = next else { return self.all_home(g, player) };
            (self.attack.target, self.attack.target_uid, self.attack.target_pos) = (id, uid, at);
            if !self.holds(g, player, pa, middle, plan.sets_out.min(100)) {
                return self.all_home(g, player);
            }
            if at.dist(middle) > MARCH {
                return self.marches(g, player, middle);
            }
            self.goes_for(g);
        }
        let [blades, bows] = [true, false].map(|b| self.army_of(g, |t| storms(t) == b));
        // (nobody else can take a tower)
        let swordsmen: usize = self.squads.iter().filter(|s| s.kind == sk::ATTACK).map(|s| Self::squad_counts(g, s).0).sum();
        let late = self.war.step == step::STORMS && g.tick > self.war.since + STORMS_FOR;
        if swordsmen == 0 || late || !self.holds(g, player, pa, middle, plan.gives_up) {
            return self.turns_round(g, player, pa);
        }
        if pa.skill_if_sturdy(g).whole > 0 {
            self.call_the_others(g, player, pa);
            self.others_join(g, player, middle);
        }
        let (target, uid) = (self.attack.target, self.attack.target_uid);
        let door = Self::door(g, target).unwrap_or(self.attack.target_pos);
        let owner = g.entities.get(target).map_or(0, |e| e.owner);
        let [abroad, _] = Self::abroad_and_at_home(g, player, pa, owner);
        let units = Self::units(g);
        let around = units.near(door, SURROUNDINGS).chain(units.near(middle, SURROUNDINGS).filter(|u| u.0.dist(door) > SURROUNDINGS));
        let foes: Vec<(Pos, i64)> = around.filter(|u| g.enemies(player, u.1)).map(|u| (u.0, i64::from(u.2) * Self::abroad_and_at_home(g, player, pa, u.1)[1])).collect();
        let left: i64 = foes.iter().map(|f| f.1).sum();
        if self.war.step != step::STORMS {
            // (those who have begun go on with half as many)
            let enough = plan.bows / if self.war.sent > 0 { 2 } else { 1 };
            let able = bows > 0 && plan.bows > 0 && bows * abroad * 100 >= left * enough;
            // (from afar nobody knows who will stand there)
            let there = middle.dist(door) <= OUT_OF_REACH + ABOUT;
            let clear = there && left * 100 <= blades * abroad * CLEAR;
            if clear || !able || g.tick > self.war.since + CLEARS_FOR {
                (self.war.step, self.war.since, self.war.sent) = (step::STORMS, g.tick, 0);
            }
        }
        let clears = self.war.step != step::STORMS;
        let nearest = foes.iter().map(|f| f.0).min_by_key(|p| (p.dist(middle), p.y, p.x));
        let mark = nearest.filter(|_| clears).unwrap_or(door);
        let moved = self.war.sent == 0 || mark.dist(self.war.mark) > MOVES && g.tick >= self.war.sent + 2 * LOOKS;
        if moved {
            (self.war.mark, self.war.sent) = (mark, g.tick);
            self.war.front = back_from(g, player, mark, middle, if clears { SHOOTS } else { COVERS });
            self.war.rear = if clears {
                let rear = back_from(g, player, mark, middle, BEHIND);
                if rear.dist(door) < OUT_OF_REACH { back_from(g, player, door, middle, OUT_OF_REACH) } else { rear }
            } else {
                door
            };
        }
        let size: usize = self.squads.iter().filter(|s| fights(s)).map(|s| s.members.len()).sum();
        let about = crate::squad::radius(size) + ABOUT;
        let (front, rear) = (self.war.front, self.war.rear);
        // (whoever has run after somebody up to the tower comes back at once, the others stay as they are)
        let strays: Vec<Id> = if clears { self.strays(g, door) } else { Vec::new() };
        if !strays.is_empty() {
            g.ai_cmd(player, Command::MoveUnits { player, ids: strays, to: rear, flags: 0 });
        }
        for s in self.squads.iter_mut().filter(|s| fights(s)) {
            (s.target, s.target_uid) = (target, uid);
            if moved || g.tick >= s.order_tick + AGAIN {
                Self::send(g, player, s, front, |t| !storms(t), (!moved).then_some(about));
                // (whoever is to take the tower has to be at its door)
                Self::send(g, player, s, rear, storms, (!moved).then_some(if clears { about } else { DOOR }));
                s.status = 3;
            }
        }
    }

    /// To a tower that is far away they go as at the beginning, or they would come there one after the other.
    fn marches(&mut self, g: &mut Desk, player: u8, middle: Pos) {
        let place = super::super::mil::sneak_position(g, player, middle, self.attack.target_pos).unwrap_or(middle);
        for s in self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK) {
            s.sneaking = true;
            Self::order(g, player, s, place);
        }
        (self.attack.state, self.war.step) = (1, step::NONE);
    }

    /// Those who have been called after the army ([`Self::call_the_others`]) come to it as a group and fight when they are there.
    fn others_join(&mut self, g: &mut Desk, player: u8, middle: Pos) {
        for s in self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK) {
            let called = !s.sneaking && s.status == 1;
            let here = Self::squad_center(g, s).is_some_and(|c| c.dist(middle) <= JOINS);
            if here {
                if s.sneaking || called {
                    (s.sneaking, s.status, s.order_tick) = (false, 3, 0);
                }
            } else if called || s.sneaking && g.tick >= s.order_tick + AGAIN && !Self::walking(g, s) {
                s.sneaking = true;
                Self::order(g, player, s, middle);
            }
        }
    }

    /// The army is beaten: whoever is left goes home without looking back.
    fn turns_round(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        for s in self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK) {
            let ids: Vec<Id> = s.members.iter().map(|m| m.0).collect();
            g.ai_cmd(player, Command::MoveUnits { player, ids, to: pa.base, flags: mv::FORCED });
            (s.kind, s.sneaking, s.dest, s.order_tick, s.status, s.next_visit) = (sk::HOME, false, Some(pa.base), g.tick, 2, g.tick);
        }
        self.all_home(g, player);
        (self.war.rests, self.war.beaten) = (g.tick + RESTS, g.tick);
    }

    /// The army has so many percent of the strength of those who defend its goal, and of those who are around `here`.
    fn holds(&self, g: &Game, player: u8, pa: &PlayerAi, here: Pos, percent: i64) -> bool {
        let owner = g.entities.get(self.attack.target).map_or(0, |e| e.owner);
        let mine = self.army_of(g, |_| true) * Self::abroad_and_at_home(g, player, pa, owner)[0];
        let theirs = [self.attack.target_pos, here].map(|at| Self::defenders(g, player, pa, at));
        mine * 100 >= theirs[0].max(theirs[1]) * percent
    }

    /// How strong those of the army are who are `one`: while it gathers all of them, later without those who are still coming.
    fn army_of(&self, g: &Game, one: impl Fn(u16) -> bool + Copy) -> i64 {
        self.squads.iter().filter(|s| fights(s) || s.kind == sk::ATTACK && self.attack.state == 1).map(|s| strength(g, s, one)).sum()
    }

    /// Where the one stands who is nearest to the middle of the army (of all who belong to it, or without those who are
    /// still coming).
    fn middle(&self, g: &Game, all: bool) -> Option<Pos> {
        let at: Vec<Pos> = self.squads.iter().filter(|s| fights(s) || all && s.kind == sk::ATTACK).flat_map(|s| &s.members).filter_map(|m| g.entities.get(m.0)).map(|e| e.pos).collect();
        let n = at.len().max(1) as i32;
        let c = Pos::new(at.iter().map(|p| p.x).sum::<i32>() / n, at.iter().map(|p| p.y).sum::<i32>() / n);
        at.into_iter().min_by_key(|p| (p.dist(c), p.y, p.x))
    }

    /// Swordsmen who stand about near a tower that is not cleared yet.
    fn strays(&self, g: &Game, door: Pos) -> Vec<Id> {
        let all = self.squads.iter().filter(|s| fights(s)).flat_map(|s| &s.members).map(|m| m.0);
        let idle = |id: Id| g.unit(id).is_some_and(|u| u.target == 0 && u.attack_until == 0 && u.dest.is_none());
        all.filter(|&id| idle(id) && g.entities.settler(id).is_some_and(|x| storms(x.stype)) && g.entities.get(id).is_some_and(|e| e.pos.dist(door) < SURROUNDINGS)).collect()
    }

    /// Those of a group who are `one` and don't fight go there; with `about` only those who stand about further away.
    fn send(g: &mut Desk, player: u8, s: &mut Squad, to: Pos, one: impl Fn(u16) -> bool, about: Option<i32>) {
        let goes = |id: Id| {
            let (Some(at), Some(u)) = (g.entities.get(id).map(|e| e.pos), g.unit(id)) else { return false };
            let free = u.target == 0 && u.attack_until == 0;
            free && g.entities.settler(id).is_some_and(|x| one(x.stype)) && about.is_none_or(|r| u.dest.is_none() && at.dist(to) > r)
        };
        let ids: Vec<Id> = s.members.iter().map(|m| m.0).filter(|&id| goes(id)).collect();
        if !ids.is_empty() {
            g.ai_cmd(player, Command::MoveUnits { player, ids, to, flags: 0 });
            (s.dest, s.order_tick) = (Some(to), g.tick);
        }
    }
}

/// It belongs to the army and is with it.
fn fights(s: &Squad) -> bool {
    s.kind == sk::ATTACK && !s.sneaking
}

/// How strong those of a group are who are `one`.
fn strength(g: &Game, s: &Squad, one: impl Fn(u16) -> bool) -> i64 {
    s.members.iter().filter_map(|m| g.entities.settler(m.0)).filter(|x| one(x.stype)).map(|x| i64::from(weight(x.stype))).sum()
}

/// A place so many steps from `mark` on the way to where the army is, on foot and not beside an own tower: whoever is sent
/// there would go into it.
fn back_from(g: &Game, player: u8, mark: Pos, army: Pos, steps: i32) -> Pos {
    let far = mark.dist(army);
    if far <= steps {
        return army;
    }
    let c = Pos::new(mark.x + (army.x - mark.x) * steps / far, mark.y + (army.y - mark.y) * steps / far);
    let sector = g.tiling().sector(&g.world, army);
    let towers: Vec<Pos> = g.ai_towers(player).iter().filter_map(|id| g.entities.get(*id)).map(|e| e.pos).filter(|p| p.dist(c) <= 16).collect();
    let on_foot = |p: &Pos| g.world.inside(*p) && !g.world.blocked(*p) && g.tiling().sector(&g.world, *p) == sector;
    Spiral::get().up_to(8).iter().map(|e| c.offset(e.dx.into(), e.dy.into())).find(|p| on_foot(p) && towers.iter().all(|t| t.dist(*p) > 7)).unwrap_or(army)
}
