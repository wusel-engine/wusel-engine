// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The wounded leave small fights, and hospitals heal them (`AiPlayer.Tactics`).

use super::Mind;
use super::field::{Field, center_of, fights, without};
use super::strikes::those;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::Building;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::BuildingKind::Hospital;
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

/// In fights of more soldiers nobody looks after one of them.
const SMALL: usize = 10;
/// Whoever has less of the health left goes, and comes back with so much, in percent.
const BADLY: i32 = 35;
const WELL: i32 = 80;
/// Those who stay must be so strong. Below the second number all come back, and also when the
/// enemies are weaker than the third, in percent.
const STAY: i64 = 80;
const HELP: i64 = 60;
const BEATEN: i64 = 25;
/// Who came back stays for so long.
const PAUSE: u32 = 20_000;
/// How far away the wounded can go to a hospital by themselves.
const WAY: i32 = 60;
/// More wounded than this without one need a new one, not closer to another than the second
/// number, and not more than the third in all.
const MANY: usize = 5;
const APART: i32 = 120;
const MOST: u32 = 3;
const CLOSE: i32 = 5;

/// Somebody who left a fight.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Rest {
    /// The fight, and where to wait.
    fight: Pos,
    to: Pos,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Care {
    /// There are so many soldiers that bows are worth more than swords.
    pub(super) has_army: bool,
    resting: BTreeMap<MovableId, Rest>,
    /// Those who came back, and until when they stay.
    back: BTreeMap<MovableId, u32>,
    /// Who goes to which hospital.
    patients: BTreeMap<MovableId, BuildingId>,
}

/// In percent.
fn health(f: &Field, m: &Movable) -> i32 {
    m.health.saturating_mul(100) / f.s.v.state().full_health(m.player, m.kind).max(1)
}

fn hospitals<'a>(f: &Field<'a>) -> Vec<&'a Building> {
    f.s.census.of(Hospital).filter(|b| b.is_finished() && b.is_occupied()).collect()
}

impl Mind {
    /// Who is hurt too badly leaves, as long as the others can do without. Whoever rests or is on
    /// the way to a hospital is not free.
    pub(super) fn tend_wounded(&mut self, f: &Field, free: &mut Vec<&Movable>) {
        let now = f.s.v.now();
        self.care.back.retain(|_, until| *until > now);
        self.leave_fights(f, free);
        let mut resting = std::mem::take(&mut self.care.resting);
        resting.retain(|id, rest| {
            let Some(m) = free.iter().copied().find(|m| m.id == *id) else { return false };
            let strike = self.strikes.list.iter_mut().find(|s| s.at.distance(rest.fight) <= WAY / 2);
            let Some(strike) = strike else { return false };
            let theirs: i64 =
                f.groups.iter().filter(|g| g.center.distance(strike.at) <= WAY / 2).map(|g| g.strength).sum();
            let ours = f.sum(&those(free, &strike.members), strike.at);
            if health(f, m) >= WELL || ours * 100 < theirs * HELP || theirs * 100 <= ours * BEATEN {
                strike.members.push(m.id);
                self.care.back.insert(m.id, now + PAUSE);
                return false;
            }
            rest.fight = strike.at;
            self.post.send(f, m, rest.to, Mode::Walk, CLOSE);
            true
        });
        self.care.resting = resting;
        self.follow_patients(f, free);
        free.retain(|m| !self.care.resting.contains_key(&m.id) && !self.care.patients.contains_key(&m.id));
    }

    fn leave_fights(&mut self, f: &Field, free: &[&Movable]) {
        if !self.character.strikes.spares_wounded {
            return;
        }
        for strike in &mut self.strikes.list {
            let members = those(free, &strike.members);
            if members.len() > SMALL {
                continue;
            }
            for &m in &members {
                let is_out = health(f, m) < BADLY && fights(m) && !self.care.back.contains_key(&m.id);
                if !is_out || strike.members.len() <= 1 {
                    continue;
                }
                let mut others = those(free, &strike.members);
                without(&mut others, &[m]);
                let need = f.opposition(m.pos, strike.at, None) * STAY / 100;
                if others.is_empty() || f.sum(&others, strike.at) < need {
                    continue;
                }
                let call = f.s.v.numbers().call_radius;
                let near = hospitals(f).into_iter().filter(|b| b.pos.distance(m.pos) <= call && f.can_go(m.pos, b.door()));
                let hospital = near.min_by_key(|b| (b.pos.distance(m.pos), b.id));
                let to = hospital.map_or_else(|| f.refuge(m.pos, strike.at), |b| b.door());
                strike.members.retain(|id| *id != m.id);
                self.care.resting.insert(m.id, Rest { fight: strike.at, to });
            }
        }
    }

    /// Those on their way to a hospital, until they are healthy.
    fn follow_patients(&mut self, f: &Field, free: &[&Movable]) {
        let hospitals = hospitals(f);
        let mut patients = std::mem::take(&mut self.care.patients);
        patients.retain(|id, hospital| {
            let m = free.iter().copied().find(|m| m.id == *id && m.is_wounded(f.s.v.state()));
            let b = hospitals.iter().find(|b| b.id == *hospital);
            let (Some(m), Some(b)) = (m, b) else { return false };
            // closer than that the healer calls them
            let radius = f.s.v.numbers().house(Hospital).radius;
            self.post.send(f, m, b.door(), Mode::Walk, (radius - 1).max(CLOSE));
            true
        });
        self.care.patients = patients;
    }

    /// Whoever has nothing else to do gets healed.
    pub(super) fn send_to_hospital(&mut self, f: &Field, free: &mut Vec<&Movable>) {
        let hospitals = hospitals(f);
        let is_hurt = |m: &&Movable| health(f, m) < WELL && f.idle.contains(&m.id);
        let hurt: Vec<&Movable> = free.iter().copied().filter(is_hurt).collect();
        let mut alone = Vec::new();
        for m in hurt {
            let near = hospitals.iter().filter(|b| b.pos.distance(m.pos) <= WAY && f.can_go(m.pos, b.door()));
            match near.min_by_key(|b| (b.pos.distance(m.pos), b.id)) {
                Some(b) => {
                    self.care.patients.insert(m.id, b.id);
                }
                None => alone.push(m),
            }
        }
        free.retain(|m| !self.care.patients.contains_key(&m.id));
        self.books.hospital = None;
        if alone.len() > MANY && f.s.census.all[Hospital] < MOST {
            let place = f.refuge(center_of(&alone), center_of(&alone));
            let is_apart = f.s.census.of(Hospital).all(|b| b.pos.distance(place) >= APART);
            self.books.hospital = is_apart.then_some(place);
        }
    }

    /// Where the biggest fight is: the own soldiers in it, and the enemies.
    pub(super) fn front(&self, f: &Field) -> Option<(Pos, Pos)> {
        if let Some(force) = self.war.force(f) {
            return Some(force);
        }
        let fights = self.strikes.list.iter().map(|s| (those(&f.soldiers, &s.members), s.at));
        let biggest = fights.filter(|s| s.0.len() > 1).max_by_key(|s| (s.0.len(), s.1))?;
        Some((center_of(&biggest.0), biggest.1))
    }
}
