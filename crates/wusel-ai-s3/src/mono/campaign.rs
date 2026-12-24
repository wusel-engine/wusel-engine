// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Attacks on towers (`AiPlayer.Campaign`, `AiPlayer.Superiority`, `WavesTrait`), and those from
//! two sides at once (`PincerTrait`).

use super::Mind;
use super::characters::Habit;
use super::field::{CLEARANCE, Field, Fort, center_of, is_infantry, without};
use super::strikes::{ids, those};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_ai::chance::Chance;
use wusel_ai::s3::MINUTE;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::geo::{Pos, at, rings};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{Arm, BuildingKind, MovableKind};
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;
use wusel_s3::path::sine;

/// They wait for each other so long, and whoever is so close is there.
const GATHER: u32 = 60_000;
const NEAR: i32 = 10;
/// So far beyond the reach of a tower they wait once more.
const SAFE: i32 = 4;
const CLOSE: i32 = 5;
/// On the way there they may be a little weaker than when they set out.
const SLACK: u32 = 85;
/// A tower that was too strong is left alone for so long, and its owner for longer, if the player
/// had to come there to see how strong they are.
const LEFT_ALONE: u32 = 60_000;
const BEATEN: u32 = 4 * MINUTE;
/// Of all who are not in towers so many must go, in percent of those the character would send. A
/// few of many would only be killed one after the other.
const MOST_OF_THEM: usize = 70;
/// So far away a tower counts as twice as well defended.
const FAR: i64 = 30;
/// Towers closer to the own ones than this are attacked first, or those not much farther away than
/// the nearest one. Who does not see everything would find those deep in the land of an enemy badly
/// defended, for nobody there has been seen.
const REACH: i32 = 60;
const BEHIND: i32 = 20;
/// From this time on whoever has so many times the army of an enemy attacks anyway, and looks
/// for that so often.
const LATE: u32 = 60 * MINUTE;
const SUPERIOR: u32 = 200;
const SUPERIOR_PAUSE: u32 = 5 * MINUTE;
/// A calm or an attack of [`Habit::Waves`] may be longer or shorter by so much, in percent.
const JITTER: u32 = 25;

/// Fewest soldiers for an attack from two sides, and of them, in percent, those in front.
const PINCER: usize = 4;
const FEINT: usize = 35;
const FEWEST_IN_FRONT: usize = 2;
/// So many more come along, in percent.
const EXTRA: usize = 50;
/// 110 degrees, of 65536 for a full turn, and how far from the tower.
const FLANK: u32 = 20_025;
const FLANK_DISTANCE: i32 = 14;
/// The others come so much later than those in front.
const DELAY: u32 = 8_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Step {
    /// All meet at the own tower, or go around the enemy to this place first.
    Gather(Option<Pos>),
    /// Those who come from the side go to their place.
    Stage(Pos),
    /// Since then all go to a place just outside of the reach of the arrows, and wait for the last.
    Close(u32),
    /// Those in front have begun at this time.
    Feint(u32),
    Attack,
}

/// Soldiers on their way to a tower.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Campaign {
    target: BuildingId,
    owner: u8,
    /// Those who come from the front, and those who come from the side.
    front: Vec<MovableId>,
    side: Vec<MovableId>,
    rally: Pos,
    /// Where those from the side begin.
    flank: Option<Pos>,
    step: Step,
    since: u32,
    /// Given up on the way below this ratio.
    abort: u32,
    /// Enemies the player had killed when the attack began.
    kills: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct War {
    campaign: Option<Campaign>,
    /// Towers that are left alone, and until when, and the same of players.
    spared: BTreeMap<BuildingId, u32>,
    beaten_by: BTreeMap<u8, u32>,
    /// Of [`Habit::Waves`]: whether it attacks now, and until when that is so.
    attacks: bool,
    turn: u32,
    next_superior: u32,
}

impl War {
    pub fn is_on(&self) -> bool {
        self.campaign.is_some()
    }

    /// Where the soldiers go, and where they are.
    pub(super) fn force(&self, f: &Field) -> Option<(Pos, Pos)> {
        let campaign = self.campaign.as_ref()?;
        let target = f.s.v.state().buildings.get(campaign.target)?.door();
        let front: Vec<&Movable> = f.soldiers.iter().copied().filter(|m| campaign.front.contains(&m.id)).collect();
        (!front.is_empty()).then(|| (center_of(&front), target))
    }
}

/// What the soldiers meet at a tower: those inside, those around it, and arrows from others.
fn defence(f: &Field, fort: &Fort) -> i64 {
    let door = fort.b.door();
    let near = f.groups.iter().filter(|g| g.is_armed() && g.center.distance(door) <= CLEARANCE);
    let others = f.forts.iter().filter(|o| o.b.id != fort.b.id && o.b.pos.distance(door) <= f.tower_range());
    let castle = if fort.b.kind == BuildingKind::Castle { 2 } else { 1 };
    (fort.infantry + fort.bows) * castle
        + near.map(|g| g.strength).sum::<i64>()
        + others.map(|o| o.bows).sum::<i64>()
}

impl Mind {
    /// Goes on with the attack there is.
    pub(super) fn follow_campaign(&mut self, f: &Field, free: &mut Vec<&Movable>) {
        self.war.spared.retain(|_, until| *until > f.s.v.now());
        self.war.beaten_by.retain(|_, until| *until > f.s.v.now());
        let Some(mut campaign) = self.war.campaign.take() else { return };
        let (front, side) = (those(free, &campaign.front), those(free, &campaign.side));
        let all: Vec<&Movable> = front.iter().chain(&side).copied().collect();
        // it is ours now, or gone, or somebody else was faster
        let fort = f.forts.iter().find(|fort| fort.b.id == campaign.target && fort.b.player == campaign.owner);
        let Some(fort) = fort else { return };
        if !all.iter().any(|m| is_infantry(m)) {
            return self.is_beaten(f, campaign.owner);
        }
        let door = fort.b.door();
        let now = f.s.v.now();
        let strength = f.sum(&all, door);
        let mut need = defence(f, fort);
        if campaign.step != Step::Attack {
            campaign.kills = f.s.v.own().statistics.kills;
        } else if !f.s.v.sees_all() {
            // nobody sees who is left in a tower, but everybody can count the dead
            let dead = i64::from(f.s.v.own().statistics.kills.saturating_sub(campaign.kills));
            need -= (dead * fort.infantry / fort.swords.max(1)).min(fort.infantry);
        }
        let ratio = if campaign.step == Step::Attack { self.character.strikes.retreat } else { campaign.abort };
        if strength < need * i64::from(ratio) / 100 {
            let center = center_of(&all);
            let mode = if campaign.step == Step::Attack && !super::tried(1) { Mode::Walk } else { Mode::Attack };
            self.post.send_all(f, &all, f.refuge(center, door), mode, CLOSE);
            self.war.spared.insert(campaign.target, now + LEFT_ALONE);
            self.is_beaten(f, campaign.owner);
            without(free, &all);
            return;
        }
        (campaign.front, campaign.side) = (ids(&front), ids(&side));
        let are_at = |members: &[&Movable], p: Pos| members.iter().all(|m| m.pos.distance(p) <= NEAR);
        campaign.step = match campaign.step {
            Step::Gather(around) => {
                let is_late = now >= campaign.since + GATHER;
                let is_there = around.map_or(are_at(&front, campaign.rally), |p| are_at(&side, p));
                match campaign.flank {
                    _ if !is_there && !is_late => Step::Gather(around),
                    Some(flank) if !side.is_empty() => Step::Stage(flank),
                    _ if super::tried(16384) => Step::Close(now),
                    _ => Step::Attack,
                }
            }
            Step::Close(since) => {
                let place = short_of(f, campaign.rally, door);
                let there = all.iter().filter(|m| m.pos.distance(door) <= place.distance(door) + NEAR).count();
                let is_there = there * 100 >= all.len() * MOST_OF_THEM;
                if is_there || now >= since + GATHER { Step::Attack } else { Step::Close(since) }
            }
            Step::Stage(flank) => {
                let is_there = are_at(&front, campaign.rally) && are_at(&side, flank);
                match is_there || now >= campaign.since + 2 * GATHER {
                    true if front.is_empty() || side.is_empty() => Step::Attack,
                    true => Step::Feint(now),
                    false => Step::Stage(flank),
                }
            }
            Step::Feint(since) if now < since + DELAY && !front.is_empty() => Step::Feint(since),
            _ => Step::Attack,
        };
        let (ahead, aside) = match campaign.step {
            Step::Gather(around) => (campaign.rally, around.unwrap_or(campaign.rally)),
            Step::Close(_) => [short_of(f, campaign.rally, door); 2].into(),
            Step::Stage(flank) => (campaign.rally, flank),
            Step::Feint(_) => (door, campaign.flank.unwrap_or(door)),
            Step::Attack => (door, door),
        };
        self.post.send_all(f, &front, ahead, Mode::Attack, CLOSE);
        self.post.send_all(f, &side, aside, Mode::Attack, CLOSE);
        without(free, &all);
        self.war.campaign = Some(campaign);
    }

    fn is_beaten(&mut self, f: &Field, by: u8) {
        if !f.s.v.sees_all() {
            self.war.beaten_by.insert(by, f.s.v.now() + BEATEN);
        }
    }

    /// Whether this is a time for attacks.
    fn is_in_the_mood(&mut self, now: u32) -> bool {
        if now < self.level().calm * MINUTE {
            return false;
        }
        if !self.has(Habit::Waves) {
            return true;
        }
        if now >= self.war.turn {
            let is_first = self.war.turn == 0;
            self.war.attacks = !is_first && !self.war.attacks;
            let (calm, attack) = self.character.waves;
            let seconds = if self.war.attacks { attack } else { calm };
            let mut chance = Chance(self.chance);
            let percent = 100 - JITTER + chance.below(2 * JITTER as usize + 1) as u32;
            self.chance = chance.0;
            self.war.turn = now + seconds * 10 * percent;
        }
        self.war.attacks
    }

    pub(super) fn begin_campaign<'a>(&mut self, f: &Field<'a>, free: &mut Vec<&'a Movable>) {
        // Who does not see everything takes everybody to be weak in the beginning, and nobody comes
        // for the soldiers who die before there is a barrack.
        let has_new = f.s.v.sees_all() || f.s.census.finished[BuildingKind::Barrack] > 0;
        if super::tried(32) {
            return;
        }
        let is_time = self.is_in_the_mood(f.s.v.now()) && has_new;
        if self.war.campaign.is_some() || f.groups.iter().any(|g| g.invades && g.is_armed()) {
            return;
        }
        let mut ready = free.clone();
        self.reserve(f, &mut ready, None);
        if (is_time && self.attack_weakest(f, &ready)) || self.attack_inferior(f, free) {
            let campaign = self.war.campaign.iter();
            let taken: Vec<MovableId> = campaign.flat_map(|c| c.front.iter().chain(&c.side).copied()).collect();
            free.retain(|m| !taken.contains(&m.id));
        }
    }

    /// The strength of everybody in the army, in and out of towers, abroad.
    fn army(&self, f: &Field) -> i64 {
        let v = f.s.v;
        let own = v.state().movables.iter().filter(|m| m.player == v.me() && m.kind.is_soldier());
        own.map(|m| f.strength(m, Pos::new(-1, -1))).sum()
    }

    /// The same of an enemy, as far as the player knows.
    fn army_of(&self, f: &Field, player: u8) -> i64 {
        let v = f.s.v;
        if v.sees_all() {
            let theirs = v.state().movables.iter().filter(|m| m.player == player && m.kind.is_soldier());
            return theirs.map(|m| f.strength(m, Pos::new(-1, -1))).sum();
        }
        i64::from(v.soldiers_of(player)) * f.new_soldier(MovableKind::soldier(Arm::Swordsman, 0))
    }

    /// Enemies the whole army is strong enough for, as this character sees it.
    pub(super) fn inferior(&self, f: &Field) -> Vec<u8> {
        let ratio = i64::from(self.careful(self.character.campaigns.army));
        let army = self.army(f);
        let is_weaker = |p: u8| ratio == 0 || army * 100 >= self.army_of(f, p) * ratio;
        f.s.v.enemies().filter(|&p| !self.war.beaten_by.contains_key(&p) && is_weaker(p)).collect()
    }

    /// Enemies whose soldiers can be met away from home. Who does not see everything sees a few of
    /// them, goes there and finds all the others, and at home everybody is twice as strong.
    pub(super) fn beatable(&self, f: &Field) -> Vec<u8> {
        if f.s.v.sees_all() {
            return f.s.v.enemies().collect();
        }
        let army = self.army(f);
        let is_weaker = |p: u8| army >= self.army_of(f, p) && !self.war.beaten_by.contains_key(&p);
        f.s.v.enemies().filter(|&p| is_weaker(p)).collect()
    }

    /// The tower that is worst defended, not too far away.
    fn attack_weakest(&mut self, f: &Field, ready: &[&Movable]) -> bool {
        let campaigns = self.character.campaigns;
        let infantry: Vec<&Movable> = ready.iter().copied().filter(|m| is_infantry(m)).collect();
        if infantry.len() < campaigns.fewest {
            return false;
        }
        let enemies = self.inferior(f);
        let center = center_of(&infantry);
        let mut targets: Vec<(i64, Pos, &Fort)> = Vec::new();
        let is_enemy = |fort: &&Fort| enemies.contains(&fort.b.player);
        let nearest = f.forts.iter().filter(is_enemy).map(|fort| f.to_tower(fort.b.door())).min();
        let far = if campaigns.reach > 0 { campaigns.reach } else { REACH.max(nearest.unwrap_or(0) + BEHIND) };
        for fort in f.forts.iter().filter(is_enemy) {
            let door = fort.b.door();
            let distance = f.to_tower(door);
            if self.war.spared.contains_key(&fort.b.id) || distance > far {
                continue;
            }
            // in thousands of what a soldier can do
            let score = (defence(f, fort) + 1000) * (FAR + i64::from(distance)) / FAR;
            targets.push((score, door, fort));
        }
        targets.sort_by_key(|t| (t.0, t.1));
        let (ratio, abort) = (self.careful(campaigns.ratio), self.careful(campaigns.abort) * SLACK / 100);
        for (_, door, fort) in targets.into_iter().take(4) {
            if f.can_go(center, door)
                && f.is_way_free(self.rally(f, door), door)
                && self.march(f, fort, ready, &infantry, (ratio, abort))
            {
                return true;
            }
        }
        false
    }

    /// Late in a match whoever is far superior brings it to an end.
    fn attack_inferior(&mut self, f: &Field, free: &[&Movable]) -> bool {
        let now = f.s.v.now();
        if now < LATE || now < self.war.next_superior {
            return false;
        }
        self.war.next_superior = now + SUPERIOR_PAUSE;
        let army = self.army(f);
        let mut enemies: Vec<(i64, u8)> = f.s.v.enemies().map(|p| (self.army_of(f, p), p)).collect();
        enemies.sort_unstable();
        let infantry: Vec<&Movable> = free.iter().copied().filter(|m| is_infantry(m)).collect();
        for (theirs, player) in enemies {
            if army * 100 < theirs * i64::from(SUPERIOR) {
                break;
            }
            let mut forts: Vec<&Fort> = f.forts.iter().filter(|fort| fort.b.player == player).collect();
            forts.sort_by_key(|fort| (defence(f, fort), f.to_tower(fort.b.pos), fort.b.id));
            for fort in forts.into_iter().take(4) {
                if self.march(f, fort, free, &infantry, (SUPERIOR, 100)) {
                    return true;
                }
            }
        }
        false
    }

    /// The own tower from which the way is shortest.
    fn rally(&self, f: &Field, target: Pos) -> Pos {
        let doors = f.towers.iter().map(|b| b.door()).filter(|&door| f.can_go(door, target));
        doors.min_by_key(|door| (door.distance(target), *door)).unwrap_or(f.s.census.center)
    }

    /// Sends enough soldiers to a tower; false when there are not enough. `ratios`: to begin, and
    /// to go on.
    fn march(&mut self, f: &Field, fort: &Fort, ready: &[&Movable], infantry: &[&Movable], ratios: (u32, u32)) -> bool {
        let campaigns = self.character.campaigns;
        let door = fort.b.door();
        let need = defence(f, fort).max(1);
        let Some(mut chosen) = f.muster(infantry, door, ratios.0, campaigns.fewest, |_| need) else { return false };
        let rally = self.rally(f, door);
        let mut others: Vec<&Movable> = ready.iter().copied().filter(|m| f.can_go(m.pos, door)).collect();
        without(&mut others, &chosen);
        others.sort_unstable_by_key(|m| (m.pos.distance(rally), m.id));
        let count = others.len() * campaigns.commit as usize / 100;
        chosen.extend(others.drain(..count));
        if chosen.len() * 10_000 < f.soldiers.len() * campaigns.commit as usize * MOST_OF_THEM {
            return false;
        }
        let mut campaign = Campaign {
            target: fort.b.id,
            owner: fort.b.player,
            front: ids(&chosen),
            side: Vec::new(),
            rally,
            flank: None,
            step: Step::Gather(None),
            since: f.s.v.now(),
            abort: ratios.1,
            kills: f.s.v.own().statistics.kills,
        };
        if self.has(Habit::Pincer)
            && chosen.len() >= PINCER
            && let Some((flank, around)) = self.flank(f, door, rally)
        {
            others.truncate((chosen.len() * EXTRA).div_ceil(100));
            chosen.extend(others);
            chosen.sort_unstable_by_key(|m| (m.pos.distance(rally), m.id));
            let front = (chosen.len() * FEINT / 100).max(FEWEST_IN_FRONT);
            // the door is broken from both sides, but only foot soldiers can do that
            campaign.front = ids(&chosen[..front]);
            campaign.side = ids(&chosen[front..]);
            campaign.flank = Some(flank);
            campaign.step = Step::Gather(Some(around));
        }
        self.war.campaign = Some(campaign);
        true
    }

    /// Where those from the side begin, and a place on their way around: on the side with fewer
    /// enemies.
    fn flank(&mut self, f: &Field, door: Pos, rally: Pos) -> Option<(Pos, Pos)> {
        let mut chance = Chance(self.chance);
        let first = chance.one_in(2);
        self.chance = chance.0;
        let distance = FLANK_DISTANCE.max(f.bow_range() + 3);
        let length = rally.distance(door);
        let side = |is_left: bool| {
            let angle = |a: u32| if is_left { a } else { 65_536 - a };
            let flank = open_place(f, turned(door, rally, angle(FLANK), distance), rally)?;
            let away = ((length + distance) / 2).max(distance + 4);
            let around = open_place(f, turned(door, rally, angle(FLANK / 2), away), rally)?;
            let is_near = |p: Pos| p.distance(flank) <= CLEARANCE || p.distance(around) <= CLEARANCE;
            let danger: i64 = f.groups.iter().filter(|g| is_near(g.center)).map(|g| g.strength).sum();
            let towers: i64 = [flank, around].map(|p| f.fire(p)).iter().sum();
            Some((danger + towers, flank, around))
        };
        let sides = [side(first), side(!first)];
        sides.into_iter().flatten().min_by_key(|s| s.0).map(|s| (s.1, s.2))
    }
}

/// The place so far from `center` that is seen from there turned by an angle from `from`. In the
/// plane the rows are half a tile apart from each other and 866 thousandths high.
fn turned(center: Pos, from: Pos, angle: u32, distance: i32) -> Pos {
    const ROW: i64 = 866;
    let ((cx, cy), (fx, fy)) = (center.xy(), from.xy());
    let (dx, dy) = (i64::from(fx - cx), i64::from(fy - cy));
    let (x, y) = (dx * 1000 - dy * 500, dy * ROW);
    let length = (x * x + y * y).isqrt().max(1);
    let (sin, cos) = (sine(angle), sine(angle + 16_384));
    let (x, y) = ((x * cos - y * sin) / 4096, (x * sin + y * cos) / 4096);
    let row = y * i64::from(distance) * 1000 / length / ROW;
    let column = x * i64::from(distance) / length + row / 2;
    at(cx + column as i32, cy + row as i32)
}

/// Where nobody can shoot at them yet from the tower.
fn short_of(f: &Field, from: Pos, door: Pos) -> Pos {
    let (away, length) = (f.tower_range() + SAFE, from.distance(door));
    if length <= away {
        return from;
    }
    let ((x, y), (tx, ty)) = (door.xy(), from.xy());
    let p = at(x + (tx - x) * away / length, y + (ty - y) * away / length);
    open_place(f, p, from).unwrap_or(from)
}

/// The nearest place somebody can stand who comes from there.
fn open_place(f: &Field, p: Pos, from: Pos) -> Option<Pos> {
    let land = f.s.v.land();
    rings(p, 0, 4).find(|&q| land.inside(q) && !land.is_blocked(q) && f.can_go(from, q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flank_is_as_far_away_as_it_should_be() {
        let (center, from) = (at(200, 200), at(260, 200));
        assert_eq!(turned(center, from, 0, 20), at(220, 200));
        let left = turned(center, from, FLANK, 20);
        let right = turned(center, from, 65_536 - FLANK, 20);
        for p in [left, right] {
            assert!((17..=24).contains(&p.distance(center)), "{p:?}");
            assert!(p.distance(at(220, 200)) > 20, "{p:?}");
        }
        assert!(left.distance(right) > 10);
    }
}
