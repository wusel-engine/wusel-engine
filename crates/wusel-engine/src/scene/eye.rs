// SPDX-License-Identifier: GPL-3.0-or-later

//! Where something on the land is on the picture, whether that is flat or in 3D: for everything that the
//! interface draws beside it, and for whoever points at it.

use super::solid::{Solid, first, round, wayside};
use super::{Scene, landscape, to_screen};
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_gpu::Camera;
use wusel_view_3d::fourth::Fourth;
use wusel_view_3d::pick::Sight;

/// A picture of the land, in pixels of the interface.
pub(super) struct Eye<'a> {
    flat: Camera,
    size: (u32, u32),
    sight: Option<Sight<'a, Fourth>>,
}

impl<'a> Eye<'a> {
    /// `flat`: the camera of the flat picture, which counts where `solid` shows nothing.
    pub fn new(solid: &'a Solid, flat: Camera, size: (u32, u32)) -> Eye<'a> {
        Eye { flat, size, sight: solid.sight(size) }
    }

    /// Where a node is, or what is so many pixels of the flat picture above it, and how many pixels one of those
    /// has there. `None`: in 3D it is behind the camera or beside the picture.
    pub fn spot(&self, w: &World, p: Pos, up: f32) -> Option<([f32; 2], f32)> {
        if let Some(sight) = &self.sight {
            let spot = first(sight.over([p.x as f32, p.y as f32], up), self.size)?;
            return Some((spot.at, spot.zoom));
        }
        let height = if w.inside(p) { w.height[w.idx(p)] } else { 0 };
        let [x, y] = landscape::point_pos(p.x.max(0) as u32, p.y.max(0) as u32, height);
        Some((to_screen(&self.flat, self.size.0, self.size.1, [x, y - up]), self.flat.zoom))
    }

    /// Which pixel of the flat picture of the land is at a point, and how large one is there. `None`: in 3D.
    pub fn on_land(&self, at: [f32; 2]) -> Option<([f32; 2], f32)> {
        let Camera { center, zoom } = self.flat;
        let size = [self.size.0 as f32, self.size.1 as f32];
        self.sight.is_none().then(|| (std::array::from_fn(|i| (at[i] - size[i] / 2.0) / zoom + center[i]), zoom))
    }

    /// Where a place between the nodes is, by its column and row. Only in 3D.
    pub fn point(&self, at: [f32; 2]) -> Option<[f32; 2]> {
        Some(first(self.sight.as_ref()?.over(at, 0.0), self.size)?.at)
    }

    /// Like [`Self::spot`] for somebody on the way from one place to the next, who has come that far (0 to 1).
    pub fn between(&self, w: &World, (from, to): (Pos, Pos), part: f32, up: f32) -> Option<([f32; 2], f32)> {
        if let Some(sight) = &self.sight {
            let spot = first(sight.over(wayside(round(w), from, to, part), up), self.size)?;
            return Some((spot.at, spot.zoom));
        }
        let ((there, zoom), from) = (self.spot(w, to, up)?, Some(from).filter(|p| w.inside(*p)));
        let here = from.map_or(there, |p| self.spot(w, p, up).map_or(there, |s| s.0));
        Some((std::array::from_fn(|i| here[i] + (there[i] - here[i]) * part), zoom))
    }

    /// The place alone.
    pub fn place(&self, w: &World, p: Pos, up: f32) -> Option<[f32; 2]> {
        Some(self.spot(w, p, up)?.0)
    }

    /// The same, if it is on the picture or no more than so many pixels beside it.
    pub fn inside(&self, w: &World, p: Pos, up: f32, beside: f32) -> Option<[f32; 2]> {
        let (wide, high) = (self.size.0 as f32 + beside, self.size.1 as f32 + beside);
        self.place(w, p, up).filter(|[x, y]| (-beside..wide).contains(x) && (-beside..high).contains(y))
    }
}

impl Scene {
    /// Where a node is on the picture, in pixels of the interface.
    pub(crate) fn on_picture(&self, p: Pos, (w, h): (u32, u32)) -> Option<[f32; 2]> {
        let world = &self.session.game().world;
        self.eye(w, h).place(world, Some(p).filter(|p| world.inside(*p))?, 0.0)
    }

    /// How the picture shows the land now.
    pub(super) fn eye(&self, w: u32, h: u32) -> Eye<'_> {
        Eye::new(&self.solid, self.over_land(w, h), (w, h))
    }
}
