// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the results make of the cup: who the sides of every duel are, and how it ended.

use crate::{Cup, Duel, No, Part, Source, Who, table::Row};
use serde::{Deserialize, Serialize};

/// Who is on one side of a duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Not known yet.
    #[default]
    Open,
    /// There will never be anybody.
    Nobody,
    Is(Who),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// Its sides are not known yet.
    #[default]
    Open,
    /// Can be played.
    Ready,
    /// Some of its games are played.
    Running,
    /// This side has won.
    Won(u8),
    /// This side goes on: there is nobody it could play.
    Free(u8),
    /// Nobody has won (only in tables).
    Draw,
    /// Neither side came.
    Nobody,
    /// Not needed: the cup is decided without it.
    Void,
}

impl End {
    pub fn is_over(self) -> bool {
        !matches!(self, End::Open | End::Ready | End::Running)
    }
}

/// How a duel stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stand {
    pub sides: [Side; 2],
    pub end: End,
}

impl Stand {
    pub fn winner(&self) -> Side {
        match self.end {
            End::Won(s) | End::Free(s) => self.sides[usize::from(s)],
            e if e.is_over() => Side::Nobody,
            _ => Side::Open,
        }
    }

    pub fn loser(&self) -> Side {
        match self.end {
            End::Won(s) => self.sides[usize::from(1 - s)],
            e if e.is_over() => Side::Nobody,
            _ => Side::Open,
        }
    }
}

impl Cup {
    /// Works out everything that follows from the results, in one go from the first duel to the
    /// last. A duel that was played by others than those who belong there now is new again.
    pub(crate) fn settle(&mut self) {
        let before = std::mem::take(&mut self.stands);
        let mut tables: Vec<(Part, Option<Vec<Row>>)> = Vec::new();
        for n in 0..self.duels.len() {
            let part = self.duels[n].part;
            if part == Part::Swiss && self.duels[n].round > 0 && self.duels[n].spot == 0 {
                self.pair(n);
            }
            let sides = self.duels[n].sides.map(|s| match s {
                Source::Entry(w) => Side::Is(w),
                Source::Winner(k) => self.stands[usize::from(k)].winner(),
                Source::Loser(k) => self.stands[usize::from(k)].loser(),
                Source::Group { group, place } => self.from_table(&mut tables, Part::Group(group), place),
                Source::Table(place) => self.from_table(&mut tables, Part::Swiss, place),
                Source::Later => Side::Open,
                Source::Nobody => Side::Nobody,
            });
            if before.get(n).is_some_and(|b| b.sides != sides && matches!(b.sides, [Side::Is(_), Side::Is(_)])) && self.duels[n].has_begun() {
                self.duels[n].clear();
            }
            let end = self.end(&self.duels[n], sides);
            self.stands.push(Stand { sides, end });
        }
    }

    fn from_table(&self, tables: &mut Vec<(Part, Option<Vec<Row>>)>, part: Part, place: u8) -> Side {
        if !tables.iter().any(|t| t.0 == part) {
            let over = self.duels.iter().zip(&self.stands).filter(|(d, _)| d.part == part).all(|(_, s)| s.end.is_over());
            tables.push((part, over.then(|| self.table(part))));
        }
        match tables.iter().find(|t| t.0 == part) {
            Some((_, Some(rows))) => rows.get(usize::from(place)).map_or(Side::Nobody, |r| Side::Is(r.who)),
            _ => Side::Open,
        }
    }

    fn end(&self, d: &Duel, sides: [Side; 2]) -> End {
        if let Some((no, side)) = d.only {
            match self.stands[usize::from(no)].end {
                End::Won(s) if s == side => {}
                e if e.is_over() => return End::Void,
                _ => return End::Open,
            }
        }
        let who = match sides {
            [Side::Open, _] | [_, Side::Open] => return End::Open,
            [Side::Nobody, Side::Nobody] => return End::Nobody,
            [Side::Is(_), Side::Nobody] => return End::Free(0),
            [Side::Nobody, Side::Is(_)] => return End::Free(1),
            [Side::Is(a), Side::Is(b)] => [a, b],
        };
        let score = d.score();
        if let Some(s) = (0..2).find(|s| score[usize::from(*s)] > d.best / 2) {
            return End::Won(s);
        }
        let gone = [0, 1].map(|n| d.gone[n] || self.entries[usize::from(who[n])].out);
        match gone {
            [true, true] => return End::Nobody,
            [true, false] => return End::Won(1),
            [false, true] => return End::Won(0),
            _ => {}
        }
        // (a table can do with nobody having won; who goes on in a bracket has to be found)
        if d.part.is_table() && d.games.len() >= usize::from(d.best) {
            return match score[0].cmp(&score[1]) {
                std::cmp::Ordering::Greater => End::Won(0),
                std::cmp::Ordering::Less => End::Won(1),
                _ => End::Draw,
            };
        }
        if d.games.is_empty() { End::Ready } else { End::Running }
    }

    /// Who meets whom in the round of the Swiss table that begins with this duel, as soon as the one
    /// before is over and as long as nothing of this one has happened.
    fn pair(&mut self, first: usize) {
        let round = self.duels[first].round;
        let here: Vec<usize> = (first..self.duels.len()).take_while(|n| self.duels[*n].part == Part::Swiss && self.duels[*n].round == round).collect();
        if here.iter().any(|n| self.duels[*n].has_begun()) {
            return;
        }
        let over = self.stands[first - here.len()..first].iter().all(|s| s.end.is_over());
        let mut pairs = if over { self.swiss_pairs() } else { Vec::new() };
        pairs.resize(here.len(), if over { [Source::Nobody; 2] } else { [Source::Later; 2] });
        for (n, p) in here.into_iter().zip(pairs) {
            self.duels[n].sides = p;
        }
    }

    /// The next round: whoever has as many points as somebody else and has not met them, the better
    /// half against the other one. If somebody is left over it is the last one who has not been yet.
    fn swiss_pairs(&self) -> Vec<[Source; 2]> {
        let rows = self.table(Part::Swiss);
        let points = |w: Who| rows.iter().find(|r| r.who == w).map_or(0, |r| r.points);
        let mut met: Vec<(Who, Who)> = Vec::new();
        let mut rested: Vec<Who> = Vec::new();
        for (_, s) in self.duels.iter().zip(&self.stands).filter(|(d, _)| d.part == Part::Swiss) {
            match s.sides {
                [Side::Is(a), Side::Is(b)] => met.extend([(a, b), (b, a)]),
                [Side::Is(a), Side::Nobody] | [Side::Nobody, Side::Is(a)] => rested.push(a),
                _ => {}
            }
        }
        let mut left: Vec<Who> = rows.iter().map(|r| r.who).filter(|w| !self.entries[usize::from(*w)].out).collect();
        let mut rest = None;
        // whoever rests must leave pairs for all others
        let rests: Vec<Option<Who>> = if left.len() % 2 == 1 {
            let mut all: Vec<Who> = left.iter().rev().copied().filter(|w| !rested.contains(w)).collect();
            all.extend(left.iter().rev().copied().filter(|w| rested.contains(w)));
            all.into_iter().map(Some).collect()
        } else {
            vec![None]
        };
        let mut found = None;
        for r in &rests {
            let those: Vec<Who> = left.iter().copied().filter(|w| Some(*w) != *r).collect();
            let mut steps = 20_000;
            let mut out = Vec::new();
            if pairs(&those, &points, &met, &mut out, &mut steps) {
                (found, rest) = (Some(out), *r);
                break;
            }
        }
        // everybody has met everybody who is left: again, then
        let found = found.unwrap_or_else(|| {
            rest = rests[0];
            left.retain(|w| Some(*w) != rest);
            left.chunks(2).map(|p| (p[0], p[1])).collect()
        });
        let mut out: Vec<[Source; 2]> = found.into_iter().map(|(a, b)| [Source::Entry(a), Source::Entry(b)]).collect();
        out.extend(rest.map(|w| [Source::Entry(w), Source::Nobody]));
        out
    }

    /// Duels that count for a part.
    pub(crate) fn of(&self, part: Part) -> impl Iterator<Item = (No, &Duel, &Stand)> {
        self.duels.iter().zip(&self.stands).enumerate().filter(move |(_, (d, _))| d.part == part).map(|(n, (d, s))| (n as No, d, s))
    }
}

/// `left` in the order of the table. Finds pairs of people who have not met, close to each other.
fn pairs(left: &[Who], points: &dyn Fn(Who) -> u16, met: &[(Who, Who)], out: &mut Vec<(Who, Who)>, steps: &mut u32) -> bool {
    let Some((&first, others)) = left.split_first() else { return true };
    // those with the same points, beginning in the middle of them, then all others from above
    let same = others.iter().take_while(|w| points(**w) == points(first)).count();
    let middle = same / 2;
    let order = (middle..same).chain(0..middle).chain(same..others.len());
    for k in order {
        if *steps == 0 {
            return false;
        }
        *steps -= 1;
        if met.contains(&(first, others[k])) {
            continue;
        }
        out.push((first, others[k]));
        let rest: Vec<Who> = others.iter().enumerate().filter(|(n, _)| *n != k).map(|(_, w)| *w).collect();
        if pairs(&rest, points, met, out, steps) {
            return true;
        }
        out.pop();
    }
    false
}
