// SPDX-License-Identifier: GPL-3.0-or-later

//! A rough drawing the generator follows: a sheet of coarse cells, each with
//! what somebody wants to have there, or nothing: then chance decides.
//!
//! The sheet is laid out like the map, only with fewer points: a cell stands
//! for some 4 to 10 steps. It belongs to the [`Recipe`](crate::Recipe) and
//! goes with it into codes and lobbies. How the steps follow it is written in
//! `guide.rs`.
//!
//! In a recipe it is an object `sketch`:
//!
//! ```text
//! "size":   [columns, rows]
//! "cells":  runs, row by row: how many (nothing = 1), then a letter for what
//!           is there, or "^" for "the same as in the row above". What is
//!           missing at the end is empty.
//! "starts": [[column, row] or null, ...] by player
//! "close":  "loose", "roughly" or "closely"
//! ```

use crate::Note;
use crate::recipe::Recipe;
use crate::settings::Value;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use wusel_map::doc::Game;
use wusel_map::grid::{Grid, Images};

/// Cells of the longer side of a sheet.
pub const LEAST: u16 = 24;
pub const MOST: u16 = 96;
/// Sheets of later versions may be larger than those of this one.
const LARGEST: u16 = 256;
const MOST_STARTS: usize = wusel_map::doc::MAX_PLAYERS;
/// Places are in 256ths of a cell.
pub const CELL: i32 = 256;
/// From a row to the next one in the same measure.
const ROW: i32 = 222;

/// What is wanted at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u8)]
pub enum Paint {
    /// Left to chance.
    #[default]
    Chance,
    Land,
    Water,
    Mountain,
    Forest,
    Desert,
    Swamp,
    /// Mountains with snow.
    Snow,
    River,
    Stones,
    /// Mountains full of ore.
    Ore,
}

impl Paint {
    pub const COUNT: usize = 11;
    pub const ALL: [Paint; Paint::COUNT] = [
        Paint::Chance, Paint::Land, Paint::Water, Paint::Mountain, Paint::Forest, Paint::Desert, Paint::Swamp, Paint::Snow,
        Paint::River, Paint::Stones, Paint::Ore,
    ];

    /// For texts and scripts.
    pub fn key(self) -> &'static str {
        ["chance", "land", "water", "mountain", "forest", "desert", "swamp", "snow", "river", "stones", "ore"][self as usize]
    }

    pub fn from_key(key: &str) -> Option<Paint> {
        Paint::ALL.into_iter().find(|p| p.key() == key)
    }

    /// In a recipe: never change one.
    fn letter(self) -> char {
        ['.', 'l', 'w', 'm', 'f', 'd', 's', 'n', 'r', 't', 'o'][self as usize]
    }

    fn from_letter(letter: char) -> Option<Paint> {
        Paint::ALL.into_iter().find(|p| p.letter() == letter)
    }

    /// Everything but water and what is left to chance.
    pub fn is_land(self) -> bool {
        !matches!(self, Paint::Chance | Paint::Water)
    }

    pub fn is_high(self) -> bool {
        matches!(self, Paint::Mountain | Paint::Snow | Paint::Ore)
    }

    /// Red, green and blue on the sheet.
    pub fn color(self) -> [u8; 3] {
        match self {
            Paint::Chance => [236, 228, 208],
            Paint::Land => [150, 196, 96],
            Paint::Water => [70, 130, 190],
            Paint::Mountain => [140, 128, 118],
            Paint::Forest => [52, 112, 54],
            Paint::Desert => [226, 196, 110],
            Paint::Swamp => [98, 110, 78],
            Paint::Snow => [246, 248, 252],
            Paint::River => [60, 170, 226],
            Paint::Stones => [186, 186, 190],
            Paint::Ore => [196, 112, 52],
        }
    }
}

/// How closely the generator keeps to the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Close {
    Loose,
    #[default]
    Roughly,
    Closely,
}

impl Close {
    pub const ALL: [Close; 3] = [Close::Loose, Close::Roughly, Close::Closely];

    pub fn key(self) -> &'static str {
        ["loose", "roughly", "closely"][self as usize]
    }

    pub fn from_key(key: &str) -> Option<Close> {
        Close::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// The images of a sheet's cells, by a word of the setting `symmetry`.
pub fn symmetry(grid: &Grid, word: &str) -> Option<Images> {
    crate::space::symmetry(grid, word)
}

/// A place on the sheet as one sees it: across and down, in 256ths of a cell.
pub type Place = (i32, i32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sketch {
    width: u16,
    height: u16,
    cells: Vec<Paint>,
    /// By player the column and row of the cell.
    starts: Vec<Option<(u16, u16)>>,
    pub close: Close,
    /// What a later version has written.
    extra: BTreeMap<String, Json>,
}

impl Sketch {
    /// An empty sheet; columns and rows are made to fit the symmetries.
    pub fn new(width: u16, height: u16) -> Sketch {
        let fit = |n: u16| n.clamp(4, LARGEST).next_multiple_of(4);
        let (width, height) = (fit(width), fit(height));
        Sketch {
            width,
            height,
            cells: vec![Paint::Chance; usize::from(width) * usize::from(height)],
            starts: Vec::new(),
            close: Close::default(),
            extra: BTreeMap::new(),
        }
    }

    /// An empty sheet for the maps of a recipe.
    pub fn for_recipe(recipe: &Recipe) -> Sketch {
        let n = |id: &str| match recipe.get(id) {
            Some(Value::Number(n)) => *n,
            _ => 0,
        };
        let width = n("size").max(32);
        let height = if n("height") > 0 { n("height") } else { width };
        let step = if recipe.game().has_rings() { 8 } else { 4 };
        let long = (width.max(height) / step).clamp(LEAST.into(), MOST.into());
        let part = |n: i32| (n * long / width.max(height)).max(8) as u16;
        Sketch::new(part(width), part(height))
    }

    pub fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    /// The cells as points of a small map of a game.
    pub fn grid(&self, game: Game) -> Grid {
        Grid::new(game, self.width, self.height)
    }

    pub fn cells(&self) -> &[Paint] {
        &self.cells
    }

    pub fn get(&self, i: usize) -> Paint {
        self.cells.get(i).copied().unwrap_or_default()
    }

    pub fn set(&mut self, i: usize, paint: Paint) {
        if let Some(c) = self.cells.get_mut(i) {
            *c = paint;
        }
    }

    pub fn has(&self, paint: Paint) -> bool {
        self.cells.contains(&paint)
    }

    /// Nothing is painted and no start is set.
    pub fn is_blank(&self) -> bool {
        self.cells.iter().all(|c| *c == Paint::Chance) && self.starts.iter().all(Option::is_none)
    }

    /// The cell where a player (from 0) begins.
    pub fn start(&self, player: usize) -> Option<usize> {
        let (x, y) = (*self.starts.get(player)?)?;
        Some(usize::from(y) * usize::from(self.width) + usize::from(x))
    }

    /// The starts of all players that have one, as (player, cell).
    pub fn starts(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.starts.len()).filter_map(|p| Some((p, self.start(p)?)))
    }

    pub fn set_start(&mut self, player: usize, cell: Option<usize>) {
        if player >= MOST_STARTS {
            return;
        }
        let width = usize::from(self.width);
        let place = cell.filter(|c| *c < self.cells.len()).map(|c| ((c % width) as u16, (c / width) as u16));
        if self.starts.len() <= player {
            self.starts.resize(player + 1, None);
        }
        self.starts[player] = place;
        while self.starts.last().is_some_and(Option::is_none) {
            self.starts.pop();
        }
    }

    /// Where the middle of a cell lies on the sheet.
    pub fn place(&self, grid: &Grid, i: usize) -> Place {
        let p = grid.hex(i);
        ((2 * p.a - p.b) * (CELL / 2), p.b * ROW)
    }

    /// The cell at a place; `None` beside the sheet.
    pub fn cell(&self, grid: &Grid, at: Place) -> Option<usize> {
        let b = (2 * at.1 + ROW).div_euclid(2 * ROW);
        let a = (2 * (at.0 + b * (CELL / 2)) + CELL).div_euclid(2 * CELL);
        grid.at(wusel_map::grid::hex(a, b))
    }

    /// Whether everything is in the sheet of the wanted size.
    pub fn resized(&self, width: u16, height: u16) -> Sketch {
        let mut out = Sketch::new(width, height);
        (out.close, out.extra) = (self.close, self.extra.clone());
        let (w, h) = (usize::from(out.width), usize::from(out.height));
        let from = |n: usize, new: usize, old: u16| (2 * n + 1) * usize::from(old) / (2 * new);
        for y in 0..h {
            for x in 0..w {
                out.cells[y * w + x] = self.cells[from(y, h, self.height) * usize::from(self.width) + from(x, w, self.width)];
            }
        }
        let to = |n: u16, new: u16, old: u16| ((2 * u32::from(n) + 1) * u32::from(new) / (2 * u32::from(old))) as u16;
        out.starts = self.starts.iter().map(|s| s.map(|(x, y)| (to(x, out.width, self.width), to(y, out.height, self.height)))).collect();
        out
    }

    // Drawing

    /// Paints everything within `radius` of the straight line between two
    /// places, on all images as well. Whether that changed anything.
    pub fn stroke(&mut self, grid: &Grid, images: &Images, from: Place, to: Place, radius: i32, paint: Paint) -> bool {
        let radius = i64::from(radius.max(CELL * 5 / 8));
        let (dx, dy) = (i64::from(to.0 - from.0), i64::from(to.1 - from.1));
        let long = dx * dx + dy * dy;
        let (left, right) = (i64::from(from.0.min(to.0)) - radius, i64::from(from.0.max(to.0)) + radius);
        let rows = (i64::from(from.1.min(to.1)) - radius).div_euclid(ROW.into())..=(i64::from(from.1.max(to.1)) + radius).div_euclid(ROW.into());
        let mut changed = false;
        for b in rows {
            let half = b * i64::from(CELL / 2);
            for a in (left + half).div_euclid(CELL.into())..=(right + half).div_euclid(CELL.into()) + 1 {
                let (x, y) = (a * i64::from(CELL) - half - i64::from(from.0), b * i64::from(ROW) - i64::from(from.1));
                let t = if long == 0 { 0 } else { ((x * dx + y * dy) * 1024 / long).clamp(0, 1024) };
                let (x, y) = (x - dx * t / 1024, y - dy * t / 1024);
                if x * x + y * y > radius * radius {
                    continue;
                }
                let Some(i) = grid.at(wusel_map::grid::hex(a as i32, b as i32)) else { continue };
                for (j, _) in images.of(grid, i) {
                    changed |= self.cells[j] != paint;
                    self.cells[j] = paint;
                }
            }
        }
        changed
    }

    /// Paints the whole area of the same kind around a cell, and its images.
    pub fn fill(&mut self, grid: &Grid, images: &Images, at: usize, paint: Paint) -> bool {
        let old = self.get(at);
        if old == paint || at >= self.cells.len() {
            return false;
        }
        let mut list = vec![at];
        let mut inside = vec![false; self.cells.len()];
        inside[at] = true;
        while let Some(i) = list.pop() {
            for j in grid.neighbours(i) {
                if !inside[j] && self.cells[j] == old {
                    inside[j] = true;
                    list.push(j);
                }
            }
        }
        for i in (0..inside.len()).filter(|i| inside[*i]) {
            for (j, _) in images.of(grid, i) {
                self.cells[j] = paint;
            }
        }
        true
    }

    /// The same sheet with equal images: what is painted on one of them goes
    /// before what is left to chance.
    pub fn evened(&self, grid: &Grid, images: &Images) -> Sketch {
        let mut out = self.clone();
        if images.parts() > 1 {
            for i in 0..self.cells.len() {
                let mut all: Vec<usize> = images.of(grid, i).into_iter().map(|j| j.0).collect();
                all.sort_unstable();
                let first = all.iter().map(|j| self.cells[*j]).find(|p| *p != Paint::Chance);
                out.cells[i] = first.unwrap_or_default();
            }
        }
        out
    }

    /// How many of 100 painted cells look the same on all images.
    pub fn evenness(&self, grid: &Grid, images: &Images) -> i32 {
        let (mut all, mut same) = (0, 0);
        for i in 0..self.cells.len() {
            for (j, _) in images.of(grid, i).into_iter().skip(1) {
                let (a, b) = (self.cells[i], self.cells[j]);
                all += i32::from(a != Paint::Chance || b != Paint::Chance);
                same += i32::from(a == b && a != Paint::Chance);
            }
        }
        if all == 0 { 0 } else { same * 100 / all }
    }

    // In a recipe

    fn runs(&self) -> String {
        let w = usize::from(self.width);
        let end = self.cells.iter().rposition(|c| *c != Paint::Chance).map_or(0, |i| i + 1);
        let mut out = String::new();
        let mut i = 0;
        while i < end {
            let above = (i..end).take_while(|&j| j >= w && self.cells[j] == self.cells[j - w]).count();
            let same = (i..end).take_while(|&j| self.cells[j] == self.cells[i]).count();
            let (n, letter) = if above > same { (above, '^') } else { (same, self.cells[i].letter()) };
            if n > 1 {
                out += &n.to_string();
            }
            out.push(letter);
            i += n;
        }
        out
    }

    pub fn to_json(&self) -> Json {
        let mut out: Map<String, Json> = self.extra.clone().into_iter().collect();
        out.insert("size".into(), json!([self.width, self.height]));
        out.insert("cells".into(), json!(self.runs()));
        out.insert("close".into(), json!(self.close.key()));
        if !self.starts.is_empty() {
            out.insert("starts".into(), json!(self.starts));
        }
        Json::Object(out)
    }

    /// `None` if it is no sketch at all. What cannot be read is left to
    /// chance, and a note says so.
    pub fn from_json(json: &Json, notes: &mut Vec<Note>) -> Option<Sketch> {
        let all = json.as_object()?;
        let side = |n: usize| all.get("size")?.get(n)?.as_u64().filter(|n| (4..=LARGEST.into()).contains(n)).map(|n| n as u16);
        let (width, height) = (side(0)?, side(1)?);
        let mut out = Sketch::new(width, height);
        if (out.width, out.height) != (width, height) {
            return None;
        }
        let w = usize::from(width);
        let (mut at, mut count, mut strange) = (0usize, 0usize, false);
        for c in all.get("cells").and_then(Json::as_str).unwrap_or_default().chars() {
            if let Some(d) = c.to_digit(10) {
                count = (count * 10 + d as usize).min(out.cells.len());
                continue;
            }
            let paint = Paint::from_letter(c);
            strange |= paint.is_none() && c != '^';
            for _ in 0..count.max(1).min(out.cells.len() - at) {
                out.cells[at] = if c == '^' && at >= w { out.cells[at - w] } else { paint.unwrap_or_default() };
                at += 1;
            }
            count = 0;
        }
        out.close = match all.get("close").and_then(Json::as_str) {
            Some(word) => Close::from_key(word).unwrap_or_else(|| {
                strange = true;
                Close::default()
            }),
            None => Close::default(),
        };
        for (p, place) in all.get("starts").and_then(Json::as_array).into_iter().flatten().take(MOST_STARTS).enumerate() {
            let side = |n: usize, most: u16| place.get(n)?.as_u64().filter(|n| *n < most.into()).map(|n| n as usize);
            if let (Some(x), Some(y)) = (side(0, width), side(1, height)) {
                out.set_start(p, Some(y * w + x));
            }
        }
        for (key, value) in all {
            if !["size", "cells", "close", "starts"].contains(&key.as_str()) {
                strange = true;
                out.extra.insert(key.clone(), value.clone());
            }
        }
        if strange {
            notes.push(Note::UnknownSetting("sketch".into()));
        }
        Some(out)
    }
}

/// Something about a sketch that cannot work, with the cells to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    pub what: Wrong,
    pub cells: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    /// There is no land at all for anybody.
    NoLand,
    /// There is room for fewer players than there are.
    TooFew { players: usize, room: usize },
    /// A player (from 0) begins where there is no land.
    InWater(usize),
    /// A player has too little room around the start.
    Narrow(usize),
    /// Two players begin too close to each other.
    TooClose(usize, usize),
}

impl Wrong {
    /// The key of its text in [`crate::TEXTS`], and what is filled in; players count from 1.
    pub fn text(self) -> (&'static str, Vec<(&'static str, usize)>) {
        match self {
            Wrong::NoLand => ("gen-sketch-no-land", Vec::new()),
            Wrong::TooFew { players, room } => ("gen-sketch-too-few", vec![("players", players), ("room", room)]),
            Wrong::InWater(p) => ("gen-sketch-in-water", vec![("n", p + 1)]),
            Wrong::Narrow(p) => ("gen-sketch-narrow", vec![("n", p + 1)]),
            Wrong::TooClose(a, b) => ("gen-sketch-too-close", vec![("a", a + 1), ("b", b + 1)]),
        }
    }

    /// No good map can come out of it; the others are only said.
    pub fn is_fatal(self) -> bool {
        matches!(self, Wrong::NoLand | Wrong::TooFew { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blob() -> Sketch {
        let mut s = Sketch::new(64, 64);
        let grid = s.grid(Game::S4);
        let none = Images::none();
        assert!(s.stroke(&grid, &none, (0, 30 * ROW), (20 * CELL, 34 * ROW), 6 * CELL, Paint::Land));
        assert!(s.stroke(&grid, &none, (4 * CELL, 32 * ROW), (12 * CELL, 32 * ROW), 2 * CELL, Paint::Mountain));
        s.set_start(2, Some(30 * 64 + 30));
        s
    }

    fn back(s: &Sketch) -> (Sketch, Vec<Note>) {
        let mut notes = Vec::new();
        (Sketch::from_json(&s.to_json(), &mut notes).unwrap(), notes)
    }

    #[test]
    fn there_and_back() {
        for s in [Sketch::new(24, 32), blob()] {
            assert_eq!(back(&s), (s, vec![]));
        }
        assert!(blob().runs().len() < 500, "{}", blob().runs());
        let mut all = Sketch::new(24, 24);
        (0..all.cells.len()).for_each(|i| all.set(i, Paint::ALL[i * 7 % 11]));
        assert_eq!(back(&all).0, all);
    }

    #[test]
    fn strange_sheets() {
        let mut notes = Vec::new();
        let json = json!({ "size": [8, 8], "cells": "3l99999999999999z5^", "close": "very", "starts": [[9, 1], "x", [2, 3]], "ink": 1 });
        let s = Sketch::from_json(&json, &mut notes).unwrap();
        assert_eq!((notes.len(), s.get(2), s.get(3), s.start(0), s.start(2)), (1, Paint::Land, Paint::Chance, None, Some(26)));
        assert_eq!(s.to_json()["ink"], 1);
        for bad in [json!(1), json!({}), json!({ "size": [0, 8] }), json!({ "size": [8, 9000] }), json!({ "size": [9, 8] })] {
            assert_eq!(Sketch::from_json(&bad, &mut notes), None, "{bad}");
        }
    }

    #[test]
    fn places_and_cells() {
        for game in [Game::S2, Game::S4] {
            let s = Sketch::new(32, 32);
            let grid = s.grid(game);
            for i in 0..grid.len() {
                let (x, y) = s.place(&grid, i);
                assert_eq!(s.cell(&grid, (x + 90, y - 80)), Some(i), "{game:?}");
            }
        }
    }

    #[test]
    fn mirrored_strokes_and_fill() {
        let mut s = Sketch::new(32, 32);
        let grid = s.grid(Game::S2);
        let images = crate::space::symmetry(&grid, "left_right").unwrap();
        s.stroke(&grid, &images, (5 * CELL, 5 * ROW), (5 * CELL, 9 * ROW), CELL * 2, Paint::Land);
        assert_eq!(s.evenness(&grid, &images), 100);
        assert_eq!(s.evened(&grid, &images), s);
        assert_eq!((s.get(6 * 32 + 5), s.get(6 * 32 + 27)), (Paint::Land, Paint::Land));
        let blank = s.get(0);
        assert!(s.fill(&grid, &images, 0, Paint::Water) && !s.fill(&grid, &images, 0, Paint::Water));
        assert!(blank == Paint::Chance && !s.has(Paint::Chance));
    }

    #[test]
    fn another_size() {
        let s = blob();
        let twice = s.resized(96, 96);
        let count = |s: &Sketch| s.cells.iter().filter(|c| c.is_land()).count() * 1000 / s.cells.len();
        assert!((count(&twice) as i32 - count(&s) as i32).abs() < 12);
        assert_eq!(twice.start(2), Some(45 * 96 + 45));
    }
}
