// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody's number in the middle of their country, on small maps: there are more players than
//! colours the eye can tell apart.

use crate::color::{FIRST, ink, too_similar};

/// When a player's number is to be seen beside the colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    /// As in the original games.
    #[default]
    Never,
    /// When somebody could mix up two of the colours.
    Alike,
    Always,
}

impl Show {
    /// Whether they are to be seen with these players.
    pub fn now(self, colors: impl IntoIterator<Item = [u8; 3]>) -> bool {
        match self {
            Show::Never => false,
            Show::Always => true,
            Show::Alike => {
                let colors: Vec<_> = colors.into_iter().collect();
                // (no need to look so closely at so many)
                colors.len() > FIRST.len() || too_similar(&colors)
            }
        }
    }
}

/// Rows of a digit, three points wide.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b011, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// Collects whose land the pixels of a picture show, then writes the numbers.
#[derive(Debug, Clone, Default)]
pub struct Numbers {
    width: i32,
    height: i32,
    /// The picture goes on at the other side (land without edges).
    joined: bool,
    /// By player number; nobody (0) has none.
    land: Vec<Vec<(i32, i32)>>,
}

impl Numbers {
    pub fn new(width: u32, height: u32, joined: bool) -> Self {
        Self { width: width as i32, height: height as i32, joined, land: Vec::new() }
    }

    /// This pixel belongs to player `owner` (from 1; 0: to nobody).
    pub fn add(&mut self, owner: u8, x: u32, y: u32) {
        let owner = usize::from(owner);
        if owner == 0 {
            return;
        }
        if self.land.len() <= owner {
            self.land.resize(owner + 1, Vec::new());
        }
        self.land[owner].push((x as i32, y as i32));
    }

    /// From `a` to `b`, the short way round.
    fn way(&self, a: i32, b: i32, side: i32) -> i32 {
        let d = b - a;
        if self.joined && side > 0 { (d + side / 2).rem_euclid(side) - side / 2 } else { d }
    }

    /// The pixel of the country closest to its middle.
    fn middle(&self, land: &[(i32, i32)]) -> Option<(i32, i32)> {
        let &(x0, y0) = land.first()?;
        let from = |&(x, y): &(i32, i32)| (self.way(x0, x, self.width), self.way(y0, y, self.height));
        let sum = land.iter().map(from).fold((0i64, 0i64), |s, d| (s.0 + i64::from(d.0), s.1 + i64::from(d.1)));
        let count = land.len() as i64;
        let (mx, my) = ((sum.0 / count) as i32, (sum.1 / count) as i32);
        land.iter().copied().min_by_key(|p| {
            let (x, y) = from(p);
            ((x - mx).pow(2) + (y - my).pow(2), *p)
        })
    }

    /// Writes the numbers into the picture (red, green, blue, opacity): on a plate in the player's
    /// colour. Where there is no room for all of them, the larger countries have theirs.
    pub fn write(&self, rgba: &mut [u8], color: impl Fn(u8) -> [u8; 3]) {
        let mut all: Vec<usize> = (1..self.land.len()).filter(|&n| !self.land[n].is_empty()).collect();
        all.sort_by_key(|&n| (std::cmp::Reverse(self.land[n].len()), n));
        let mut taken: Vec<[i32; 4]> = Vec::new();
        for n in all {
            let Some((x, y)) = self.middle(&self.land[n]) else { continue };
            let text = n.to_string();
            let (w, h) = (text.len() as i32 * 4 + 1, 7);
            if w > self.width || h > self.height {
                return;
            }
            let (left, top) = ((x - w / 2).clamp(0, self.width - w), (y - h / 2).clamp(0, self.height - h));
            if taken.iter().any(|t| left < t[0] + t[2] && t[0] < left + w && top < t[1] + t[3] && t[1] < top + h) {
                continue;
            }
            taken.push([left, top, w, h]);
            let plate = color(n as u8);
            let ink = ink(plate);
            for dy in 0..h {
                for dx in 0..w {
                    let digit = text.as_bytes()[(dx / 4).min(text.len() as i32 - 1) as usize] - b'0';
                    let (column, row) = (dx % 4, dy - 1);
                    let on = (1..4).contains(&column) && (0..5).contains(&row) && DIGITS[usize::from(digit)][row as usize] & (0b1000 >> column) != 0;
                    let c = if on { ink } else { plate };
                    let at = ((top + dy) * self.width + left + dx) as usize * 4;
                    if let Some(pixel) = rgba.get_mut(at..at + 4) {
                        pixel.copy_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_the_middle_of_a_country() {
        let mut n = Numbers::new(40, 20, true);
        // around the edge of a land without edges
        for y in 5..14 {
            for x in 32..48 {
                n.add(17, x % 40, y);
            }
        }
        n.add(2, 39, 9);
        assert_eq!(n.middle(&n.land[17]), Some((39, 9)));
        let mut picture = vec![0; 40 * 20 * 4];
        n.write(&mut picture, |p| if p == 17 { [250, 250, 0] } else { [255, 0, 0] });
        let count = |c: [u8; 4]| picture.chunks(4).filter(|p| *p == c).count();
        // 8 points of the one, 9 of the seven are ink
        assert_eq!((count([0, 0, 0, 255]), count([250, 250, 0, 255])), (15, 9 * 7 - 15));
        assert_eq!(count([255, 0, 0, 255]), 0, "no room for the smaller one");
    }

    #[test]
    fn nobody_at_all() {
        let mut picture = vec![7; 16];
        Numbers::new(2, 2, false).write(&mut picture, |_| [0; 3]);
        assert_eq!(picture, [7; 16]);
    }
}
