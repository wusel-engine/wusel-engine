// SPDX-License-Identifier: GPL-3.0-or-later

//! What part of the land a view shows.

use crate::layout::Area;
use crate::options::Options;
use wusel_gpu::Camera;
use wusel_view_s3::grid::{POINT_WIDTH, Rows};

/// Places to go back to.
const REMEMBERED: usize = 20;
/// Land pixels that may be seen beyond the edge of the map, so that its last
/// points are not under the frame.
const BEYOND: f32 = 40.0;

/// Pixels of the screen for one of the land at the original's size: whole
/// numbers, because its pictures look bad otherwise. `near`: for somebody far
/// from the screen or with a small one.
pub fn land_scale((_, height): (u32, u32), near: bool) -> u32 {
    if near { ((height as f32 / 480.0).round() as u32).max(1) } else { (height / 1000).max(1) }
}

#[derive(Clone, Debug)]
pub struct Eye {
    /// Middle of the part of the view that the panel does not cover, in land
    /// pixels.
    pub center: [f32; 2],
    /// Size of the land, times `scale`.
    pub zoom: f32,
    scale: u32,
    size: (u32, u32),
    /// Pixels of the screen at the left that the panel covers.
    covered: u32,
    /// Points of the map.
    map: (u32, u32),
    rows: Rows,
    /// It may go beyond the edges of the map: somebody else moves it.
    pub free: bool,
    /// Where the view was before jumps, the last one at the end.
    before: Vec<[f32; 2]>,
    /// The places one has come back from, the next one at the end.
    after: Vec<[f32; 2]>,
}

impl Eye {
    pub fn new(map: (u32, u32), rows: Rows, at: (u16, u16)) -> Self {
        let center = rows.to_land(at.0 as f32, at.1 as f32, 0.0);
        Self { center, zoom: 1.0, scale: 1, size: (640, 480), covered: 0, map, rows, free: false, before: Vec::new(), after: Vec::new() }
    }

    /// The land is seen from another angle: the same points stay in the middle.
    pub fn set_rows(&mut self, rows: Rows) {
        for at in self.before.iter_mut().chain(&mut self.after).chain([&mut self.center]) {
            at[1] *= rows.0 / self.rows.0;
        }
        self.rows = rows;
    }

    /// The view has another size.
    pub fn fit(&mut self, area: Area, covered: u32, scale: u32) {
        (self.size, self.covered, self.scale) = (area.size(), covered.min(area.w / 2), scale.max(1));
        self.stay();
    }

    /// Pixels of the screen for one of the land.
    pub fn enlargement(&self) -> f32 {
        self.zoom * self.scale as f32
    }

    pub fn camera(&self) -> Camera {
        let zoom = self.enlargement();
        let [x, y] = self.center;
        Camera { center: [x - self.covered as f32 / 2.0 / zoom, y], zoom }
    }

    /// The opposite of [`Self::camera`].
    pub fn put(&mut self, camera: Camera) {
        self.zoom = camera.zoom / self.scale as f32;
        self.center = [camera.center[0] + self.covered as f32 / 2.0 / camera.zoom, camera.center[1]];
        self.stay();
    }

    /// The place on the land, in its pixels, below one of the view.
    pub fn to_land(&self, at: [f32; 2]) -> [f32; 2] {
        let Camera { center, zoom } = self.camera();
        let size = [self.size.0 as f32, self.size.1 as f32];
        [0, 1].map(|i| center[i] + (at[i] - size[i] / 2.0) / zoom)
    }

    /// The opposite of [`Self::to_land`].
    pub fn to_view(&self, at: [f32; 2]) -> [f32; 2] {
        let Camera { center, zoom } = self.camera();
        let size = [self.size.0 as f32, self.size.1 as f32];
        [0, 1].map(|i| (at[i] - center[i]) * zoom + size[i] / 2.0)
    }

    /// Moves the view by pixels of the screen.
    pub fn scroll(&mut self, by: [f32; 2]) {
        let k = self.enlargement();
        self.center = [0, 1].map(|i| self.center[i] + by[i] / k);
        self.stay();
    }

    /// The map does not go round the world: the view ends at its edges, or
    /// shows its middle where it is smaller than the view.
    fn stay(&mut self) {
        if self.free {
            return;
        }
        let k = self.enlargement();
        let free = [self.size.0 - self.covered, self.size.1].map(|s| s as f32 / k / 2.0 - BEYOND);
        let within = |v: f32, from: f32, to: f32, half: f32| {
            let (low, high) = (from + half.max(0.0), to - half.max(0.0));
            if low > high { (from + to) / 2.0 } else { v.clamp(low, high) }
        };
        let (width, height) = (self.map.0 as f32 * POINT_WIDTH, self.map.1 as f32 * self.rows.0);
        self.center[1] = within(self.center[1], 0.0, height, free[1]);
        // Every row begins a little further to the left.
        let left = self.rows.to_land(0.0, self.center[1] / self.rows.0, 0.0)[0];
        self.center[0] = within(self.center[0], left, left + width, free[0]);
    }

    /// Shows a point in the middle.
    pub fn jump(&mut self, at: (u16, u16)) {
        self.after.clear();
        self.before.push(self.center);
        if self.before.len() > REMEMBERED {
            self.before.remove(0);
        }
        self.look_at(at);
    }

    /// The same without a way back, for holding the button on the small map.
    pub fn look_at(&mut self, (x, y): (u16, u16)) {
        self.center = self.rows.to_land(x as f32, y as f32, 0.0);
        self.stay();
    }

    /// Back to where the view was before the last jump; again: forth.
    pub fn back(&mut self) {
        if let Some(place) = self.before.pop() {
            self.before.push(std::mem::replace(&mut self.center, place));
            self.stay();
        }
    }

    /// One place back, or forward again.
    pub fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.before, &mut self.after) } else { (&mut self.after, &mut self.before) };
        if let Some(place) = from.pop() {
            to.push(std::mem::replace(&mut self.center, place));
            self.stay();
        }
    }

    /// The middle of what the panel leaves free, in pixels of the view.
    pub fn centre(&self) -> [f32; 2] {
        [(self.size.0 + self.covered) as f32 / 2.0, self.size.1 as f32 / 2.0]
    }

    /// Zooms so that the point `at` (pixels of the view) stays where it is.
    pub fn zoom_to(&mut self, zoom: f32, at: [f32; 2]) {
        let before = self.to_land(at);
        self.zoom = zoom;
        let after = self.to_land(at);
        self.center = [0, 1].map(|i| self.center[i] + before[i] - after[i]);
        self.stay();
    }

    pub fn zoom_by(&mut self, options: &Options, by: f32, at: [f32; 2]) {
        self.zoom_to(self.allowed(options, self.zoom * by), at);
    }

    /// The nearest size to this one that the options allow.
    pub fn allowed(&self, options: &Options, zoom: f32) -> f32 {
        let (low, high) = options.zoom;
        // every row begins half a point further to the left
        let (points, rows) = (self.map.0 as f32 + self.map.1 as f32 / 2.0, self.map.1 as f32);
        let land = [points * POINT_WIDTH, rows * self.rows.0];
        let view = (self.size.0 - self.covered, self.size.1);
        let low = wusel_gpu::farthest(low, self.scale as f32, view, land);
        zoom.clamp(low, high)
    }

    /// The size of the land is one that the options allow.
    pub fn fit_zoom(&mut self, options: &Options) {
        let middle = [self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0];
        match options.free_zoom {
            true => self.zoom_by(options, 1.0, middle),
            false => self.zoom_to(1.0, middle),
        }
    }

    /// The point in the middle, as if the land were flat.
    pub fn middle(&self) -> (u16, u16) {
        let [x, y] = self.rows.to_point(self.center, 0.0);
        let on = |v: f32, size: u32| v.round().clamp(0.0, size.max(1) as f32 - 1.0) as u16;
        (on(x, self.map.0), on(y, self.map.1))
    }

    /// The part of the land in the view that nothing covers: left, top, right
    /// and bottom in land pixels.
    pub fn area(&self) -> [f32; 4] {
        let [left, top] = self.to_land([self.covered as f32, 0.0]);
        let [right, bottom] = self.to_land([self.size.0 as f32, self.size.1 as f32]);
        [left, top, right, bottom]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_view_s3::grid::{ROW_HEIGHT, to_land};

    fn eye(covered: u32) -> Eye {
        let mut eye = Eye::new((256, 256), Rows::default(), (128, 128));
        eye.fit(Area { x: 0, y: 0, w: 800, h: 600 }, covered, 1);
        eye
    }

    #[test]
    fn jumps_go_back_and_forth() {
        let mut eye = eye(0);
        let first = eye.center;
        eye.jump((150, 90));
        let second = eye.center;
        assert_ne!(first, second);
        eye.back();
        assert_eq!(eye.center, first);
        eye.back();
        assert_eq!(eye.center, second);
    }

    #[test]
    fn zooming_keeps_the_point_below_the_pointer() {
        let mut eye = eye(200);
        let at = [500.0, 260.0];
        let before = eye.to_land(at);
        eye.zoom_to(1.7, at);
        let after = eye.to_land(at);
        assert!((0..2).all(|i| (before[i] - after[i]).abs() < 0.01), "{before:?} {after:?}");
        let there = eye.to_view(eye.to_land([31.0, 77.0]));
        assert!((there[0] - 31.0).abs() < 0.01 && (there[1] - 77.0).abs() < 0.01);
    }

    #[test]
    fn places_back_and_forth() {
        let mut eye = eye(0);
        let mut seen = vec![eye.center];
        for at in [(40, 40), (90, 60), (60, 90)] {
            eye.jump(at);
            seen.push(eye.center);
        }
        eye.step(false);
        assert_eq!(eye.center, seen[3]);
        for (back, n) in [(true, 2), (true, 1), (false, 2), (true, 1), (true, 0), (true, 0), (false, 1)] {
            eye.step(back);
            assert_eq!(eye.center, seen[n]);
        }
        // a jump begins anew
        eye.jump((70, 70));
        let here = eye.center;
        eye.step(false);
        assert_eq!(eye.center, here);
    }

    #[test]
    fn the_view_stays_on_the_map() {
        let mut eye = eye(0);
        for by in [[-1e6, -1e6], [1e6, -1e6], [1e6, 1e6], [-1e6, 1e6], [0.0, -1e5]] {
            eye.scroll(by);
            let (x, y) = eye.middle();
            assert!(x > 0 && x < 255 && y > 0 && y < 255, "{by:?}: {x} {y}");
        }
        // A map smaller than the view stands in its middle.
        eye.zoom_to(0.1, [0.0, 0.0]);
        assert!((eye.center[1] - 128.0 * ROW_HEIGHT).abs() < 1.0);
    }

    /// What the panel covers is not part of the view.
    #[test]
    fn the_middle_is_beside_the_panel() {
        let mut eye = eye(200);
        eye.look_at((100, 128));
        let at = eye.to_view(to_land(100.0, 128.0, 0.0));
        assert!((at[0] - 500.0).abs() < 0.01 && (at[1] - 300.0).abs() < 0.01, "{at:?}");
        assert_eq!(eye.middle(), (100, 128));
        // from there it zooms without moving the land
        assert_eq!(eye.centre(), [500.0, 300.0]);
        let center = eye.center;
        eye.zoom_to(1.7, eye.centre());
        assert!((0..2).all(|i| (eye.center[i] - center[i]).abs() < 0.01), "{center:?} {:?}", eye.center);
    }
}
