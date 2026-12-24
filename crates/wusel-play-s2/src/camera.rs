// SPDX-License-Identifier: GPL-3.0-or-later

//! What part of the land a view shows.

use wusel_gpu::Camera;
use wusel_view_s2::scene::Land;

/// Places to go back to.
const REMEMBERED: usize = 20;

#[derive(Clone, Debug)]
pub struct Eye {
    /// Middle of the view in pixels of the land.
    pub center: [f32; 2],
    /// Size of the land, times that of the interface.
    pub zoom: f32,
    /// The original's switch: small or large.
    large: bool,
    /// Where the view was before jumps, the last one at the end.
    before: Vec<[f32; 2]>,
}

impl Eye {
    pub fn new(land: &Land, node: (u16, u16)) -> Self {
        let (x, y) = land.home(node.0, node.1);
        Self { center: land.place(x, y), zoom: 1.0, large: false, before: Vec::new() }
    }

    /// `scale`: pixels of the screen for one of the interface.
    pub fn camera(&self, scale: u32) -> Camera {
        Camera { center: self.center, zoom: self.zoom * scale as f32 }
    }

    /// Moves the view by pixels of the screen.
    pub fn scroll(&mut self, land: &Land, scale: u32, by: [f32; 2]) {
        let k = self.zoom * scale as f32;
        self.center = [0, 1].map(|i| self.center[i] + by[i] / k);
        self.wrap(land);
    }

    fn wrap(&mut self, land: &Land) {
        self.center = land.keep(self.center);
    }

    /// Shows a node in the middle.
    pub fn jump(&mut self, land: &Land, (x, y): (u16, u16)) {
        self.before.push(self.center);
        if self.before.len() > REMEMBERED {
            self.before.remove(0);
        }
        self.look_at(land, (x, y));
    }

    /// The same without a way back, for holding the button on the small map.
    pub fn look_at(&mut self, land: &Land, (x, y): (u16, u16)) {
        let (x, y) = land.home(x, y);
        self.center = land.place(x, y);
        self.wrap(land);
    }

    /// Back to where the view was before the last jump; again: forth.
    pub fn back(&mut self) {
        if let Some(place) = self.before.pop() {
            self.before.push(std::mem::replace(&mut self.center, place));
        }
    }

    /// Zooms so that the point `at` (pixels of the screen from the middle of
    /// the view) stays where it is.
    pub fn zoom_to(&mut self, land: &Land, scale: u32, zoom: f32, at: [f32; 2]) {
        let k = scale as f32;
        let (old, new) = (self.zoom * k, zoom * k);
        self.center = [0, 1].map(|i| self.center[i] + at[i] / old - at[i] / new);
        self.zoom = zoom;
        self.wrap(land);
    }

    pub fn is_large(&self) -> bool {
        self.large
    }

    pub fn toggle_zoom(&mut self, land: &Land, scale: u32) {
        self.large = !self.large;
        self.zoom_to(land, scale, if self.large { 2.0 } else { 1.0 }, [0.0; 2]);
    }

    /// Zooms to one of the original's two sizes, the one that is nearer.
    pub fn settle_zoom(&mut self, land: &Land, scale: u32) {
        self.large = self.zoom > 1.5;
        self.zoom_to(land, scale, if self.large { 2.0 } else { 1.0 }, [0.0; 2]);
    }

    /// The node in the middle and the size of the view in nodes, for the frame
    /// on the small map.
    pub fn frame(&self, land: &Land, scale: u32, size: (u32, u32)) -> ((u16, u16), (u16, u16)) {
        let grid = land.grid;
        let k = self.zoom * scale as f32;
        let nodes = |pixels: u32, node: i32| (pixels as f32 / k / node as f32) as u16;
        let [x, y] = self.center;
        let node = land.wrap((x / grid.width as f32) as i32, (y / grid.height as f32) as i32);
        (node, (nodes(size.0, grid.width), nodes(size.1, grid.height)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats_s2::terrain::Landscape;

    fn land() -> Land {
        Land::new(Landscape::Greenland, 32, 32, 8)
    }

    #[test]
    fn jumps_go_back_and_forth() {
        let land = land();
        let mut eye = Eye::new(&land, (4, 4));
        let first = eye.center;
        eye.jump(&land, (20, 10));
        let second = eye.center;
        assert_ne!(first, second);
        eye.back();
        assert_eq!(eye.center, first);
        eye.back();
        assert_eq!(eye.center, second);
    }

    #[test]
    fn zooming_keeps_the_point_below_the_pointer() {
        let land = land();
        let mut eye = Eye::new(&land, (16, 16));
        let at = [100.0, -40.0];
        let below = |eye: &Eye| [0, 1].map(|i| eye.center[i] + at[i] / (eye.zoom * 2.0));
        let before = below(&eye);
        eye.zoom_to(&land, 2, 1.7, at);
        let after = below(&eye);
        assert!((0..2).all(|i| (before[i] - after[i]).abs() < 0.01), "{before:?} {after:?}");
    }

    #[test]
    fn the_view_stays_on_the_map() {
        let land = land();
        let mut eye = Eye::new(&land, (0, 0));
        eye.scroll(&land, 1, [-100.0, -5000.0]);
        let size = land.size();
        assert!((0..2).all(|i| eye.center[i] >= 0.0 && eye.center[i] < size[i]));
    }
}
