// SPDX-License-Identifier: GPL-3.0-or-later

//! How everybody was doing in the course of a match: the same few numbers for
//! the players of all games, once a minute, for the table and the curves at
//! its end. They are saved with the match, but no rule asks for them and they
//! are never part of a hash.


use crate::{Match, Part};
use serde::{Deserialize, Serialize};
use wusel_game::{
    entity::Kind,
    game::{Game, PlayerState},
    ids::{good, settler},
    military::{warrior_type, wt},
};
use wusel_s2::{State as S2, data::SOLDIERS, statistics::Stat as S2Stat};
use wusel_s3::{
    kinds::{Arm, Good, MovableKind},
    state::State as S3,
};
use wusel_wl::{State as Wl, state::What};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    /// Points of the map. A point of Settlers II counts nine in a match with
    /// Settlers IV: so much is under it.
    Land,
    Buildings,
    /// Everybody but the soldiers.
    Settlers,
    Soldiers,
    /// Made since the start, of all kinds.
    Goods,
    /// Gold made since the start; coins in Settlers II.
    Gold,
    /// Beaten soldiers of others.
    Beaten,
}

impl Number {
    pub const ALL: [Number; 7] = [
        Number::Land,
        Number::Buildings,
        Number::Settlers,
        Number::Soldiers,
        Number::Goods,
        Number::Gold,
        Number::Beaten,
    ];
}

/// What people do. Donkeys, ships and machines are not among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Carriers,
    /// Everybody with a trade, also who digs and builds.
    Workers,
    /// Geologists, pioneers, thieves, gardeners …
    Specialists,
    Priests,
    Swordsmen,
    Archers,
    /// Pikemen, leaders, and what only one tribe has.
    OtherSoldiers,
}

impl Work {
    pub const ALL: [Work; 7] = [
        Work::Carriers,
        Work::Workers,
        Work::Specialists,
        Work::Priests,
        Work::Swordsmen,
        Work::Archers,
        Work::OtherSoldiers,
    ];
}

/// By [`Work`].
pub type People = [u32; Work::ALL.len()];

/// By [`Number`].
pub type Sample = [u32; Number::ALL.len()];

/// The most samples that are kept. When there are more, every other one goes.
const MOST: usize = 240;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chronicle {
    /// Minutes between two samples, less one.
    skipped: u32,
    /// The minute, and everybody's numbers by player.
    samples: Vec<(u32, Vec<Sample>)>,
}

impl Chronicle {
    pub(crate) fn wants(&self, minute: u32) -> bool {
        minute.is_multiple_of(self.skipped + 1) && self.samples.last().is_none_or(|l| l.0 < minute)
    }

    pub(crate) fn add(&mut self, minute: u32, all: Vec<Sample>) {
        self.samples.push((minute, all));
        if self.samples.len() > MOST {
            self.skipped = self.skipped * 2 + 1;
            let step = self.skipped + 1;
            self.samples.retain(|s| s.0.is_multiple_of(step));
        }
    }

    /// Minutes since the start and the number then, oldest first.
    pub fn curve(&self, player: u8, number: Number) -> impl Iterator<Item = (u32, u32)> {
        let at = usize::from(player).wrapping_sub(1);
        self.samples.iter().filter_map(move |(minute, all)| Some((*minute, all.get(at)?[number as usize])))
    }
}

impl Match {
    pub fn chronicle(&self) -> &Chronicle {
        &self.chronicle
    }

    /// How long it has been played, in its own time.
    pub fn seconds(&self) -> u64 {
        u64::from(self.tick()) * u64::from(self.tick_ms()) / 1000
    }

    /// How everybody is doing now, by player.
    pub fn samples(&self) -> Vec<Sample> {
        match &self.part {
            Part::S4(g) => of_s4(g),
            Part::S2(g) => of_s2(g),
            Part::S3(g) => of_s3(g),
            Part::Wl(g) => of_wl(g),
            Part::Mixed(m) => {
                let mut all = of_s4(&m.s4);
                let (s2, s3) = (m.s2().map(of_s2).unwrap_or_default(), m.s3().map(of_s3).unwrap_or_default());
                for (player, s) in (1u8..).zip(&mut all) {
                    let at = usize::from(player) - 1;
                    if m.plays_s2(player) {
                        *s = s2[at];
                        s[Number::Land as usize] *= 9;
                    } else if m.plays_s3(player) {
                        *s = s3[at];
                    }
                }
                all
            }
        }
    }
}

impl Match {
    /// What everybody's people do now, by player; empty for players of Settlers I and II and of
    /// Widelands, whose people are bound to their houses.
    pub fn people_by_work(&self) -> Vec<Option<People>> {
        let s4 = |g: &Game| people_of_s4(g).into_iter().map(Some).collect();
        let s3 = |g: &S3| people_of_s3(g).into_iter().map(Some).collect();
        match &self.part {
            Part::S4(g) => s4(g),
            Part::S3(g) => s3(g),
            Part::S2(_) | Part::Wl(_) => vec![None; usize::from(self.players())],
            Part::Mixed(m) => {
                let mut all: Vec<Option<People>> = s4(&m.s4);
                let of_s3: Vec<Option<People>> = m.s3().map(s3).unwrap_or_default();
                for (player, p) in (1u8..).zip(&mut all) {
                    if m.plays_s2(player) {
                        *p = None;
                    } else if m.plays_s3(player) {
                        *p = of_s3.get(usize::from(player) - 1).copied().flatten();
                    }
                }
                all
            }
        }
    }
}

fn people_of_s4(g: &Game) -> Vec<People> {
    let mut all = vec![People::default(); g.players.len()];
    for e in g.entities.iter().filter(|e| e.alive) {
        let (Kind::Settler(s), Some(p)) = (&e.kind, all.get_mut(usize::from(e.owner).wrapping_sub(1))) else { continue };
        let work = match warrior_type(s.stype) {
            wt::NONE if s.stype == settler::CARRIER => Work::Carriers,
            wt::NONE | wt::DARK_WORKER => Work::Workers,
            wt::MISC => Work::Specialists,
            wt::PRIEST => Work::Priests,
            wt::SWORD => Work::Swordsmen,
            wt::BOW => Work::Archers,
            wt::SPECIAL | wt::LEADER => Work::OtherSoldiers,
            _ => continue,
        };
        p[work as usize] += 1;
    }
    all
}

fn people_of_s3(g: &S3) -> Vec<People> {
    let mut all = vec![People::default(); g.players.len()];
    for m in g.movables.iter() {
        let Some(p) = all.get_mut(usize::from(m.player)) else { continue };
        let work = match m.kind {
            MovableKind::Bearer => Work::Carriers,
            MovableKind::Geologist | MovableKind::Pioneer | MovableKind::Thief => Work::Specialists,
            MovableKind::Mage => Work::Priests,
            k if k.is_ship() || k.is_trader() || k.is_machine() => continue,
            k => match k.arm() {
                Some(Arm::Swordsman) => Work::Swordsmen,
                Some(Arm::Bowman) => Work::Archers,
                Some(Arm::Pikeman) => Work::OtherSoldiers,
                None => Work::Workers,
            },
        };
        p[work as usize] += 1;
    }
    all
}

fn of_s4(g: &Game) -> Vec<Sample> {
    let made = |p: &PlayerState| {
        let mut s = Sample::default();
        s[Number::Goods as usize] = p.produced.iter().sum();
        s[Number::Gold as usize] = p.produced.get(usize::from(good::GOLDBAR)).copied().unwrap_or(0);
        s
    };
    let mut all: Vec<Sample> = g.players.iter().map(made).collect();
    let mut add = |player: u8, number: Number, n: u32| {
        if let Some(s) = all.get_mut(usize::from(player).wrapping_sub(1)) {
            s[number as usize] += n;
        }
    };
    let mut land = [0u32; 256];
    g.world.owner.iter().for_each(|o| land[usize::from(*o)] += 1);
    (1u8..=u8::MAX).for_each(|p| add(p, Number::Land, land[usize::from(p)]));
    (1u8..).zip(&g.mil.players).for_each(|(p, m)| add(p, Number::Beaten, m.kills));
    for e in g.entities.iter().filter(|e| e.alive) {
        match &e.kind {
            Kind::Building(_) => add(e.owner, Number::Buildings, 1),
            Kind::Settler(_) if g.unit(e.id).is_some() => add(e.owner, Number::Soldiers, 1),
            Kind::Settler(_) => add(e.owner, Number::Settlers, 1),
            _ => {}
        }
    }
    all
}

fn of_s2(g: &S2) -> Vec<Sample> {
    let one = |p: &wusel_s2::player::Player| {
        let soldiers: u32 = SOLDIERS.iter().map(|s| p.stock.people[*s]).sum();
        let people: u32 = p.stock.people.iter().sum();
        let now = |s: S2Stat| p.statistics.current[s].max(0) as u32;
        [
            now(S2Stat::Country),
            now(S2Stat::Buildings),
            people - soldiers,
            soldiers,
            p.statistics.made,
            now(S2Stat::Gold),
            now(S2Stat::Vanquished),
        ]
    };
    g.players.iter().map(one).collect()
}

fn of_s3(g: &S3) -> Vec<Sample> {
    let of = |(s, p): (wusel_s3::history::Sample, &wusel_s3::player::Player)| {
        let goods = p.statistics.produced.iter().sum();
        let gold = p.statistics.produced.get(Good::Gold.index()).copied().unwrap_or(0);
        [s.land, s.buildings, s.settlers, s.soldiers, goods, gold, s.kills]
    };
    let all = g.read().map(|r| r.samples()).unwrap_or_default();
    all.into_iter().zip(&g.players).map(of).collect()
}

fn of_wl(g: &Wl) -> Vec<Sample> {
    let gold = g.data.wares.iter().position(|w| w.object.name == "gold").unwrap_or(usize::MAX);
    let start = |p: &wusel_wl::player::Player| {
        let mut s = Sample::default();
        s[Number::Goods as usize] = p.produced.iter().sum();
        s[Number::Gold as usize] = p.produced.get(gold).copied().unwrap_or(0);
        s[Number::Beaten as usize] = p.counts.killed;
        s
    };
    let mut all: Vec<Sample> = g.players.iter().skip(1).map(start).collect();
    let mut add = |player: u8, number: Number, n: u32| {
        if let Some(s) = all.get_mut(usize::from(player).wrapping_sub(1)) {
            s[number as usize] += n;
        }
    };
    g.ground.size.points().for_each(|p| add(g.ground[p].owner, Number::Land, 1));
    g.things().filter(|(_, t)| matches!(t.what, What::Building(_))).for_each(|(_, t)| add(t.owner, Number::Buildings, 1));
    for (player, [workers, soldiers]) in (0u8..).zip(g.people()) {
        add(player, Number::Settlers, workers);
        add(player, Number::Soldiers, soldiers);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_matches_keep_few_samples() {
        let mut c = Chronicle::default();
        for minute in 0..2000 {
            if c.wants(minute) {
                c.add(minute, vec![[minute; 7]; 2]);
            }
        }
        let curve: Vec<_> = c.curve(2, Number::Gold).collect();
        assert!(curve.len() > MOST / 2 && curve.len() <= MOST, "{}", curve.len());
        assert_eq!(curve[0], (0, 0));
        assert!(curve.iter().all(|(m, n)| m == n));
        let steps: Vec<u32> = curve.windows(2).map(|w| w[1].0 - w[0].0).collect();
        assert!(steps.iter().all(|s| *s == steps[0]) && 2000 - curve[curve.len() - 1].0 <= steps[0]);
        assert_eq!(c.curve(3, Number::Gold).count() + c.curve(0, Number::Gold).count(), 0);
    }
}
