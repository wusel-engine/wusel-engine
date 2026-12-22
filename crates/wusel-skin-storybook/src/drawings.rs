// SPDX-License-Identifier: GPL-3.0-or-later
//! Landmarks, trees, flags and icons: `assets/drawings.txt`.

use crate::{
    color::Rgb,
    cut::{Path, Sheet},
};
use std::collections::HashMap;

const FILE: &str = include_str!("../assets/drawings.txt");

struct Piece {
    depth: usize,
    color: Rgb,
    alpha: f32,
    path: Path,
}

/// Sheets on each other, the lowest first.
pub struct Drawing(Vec<Piece>);

pub struct Drawings(HashMap<&'static str, Drawing>);

fn piece(line: &str) -> Option<Piece> {
    let mut words = line.splitn(3, ' ');
    let (kind, color, path) = (words.next()?, words.next()?, Path::read(words.next()?)?);
    let v = |i: usize| u8::from_str_radix(color.get(i..i + 2)?, 16).ok();
    let alpha = if color.len() > 6 { v(6)? as f32 / 255.0 } else { 1.0 };
    let color = [v(0)?, v(2)?, v(4)?];
    let (depth, path) = match kind.strip_prefix('s') {
        Some(wide) => (0, path.stroke(wide.parse().ok()?, false)),
        None => (kind.parse().ok()?, path),
    };
    Some(Piece { depth, color, alpha, path })
}

impl Drawings {
    pub fn new() -> Drawings {
        Drawings::read(FILE)
    }

    /// A line that is not as it should be is left out (the tests find it).
    fn read(file: &'static str) -> Drawings {
        let mut all: HashMap<&str, Drawing> = HashMap::new();
        let mut name = "";
        for line in file.lines() {
            if let Some(n) = line.strip_prefix("= ") {
                name = n.trim();
                all.insert(name, Drawing(Vec::new()));
            } else if let (Some(p), Some(d)) = (piece(line), all.get_mut(name)) {
                d.0.push(p);
            }
        }
        Drawings(all)
    }

    /// Its foot (icons: the upper left corner) at `x`, `y`.
    pub fn draw(&self, to: &mut Sheet, name: &str, x: f32, y: f32, scale: f32) {
        let Some(d) = self.0.get(name) else { return };
        for p in &d.0 {
            to.cut_with(&p.path.at(x, y, scale), p.color, p.alpha, p.depth, to.k * scale);
        }
    }

    /// Mirrored, perhaps in other colours.
    pub fn draw_back(&self, to: &mut Sheet, name: &str, x: f32, y: f32, scale: f32, color: impl Fn(Rgb) -> Rgb) {
        let Some(d) = self.0.get(name) else { return };
        for p in &d.0 {
            to.cut_with(&p.path.map(|q| (x - q.0 * scale, y + q.1 * scale)), color(p.color), p.alpha, p.depth, to.k * scale);
        }
    }

    /// In other colours.
    pub fn draw_in(&self, to: &mut Sheet, name: &str, x: f32, y: f32, scale: f32, color: impl Fn(Rgb) -> Rgb) {
        let Some(d) = self.0.get(name) else { return };
        for p in &d.0 {
            to.cut_with(&p.path.at(x, y, scale), color(p.color), p.alpha, p.depth, to.k * scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_understood() {
        let mut names = 0;
        for (n, line) in FILE.lines().enumerate() {
            if line.starts_with("= ") {
                names += 1;
            } else {
                assert!(piece(line).is_some(), "line {}: {line}", n + 1);
            }
        }
        assert_eq!(names, Drawings::new().0.len());
        assert!(Drawings::new().0.values().all(|d| !d.0.is_empty()));
    }
}
