// SPDX-License-Identifier: GPL-3.0-or-later

//! What part of the land a view shows.

use wusel_gpu::Camera;
use wusel_s2::geometry::Pt;
use wusel_view_wl::scene::Land;

/// Places to go back to.
const REMEMBERED: usize = 20;

/// The same place of the land, in the map.
pub(crate) fn kept(land: &Land, center: [f32; 2]) -> [f32; 2] {
    let whole = land.extent();
    [0, 1].map(|i| center[i].rem_euclid(whole[i]))
}

#[derive(Clone, Debug)]
pub struct Eye {
    /// Middle of the view in pixels of the land.
    pub center: [f32; 2],
    /// Size of the land, times that of the interface.
    pub zoom: f32,
    /// Where the view was before jumps, the last one at the end.
    before: Vec<[f32; 2]>,
}

impl Eye {
    pub fn new(land: &Land, p: Pt) -> Self {
        Self { center: land.place(p.x.into(), p.y.into()), zoom: 1.0, before: Vec::new() }
    }

    /// `k`: pixels of the screen for one of the interface.
    pub fn camera(&self, k: f32) -> Camera {
        Camera { center: self.center, zoom: self.zoom * k }
    }

    /// The opposite of [`Self::camera`].
    pub fn put(&mut self, land: &Land, k: f32, camera: Camera) {
        (self.center, self.zoom) = (camera.center, camera.zoom / k);
        self.keep(land);
    }

    fn keep(&mut self, land: &Land) {
        self.center = kept(land, self.center);
    }

    /// Moves the view by pixels of the screen.
    pub fn scroll(&mut self, land: &Land, k: f32, by: [f32; 2]) {
        self.center = [0, 1].map(|i| self.center[i] + by[i] / (self.zoom * k));
        self.keep(land);
    }

    /// Shows a node in the middle.
    pub fn jump(&mut self, land: &Land, p: Pt) {
        self.before.push(self.center);
        if self.before.len() > REMEMBERED {
            self.before.remove(0);
        }
        self.look_at(land, p);
    }

    /// The same without a way back, for holding the button on the small map.
    pub fn look_at(&mut self, land: &Land, p: Pt) {
        self.center = land.place(p.x.into(), p.y.into());
        self.keep(land);
    }

    /// Back to where the view was before the last jump; again: forth.
    pub fn back(&mut self) {
        if let Some(place) = self.before.pop() {
            self.before.push(std::mem::replace(&mut self.center, place));
        }
    }

    /// Zooms so that the point `at` (pixels of the screen from the middle of
    /// the view) stays where it is.
    pub fn zoom_to(&mut self, land: &Land, k: f32, zoom: f32, at: [f32; 2]) {
        let (old, new) = (self.zoom * k, zoom * k);
        self.center = [0, 1].map(|i| self.center[i] + at[i] / old - at[i] / new);
        self.zoom = zoom;
        self.keep(land);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::geometry::Size;

    fn land() -> Land {
        let size = Size::new(32, 32);
        Land { size, nodes: vec![Default::default(); size.count()] }
    }

    #[test]
    fn jumps_go_back_and_forth() {
        let land = land();
        let mut eye = Eye::new(&land, Pt::new(4, 4));
        let first = eye.center;
        eye.jump(&land, Pt::new(20, 10));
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
        let mut eye = Eye::new(&land, Pt::new(16, 16));
        let at = [100.0, -40.0];
        let below = |eye: &Eye| [0, 1].map(|i| eye.center[i] + at[i] / (eye.zoom * 2.0));
        let before = below(&eye);
        eye.zoom_to(&land, 2.0, 1.7, at);
        let after = below(&eye);
        assert!((0..2).all(|i| (before[i] - after[i]).abs() < 0.01), "{before:?} {after:?}");
    }
}
