// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where everything is in the picture of a bracket, for whoever draws it: a [`Board`] has columns
//! and rows, and [`Board::lay`] makes boxes and lines of them in any size.

use crate::{Cup, No, Part, Source};
use serde::{Deserialize, Serialize};

/// How a bracket lies there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// From left to right.
    #[default]
    Long,
    /// From both sides to the final in the middle. Only for brackets where whoever loses is out;
    /// others stay long.
    Mirror,
}

/// What a round or a duel is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub no: No,
    pub x: f32,
    pub y: f32,
}

/// The winner of `from` goes on to a side of `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub from: No,
    pub to: No,
    pub side: u8,
}

/// What stands above a column, at `y` above its first duel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub title: Title,
    pub part: Part,
    pub round: u8,
    pub x: f32,
    pub y: f32,
}

/// Columns are 1 wide and duels 1 high, with their middle at a spot; the first of both is at 0.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Board {
    pub wide: f32,
    pub high: f32,
    pub spots: Vec<Spot>,
    pub lines: Vec<Line>,
    pub heads: Vec<Head>,
}

/// How large everything is, in whatever unit the picture has.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Size {
    /// The box of a duel.
    pub wide: f32,
    pub high: f32,
    /// Between two columns, where the lines turn, and between two boxes above each other.
    pub across: f32,
    pub down: f32,
    /// Height of the name of a round, which stands right above its first box. At most what is free
    /// there: half a box and one and a half times `down`.
    pub head: f32,
}

impl Default for Size {
    fn default() -> Size {
        Size { wide: 220.0, high: 60.0, across: 48.0, down: 24.0, head: 32.0 }
    }
}

/// The upper left corner and the size.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Box {
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub high: f32,
}

/// A bracket in a size.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Laid {
    pub wide: f32,
    pub high: f32,
    pub boxes: Vec<(No, Box)>,
    /// From the side of one box to the side of another one, straight or with two corners. They end
    /// at the half of the box where the winner will stand.
    pub lines: Vec<(Line, Vec<(f32, f32)>)>,
    pub heads: Vec<(Head, Box)>,
}

impl Board {
    pub fn spot(&self, no: No) -> Option<&Spot> {
        self.spots.iter().find(|s| s.no == no)
    }

    /// Boxes, lines and names of rounds in this size.
    pub fn lay(&self, size: &Size) -> Laid {
        if self.spots.is_empty() {
            return Laid::default();
        }
        let (step, row) = (size.wide + size.across, size.high + size.down);
        let head = size.head.min(row / 2.0 + size.down);
        let at = |x: f32, y: f32| Box { x: x * step, y: head + y * row, wide: size.wide, high: size.high };
        let boxes: Vec<(No, Box)> = self.spots.iter().map(|s| (s.no, at(s.x, s.y))).collect();
        let of = |no: No| boxes.iter().find(|b| b.0 == no).map(|b| b.1);
        let way = |l: &Line| {
            let (a, b) = (of(l.from)?, of(l.to)?);
            // (to the right, or in the other half of a mirrored bracket to the left)
            let (x, end, turn) = if a.x < b.x { (a.x + a.wide, b.x, b.x - size.across / 2.0) } else { (a.x, b.x + b.wide, b.x + b.wide + size.across / 2.0) };
            let from = a.y + a.high / 2.0;
            // (one that comes alone from this side and lies at the same height is straight)
            let beside = |o: &Line| of(o.from).is_some_and(|o| (o.x < b.x) == (a.x < b.x));
            let only = !self.lines.iter().any(|o| o.to == l.to && o.side != l.side && beside(o));
            let to = b.y + b.high * if only && (from - b.y - b.high / 2.0).abs() < 0.01 { 0.5 } else { [0.25, 0.75][usize::from(l.side.min(1))] };
            let all = if from == to { vec![(x, from), (end, to)] } else { vec![(x, from), (turn, from), (turn, to), (end, to)] };
            Some((*l, all))
        };
        Laid {
            wide: self.wide * step - size.across,
            high: head + self.high * row - size.down,
            lines: self.lines.iter().filter_map(way).collect(),
            heads: self.heads.iter().map(|h| (*h, at(h.x, h.y))).map(|(h, b)| (h, Box { y: b.y - head, high: head, ..b })).collect(),
            boxes,
        }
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

    /// All duels that are played.
    pub fn real(&self) -> Vec<No> {
        self.empty().iter().enumerate().filter(|(_, e)| **e == [false; 2]).map(|(n, _)| n as No).collect()
    }

    /// Which duel a side of a bracket really comes from, and whether as its winner. `None`: from the
    /// draw or a table.
    pub fn comes_from(&self, no: No, side: u8) -> Option<(No, bool)> {
        if self.duel(no)?.part.is_table() {
            return None;
        }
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
        if d.part.is_table() {
            return Title::Round(d.round + 1);
        }
        let rounds = |p: Part| self.duels.iter().filter(|d| d.part == p).map(|d| d.round + 1).max().unwrap_or(0);
        let double = rounds(Part::Final) > 0;
        let left = rounds(d.part) - d.round;
        match d.part {
            Part::Third => Title::Third,
            Part::Final if d.round == 0 => Title::Final,
            Part::Final => Title::Decider,
            Part::Lower if left == 1 => Title::LowerFinal,
            Part::Lower => Title::Lower(self.seen_round(d.part, d.round)),
            Part::Upper if double && left == 1 => Title::UpperFinal,
            Part::Upper if double => Title::Upper(d.round + 1),
            _ => match left {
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
