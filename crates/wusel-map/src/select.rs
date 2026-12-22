// SPDX-License-Identifier: GPL-3.0-or-later

//! Copying a piece of a map and putting it down elsewhere, also turned,
//! mirrored, or on another map.

use crate::doc::{Document, Game, Layer, Thing, blocked};
use crate::edit::Editor;
use crate::grid::{Grid, Hex, Transform, hex};
use crate::rings;
use crate::terrain::{Table, layer_of};
use crate::{Error, Result};

/// What to copy or paste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct What {
    pub ground: bool,
    pub heights: bool,
    pub objects: bool,
    pub resources: bool,
    pub owner: bool,
    pub things: bool,
}

impl What {
    pub const ALL: What =
        What { ground: true, heights: true, objects: true, resources: true, owner: true, things: true };
    pub const NONE: What =
        What { ground: false, heights: false, objects: false, resources: false, owner: false, things: false };

    fn layers(self) -> Vec<Layer> {
        let mut out = Vec::new();
        let mut add = |on: bool, layers: &[Layer]| {
            if on {
                out.extend(layers);
            }
        };
        add(self.objects, &[Layer::Object, Layer::Animal]);
        add(self.resources, &[Layer::Resource]);
        add(self.owner, &[Layer::Owner, Layer::Dark]);
        add(self.ground, &[Layer::Harbour]);
        out
    }
}

/// A copied piece. Places are steps from its middle.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub ground: Game,
    pub landscape: u8,
    cells: Vec<Hex>,
    /// Terrain by cell, for ground with rings.
    terrain: Vec<u16>,
    /// Terrain of triangles that lie wholly in the piece.
    triangles: Vec<(Hex, bool, u16)>,
    heights: Vec<u16>,
    layers: Vec<(Layer, Vec<u16>)>,
    names: Vec<String>,
    things: Vec<(Hex, Thing)>,
}

impl Clip {
    pub fn cells(&self) -> &[Hex] {
        &self.cells
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

/// The points of an upright rectangle on the screen between two corners,
/// sorted.
pub fn rectangle(grid: &Grid, from: usize, to: usize) -> Vec<usize> {
    let (p, d) = (grid.hex(from), grid.way(from, to));
    // half points to the right
    let across = 2 * d.a - d.b;
    let (left, right) = (across.min(0), across.max(0));
    let mut out = Vec::new();
    for b in d.b.min(0)..=d.b.max(0) {
        for a in (left + b).div_euclid(2)..=(right + b).div_euclid(2) + 1 {
            if (left..=right).contains(&(2 * a - b)) {
                out.extend(grid.at(p + hex(a, b)));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Copies the given points; `middle` is where the pointer holds the piece.
pub fn copy(doc: &Document, cells: &[usize], middle: usize) -> Clip {
    let grid = doc.grid();
    let mut inside = vec![false; grid.len()];
    let mut cells: Vec<usize> = cells.iter().copied().filter(|&i| i < grid.len()).collect();
    cells.sort_unstable();
    cells.dedup();
    for &i in &cells {
        inside[i] = true;
    }
    let middle = middle.min(grid.len() - 1);
    let place = |i: usize| grid.way(middle, i);
    let mut triangles = Vec::new();
    if doc.ground().has_triangles() {
        for &i in &cells {
            for second in [false, true] {
                let corners = Grid::corners(grid.hex(i), second);
                if corners.iter().all(|&c| grid.at(c).is_some_and(|c| inside[c])) {
                    triangles.push((place(i), second, doc.get(layer_of(second), i)));
                }
            }
        }
    }
    let values = |l: Layer| cells.iter().map(|&i| doc.get(l, i)).collect::<Vec<u16>>();
    let of_thing = |t: &Thing| {
        let i = grid.index(t.x, t.y)?;
        inside[i].then(|| (place(i), t.clone()))
    };
    Clip {
        ground: doc.ground(),
        landscape: doc.landscape(),
        cells: cells.iter().map(|&i| place(i)).collect(),
        terrain: if doc.ground().has_rings() { values(Layer::Ground) } else { Vec::new() },
        triangles,
        heights: values(Layer::Height),
        layers: What::ALL.layers().into_iter().map(|l| (l, values(l))).collect(),
        names: doc.names().iter().map(|(_, n)| n.to_owned()).collect(),
        things: doc.things().iter().filter_map(of_thing).collect(),
    }
}

/// How a piece is put down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paste {
    pub what: What,
    /// Sixths of a full turn, clockwise.
    pub turns: u8,
    /// Mirrored left and right, before turning.
    pub mirrored: bool,
    /// Heights fit the ground at the middle instead of staying as they were.
    pub follow: bool,
}

impl Default for Paste {
    fn default() -> Self {
        Paste { what: What::ALL, turns: 0, mirrored: false, follow: false }
    }
}

impl Editor {
    /// Copies and removes: objects, resources and things go; the ground
    /// stays.
    pub fn cut(&mut self, cells: &[usize], middle: usize) -> Clip {
        let clip = copy(self.doc(), cells, middle);
        self.clear(cells);
        clip
    }

    /// Removes objects, resources, owners and things of the given points.
    pub fn clear(&mut self, cells: &[usize]) {
        let mut sorted: Vec<usize> = cells.iter().copied().filter(|&i| i < self.grid().len()).collect();
        sorted.sort_unstable();
        self.step("clear", |e| {
            let mark = e.mark();
            for &i in &sorted {
                for l in [Layer::Object, Layer::Animal, Layer::Resource, Layer::Owner] {
                    e.set(l, i, 0);
                }
            }
            e.remove_things_on(&sorted);
            e.tidy(mark);
        });
    }

    /// `cells` must be sorted.
    fn remove_things_on(&mut self, cells: &[usize]) {
        for n in (0..self.doc().things().len()).rev() {
            let t = &self.doc().things()[n];
            if self.grid().index(t.x, t.y).is_some_and(|i| cells.binary_search(&i).is_ok()) {
                self.remove_thing(n);
            }
        }
    }

    /// The points a paste would cover, for showing it under the pointer.
    pub fn paste_cells(&self, clip: &Clip, at: usize, how: &Paste) -> Vec<usize> {
        let turn = Transform::turn(how.turns, how.mirrored);
        let p = self.grid().hex(at);
        clip.cells.iter().filter_map(|&d| self.grid().at(p + turn.direction(d))).collect()
    }

    /// Puts a piece down with its middle at `at`, and its mirror images. The
    /// ground can only come from a map of the same game.
    pub fn paste(&mut self, clip: &Clip, at: usize, how: &Paste) -> Result<()> {
        if at >= self.grid().len() {
            return Err(Error::Invalid("the point is not on the map".into()));
        }
        let same = clip.ground == self.doc().ground();
        if how.what.ground && !(same && clip.landscape == self.doc().landscape()) && !clip.cells.is_empty() {
            return Err(Error::Invalid("the ground of this piece belongs to another game".into()));
        }
        self.step("paste", |e| {
            // done in one go so that half a piece is never left behind
            let mut names = vec![0];
            for n in &clip.names {
                names.push(e.name(n)?);
            }
            let mark = e.mark();
            e.paste_here(clip, at, how, &names)?;
            e.tidy(mark);
            Ok(())
        })
    }

    fn paste_here(&mut self, clip: &Clip, at: usize, how: &Paste, names: &[u16]) -> Result<()> {
        let grid = *self.grid();
        let images = self.images().clone();
        let turn = Transform::turn(how.turns, how.mirrored);
        let p = grid.hex(at);
        // every point with the cell of the piece it gets; where mirror images
        // overlap the first cell wins, the same one in every image
        let mut points: Vec<(usize, usize)> = Vec::new();
        for (n, &d) in clip.cells.iter().enumerate() {
            if let Some(i) = grid.at(p + turn.direction(d)) {
                points.extend(images.of(&grid, i).into_iter().map(|(j, _)| (j, n)));
            }
        }
        points.sort_unstable();
        points.dedup_by_key(|c| c.0);

        if how.what.ground {
            if let Some(table) = Table::of(clip.ground) {
                let pieces: Vec<(usize, u16)> = points.iter().map(|&(i, n)| (i, clip.terrain[n])).collect();
                for (i, t) in rings::place(&grid, table, &self.doc().full_layer(Layer::Ground), &pieces) {
                    self.set(Layer::Ground, i, t);
                }
            }
            let mut triangles: Vec<(usize, bool, usize, u16)> = Vec::new();
            for (n, &(d, second, terrain)) in clip.triangles.iter().enumerate() {
                let (owner, second) = turn.triangle(d, second);
                if let Some(i) = grid.at(p + owner) {
                    let all = images.of_triangle(&grid, i, second);
                    triangles.extend(all.into_iter().map(|(j, s)| (j, s, n, terrain)));
                }
            }
            triangles.sort_unstable();
            triangles.dedup_by_key(|t| (t.0, t.1));
            for (i, second, _, terrain) in triangles {
                self.set(layer_of(second), i, terrain);
            }
        }
        if how.what.heights {
            let zero = clip.cells.iter().position(|&d| d == hex(0, 0));
            let by = match zero {
                Some(n) if how.follow => self.doc().get(Layer::Height, at) as i32 - clip.heights[n] as i32,
                _ => 0,
            };
            let wanted: Vec<(usize, i32)> =
                points.iter().map(|&(i, n)| (i, clip.heights[n] as i32 + by)).collect();
            self.set_heights(&wanted);
        }
        let players = self.doc().info().players.len() as u16;
        for (layer, values) in &clip.layers {
            if !how.what.layers().contains(layer) {
                continue;
            }
            for &(i, n) in &points {
                let v = match layer {
                    Layer::Object => names.get(values[n] as usize).copied().unwrap_or(0),
                    // land of players this map does not have
                    Layer::Owner if values[n] > players => 0,
                    _ => values[n],
                };
                self.set(*layer, i, v);
            }
        }
        if how.what.things {
            let covered: Vec<usize> = points.iter().map(|c| c.0).collect();
            self.remove_things_on(&covered);
            for (d, thing) in &clip.things {
                let Some(i) = grid.at(p + turn.direction(*d)) else { continue };
                let (x, y) = grid.xy(i);
                let name = clip.names.get((thing.name as usize).wrapping_sub(1)).map_or("", String::as_str);
                let garrison = |&(g, n): &(u16, u8)| (names.get(g as usize).copied().unwrap_or(0), n);
                let garrison = thing.garrison.iter().map(garrison).collect();
                let owner = if thing.owner as u16 > players { 0 } else { thing.owner };
                if !name.is_empty() {
                    self.place_thing(name, Thing { x, y, owner, garrison, ..thing.clone() })?;
                }
            }
        }
        // buildings do not come along in the blocked ground
        for &(i, _) in &points {
            let old = self.doc().get(Layer::Blocked, i);
            if how.what.things && old & blocked::BUILDING != 0 {
                self.set(Layer::Blocked, i, old & !(blocked::BUILDING | blocked::SLOW));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Brush;
    use crate::doc::ThingKind;
    use crate::grid::Symmetry;
    use crate::rings::Grow;
    use crate::tools::Tool;

    fn ground(t: u16) -> Tool {
        Tool::Ground { mix: vec![(t, 1)], grow: Grow::Auto }
    }

    #[test]
    fn rectangles() {
        for g in [Game::S2, Game::S4] {
            let grid = Grid::new(g, 32, 32);
            let r = rectangle(&grid, 10 * 32 + 10, 10 * 32 + 14);
            assert_eq!(r.len(), 5);
            let (a, b) = (10 * 32 + 10, 14 * 32 + 16);
            assert_eq!(rectangle(&grid, a, b), rectangle(&grid, b, a));
            assert!(rectangle(&grid, a, b).contains(&a) && rectangle(&grid, a, b).contains(&b));
        }
    }

    #[test]
    fn copy_turn_paste() {
        for g in [Game::S2, Game::S4] {
            let mut e = Editor::new(Document::new(g, 0, 64, 64).unwrap());
            let (from, to) = (30 * 64 + 16, 32 * 64 + 45);
            let terrain = if g == Game::S2 { 1 } else { 64 };
            e.stroke(&ground(if g == Game::S2 { 8 } else { 16 }), &Brush::round(20), 32 * 64 + 32, 32 * 64 + 32, 1).unwrap();
            e.stroke(&ground(terrain), &Brush::round(3), from, from, 1).unwrap();
            e.stroke(&Tool::Raise(9), &Brush::round(2), from, from, 1).unwrap();
            let name = if g == Game::S2 { "s2:tree_1.0" } else { "s4:cactus1" };
            let id = e.name(name).unwrap();
            e.set(Layer::Object, from + 1, id);
            let thing = Thing { kind: ThingKind::Building, name: 0, x: 16, y: 31, owner: 1, amount: 0, garrison: vec![], marks: 0 };
            e.place_thing("s2:bakery", thing).unwrap();
            let cells = e.grid().around(from, 5);
            let clip = copy(e.doc(), &cells, from);
            for turns in 0..6 {
                for mirrored in [false, true] {
                    let before = e.doc().clone();
                    let how = Paste { turns, mirrored, ..Paste::default() };
                    e.paste(&clip, to, &how).unwrap();
                    let turn = Transform::turn(turns, mirrored);
                    let count = |d: &Document, at: usize| {
                        d.grid().around(at, 3).iter().filter(|&&i| d.get(Layer::Ground, i) == terrain).count()
                    };
                    assert_eq!(count(e.doc(), to), count(&before, from), "{g:?} {turns}");
                    let i = e.grid().at(e.grid().hex(to) + turn.direction(hex(1, 0))).unwrap();
                    assert_eq!(e.doc().object(i), name);
                    assert_eq!(e.doc().get(Layer::Height, to), before.get(Layer::Height, from));
                    assert_eq!(e.doc().things().len(), 2);
                    e.undo();
                    assert!(*e.doc() == before);
                }
            }
            // copying back gives the same piece
            e.paste(&clip, from, &Paste::default()).unwrap();
            assert_eq!(copy(e.doc(), &cells, from), clip);
        }
    }

    #[test]
    fn mirrored_paste() {
        let mut e = Editor::new(Document::new(Game::S4, 0, 64, 64).unwrap());
        e.set_symmetry(Symmetry::BothDiagonals).unwrap();
        e.stroke(&ground(16), &Brush::round(30), 32 * 64 + 20, 32 * 64 + 20, 1).unwrap();
        e.stroke(&ground(32), &Brush::round(3), 32 * 64 + 20, 32 * 64 + 20, 1).unwrap();
        let clip = copy(e.doc(), &e.grid().around(32 * 64 + 20, 6), 32 * 64 + 20);
        // over the middle, where all four images overlap
        e.paste(&clip, 30 * 64 + 31, &Paste { turns: 2, ..Paste::default() }).unwrap();
        let images = e.images().clone();
        for l in Layer::ALL {
            // light follows the slope and is not the same in mirror images
            if l == Layer::Light {
                continue;
            }
            for i in 0..e.grid().len() {
                for (j, _) in images.of(e.grid(), i) {
                    assert_eq!(e.doc().get(l, i), e.doc().get(l, j), "{l:?}");
                }
            }
        }
        let table = Table::of(Game::S4).unwrap();
        assert!(rings::misfits(e.grid(), table, e.doc().layer(Layer::Ground)).is_empty());
    }

    #[test]
    fn cut_and_other_games() {
        let mut e = Editor::new(Document::new(Game::S2, 0, 32, 32).unwrap());
        let id = e.name("s2:granite_1.6").unwrap();
        e.set(Layer::Object, 100, id);
        let cells = e.grid().around(100, 2);
        let clip = e.cut(&cells, 100);
        assert_eq!(e.doc().object(100), "");
        let mut other = Editor::new(Document::new(Game::S4, 0, 32, 32).unwrap());
        assert!(other.paste(&clip, 500, &Paste::default()).is_err());
        let what = What { objects: true, ..What::NONE };
        other.paste(&clip, 500, &Paste { what, ..Paste::default() }).unwrap();
        assert_eq!(other.doc().object(500), "s2:granite_1.6");
    }
}
