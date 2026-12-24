// SPDX-License-Identifier: GPL-3.0-or-later

//! The land as the view wants it, once for all eyes.
//!
//! The rules do not tell what changed on the land, so it is compared: what is
//! in a view a few times a second, all the rest little by little, once a
//! second.

use crate::names;
use wusel_formats_s3::contents::Landscape as Shown;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::Landscape;
use wusel_s3::land::S3Ground;
use wusel_s3::state::State;
use wusel_view_s3::grid::{self, Rows, Visible};
use wusel_view_s3::scene::NOBODY;

/// In a match with another game, on its land.
#[derive(Clone, Debug, Default)]
pub struct Among {
    /// Heights of all points as that game counts them, and land pixels for one
    /// step of these.
    pub heights: Vec<u8>,
    pub step: f32,
    pub rows: Rows,
    /// What can be seen of each point, as in a scene's land, if it is the other
    /// game's fog that counts.
    pub seen: Option<Vec<u8>>,
}

/// Looks, one for each game frame unless it goes faster, until everything was
/// compared.
const FRAMES: usize = 20;
/// Looks until everything in a view was compared, some rows in each.
pub const PAUSE: u32 = 4;

pub struct Terrain {
    pub width: usize,
    pub height: usize,
    pub heights: Vec<u8>,
    pub landscape: Vec<Shown>,
    pub owner: Vec<u8>,
    /// For each row the number of the look that found the last change in it.
    changed: Vec<u32>,
    looks: u32,
    /// The highest point there ever was, in the rules' steps.
    highest: u8,
    /// Where the comparison goes on.
    next: usize,
    names: Vec<Shown>,
    /// The heights if they are not those of the rules, see [`Among`].
    given: Option<Vec<u8>>,
    /// Land pixels for a step of the heights.
    pub step: f32,
    pub rows: Rows,
}

/// The columns of a view in a row, within the map.
pub fn columns(view: &Visible, y: usize, width: usize) -> std::ops::Range<usize> {
    let columns = view.columns(y as i32);
    let from = (*columns.start()).clamp(0, width as i32) as usize;
    from..((*columns.end()).saturating_add(1).clamp(0, width as i32) as usize).max(from)
}

/// The rows of a view, within the map.
pub fn rows(view: &Visible, height: usize) -> std::ops::Range<usize> {
    let rows = view.rows();
    let from = (*rows.start()).clamp(0, height as i32) as usize;
    from..((*rows.end()).saturating_add(1).clamp(0, height as i32) as usize).max(from)
}

/// Those rows of a view that are compared in a look. The looks are counted and
/// not the time: a fast match goes several frames on from one to the next, and
/// some rows would never have their turn.
pub fn rows_now(view: &Visible, height: usize, look: u32) -> impl Iterator<Item = usize> + use<> {
    let phase = look % PAUSE;
    rows(view, height).filter(move |y| *y as u32 % PAUSE == phase)
}

impl Terrain {
    pub fn new(state: &State) -> Self {
        Self::of(state, None)
    }

    pub fn of(state: &State, among: Option<&Among>) -> Self {
        let (width, height) = state.size();
        let (width, height) = (width.max(0) as usize, height.max(0) as usize);
        let mut terrain = Self {
            width,
            height,
            heights: vec![0; width * height],
            landscape: vec![Shown::Water8; width * height],
            owner: vec![NOBODY; width * height],
            changed: vec![0; height],
            looks: 0,
            highest: 0,
            next: 0,
            names: Landscape::ALL.iter().map(|&l| names::landscape(l)).collect(),
            given: among.map(|a| a.heights.clone()).filter(|h| h.len() == width * height),
            step: among.map_or(grid::HEIGHT_STEP, |a| a.step),
            rows: among.map_or(Rows::default(), |a| a.rows),
        };
        terrain.look_everywhere(state);
        terrain
    }

    /// The other game's land has changed: it is found like everything else.
    pub fn set_heights(&mut self, heights: &[u8]) {
        if let Some(given) = self.given.as_mut().filter(|g| g.len() == heights.len()) {
            given.copy_from_slice(heights);
        }
    }

    pub fn highest(&self) -> u8 {
        self.highest
    }

    /// Whether something in a row has changed since a look.
    pub fn is_newer(&self, y: usize, look: u32) -> bool {
        self.changed[y] > look
    }

    /// The number of the last look.
    pub fn looks(&self) -> u32 {
        self.looks
    }

    /// The state is another one of the same map.
    pub fn look_everywhere(&mut self, state: &State) {
        self.looks += 1;
        let Some(land) = state.land() else { return };
        for y in 0..self.height {
            self.compare(land, y, 0..self.width);
        }
        // Whoever was told about changes before may have seen another state.
        self.changed.fill(self.looks);
    }

    /// Once for every new state. `views`: what is on the screen.
    pub fn look(&mut self, state: &State, views: impl Iterator<Item = Visible>) {
        self.looks += 1;
        let Some(land) = state.land() else { return };
        let part = self.height.div_ceil(FRAMES);
        for y in self.next..(self.next + part).min(self.height) {
            self.compare(land, y, 0..self.width);
        }
        self.next = if self.next + part >= self.height { 0 } else { self.next + part };
        for view in views {
            for y in rows_now(&view, self.height, self.looks) {
                self.compare(land, y, columns(&view, y, self.width));
            }
        }
    }

    fn compare(&mut self, land: &S3Ground, y: usize, columns: std::ops::Range<usize>) {
        let mut changed = false;
        for x in columns {
            let (i, p) = (y * self.width + x, Pos::new(x as i32, y as i32));
            let height = self.given.as_ref().map_or_else(|| land.height(p), |g| g[i]);
            let landscape = self.names[land.landscape(p).index()];
            let owner = land.owner(p).unwrap_or(NOBODY);
            if self.heights[i] != height || self.landscape[i] != landscape || self.owner[i] != owner {
                (self.heights[i], self.landscape[i], self.owner[i]) = (height, landscape, owner);
                self.highest = self.highest.max(height);
                changed = true;
            }
        }
        if changed {
            self.changed[y] = self.looks;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial;
    use wusel_s3::kinds::{BuildingKind, People};
    use wusel_s3::state::Options;

    #[test]
    fn finds_every_change_within_a_second() {
        let mut state = trial::meadow((120, 100), &[People::Roman], Options::default());
        (0..80).for_each(|_| state.step());
        let mut terrain = Terrain::new(&state);
        assert!(terrain.highest() > 20);
        let before = terrain.looks();
        assert!((0..100).all(|y| !terrain.is_newer(y, before)));
        trial::build(&mut state, 0, BuildingKind::Sawmill).unwrap();
        // The diggers make the ground flat.
        for _ in 0..60 * 20 {
            (0..2).for_each(|_| state.step());
            terrain.look(&state, std::iter::empty());
        }
        assert!((0..100).any(|y| terrain.is_newer(y, before)));
        for _ in 0..FRAMES {
            terrain.look(&state, std::iter::empty());
        }
        let fresh = Terrain::new(&state);
        assert!(terrain.heights == fresh.heights && terrain.landscape == fresh.landscape && terrain.owner == fresh.owner);
    }
}
