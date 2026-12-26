// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tables, and who has come in which place.

use crate::{Cup, End, Part, Side, Who};
use serde::{Deserialize, Serialize};

/// Somebody in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Row {
    pub who: Who,
    /// Two for every duel won (also without playing), one if nobody has.
    pub points: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    /// Single games.
    pub games: [u16; 2],
    /// The points of all they have played against: how hard it was.
    pub against: u16,
}

/// Where somebody has come in, from one place to another: whoever loses in the same round shares
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub who: Who,
    pub from: u16,
    pub to: u16,
}

impl Cup {
    /// The groups there are.
    pub fn groups(&self) -> Vec<Part> {
        let mut out: Vec<Part> = Vec::new();
        for d in &self.duels {
            if matches!(d.part, Part::Group(_)) && !out.contains(&d.part) {
                out.push(d.part);
            }
        }
        out
    }

    /// The table of a part as it is now, the best first. Equal points: what they did against each
    /// other counts (in groups), or how good those were they played (Swiss), then the games, then
    /// the draw.
    pub fn table(&self, part: Part) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let swiss = part == Part::Swiss;
        // (in the order of the draw: the last word where all else is equal)
        let mut there = vec![swiss; self.entries.len()];
        for s in self.duels.iter().filter(|d| !swiss && d.part == part).flat_map(|d| d.sides) {
            if let crate::Source::Entry(w) = s {
                there[usize::from(w)] = true;
            }
        }
        rows.extend(self.order.iter().filter(|w| there[usize::from(**w)]).map(|w| Row { who: *w, ..Row::default() }));
        let at = |rows: &[Row], w: Who| rows.iter().position(|r| r.who == w);
        for (_, d, s) in self.of(part) {
            let score = d.score().map(u16::from);
            for side in 0..2 {
                let Side::Is(who) = s.sides[side] else { continue };
                let Some(n) = at(&rows, who) else { continue };
                let r = &mut rows[n];
                r.games[0] += score[side];
                r.games[1] += score[1 - side];
                match s.end {
                    End::Won(w) | End::Free(w) if usize::from(w) == side => (r.points, r.won) = (r.points + 2, r.won + 1),
                    End::Won(_) | End::Nobody => r.lost += 1,
                    End::Draw => (r.points, r.drawn) = (r.points + 1, r.drawn + 1),
                    _ => {}
                }
            }
        }
        // against whom, and what came out of it
        let points: Vec<(Who, u16)> = rows.iter().map(|r| (r.who, r.points)).collect();
        for (_, _, s) in self.of(part) {
            if let ([Side::Is(a), Side::Is(b)], true) = (s.sides, s.end.is_over()) {
                for (me, other) in [(a, b), (b, a)] {
                    if let (Some(n), Some(p)) = (at(&rows, me), points.iter().find(|p| p.0 == other)) {
                        rows[n].against += p.1;
                    }
                }
            }
        }
        let among = |those: &[Who], me: Who| -> u16 {
            let duels = self.of(part).filter(|(_, _, s)| s.sides.iter().all(|x| matches!(x, Side::Is(w) if those.contains(w))));
            duels.map(|(_, _, s)| if s.winner() == Side::Is(me) { 2 } else { u16::from(s.end == End::Draw && s.sides.contains(&Side::Is(me))) }).sum()
        };
        rows.sort_by_key(|r| std::cmp::Reverse(r.points));
        let mut out: Vec<Row> = Vec::new();
        while !rows.is_empty() {
            let same = rows.iter().take_while(|r| r.points == rows[0].points).count();
            let mut part: Vec<Row> = rows.drain(..same).collect();
            let those: Vec<Who> = part.iter().map(|r| r.who).collect();
            let better = |r: &Row| i32::from(r.games[0]) - i32::from(r.games[1]);
            part.sort_by_key(|r| std::cmp::Reverse((if swiss { r.against } else { among(&those, r.who) }, better(r), r.games[0])));
            out.append(&mut part);
        }
        out
    }

    /// Everybody whose place nothing can change any more, the best first.
    pub fn places(&self) -> Vec<Place> {
        let mut out: Vec<Place> = Vec::new();
        let bracket = self.duels.iter().any(|d| !d.part.is_table());
        if bracket {
            self.places_in_bracket(&mut out);
            // whoever has not come out of the tables, all of the same place together
            let parts: Vec<Part> = if self.groups().is_empty() { vec![Part::Swiss] } else { self.groups() };
            if parts.iter().any(|p| self.of(*p).any(|(_, _, s)| !s.end.is_over())) || self.of(parts[0]).next().is_none() {
                return out;
            }
            let inside: Vec<Who> = self.in_bracket();
            let tables: Vec<Vec<Row>> = parts.iter().map(|p| self.table(*p)).collect();
            let mut next = inside.len() as u16 + 1;
            for n in 0..tables.iter().map(Vec::len).max().unwrap_or(0) {
                let those: Vec<Who> = tables.iter().filter_map(|t| t.get(n)).map(|r| r.who).filter(|w| !inside.contains(w)).collect();
                let to = next + those.len() as u16 - u16::from(!those.is_empty());
                out.extend(those.iter().map(|w| Place { who: *w, from: next, to }));
                next += those.len() as u16;
            }
        } else if self.has_begun() && self.stands.iter().all(|s| s.end.is_over()) {
            let part = self.duels.first().map_or(Part::Swiss, |d| d.part);
            out.extend(self.table(part).iter().enumerate().map(|(n, r)| Place { who: r.who, from: n as u16 + 1, to: n as u16 + 1 }));
        }
        out
    }

    /// Everybody who has a place in the bracket.
    fn in_bracket(&self) -> Vec<Who> {
        let first = self.duels.iter().zip(&self.stands).filter(|(d, _)| d.part == Part::Upper && d.round == 0);
        first.flat_map(|(_, s)| s.sides).filter_map(|x| if let Side::Is(w) = x { Some(w) } else { None }).collect()
    }

    fn places_in_bracket(&self, out: &mut Vec<Place>) {
        let mut left = self.in_bracket();
        let known = self.duels.iter().zip(&self.stands).filter(|(d, _)| d.part == Part::Upper && d.round == 0).all(|(_, s)| !s.sides.contains(&Side::Open));
        if !known {
            return;
        }
        let double = self.duels.last().is_some_and(|d| d.part == Part::Final);
        // rounds in which somebody goes for good, the first one first
        let mut rounds: Vec<Vec<usize>> = Vec::new();
        let of = |f: &dyn Fn(&crate::Duel) -> Option<u8>| {
            let mut all: Vec<Vec<usize>> = Vec::new();
            for (n, d) in self.duels.iter().enumerate() {
                if let Some(r) = f(d) {
                    let r = usize::from(r);
                    all.resize(all.len().max(r + 1), Vec::new());
                    all[r].push(n);
                }
            }
            all
        };
        if double {
            rounds.extend(of(&|d| (d.part == Part::Lower).then_some(d.round)));
            rounds.extend(of(&|d| (d.part == Part::Final).then_some(0)));
        } else {
            rounds.extend(of(&|d| (d.part == Part::Upper).then_some(d.round)));
        }
        let third = self.duels.iter().position(|d| d.part == Part::Third);
        let last = rounds.len().saturating_sub(1);
        let mut found = Vec::new();
        for (r, duels) in rounds.iter().enumerate() {
            if !duels.iter().all(|n| self.stands[*n].end.is_over()) {
                break;
            }
            // who goes: everybody in this round who is not in a later one
            let mut gone: Vec<Who> = Vec::new();
            let mut stays: Vec<Who> = Vec::new();
            for n in duels {
                let s = &self.stands[*n];
                if let Side::Is(w) = s.winner() {
                    stays.push(w);
                }
                gone.extend(s.sides.iter().filter_map(|x| if let Side::Is(w) = x { Some(*w) } else { None }));
            }
            if r == last {
                // (with a second final the later one counts)
                stays = duels.iter().rev().filter_map(|n| if let Side::Is(w) = self.stands[*n].winner() { Some(w) } else { None }).take(1).collect();
            }
            gone.retain(|w| !stays.contains(w) && left.contains(w));
            gone.sort_unstable();
            gone.dedup();
            // (two who both did not come in the upper half are gone when one of them would have lost
            // in the lower one)
            if double && r < last {
                let falls = |d: &crate::Duel| if d.round == 0 { 0 } else { usize::from(d.round) * 2 - 1 };
                let both = self.duels.iter().zip(&self.stands).filter(|(d, s)| d.part == Part::Upper && s.end == End::Nobody && falls(d) == r);
                gone.extend(both.flat_map(|(_, s)| s.sides).filter_map(|x| if let Side::Is(w) = x { Some(w) } else { None }).filter(|w| left.contains(w)));
            }
            left.retain(|w| !gone.contains(w));
            let from = left.len() as u16 + 1;
            let to = left.len() as u16 + gone.len() as u16;
            let small = !double && r + 1 == last;
            match third.map(|n| (&self.stands[n], n)).filter(|_| small) {
                Some((s, _)) if s.end.is_over() => {
                    let first = if let Side::Is(w) = s.winner() { Some(w) } else { None };
                    for w in gone {
                        let place = if first.is_none() { (from, to) } else if first == Some(w) { (from, from) } else { ((from + 1).min(to), to) };
                        found.push(Place { who: w, from: place.0, to: place.1 });
                    }
                }
                Some(_) => {}
                None => found.extend(gone.iter().map(|w| Place { who: *w, from, to })),
            }
            if r == last {
                found.extend(left.iter().map(|w| Place { who: *w, from: 1, to: left.len() as u16 }));
            }
        }
        found.sort_by_key(|p| p.from);
        out.extend(found);
    }
}
