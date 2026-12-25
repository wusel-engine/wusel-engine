// SPDX-License-Identifier: GPL-3.0-or-later

//! Where everything is in the picture of a bracket: columns and rows, for whoever draws it.

use crate::{Cup, No, Part, Source};

/// How a bracket lies there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// From left to right.
    #[default]
    Long,
    /// From both sides to the final in the middle. Only for brackets where whoever loses is out;
    /// others stay long.
    Mirror,
}

/// What a round or a duel is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Title {
    /// A round of a table, from 1.
    Round(u8),
    /// So many are left.
    Last(u16),
    Quarter,
    Semi,
    Final,
    Third,
    /// The second final, if whoever had not lost yet has lost the first.
    Decider,
    /// Of those who have not lost yet, from 1.
    Upper(u8),
    UpperFinal,
    /// Of those who have lost once, from 1.
    Lower(u8),
    LowerFinal,
}

/// The middle of a duel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub no: No,
    pub x: f32,
    pub y: f32,
}

/// The winner of `from` goes on to a side of `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub from: No,
    pub to: No,
    pub side: u8,
}

/// What stands above a column, at `y` above its first duel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    pub title: Title,
    pub part: Part,
    pub round: u8,
    pub x: f32,
    pub y: f32,
}

/// Columns are 1 wide and duels 1 high, with their middle at a spot; the first of both is at 0.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Board {
    pub wide: f32,
    pub high: f32,
    pub spots: Vec<Spot>,
    pub lines: Vec<Line>,
    pub heads: Vec<Head>,
}

impl Board {
    pub fn spot(&self, no: No) -> Option<&Spot> {
        self.spots.iter().find(|s| s.no == no)
    }
}

impl Cup {
    /// Sides that nobody will ever come to, whatever happens: the draw had too few people.
    fn empty(&self) -> Vec<[bool; 2]> {
        let mut out: Vec<[bool; 2]> = Vec::with_capacity(self.duels.len());
        for d in &self.duels {
            let sides = d.sides.map(|s| match s {
                Source::Nobody => !d.part.is_table(),
                Source::Winner(n) => out[usize::from(n)] == [true; 2],
                Source::Loser(n) => out[usize::from(n)] != [false; 2],
                _ => false,
            });
            out.push(sides);
        }
        out
    }

    /// Is this duel played at all? In a bracket with too few people some are not.
    pub fn is_real(&self, no: No) -> bool {
        self.empty().get(usize::from(no)).is_some_and(|e| *e == [false; 2])
    }

    /// Which duel a side of a bracket really comes from, and whether as its winner. `None`: from the
    /// draw or a table.
    pub fn comes_from(&self, no: No, side: u8) -> Option<(No, bool)> {
        self.from(&self.empty(), no, side)
    }

    fn from(&self, empty: &[[bool; 2]], no: No, side: u8) -> Option<(No, bool)> {
        let mut source = *self.duel(no)?.sides.get(usize::from(side))?;
        loop {
            let (n, won) = match source {
                Source::Winner(n) => (n, true),
                Source::Loser(n) => (n, false),
                _ => return None,
            };
            match empty[usize::from(n)] {
                [false, false] => return Some((n, won)),
                [first, _] => source = self.duels[usize::from(n)].sides[usize::from(first)],
            }
        }
    }

    pub fn title(&self, no: No) -> Title {
        let Some(d) = self.duel(no) else { return Title::Round(1) };
        let rounds = |p: Part| self.duels.iter().filter(|d| d.part == p).map(|d| d.round + 1).max().unwrap_or(0);
        let double = rounds(Part::Final) > 0;
        let left = rounds(d.part) - d.round;
        match d.part {
            Part::Group(_) | Part::Swiss => Title::Round(d.round + 1),
            Part::Third => Title::Third,
            Part::Final if d.round == 0 => Title::Final,
            Part::Final => Title::Decider,
            Part::Lower if left == 1 => Title::LowerFinal,
            Part::Lower => Title::Lower(self.seen_round(d.part, d.round)),
            Part::Upper if double && left == 1 => Title::UpperFinal,
            Part::Upper if double => Title::Upper(d.round + 1),
            Part::Upper => match left {
                1 => Title::Final,
                2 => Title::Semi,
                3 => Title::Quarter,
                n => Title::Last(1 << n),
            },
        }
    }

    /// The number of a round among those in which somebody plays.
    fn seen_round(&self, part: Part, round: u8) -> u8 {
        let empty = self.empty();
        let mut all: Vec<u8> = self.duels.iter().zip(&empty).filter(|(d, e)| d.part == part && d.round <= round && **e == [false; 2]).map(|(d, _)| d.round).collect();
        all.sort_unstable();
        all.dedup();
        all.len().max(1) as u8
    }

    /// The picture of everything that is no table.
    pub fn board(&self, shape: Shape) -> Board {
        let empty = self.empty();
        let real = |n: usize| empty[n] == [false; 2];
        let last = |part: Part| (0..self.duels.len()).rev().find(|n| self.duels[*n].part == part && real(*n));
        let mut b = Board::default();
        let Some(top) = last(Part::Upper) else { return b };
        let double = last(Part::Final).is_some();
        let final_round = self.duels[top].round;
        if double {
            let column = |d: &crate::Duel| match (d.part, d.round) {
                (Part::Upper, 0) => 0.0,
                (Part::Upper, r) => f32::from(r) * 2.0 - 1.0,
                (_, r) => f32::from(r) + 1.0,
            };
            let mut rows = 0.0;
            let up = self.place(&empty, top as No, &column, &mut rows, &mut b.spots);
            let mut end = up;
            let mut right = column(&self.duels[top]);
            if let Some(low) = last(Part::Lower) {
                // (a row between the halves for the names of the rounds)
                rows += 1.0;
                end = self.place(&empty, low as No, &column, &mut rows, &mut b.spots);
                right = right.max(column(&self.duels[low]));
            }
            for n in (0..self.duels.len()).filter(|n| self.duels[*n].part == Part::Final) {
                b.spots.push(Spot { no: n as No, x: right + 1.0 + f32::from(self.duels[n].round), y: (up + end) / 2.0 });
            }
        } else {
            let semis = [0, 1].map(|s| self.from(&empty, top as No, s).map(|f| f.0));
            let mut rows = 0.0;
            let y = match (shape, semis) {
                (Shape::Mirror, [Some(left), Some(right)]) => {
                    let middle = f32::from(final_round);
                    let a = self.place(&empty, left, &|d| f32::from(d.round), &mut rows, &mut b.spots);
                    let mut others = Vec::new();
                    let mut rows = 0.0;
                    let z = self.place(&empty, right, &|d| 2.0 * middle - f32::from(d.round), &mut rows, &mut others);
                    // both semifinals lie at the same height
                    let (down, up) = ((a - z).max(0.0), (z - a).max(0.0));
                    others.iter_mut().for_each(|s| s.y += down);
                    b.spots.iter_mut().for_each(|s| s.y += up);
                    b.spots.extend(others);
                    b.spots.push(Spot { no: top as No, x: middle, y: a.max(z) });
                    a.max(z)
                }
                _ => self.place(&empty, top as No, &|d| f32::from(d.round), &mut rows, &mut b.spots),
            };
            if let Some(n) = last(Part::Third) {
                let x = b.spot(top as No).map_or(0.0, |s| s.x);
                b.spots.push(Spot { no: n as No, x, y: y + 1.5 });
            }
        }
        // columns in which nobody plays are not there
        let mut columns: Vec<f32> = b.spots.iter().map(|s| s.x).collect();
        columns.sort_by(f32::total_cmp);
        columns.dedup();
        for s in &mut b.spots {
            s.x = columns.iter().position(|c| *c == s.x).unwrap_or(0) as f32;
        }
        b.wide = columns.len() as f32;
        b.high = b.spots.iter().map(|s| s.y + 1.0).fold(0.0, f32::max);
        for s in &b.spots {
            for side in 0..2 {
                if let Some((from, true)) = self.from(&empty, s.no, side)
                    && self.duels[usize::from(s.no)].only.is_none()
                {
                    b.lines.push(Line { from, to: s.no, side });
                }
            }
            if let Some((first, _)) = self.duels[usize::from(s.no)].only {
                b.lines.push(Line { from: first, to: s.no, side: 0 });
            }
        }
        for s in &b.spots {
            let d = &self.duels[usize::from(s.no)];
            match b.heads.iter_mut().find(|h| (h.part, h.round, h.x) == (d.part, d.round, s.x)) {
                Some(h) => h.y = h.y.min(s.y),
                None => b.heads.push(Head { title: self.title(s.no), part: d.part, round: d.round, x: s.x, y: s.y }),
            }
        }
        b
    }

    /// Puts a duel in the middle of those its sides come from; one that has none gets a row of its
    /// own.
    fn place(&self, empty: &[[bool; 2]], no: No, column: &dyn Fn(&crate::Duel) -> f32, rows: &mut f32, out: &mut Vec<Spot>) -> f32 {
        let d = &self.duels[usize::from(no)];
        let from = [0, 1].map(|s| self.from(empty, no, s).filter(|(n, won)| *won && self.duels[usize::from(*n)].part == d.part));
        let ys: Vec<f32> = from.into_iter().flatten().map(|(n, _)| self.place(empty, n, column, rows, out)).collect();
        let y = if ys.is_empty() {
            *rows += 1.0;
            *rows - 1.0
        } else {
            ys.iter().sum::<f32>() / ys.len() as f32
        };
        out.push(Spot { no, x: column(d), y });
        y
    }
}
