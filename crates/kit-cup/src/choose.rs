// SPDX-License-Identifier: MIT OR Apache-2.0

//! Choosing before a game: who takes maps, factions and places out or picks them, in which order.
//! [`Way`] says how maps are found; [`Rules::before`] and [`Rules::each`] are steps of one's own,
//! once for a duel and before each of its games.

use crate::{Cup, Duel, No, Refused, lot::Lot, rules::*};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Map,
    /// What a side plays with: a faction, a character, a deck.
    Faction,
    /// Where on the map a side begins.
    Place,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    /// Nobody can have it any more: for this game, or before a duel for all of them.
    Ban,
    /// A map: before a duel for its next game that has none yet. A faction or a place: one's own.
    Pick,
}

/// Whose turn it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    /// The better side by the draw, or by lot.
    First,
    Second,
    /// Of the game before; before the first one it is as [`Turn::First`].
    Winner,
    /// The same with [`Turn::Second`].
    Loser,
    /// Both, and nobody sees what the other one takes until both have.
    Both,
    /// Nobody: chance.
    Lot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub turn: Turn,
    pub act: Act,
    pub what: What,
}

impl Step {
    pub const fn new(turn: Turn, act: Act, what: What) -> Step {
        Step { turn, act, what }
    }
}

/// What was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    /// Before this game; `None`: before the duel.
    pub game: Option<u8>,
    /// Which of the steps.
    pub step: u8,
    /// `None`: chance.
    pub side: Option<u8>,
    pub act: Act,
    pub what: What,
    pub name: String,
    /// Chance took it for somebody who did not choose in time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
}

/// What has to be chosen now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Open {
    pub game: Option<u8>,
    pub step: u8,
    pub act: Act,
    pub what: What,
    /// Who still has to say something.
    pub sides: [bool; 2],
    pub from: Vec<String>,
}

/// What counts in the next game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Deal {
    pub map: Option<String>,
    pub factions: [Option<String>; 2],
    /// Nobody may have these.
    pub banned: Vec<String>,
    /// From 1.
    pub places: [Option<u8>; 2],
}

/// How the maps of a duel are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// By chance, for all duels of a round the same; none twice as long as there are others.
    #[default]
    Chance,
    /// By turns: maps are taken out until as many are left as the duel can have games; each side
    /// picks, and the last one is left over.
    ByTurns,
    /// The first by chance, then whoever has lost picks.
    LoserPicks,
    /// Only by the steps of the rules.
    Own,
}

impl Rules {
    /// All steps of a duel of so many games: once, and before each game.
    pub fn steps(&self, best: u8) -> (Vec<Step>, Vec<Step>) {
        use {Act::*, Turn::*, What::*};
        let (mut before, mut each) = (Vec::new(), Vec::new());
        if !self.maps.is_empty() {
            match self.way {
                Way::Own => {}
                Way::Chance => each.push(Step::new(Lot, Pick, Map)),
                Way::LoserPicks => {
                    before.push(Step::new(Lot, Pick, Map));
                    each.push(Step::new(Loser, Pick, Map));
                }
                Way::ByTurns => {
                    let games = usize::from(best);
                    let out = self.maps.len().saturating_sub(games);
                    // (two are taken out before the first pick, the others after the last: whoever
                    // picks can still be answered)
                    let early = if games > 1 { out.min(2) } else { out };
                    let acts = std::iter::repeat_n(Ban, early).chain(std::iter::repeat_n(Pick, games - 1)).chain(std::iter::repeat_n(Ban, out - early));
                    before.extend(acts.enumerate().map(|(n, act)| Step::new(if n % 2 == 0 { First } else { Second }, act, Map)));
                    before.push(Step::new(Lot, Pick, Map));
                }
            }
        }
        before.extend(&self.before);
        each.extend(&self.each);
        (before, each)
    }

    /// Is there always something to choose from?
    pub(crate) fn can_choose(&self) -> bool {
        let all = || self.before.iter().chain(&self.each);
        let bans = |what| all().filter(|s| s.act == Act::Ban && s.what == what).map(|s| if s.turn == Turn::Both { 2 } else { 1 }).sum::<usize>();
        let some = |what| all().any(|s| s.what == what);
        let maps = match self.way {
            Way::Chance => !some(What::Map),
            Way::Own => !some(What::Map) || bans(What::Map) < self.maps.len(),
            _ => !self.maps.is_empty() && !some(What::Map),
        };
        let factions = !some(What::Faction) || bans(What::Faction) < self.factions.len();
        // (places are those of a map: nobody can choose one before it is known, and each has their own)
        let place = |s: &Step| s.what != What::Place || (s.act == Act::Pick && s.turn != Turn::Both && self.places >= 2);
        maps && factions && self.each.iter().all(place) && !self.before.iter().any(|s| s.what == What::Place)
    }
}

impl Cup {
    /// What has to be chosen before the next game of a duel can begin.
    pub fn open(&self, no: No) -> Option<Open> {
        self.can_play(no).ok()?;
        let d = self.duel(no)?;
        let next = d.games.len() as u8;
        let (before, each) = self.rules.steps(d.best);
        let steps = before.iter().enumerate().map(|(n, s)| (n, None, s));
        for (n, game, step) in steps.chain(each.iter().enumerate().map(|(n, s)| (n, Some(next), s))) {
            if self.is_done(d, game, step) {
                continue;
            }
            let there = |side: Option<u8>| d.picks.iter().any(|p| p.game == game && usize::from(p.step) == n && p.side == side);
            let first = u8::from(d.turned);
            let last = d.games.last().and_then(|g| g.winner);
            let whose = match step.turn {
                Turn::First => Some(first),
                Turn::Second => Some(1 - first),
                Turn::Winner => Some(last.unwrap_or(first)),
                Turn::Loser => Some(1 - last.unwrap_or(first)),
                Turn::Both | Turn::Lot => None,
            };
            let sides = match (step.turn, whose) {
                (Turn::Both, _) => [!there(Some(0)), !there(Some(1))],
                (Turn::Lot, _) if there(None) => [false; 2],
                (Turn::Lot, _) => [true; 2],
                (_, Some(s)) => [0, 1].map(|n| n == s && !there(Some(s))),
                _ => [false; 2],
            };
            if sides == [false; 2] {
                continue;
            }
            let from = self.choices(d, game, step, n);
            return Some(Open { game, step: n as u8, act: step.act, what: step.what, sides, from });
        }
        None
    }

    /// Steps that lead nowhere: more maps than a duel has games, or one that is known already.
    fn is_done(&self, d: &Duel, game: Option<u8>, step: &Step) -> bool {
        let maps = d.picks.iter().filter(|p| p.game.is_none() && p.what == What::Map && p.act == Act::Pick).count();
        match (step.what, step.act, game) {
            (What::Map, Act::Pick, None) => maps >= usize::from(d.best),
            (What::Map, Act::Pick, Some(n)) => usize::from(n) < maps,
            (What::Map, Act::Ban, Some(n)) => usize::from(n) < maps,
            _ => false,
        }
    }

    fn choices(&self, d: &Duel, game: Option<u8>, step: &Step, n: usize) -> Vec<String> {
        let counts = |p: &&Pick| p.what == step.what && (p.game.is_none() || p.game == game);
        let taken: Vec<&str> = match step.what {
            What::Map => {
                let picks = d.picks.iter().filter(|p| p.what == What::Map && (p.act == Act::Pick || counts(p))).map(|p| p.name.as_str());
                picks.chain(d.games.iter().map(|g| g.map.as_str())).collect()
            }
            // both may have the same faction
            What::Faction => d.picks.iter().filter(counts).filter(|p| p.act == Act::Ban).map(|p| p.name.as_str()).collect(),
            What::Place => d.picks.iter().filter(counts).filter(|p| usize::from(p.step) != n).map(|p| p.name.as_str()).collect(),
        };
        let all: Vec<String> = match step.what {
            What::Map => self.rules.maps.clone(),
            What::Faction => self.rules.factions.clone(),
            What::Place => (1..=self.rules.places).map(|n| n.to_string()).collect(),
        };
        let left: Vec<String> = all.iter().filter(|m| !taken.contains(&m.as_str())).cloned().collect();
        // every map was played: again, but never what somebody took out
        let banned = |m: &&String| d.picks.iter().any(|p| p.act == Act::Ban && p.what == step.what && (p.game.is_none() || p.game == game) && p.name == **m);
        if left.is_empty() { all.iter().filter(|m| !banned(m)).cloned().collect() } else { left }
    }

    /// Somebody chooses. What is left to chance is done at once.
    pub fn choose(&mut self, no: No, side: u8, name: &str, now: i64) -> Result<(), Refused> {
        let open = self.open(no).ok_or(Refused::NotNow)?;
        if side > 1 || !open.sides[usize::from(side)] || self.is_lot(no, &open) || !open.from.iter().any(|m| m == name) {
            return Err(Refused::Choice);
        }
        self.add(no, &open, Some(side), name.into(), false);
        self.duels[usize::from(no)].here[usize::from(side)] = true;
        self.chance(no, now);
        Ok(())
    }

    /// Chance chooses for whoever is too slow.
    pub fn choose_for(&mut self, no: No, now: i64) {
        if let Some(open) = self.open(no).filter(|o| !self.is_lot(no, o)) {
            for side in 0..2 {
                if open.sides[usize::from(side)]
                    && let Some(name) = self.by_lot(no, &open, u64::from(side) + 1)
                {
                    self.add(no, &open, Some(side), name, true);
                }
            }
        }
        self.chance(no, now);
    }

    /// Duels in which somebody has thought for longer than the rules allow ([`Rules::think`]). The
    /// time begins when both sides are there.
    pub fn slow(&self, now: i64) -> Vec<No> {
        let think = i64::from(self.rules.think);
        let slow = |n: &No| {
            let d = &self.duels[usize::from(*n)];
            let both = d.here == [true; 2] || !d.games.is_empty();
            think > 0 && d.asked > 0 && both && now.saturating_sub(d.asked) >= think && self.open(*n).is_some()
        };
        (0..self.duels.len() as No).filter(slow).collect()
    }

    /// All steps that nobody has to say anything about, and the next one is asked from now on.
    pub(crate) fn chance(&mut self, no: No, now: i64) {
        while let Some(open) = self.open(no).filter(|o| self.is_lot(no, o)) {
            let Some(name) = self.by_lot(no, &open, 0) else { break };
            self.add(no, &open, None, name, false);
        }
        let asked = self.open(no).map(|o| (o.game, o.step));
        let d = &mut self.duels[usize::from(no)];
        if d.called != 0 && asked != d.step {
            (d.step, d.asked) = (asked, if asked.is_some() { now.max(1) } else { 0 });
        }
    }

    fn turn_at(&self, no: No, open: &Open) -> Option<Turn> {
        let (before, each) = self.rules.steps(self.duel(no)?.best);
        if open.game.is_none() { before } else { each }.get(usize::from(open.step)).map(|s| s.turn)
    }

    fn is_lot(&self, no: No, open: &Open) -> bool {
        self.turn_at(no, open) == Some(Turn::Lot)
    }

    fn by_lot(&self, no: No, open: &Open, whose: u64) -> Option<String> {
        if self.rules.way == Way::Chance && open.what == What::Map {
            return self.any_map(self.duel(no)?);
        }
        let about = u64::from(no) << 24 | u64::from(open.game.map_or(255, |g| g)) << 16 | u64::from(open.step) << 8 | whose;
        open.from.get(Lot::new(self.seed, about).below(open.from.len())).cloned()
    }

    fn add(&mut self, no: No, open: &Open, side: Option<u8>, name: String, late: bool) {
        self.duels[usize::from(no)].picks.push(Pick { game: open.game, step: open.step, side, act: open.act, what: open.what, name, late });
    }

    /// What is known about the next game. There is a map only if the rules have any.
    pub fn deal(&self, no: No) -> Deal {
        let Some(d) = self.duel(no) else { return Deal::default() };
        let next = d.games.len();
        let here = |p: &&Pick| p.game == Some(next as u8) || p.game.is_none();
        let maps: Vec<&Pick> = d.picks.iter().filter(|p| p.what == What::Map && p.act == Act::Pick).collect();
        let own = maps.iter().find(|p| p.game == Some(next as u8));
        let map = own.or(maps.iter().filter(|p| p.game.is_none()).nth(next)).map(|p| p.name.clone());
        let of = |side: u8, what: What| d.picks.iter().filter(here).rfind(|p| p.side == Some(side) && p.act == Act::Pick && p.what == what).map(|p| p.name.clone());
        let mut places = [0, 1].map(|s| of(s, What::Place).and_then(|n| n.parse::<u8>().ok()));
        // with two places the other one is what is left
        if self.rules.places == 2 {
            for s in 0..2 {
                if places[s].is_none() {
                    places[s] = places[1 - s].map(|n| 3 - n);
                }
            }
        }
        let banned = d.picks.iter().filter(here).filter(|p| p.act == Act::Ban && p.what == What::Faction).map(|p| p.name.clone()).collect();
        Deal { map, factions: [0, 1].map(|s| of(s, What::Faction)), banned, places }
    }

    /// Every duel of a round has the same maps, and the next round begins with another one.
    fn any_map(&self, d: &Duel) -> Option<String> {
        let mut all = self.rules.maps.clone();
        Lot::new(self.seed, 0x3a95).shuffle(&mut all);
        let (part, round) = self.turn_of(d);
        let begin = usize::from(part) * 3 + usize::from(round) + d.games.len();
        let at = |k: usize| all.get((begin + k) % all.len().max(1));
        let new = (0..all.len()).filter_map(at).find(|m| !d.games.iter().any(|g| g.map == **m));
        new.or(at(0)).cloned()
    }

    /// The same cup as somebody sees it: what the other side has chosen while both choose at once is
    /// not there until both have. Nor is the number behind all chance.
    pub fn hidden(&self, who: Option<crate::Who>) -> Cup {
        let mut c = Cup { seed: 0, ..self.clone() };
        for no in 0..c.duels.len() {
            let side = who.and_then(|w| self.side_of(no as No, w));
            let half = |o: &Open| o.sides[0] != o.sides[1] && self.turn_at(no as No, o) == Some(Turn::Both);
            if let Some(open) = self.open(no as No).filter(half) {
                for p in c.duels[no].picks.iter_mut().filter(|p| p.game == open.game && p.step == open.step && p.side != side) {
                    p.name.clear();
                }
            }
        }
        c
    }
}
