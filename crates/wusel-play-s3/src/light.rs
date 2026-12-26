// SPDX-License-Identifier: GPL-3.0-or-later

//! How bright the land is drawn: the edge of what a player sees is soft, and
//! what was seen before lies in the dark. The fog itself knows three values
//! only; the light follows it a little later.

use std::ops::Range;
use wusel_view_s3::grid::Visible;
use wusel_view_s3::scene::{EXPLORED, Land, VISIBLE};

/// Points from the edge of the view to full light.
const SOFT: u8 = 8;
/// In the original the light falls with the square over 7.2 fields, and is full from 7.5 fields within the
/// edge on: in twentieths of a field.
const FALL: u32 = 144;
const FULL: u32 = 150;
/// Land seen before, of 100.
const DIM: u32 = 30;
/// The light changes by this much at once: about a second and a half from dark
/// to full light.
const STEP: u8 = 15;

/// Light by the distance from the edge.
fn curve(distance: u8) -> u32 {
    let missing = FULL.saturating_sub(distance as u32 * 20).min(FALL);
    VISIBLE as u32 - VISIBLE as u32 * missing * missing / (FALL * FALL)
}

/// Points of a part of the land to the next one with less fog than `least`, at
/// most [`SOFT`]. The end of the map is no edge.
fn distances(land: &Land, columns: &Range<usize>, rows: &Range<usize>, least: u8, out: &mut Vec<u8>) {
    let (wide, high) = (columns.len(), rows.len());
    out.clear();
    for y in rows.clone() {
        let row = y * land.width as usize;
        let fog = &land.fog[row + columns.start..row + columns.end];
        out.extend(fog.iter().map(|&f| if f < least { 0 } else { SOFT }));
    }
    // there and back; a point has six neighbours
    for y in 0..high {
        for x in 0..wide {
            let i = y * wide + x;
            let left = if x > 0 { out[i - 1] } else { SOFT };
            let above = if y > 0 { out[i - wide] } else { SOFT };
            let both = if x > 0 && y > 0 { out[i - wide - 1] } else { SOFT };
            out[i] = out[i].min(left.min(above).min(both) + 1);
        }
    }
    for y in (0..high).rev() {
        for x in (0..wide).rev() {
            let i = y * wide + x;
            let right = if x + 1 < wide { out[i + 1] } else { SOFT };
            let below = if y + 1 < high { out[i + wide] } else { SOFT };
            let both = if x + 1 < wide && y + 1 < high { out[i + wide + 1] } else { SOFT };
            out[i] = out[i].min(right.min(below).min(both) + 1);
        }
    }
}

#[derive(Default)]
pub struct Light {
    visible: Vec<u8>,
    known: Vec<u8>,
}

impl Light {
    /// All rows at once, and at once as bright as they should be.
    pub fn everywhere(&mut self, land: &mut Land) {
        land.light = vec![0; land.fog.len()];
        self.part(land, 0..land.width as usize, 0..land.height as usize, |_, _| VISIBLE);
    }

    /// Rows that are not in a view get their light at once.
    pub fn elsewhere(&mut self, land: &mut Land, rows: Range<usize>, views: &[Visible]) -> bool {
        let columns = 0..land.width as usize;
        self.part(land, columns, rows, |x, y| if views.iter().any(|v| v.contains(x, y)) { 0 } else { VISIBLE })
    }

    /// In a view it changes slowly.
    pub fn view(&mut self, land: &mut Land, view: &Visible) -> bool {
        let rows = crate::terrain::rows(view, land.height as usize);
        let ends = [rows.start, rows.end.saturating_sub(1)].map(|y| crate::terrain::columns(view, y, land.width as usize));
        let columns = ends[0].start.min(ends[1].start)..ends[0].end.max(ends[1].end);
        self.part(land, columns, rows, |_, _| STEP)
    }

    /// `step`: by how much a point may change. `true`: something did.
    fn part(&mut self, land: &mut Land, columns: Range<usize>, rows: Range<usize>, step: impl Fn(i32, i32) -> u8) -> bool {
        if land.light.is_empty() || columns.is_empty() || rows.is_empty() {
            return false;
        }
        // the edge may be a little outside
        let more = |r: &Range<usize>, end: u32| r.start.saturating_sub(SOFT as usize)..(r.end + SOFT as usize).min(end as usize);
        let (around, above) = (more(&columns, land.width), more(&rows, land.height));
        distances(land, &around, &above, VISIBLE, &mut self.visible);
        distances(land, &around, &above, EXPLORED, &mut self.known);
        let mut changed = false;
        for y in rows {
            for x in columns.clone() {
                let i = (y - above.start) * around.len() + x - around.start;
                let light = curve(self.visible[i]).max(curve(self.known[i]) * DIM / 100) as u8;
                let old = &mut land.light[y * land.width as usize + x];
                if *old != light {
                    let step = step(x as i32, y as i32);
                    let new = light.clamp(old.saturating_sub(step), old.saturating_add(step));
                    changed |= new != *old;
                    *old = new;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_edges() {
        let mut land = Land::new(40, 30);
        // seen now, seen before, never seen
        land.fog = (0..30 * 40).map(|i| [VISIBLE, EXPLORED, 0][(i % 40 + 7) / 20]).collect();
        let mut light = Light::default();
        light.everywhere(&mut land);
        let row: Vec<u8> = land.light[40 * 12..40 * 13].to_vec();
        assert_eq!(row[..6], [100; 6], "the end of the map is no edge");
        assert_eq!((row[12], row[20], row[33]), (30, 30, 0));
        assert!(row.is_sorted_by(|a, b| a >= b), "{row:?}");
        assert!(row.windows(2).all(|w| w[0] - w[1] <= 25), "{row:?}");
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(curve), [0, 19, 42, 61, 77, 88, 96, 100, 100]);

        // one more step into the dark: it gets lighter little by little
        let view = Visible::new([0.0, 0.0, 700.0, 300.0], 0.0);
        land.fog.iter_mut().for_each(|f| *f = VISIBLE);
        let at = 40 * 12 + 34;
        let mut seen = Vec::new();
        while light.view(&mut land, &view) {
            seen.push(land.light[at]);
        }
        assert_eq!(seen, [15, 30, 45, 60, 75, 90, 100]);
        // elsewhere at once
        land.fog.iter_mut().for_each(|f| *f = EXPLORED);
        assert!(!light.elsewhere(&mut land, 12..13, &[view]) || land.light[at] == 100);
        assert!(light.elsewhere(&mut land, 12..13, &[]));
        assert_eq!(land.light[at], 30);
    }
}
