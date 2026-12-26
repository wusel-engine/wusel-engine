// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Fights between two soldiers.
//!
//! They strike in turn. Before each blow both throw a die that is larger for higher ranks;
//! only if the attacker's shows more he hits, and the other one loses a hit point (or as many
//! as the [`numbers`](crate::numbers) say). In the original game the one who strikes may miss
//! and the other one may parry, both by their rank, and the blows are faster. During
//! the fight the soldiers are not on the map themselves, the fight stands there instead.

use crate::State;
use crate::arena::ObjId;
use crate::event::Timer;
use crate::notes::Note;
use crate::object::{Blocking, Kind};
use crate::pace::clock;
use crate::settings::{Pace, RankStrength};
use crate::statistics::Stat;
use serde::{Deserialize, Serialize};

/// Frames for a blow, and for stepping apart at the start.
pub const BLOW: u32 = 15;
const QUICK_BLOW: u32 = clock(8);
/// Frames the loser needs to die.
pub const DYING: u32 = 30;
/// Ways to parry.
const PARRIES: u32 = 3;

/// What happens in a fight at the moment. Fighters are 0 (stands on the left) and 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FightPhase {
    /// The first moment: both step apart.
    StepApart,
    /// Fighter `by` strikes. The other one parries in one of three ways (0 to 2), or
    /// (`None`) he will be hit at the end of the blow.
    Blow { by: u8, parry: Option<u8> },
    /// Only this one is left in the fight; the winner has gone on.
    Dying { loser: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fight {
    /// Who has gone on is not here any more.
    pub fighters: [Option<ObjId>; 2],
    pub phase: FightPhase,
    /// Player who won.
    pub winner: Option<u8>,
    /// The dice are cast already: this one will lose. (As the first game does it.)
    doomed: Option<u8>,
    /// The current phase: when it started and how long it lasts.
    pub timer: Option<Timer>,
}

/// What the dice know of a fighter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Skill {
    rank: u32,
    /// Percent.
    strength: u32,
}

/// Somebody who fights only to see who would win ([`State::try_fight`]).
#[derive(Clone, Copy, Debug)]
pub struct Champion {
    pub player: u8,
    pub rank: usize,
    pub hit_points: u8,
    /// Percent; it counts in the first game only, where everybody at home has 100.
    pub morale: u32,
}

impl Fight {
    /// Nobody passes. Over the dying one they do.
    pub fn is_active(&self) -> bool {
        !matches!(self.phase, FightPhase::Dying { .. })
    }
}

impl State {
    fn fight_mut(&mut self, id: ObjId) -> Option<&mut Fight> {
        match &mut self.objects.get_mut(id)?.kind {
            Kind::Fight(fight) => Some(fight),
            _ => None,
        }
    }

    /// Does somebody of this player fight here (or did he just win)?
    pub(crate) fn fights_here(&self, fight: &Fight, player: u8) -> bool {
        fight.winner == Some(player) || fight.fighters.iter().flatten().any(|&f| self.fig(f).player == player)
    }

    /// Two soldiers on the same node begin to fight. The caller sets what they do.
    pub(crate) fn start_fight(&mut self, first: ObjId, second: ObjId) {
        let pos = self.pos(first);
        debug_assert_eq!(pos, self.pos(second));
        self.world.remove_figure(pos, first);
        self.world.remove_figure(pos, second);
        let id = self.add(pos, Kind::Fight(Box::new(Fight {
            fighters: [Some(first), Some(second)],
            phase: FightPhase::StepApart,
            winner: None,
            doomed: None,
            timer: None,
        })));
        let timer = Some(self.events.add(id, self.blow(), 0));
        if let Some(fight) = self.fight_mut(id) {
            fight.timer = timer;
        }
        self.stop_on_roads(pos, None);
        let doomed = self.doom([first, second]);
        if let Some(fight) = self.fight_mut(id) {
            fight.doomed = doomed;
        }
        for fighter in [first, second] {
            self.make_visible_around(pos, self.numbers.soldier_sight, self.fig(fighter).player);
        }
        self.world.add_figure(pos, id);
    }

    pub(crate) fn fight_event(&mut self, id: ObjId) {
        let Kind::Fight(fight) = &self.get(id).kind else { return };
        let (phase, fighters) = (fight.phase, fight.fighters);
        let next = match (phase, fighters) {
            (FightPhase::StepApart, _) => self.rng.rand(2) as u8,
            (FightPhase::Blow { by, parry }, [Some(first), Some(second)]) => {
                let hit = if by == 0 { second } else { first };
                if parry.is_none() {
                    let striker = if by == 0 { first } else { second };
                    let damage = self.book(self.fig(striker).player).rank(self.soldier_rank(striker)).damage;
                    self.take_hit(hit, damage);
                    if self.soldier(hit).hit_points == 0 {
                        self.fight_decided(id, by, striker, hit);
                        return;
                    }
                }
                1 - by
            }
            (FightPhase::Dying { loser }, _) => {
                if let Some(soldier) = fighters[usize::from(loser)] {
                    self.fight_ends(id, soldier);
                }
                return;
            }
            (FightPhase::Blow { .. }, _) => {
                debug_assert!(false, "a fight without two fighters");
                return;
            }
        };
        self.strike(id, next, fighters);
    }

    fn blow(&self) -> u32 {
        match self.world_pace() {
            Pace::Roots => BLOW,
            Pace::Original => QUICK_BLOW,
        }
    }

    pub(crate) fn skill(&self, fighter: Option<ObjId>) -> Skill {
        fighter.map_or(Skill { rank: 0, strength: 100 }, |f| self.skill_of(self.fig(f).player, self.soldier_rank(f)))
    }

    fn skill_of(&self, player: u8, rank: usize) -> Skill {
        Skill { rank: rank as u32, strength: self.book(player).rank(rank).strength }
    }

    /// The dice of the original game: does this one hit the other one?
    pub(crate) fn hits(&mut self, striker: Skill, other: Skill) -> bool {
        /// Of these many tries a soldier hits or parries as often as he has skill.
        const STRIKE: u32 = 130;
        const PARRY: u32 = 160;
        let step = match self.settings.options.rank_strength {
            RankStrength::Maximum => 15,
            RankStrength::Medium => 10,
            RankStrength::Minimum => 0,
        };
        let [skill, defence] = [striker, other].map(|s| (70 + step * s.rank) * s.strength / 100);
        // Whatever the numbers say, a fight ends some time.
        self.rng.rand(STRIKE) < skill.max(5) && self.rng.rand(PARRY) >= defence.min(PARRY - 10)
    }

    /// Fighter `by` strikes: does he hit? `doomed`: this one loses in the end.
    fn dice(&mut self, by: u8, skills: [Skill; 2], doomed: Option<u8>) -> bool {
        let results = skills.map(|s| {
            let sides = match self.settings.options.rank_strength {
                RankStrength::Maximum => s.rank + 6,
                RankStrength::Medium => s.rank + 10,
                RankStrength::Minimum => 10,
            };
            self.rng.rand((sides * s.strength / 100).max(1))
        });
        let attacker = usize::from(by);
        match doomed {
            Some(loser) => loser != by && results[0] % 2 == 0,
            None if self.world_pace() == Pace::Original => self.hits(skills[attacker], skills[1 - attacker]),
            None => results[attacker] > results[1 - attacker],
        }
    }

    /// Two soldiers who are nowhere on the map fight until one is dead, as they would do on it: who
    /// is left, and with how many hit points. Only the dice of this state are used.
    pub fn try_fight(&mut self, men: [Champion; 2]) -> (usize, u8) {
        /// Numbers can be so odd that nobody ever hits.
        const LONG: u32 = 100_000;
        let doomed = men.iter().any(|m| self.is_first(m.player)).then(|| {
            let strength = men.map(|m| m.morale.max(1) << m.rank);
            u8::from(self.rng.rand(strength[0] + strength[1]) < strength[0])
        });
        let skills = men.map(|m| self.skill_of(m.player, m.rank));
        let damage = men.map(|m| self.book(m.player).rank(m.rank).damage);
        let mut left = men.map(|m| m.hit_points);
        let mut by = self.rng.rand(2) as u8;
        for _ in 0..LONG {
            let (me, other) = (usize::from(by), usize::from(1 - by));
            if self.dice(by, skills, doomed) {
                left[other] = left[other].saturating_sub(damage[me]);
                if left[other] == 0 {
                    return (me, left[me]);
                }
            }
            by = 1 - by;
        }
        (usize::from(by), left[usize::from(by)])
    }

    /// Hit points of a player's soldiers of this rank.
    pub fn hit_points_of(&self, player: u8, rank: usize) -> u8 {
        self.book(player).rank(rank).health
    }

    fn strike(&mut self, id: ObjId, by: u8, fighters: [Option<ObjId>; 2]) {
        let skills = fighters.map(|f| self.skill(f));
        let doomed = match &self.get(id).kind {
            Kind::Fight(fight) => fight.doomed,
            _ => None,
        };
        let hits = self.dice(by, skills, doomed);
        let parry = if hits { None } else { Some(self.rng.rand(PARRIES) as u8) };
        let timer = Some(self.events.add(id, self.blow(), 0));
        if let Some(fight) = self.fight_mut(id) {
            fight.phase = FightPhase::Blow { by, parry };
            fight.timer = timer;
        }
    }

    fn fight_decided(&mut self, id: ObjId, by: u8, winner: ObjId, loser: ObjId) {
        let (pos, player) = (self.pos(id), self.fig(winner).player);
        if let Some(fight) = self.fight_mut(id) {
            fight.winner = Some(player);
        }
        self.soldier_lost(loser);
        self.world.add_figure(pos, winner);
        if let Some(fight) = self.fight_mut(id) {
            fight.fighters[usize::from(by)] = None;
            fight.phase = FightPhase::Dying { loser: 1 - by };
        }
        self.soldier_won(winner);
        let timer = Some(self.events.add(id, DYING, 0));
        if let Some(fight) = self.fight_mut(id) {
            fight.timer = timer;
        }
        self.node_available(pos);
        self.change_stat(player, Stat::Vanquished, 1);
    }

    fn fight_ends(&mut self, id: ObjId, loser: ObjId) {
        let pos = self.pos(id);
        let winner = match &self.get(id).kind {
            Kind::Fight(fight) => fight.winner,
            _ => None,
        };
        self.remove_figure(id);
        let free = match self.object_at(pos).map(|o| self.get(o)) {
            None => true,
            Some(object) => match &object.kind {
                Kind::Decoration(_) => object.blocking() == Blocking::None,
                Kind::Fading(_) | Kind::Sign(..) | Kind::Skeleton(_) => true,
                _ => false,
            },
        };
        if free {
            self.destroy_at(pos);
            self.leave_skeleton(pos);
        }
        // The fight does not see anything any more.
        let lost = self.fig(loser).player;
        for player in [Some(lost), winner].into_iter().flatten() {
            self.recalc_visibility_around(pos, self.numbers.soldier_sight, player, None);
        }
        self.note(Note::SoldierDied { player: lost, by: winner, rank: self.soldier_rank(loser), at: pos });
        self.figure_leaves_stock(loser);
        self.destroy(loser);
        if let Some(fight) = self.fight_mut(id) {
            fight.fighters = [None; 2];
        }
    }
}
