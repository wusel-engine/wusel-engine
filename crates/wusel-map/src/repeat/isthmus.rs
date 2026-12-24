// SPDX-License-Identifier: GPL-3.0-or-later

//! Copies of a map without an edge that nobody can leave on foot.
//!
//! Most maps of Settlers II and many of Widelands are an island, or a valley
//! among mountains: side by side, every copy would stay a world of its own.
//! If the players of the map live on one land, an isthmus leads from every
//! copy to the next, where the way is shortest. It is dug into the map
//! itself before it is repeated, so all copies are still the same and
//! nothing has a seam, mirror images neither.

use super::{Layout, Repeat};
use crate::brush::noise;
use crate::doc::{Document, Game, Layer};
use crate::edit::Editor;
use crate::grid::{Grid, Hex};
use crate::land::{Floor, Lands};
use crate::terrain::{Kind, kinds, layer_of};
use crate::tools::Tool;
use crate::{Result, heights};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// From the middle to the side, in the middle of the way and at its ends.
const NARROW: i32 = 4;
const WIDE: i32 = 7;
/// It rises or falls by so much with every step.
const RISE: i32 = 2;
/// So many times ways are looked for. (One leads to the right and one down;
/// more are needed where the land of a map is only one across its edges.)
const MOST: usize = 12;

/// A map as far as this needs it.
pub struct Isle<'a> {
    pub ground: Game,
    pub size: (u16, u16),
    /// By number of the terrain.
    pub kinds: Vec<Option<Kind>>,
    /// The first and the second triangle of every point.
    pub terrain: [&'a [u16]; 2],
    pub heights: &'a [u16],
    pub starts: Vec<usize>,
    /// Where ships land: ways keep away from there.
    pub harbours: Vec<usize>,
}

/// What an isthmus changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dug {
    /// Point, whether its second triangle, and the new terrain.
    pub triangles: Vec<(usize, bool, u16)>,
    pub heights: Vec<(usize, u16)>,
    /// The points it covers.
    pub points: Vec<usize>,
}

/// One way from land to land.
struct Way {
    /// On the large map, from the last point of the one land to the first of
    /// the other.
    points: Vec<usize>,
}

impl Isle<'_> {
    /// What has to change on the map so that everybody can walk to everybody
    /// when it is repeated. Empty if they can already, or if not even the
    /// players of the one map can.
    pub fn joined(&self, repeat: Repeat) -> Result<Vec<Dug>> {
        let (w, h) = self.size;
        let old = Grid::new(self.ground, w, h);
        // A few copies stand for any number: two, or four if every other one
        // is a mirror image, as then there are two kinds of borders.
        let enough = if repeat.mirrored { 4 } else { 2 };
        let few = Repeat { across: repeat.across.min(enough), down: repeat.down.min(enough), ..repeat };
        let layout = Layout::new(self.ground, w, h, few, [0; 4])?;
        let mut terrain = self.terrain.map(<[u16]>::to_vec);
        let mut relief = Document::blank(self.ground, 0, w, h);
        relief.set_layer(Layer::Height, self.heights.to_vec());
        let floor = Floor::new(old, [&terrain[0], &terrain[1]], &self.kinds);
        if few.copies() == 1 || homes(&floor, &self.starts).1.len() != 1 {
            return Ok(Vec::new());
        }
        let starts: Vec<usize> = (0..layout.copies()).flat_map(|c| self.starts.iter().filter_map(move |&i| Some((c, i)))).filter_map(|(c, i)| layout.target(c, i)).collect();
        let keep_off = self.keep_off(&old);
        let mut out = Vec::new();
        for n in 0..MOST {
            let [first, second] = layout.triangles(&terrain[0], &terrain[1]);
            let floor = Floor::new(*layout.grid(), [&first, &second], &self.kinds);
            let (lands, homes) = homes(&floor, &starts);
            if homes.len() < 2 {
                return Ok(out);
            }
            let ways = shortest(&floor, &lands, &homes, |j| keep_off[layout.source(j).1]);
            if ways.is_empty() {
                break;
            }
            for (k, way) in ways.iter().enumerate() {
                let dug = self.dig(&layout, &relief, &terrain, way, (n * 16 + k) as u64);
                for &(i, second, t) in &dug.triangles {
                    terrain[usize::from(second)][i] = t;
                }
                for &(i, h) in &dug.heights {
                    relief.put(Layer::Height, i, h);
                }
                out.push(dug);
            }
        }
        Ok(out)
    }

    /// Near starts and harbours nobody digs if there is another way.
    fn keep_off(&self, grid: &Grid) -> Vec<bool> {
        let mut out = vec![false; grid.len()];
        for &i in self.starts.iter().chain(&self.harbours) {
            grid.around(i, WIDE + 3).into_iter().for_each(|j| out[j] = true);
        }
        out
    }

    fn dig(&self, layout: &Layout, relief: &Document, terrain: &[Vec<u16>; 2], way: &Way, seed: u64) -> Dug {
        let old = &relief.grid();
        let height = |i: usize| i32::from(relief.get(Layer::Height, i));
        let large = layout.grid();
        let n = way.points.len() as i32 - 1;
        // for every point of the map how far along and how far aside it lies
        let mut near: BTreeMap<usize, (i32, i32)> = BTreeMap::new();
        let mut spots: Vec<usize> = Vec::new();
        for (k, &j) in way.points.iter().enumerate() {
            let k = k as i32;
            let wide = (WIDE - k.min(n - k) / 2).max(NARROW);
            let c = large.hex(j);
            for d in Hex::within(wide + 2) {
                let p = c + d;
                let ragged = (noise(seed ^ 0x15_7A, (p.a.div_euclid(2) + p.b.div_euclid(2) * 4096) as usize) % 3) as i32 - 1;
                if d.straight2() > (wide + ragged) * (wide + ragged) {
                    continue;
                }
                let Some(at) = large.at(p) else { continue };
                spots.push(at);
                let i = layout.source(at).1;
                let here = (d.straight2(), k);
                near.entry(i).and_modify(|e| *e = (*e).min(here)).or_insert(here);
            }
        }
        // no single points out in the sea
        for _ in 0..2 {
            let lonely = |i: &usize| old.neighbours(*i).filter(|j| near.contains_key(j)).count() < 3;
            let lonely: Vec<usize> = near.keys().copied().filter(lonely).collect();
            lonely.iter().for_each(|i| _ = near.remove(i));
        }
        let bad = |t: u16| self.kinds.get(usize::from(t)).copied().flatten().is_none_or(Kind::is_blocked);
        let ends = [way.points[0], way.points[n as usize]].map(|j| layout.source(j).1);
        let [green_a, green_b] = ends.map(|i| self.green(old, terrain, i));
        let coast = self.coast(old, terrain);
        let mut out = Dug::default();
        // All triangles with every corner on it. (Looked for on the large map:
        // the triangles along the line of a mirror have others there.)
        spots.sort_unstable();
        spots.dedup();
        let is_near = |j: usize| near.contains_key(&layout.source(j).1);
        for &j in &spots {
            for second in [false, true] {
                let corners = Grid::corners(large.hex(j), second).map(|p| large.at(p).unwrap_or(j));
                let (i, there) = layout.source_triangle(j, second);
                if !bad(terrain[usize::from(there)][i]) || !corners.iter().all(|&c| is_near(c)) {
                    continue;
                }
                // (a rim of what the coast is made of, one triangle wide)
                let rim = corners.iter().any(|&c| large.neighbours(c).any(|m| !is_near(m)));
                let first_half = near.get(&layout.source(j).1).is_none_or(|e| e.1 * 2 <= n);
                let green = if first_half { green_a } else { green_b };
                let new = if rim { coast.or(green) } else { green.or(coast) };
                if let Some(t) = new {
                    out.triangles.push((i, there, t));
                }
            }
        }
        out.triangles.sort_unstable();
        out.triangles.dedup_by_key(|t| (t.0, t.1));
        let [a, b] = ends.map(height);
        let mut levels: Vec<(usize, i32)> = Vec::new();
        for (&i, &(_, k)) in &near {
            let was = height(i);
            if old.triangles_around(i).into_iter().flatten().all(|(j, second)| !bad(terrain[usize::from(second)][j])) {
                continue;
            }
            let least = (a - RISE * k).max(b - RISE * (n - k));
            let most = (a + RISE * k).min(b + RISE * (n - k));
            let bump = (noise(seed ^ 0xB0B, i / 3) % 2) as i32;
            // (the ends can be too far apart for both)
            let level = if least > most { (least + most) / 2 } else { (was + bump).clamp(least, most) };
            levels.push((i, level));
        }
        out.heights = heights::settle(relief, old, &levels);
        out.points = near.into_keys().collect();
        out
    }

    /// What houses can stand on near a point, else anywhere.
    fn green(&self, grid: &Grid, terrain: &[Vec<u16>; 2], at: usize) -> Option<u16> {
        let good = |t: &u16| self.kinds.get(usize::from(*t)).copied().flatten().is_some_and(Kind::is_building_land);
        let near = grid.around(at, 12).into_iter().flat_map(|i| [terrain[0][i], terrain[1][i]]).filter(good);
        most_frequent(near).or_else(|| most_frequent(terrain.iter().flatten().copied().filter(good)))
    }

    /// The land that lies beside water most often.
    fn coast(&self, grid: &Grid, terrain: &[Vec<u16>; 2]) -> Option<u16> {
        let kind = |t: u16| self.kinds.get(usize::from(t)).copied().flatten();
        let beside = |i: usize| {
            let around = grid.triangles_around(i).map(|t| t.map_or(0, |(j, s)| terrain[usize::from(s)][j]));
            let wet = around.iter().any(|&t| kind(t) == Some(Kind::Water));
            around.into_iter().filter(move |_| wet)
        };
        most_frequent((0..grid.len()).flat_map(beside).filter(|&t| kind(t).is_some_and(|k| !k.is_blocked() && k != Kind::Mountain)))
    }
}

fn most_frequent(all: impl Iterator<Item = u16>) -> Option<u16> {
    let mut count: BTreeMap<u16, usize> = BTreeMap::new();
    all.for_each(|t| *count.entry(t).or_default() += 1);
    count.into_iter().max_by_key(|&(t, n)| (n, Reverse(t))).map(|c| c.0)
}

/// The lands, and the numbers of those with a start.
fn homes(floor: &Floor, starts: &[usize]) -> (Lands, Vec<u32>) {
    let lands = Lands::new(&floor.grid, &floor.walkable(), |i, j| floor.step(i, j));
    let near = |i: usize| (0..12).find_map(|r| floor.grid.around(i, r).into_iter().map(|j| lands.number[j]).find(|&n| n != 0));
    let mut homes: Vec<u32> = starts.iter().map(|&i| near(i).unwrap_or(0)).collect();
    homes.sort_unstable();
    homes.dedup();
    (lands, homes)
}

/// The shortest way from the land of the first start to another one where
/// somebody starts: the parts of it where nobody can walk yet.
fn shortest(floor: &Floor, lands: &Lands, homes: &[u32], keep_off: impl Fn(usize) -> bool) -> Vec<Way> {
    let grid = &floor.grid;
    let home = homes[0];
    let mut best = vec![u32::MAX; grid.len()];
    let mut before = vec![usize::MAX; grid.len()];
    let mut open = BinaryHeap::new();
    for i in (0..grid.len()).filter(|&i| lands.number[i] == home) {
        best[i] = 0;
        // (only from the coast)
        if grid.neighbours(i).any(|j| lands.number[j] != home) {
            open.push((Reverse(0), Reverse(i)));
        }
    }
    let mut end = None;
    while let Some((Reverse(cost), Reverse(i))) = open.pop() {
        if cost > best[i] {
            continue;
        }
        let here = lands.number[i];
        if here != home && homes.binary_search(&here).is_ok() {
            end = Some(i);
            break;
        }
        for j in grid.neighbours(i) {
            let there = lands.number[j];
            let step = if there != 0 && there == here && floor.step(i, j) { 0 } else { floor.toil(j) };
            let sum = cost + step * if step > 0 && keep_off(j) { 8 } else { 1 };
            if sum < best[j] {
                (best[j], before[j]) = (sum, i);
                open.push((Reverse(sum), Reverse(j)));
            }
        }
    }
    let Some(mut i) = end else { return Vec::new() };
    let mut all = vec![i];
    while before[i] != usize::MAX {
        i = before[i];
        all.push(i);
    }
    all.reverse();
    // cut it into the parts between two lands
    let dry = |k: usize| lands.number[all[k]] != 0;
    let mut out = Vec::new();
    let mut from = 0;
    for k in 1..all.len() {
        if !dry(k) {
            continue;
        }
        if k > from + 1 || lands.number[all[k]] != lands.number[all[from]] {
            out.push(Way { points: all[from..=k].to_vec() });
        }
        from = k;
    }
    out
}

/// The same for a map of Settlers II, with everything that follows from new
/// ground. `None` if nothing has to change.
pub(super) fn of_document(doc: &Document, repeat: Repeat) -> Result<Option<Document>> {
    let grid = doc.grid();
    let points = |l: Layer| doc.layer(l).iter().enumerate().filter(|v| *v.1 != 0).map(|v| v.0).collect::<Vec<usize>>();
    let (first, second, heights) = (doc.full_layer(Layer::Ground), doc.full_layer(Layer::Ground2), doc.full_layer(Layer::Height));
    let isle = Isle {
        ground: doc.ground(),
        size: doc.size(),
        kinds: kinds(doc),
        terrain: [&first, &second],
        heights: &heights,
        starts: doc.info().players.iter().filter_map(|p| p.start).filter_map(|(x, y)| grid.index(x, y)).collect(),
        harbours: points(Layer::Harbour),
    };
    let all = isle.joined(repeat)?;
    if all.is_empty() {
        return Ok(None);
    }
    let trees = super::trees(doc);
    let mut e = Editor::new(doc.clone());
    for (n, dug) in all.iter().enumerate() {
        e.begin("isthmus");
        let mark = e.mark();
        for &(i, second, t) in &dug.triangles {
            e.set(layer_of(second), i, t);
        }
        for &(i, h) in &dug.heights {
            e.set(Layer::Height, i, h);
        }
        e.tidy(mark);
        if !trees.is_empty() {
            let mix = trees.iter().map(|t| (t.clone(), 1)).collect();
            let new: Vec<usize> = dug.triangles.iter().filter(|t| !t.1).map(|t| t.0).collect();
            e.fill(&Tool::Objects { mix, spacing: 3, fitting: true, replace: false }, &new, 10, n as u64)?;
        }
        e.commit();
    }
    Ok(Some(e.into_doc()))
}
