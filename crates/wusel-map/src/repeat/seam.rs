// SPDX-License-Identifier: GPL-3.0-or-later

//! Where two copies of a map of Settlers III or IV meet.
//!
//! All around such a map lies the sea. Of it the rows and columns that are
//! water from one end to the other are left out, so that the copies move
//! together. What is left between them is either sea for ships, if the
//! players of the map do not all live on one land, or gets land bridges at
//! the narrowest places. Every seam gets the same ones, so all copies stay as
//! good as each other.

use super::{Layout, Repeat, lay};
use crate::Result;
use crate::brush::{Random, noise};
use crate::doc::{Document, Layer};
use crate::edit::Editor;
use crate::grid::{Grid, Hex, hex};
use crate::heights;
use crate::land::{Lands, walkable};
use crate::names::ObjectKind;
use crate::rings::Grow;
use crate::terrain::{BEACH, DEEP, GRASS, Kind, kinds};
use crate::tools::Tool;

/// Steps of open sea between two lands that ships should pass.
const STRAIT: u16 = 24;
/// A bridge at its narrowest and at its ends, from the middle to the side.
const NARROW: i32 = 7;
const WIDE: i32 = 12;
/// For every so many rows (columns) along a seam there may be one bridge more.
const EVERY: i32 = 224;
/// Bridges stay so far away from the corners of the map.
const CORNER: i32 = 28;
/// How far the ends of a bridge may be shifted against each other.
const ASKEW: i32 = 40;

/// The coast of a map, and how its copies are to be joined.
pub(super) struct Shore {
    /// What can be left out at the left, top, right and bottom.
    pub cut: [u16; 4],
    /// All starts are on one land.
    pub by_land: bool,
    /// From the point where it leaves one copy to that where it reaches the
    /// next; the second with the coordinates of its own copy.
    across: Vec<(Hex, Hex)>,
    down: Vec<(Hex, Hex)>,
}

fn is_water(doc: &Document, i: usize) -> bool {
    doc.get(Layer::Ground, i) <= DEEP
}

/// Water all along a side, in rows (columns).
fn sea(doc: &Document) -> [u16; 4] {
    let (w, h) = doc.size();
    let (w, h) = (usize::from(w), usize::from(h));
    let mut out = [w.min(h) / 2; 4];
    for y in 0..h {
        let row = |x: &usize| !is_water(doc, y * w + x);
        out[0] = out[0].min((0..w).position(|x| row(&x)).unwrap_or(w));
        out[2] = out[2].min((0..w).rev().position(|x| row(&x)).unwrap_or(w));
    }
    for x in 0..w {
        let column = |y: &usize| !is_water(doc, y * w + x);
        out[1] = out[1].min((0..h).position(|y| column(&y)).unwrap_or(h));
        out[3] = out[3].min((0..h).rev().position(|y| column(&y)).unwrap_or(h));
    }
    out.map(|n| n as u16)
}

impl Shore {
    pub fn of(doc: &Document) -> Shore {
        let sea = sea(doc);
        let grid = doc.grid();
        let walk = walkable(doc);
        let lands = Lands::new(&grid, &walk, |_, _| true);
        // (a start can lie under a tree or in a swamp)
        let land = |i: usize| (0..12).find_map(|r| grid.around(i, r).into_iter().map(|j| lands.number[j]).find(|&n| n != 0));
        let starts = doc.info().players.iter().filter_map(|p| p.start).filter_map(|(x, y)| grid.index(x, y));
        let mut homes: Vec<Option<u32>> = starts.map(land).collect();
        homes.sort_unstable();
        homes.dedup();
        if let [Some(home)] = homes[..] {
            let on = |i: usize| lands.number[i] == home;
            // one row stays, so that only water meets water
            let cut = sea.map(|n| n.saturating_sub(1));
            let across = bridges(grid.w, grid.h, cut, |x, y| on((y * grid.w + x) as usize));
            // the same with columns and rows exchanged
            let turned = [cut[1], cut[0], cut[3], cut[2]];
            let down = bridges(grid.h, grid.w, turned, |y, x| on((y * grid.w + x) as usize));
            let turn = |p: Hex| hex(p.b, p.a);
            let down: Vec<(Hex, Hex)> = down.into_iter().map(|(p, q)| (turn(p), turn(q))).collect();
            if !across.is_empty() && !down.is_empty() {
                return Shore { cut, by_land: true, across, down };
            }
        }
        let cut = sea.map(|n| n.saturating_sub(STRAIT / 2));
        Shore { cut, by_land: false, across: Vec::new(), down: Vec::new() }
    }

    /// Makes the copies on `out` fit together.
    pub fn join(&self, doc: &Document, layout: &Layout, out: &mut Document) -> Result<()> {
        shallow(out, layout);
        if !self.by_land {
            return Ok(());
        }
        let Repeat { across, down, .. } = layout.repeat();
        let mut changed = vec![false; if doc.things.is_empty() { 0 } else { layout.grid().len() }];
        for (bridges, pair) in [(&self.across, Repeat::new(2, 1)), (&self.down, Repeat::new(1, 2))] {
            let sideways = pair.across == 2;
            if (if sideways { across } else { down }) < 2 {
                continue;
            }
            let patch = build(doc, self.cut, pair, bridges)?;
            let [l, t, r, b] = self.cut.map(i32::from);
            let (wide, high) = (i32::from(doc.w) - l - r, i32::from(doc.h) - t - b);
            let (nx, ny) = if sideways { (across - 1, down) } else { (across, down - 1) };
            for at in (0..i32::from(ny)).flat_map(|y| (0..i32::from(nx)).map(move |x| hex(x * wide, y * high))) {
                for (p, values) in &patch {
                    let Some(i) = layout.grid().at(*p + at) else { continue };
                    let ground = values.iter().find(|v| v.0 == Layer::Ground).map(|v| v.1);
                    // Near a corner two bridges can meet, or shallow water of
                    // the other seam: what is nearer to the land counts. Both
                    // rise by single steps, so this does as well.
                    if ground.and_then(rank).zip(rank(out.get(Layer::Ground, i))).is_some_and(|(new, old)| new < old) {
                        continue;
                    }
                    values.iter().for_each(|&(layer, v)| out.put(layer, i, v));
                    if ground.is_some() && !changed.is_empty() {
                        changed[i] = true;
                    }
                }
            }
        }
        // ships of the map that would lie on the bridge now
        let w = usize::from(out.w);
        out.things.retain(|t| !changed.get(usize::from(t.y) * w + usize::from(t.x)).is_some_and(|c| *c));
        Ok(())
    }
}

/// The way from the deep water to the grass, step by step.
fn rank(ground: u16) -> Option<u16> {
    match ground {
        0..=DEEP => Some(DEEP - ground),
        BEACH => Some(DEEP + 1),
        GRASS => Some(DEEP + 2),
        _ => None,
    }
}

/// What a bridge changes at one point.
type Patch = Vec<(Hex, Vec<(Layer, u16)>)>;

/// The best places for bridges from the right side of a map to the left side
/// of the next copy. `on`: whether the land of the players is there.
fn bridges(w: i32, h: i32, cut: [u16; 4], on: impl Fn(i32, i32) -> bool) -> Vec<(Hex, Hex)> {
    let [left, top, right, bottom] = cut.map(i32::from);
    let last = |y: i32| (0..w).rev().find(|&x| on(x, y));
    let first = |y: i32| (0..w).find(|&x| on(x, y));
    let ends: Vec<(Option<i32>, Option<i32>)> = (0..h).map(|y| (last(y), first(y))).collect();
    let period = w - left - right;
    let corner = CORNER.min((h - top - bottom) / 5);
    let rows = top + corner..h - bottom - corner;
    // the shortest way from every row
    let mut ways: Vec<(i32, i32, Hex, Hex)> = Vec::new();
    for y in rows.clone() {
        let Some(from) = ends[y as usize].0.map(|x| hex(x, y)) else { continue };
        let to = (y - ASKEW..=y + ASKEW).filter(|z| rows.contains(z)).filter_map(|z| Some(hex(ends[z as usize].1?, z)));
        let long = |q: &Hex| (hex(q.a + period, q.b) - from).steps();
        if let Some(q) = to.min_by_key(|q| (long(q), (q.b - y).abs(), q.b)) {
            ways.push((long(&q), y, from, q));
        }
    }
    ways.sort_unstable_by_key(|w| (w.0, w.1));
    let Some(best) = ways.first().map(|w| w.0) else { return Vec::new() };
    let most = 1 + (rows.end - rows.start) / EVERY;
    let apart = ((rows.end - rows.start) / (most + 1)).max(2 * WIDE + 16);
    let mut out: Vec<(Hex, Hex)> = Vec::new();
    for (long, _, p, q) in ways {
        let middle = |(p, q): &(Hex, Hex)| (p.b + q.b) / 2;
        let far = |o: &(Hex, Hex)| (middle(o) - middle(&(p, q))).abs() >= apart;
        if long <= best * 3 / 2 + 12 && out.len() < most as usize && out.iter().all(far) {
            out.push((p, q));
        }
    }
    out
}

/// Water gets no deeper from one point to the next than by one step.
fn shallow(out: &mut Document, layout: &Layout) {
    let grid = out.grid();
    let (columns, rows) = layout.seams();
    let mut open: Vec<Vec<usize>> = vec![Vec::new(); usize::from(DEEP) + 1];
    let beside = |s: i32| [s - 1, s];
    let near_columns = columns.into_iter().flat_map(beside).flat_map(|x| (0..grid.h).map(move |y| (x, y)));
    let near_rows = rows.into_iter().flat_map(beside).flat_map(|y| (0..grid.w).map(move |x| (x, y)));
    for (x, y) in near_columns.chain(near_rows) {
        let i = (y * grid.w + x) as usize;
        if is_water(out, i) {
            open[usize::from(out.get(Layer::Ground, i))].push(i);
        }
    }
    for depth in 0..DEEP {
        while let Some(i) = open[usize::from(depth)].pop() {
            if out.get(Layer::Ground, i) != depth {
                continue;
            }
            for j in grid.neighbours(i) {
                if is_water(out, j) && out.get(Layer::Ground, j) > depth + 1 {
                    out.put(Layer::Ground, j, depth + 1);
                    open[usize::from(depth) + 1].push(j);
                }
            }
        }
    }
}

/// Builds the bridges between two copies and says what they change.
fn build(doc: &Document, cut: [u16; 4], pair: Repeat, bridges: &[(Hex, Hex)]) -> Result<Patch> {
    let layout = Layout::new(doc.ground(), doc.w, doc.h, pair, cut)?;
    let (w, h) = (layout.grid().w as u16, layout.grid().h as u16);
    let mut both = Document::blank(doc.ground(), doc.landscape(), w, h);
    both.names = doc.names.clone();
    lay(doc, &layout, 1, &mut both);
    shallow(&mut both, &layout);
    let grid = both.grid();
    let trees = trees(doc);
    let [l, t, r, b] = cut.map(i32::from);
    let next = if pair.across == 2 { hex(i32::from(doc.w) - l - r, 0) } else { hex(0, i32::from(doc.h) - t - b) };
    let mut e = Editor::new(both);
    e.begin("bridge");
    let start = e.mark();
    for (n, &(p, q)) in bridges.iter().enumerate() {
        let n = n as u64;
        let ways = way(&grid, p, q + next, n);
        // sand first, wider and ragged, then grass: land stays as it is, only its beach goes
        let of = |e: &Editor, i: usize| {
            let ground = kinds(e.doc());
            ground.get(usize::from(e.doc().get(Layer::Ground, i))).copied().flatten()
        };
        let sand: Vec<usize> = around(&grid, &ways, 2, 4, n).into_iter().filter(|&i| of(&e, i) == Some(Kind::Water)).collect();
        e.fill(&Tool::Ground { mix: vec![(BEACH, 1)], grow: Grow::Outside }, &sand, 100, n)?;
        let green = around(&grid, &ways, 0, 2, n + 99);
        let green: Vec<usize> = green.into_iter().filter(|&i| matches!(of(&e, i), Some(Kind::Water | Kind::Beach))).collect();
        e.fill(&Tool::Ground { mix: vec![(GRASS, 1)], grow: Grow::Outside }, &green, 100, n)?;
        relief(&mut e, &grid, &green, n);
        if !trees.is_empty() {
            // a few at the sides; the middle stays open for people and carts
            let inner = around(&grid, &ways, -3, 0, n);
            let side: Vec<usize> = green.iter().copied().filter(|i| inner.binary_search(i).is_err()).collect();
            let mix = trees.iter().map(|t| (t.clone(), 1)).collect();
            e.fill(&Tool::Objects { mix, spacing: 2, fitting: true, replace: false }, &side, 22, n)?;
        }
    }
    let mut seen: Vec<(usize, Layer)> = e.since(start).map(|(l, i)| (i, l)).collect();
    seen.sort_unstable();
    seen.dedup();
    let names = e.doc().names().len();
    let of_point = |c: &[(usize, Layer)]| (grid.hex(c[0].0), c.iter().map(|&(i, l)| (l, e.doc().get(l, i))).collect());
    let changes = seen.chunk_by(|a, b| a.0 == b.0).map(of_point).collect();
    e.commit();
    debug_assert_eq!(names, doc.names.len(), "the trees of the map have a name already");
    Ok(changes)
}

/// The three most frequent trees of the map.
fn trees(doc: &Document) -> Vec<String> {
    let kinds = crate::tidy::object_kinds(doc);
    let mut count = vec![0usize; kinds.len()];
    for &o in doc.layer(Layer::Object) {
        count[usize::from(o)] += 1;
    }
    let mut all: Vec<usize> = (1..kinds.len()).filter(|&n| kinds[n] == ObjectKind::Tree && count[n] > 0).collect();
    all.sort_unstable_by_key(|&n| (std::cmp::Reverse(count[n]), n));
    all.into_iter().take(3).map(|n| doc.names.get(n as u16).to_owned()).collect()
}

/// The middle line of a bridge and how wide it is there: narrow in the
/// middle, wide at the coasts, never quite straight.
fn way(grid: &Grid, p: Hex, q: Hex, seed: u64) -> Vec<(Hex, i32)> {
    let (Some(from), Some(to)) = (grid.at(p), grid.at(q)) else { return Vec::new() };
    let line = crate::brush::line(grid, from, to);
    let mut random = Random::new(0x5EA + seed);
    let n = line.len() as i32;
    // sideways, a step to the left or right of the way
    let d = q - p;
    let aside = if d.a.abs() > d.b.abs() { hex(0, 1) } else { hex(1, 0) };
    let most = (n / 7).min(9);
    let mut bend = 0;
    let mut out = Vec::with_capacity(line.len());
    for (k, &c) in line.iter().enumerate() {
        let k = k as i32;
        let end = k.min(n - 1 - k);
        if k % 4 == 0 {
            bend += random.below(3) as i32 - 1;
        }
        // back to the line where it reaches the land
        bend = bend.clamp(-most.min(end / 2), most.min(end / 2));
        out.push((c + hex(aside.a * bend, aside.b * bend), (WIDE - end / 3).max(NARROW)));
    }
    out
}

/// All points near a way: `more` steps wider than it says, and up to `ragged`
/// beyond that by chance.
fn around(grid: &Grid, way: &[(Hex, i32)], more: i32, ragged: i32, seed: u64) -> Vec<usize> {
    let mut out = Vec::new();
    for &(c, wide) in way {
        for d in Hex::within(wide + more + ragged + 1) {
            let p = c + d;
            // (patches of a few points reach out together)
            let patch = (p.a.div_euclid(3) + p.b.div_euclid(3) * 4096) as usize;
            let r = wide + more + (noise(seed ^ 0x7A6, patch) % (ragged as u32 + 1)) as i32;
            if d.straight2() <= r * r {
                out.extend(grid.at(p));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// New land rises gently from the water.
fn relief(e: &mut Editor, grid: &Grid, cells: &[usize], seed: u64) {
    let mark = e.mark();
    let dry = |e: &Editor, i: usize| !is_water(e.doc(), i);
    let mut wanted: Vec<(usize, i32)> = Vec::new();
    for &i in cells.iter().filter(|&&i| dry(e, i) && e.doc().get(Layer::Ground, i) != BEACH) {
        let p = grid.hex(i);
        let shore = (1..6).find(|&r| Hex::within(r).any(|d| d.steps() == r && grid.at(p + d).is_some_and(|j| !dry(e, j)))).unwrap_or(6);
        let bump = (noise(seed ^ 0xB0B, (p.a / 5 + p.b / 5 * 512) as usize) % 4) as i32;
        let old = i32::from(e.doc().get(Layer::Height, i));
        wanted.push((i, old.max(shore * 2 - 1 + if shore > 3 { bump } else { 0 })));
    }
    for (i, h) in heights::settle(e.doc(), grid, &wanted) {
        e.set(Layer::Height, i, h);
    }
    e.tidy(mark);
}

/// Whether all neighbours along the seams fit, for tests.
#[cfg(test)]
pub(super) fn fits(doc: &Document) -> bool {
    let table = crate::terrain::Table::of(doc.ground()).unwrap();
    crate::rings::misfits(&doc.grid(), table, &doc.full_layer(Layer::Ground)).is_empty()
}
