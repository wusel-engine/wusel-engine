//! The option `large_map`: a right click on the small map shows it as large as the view has room
//! for, over the match, and it does all that the small one does. The next one closes it.
//!
//! On a phone a button shows it, in the same shape as the small one and as high as the glass, and a tap closes it.

use std::collections::HashMap;

use wusel_game::grid::Pos;
use wusel_match::GameId;

use super::Scene;
use crate::gpu::Gpu;
use crate::minimap::{Minimap, Shape, Shown};
use crate::sprite::{SpriteRef, linear};

/// Times as large as the small map: how many pixels of its own the picture has for each of the
/// small one's, and how large each of them is shown.
const SIZES: [(i32, i32); 5] = [(2, 1), (3, 1), (2, 2), (3, 2), (4, 2)];
/// What it is like, and how large each pixel of its picture is shown.
type Size = (Shape, i32);
/// Left of it is the panel.
const LEFT: f32 = 214.0;
/// Room to the edges of the view.
const EDGE: f32 = 4.0;
/// Fingers that go so many steps of the zoom apart on a map make it larger.
const PINCH: f32 = 3.0;

struct Large {
    map: Minimap,
    size: Size,
}

#[derive(Default)]
pub(super) struct LargeMap {
    /// It is to be there.
    wanted: bool,
    open: Option<Large>,
    pictures: HashMap<(u32, u32), SpriteRef>,
    pinched: f32,
}

fn sides((shape, zoom): Size) -> [f32; 2] {
    [(shape.w as i32 * zoom) as f32, (shape.h as i32 * zoom) as f32]
}

/// The largest that a view has room for.
fn largest((w, h): (u32, u32), phone: bool) -> Option<Size> {
    if phone {
        return Some((Shape::phone((h as i32 - 2 * EDGE as i32).min(w as i32 * 2 / 3)), 1));
    }
    let room = [w as f32 - LEFT - EDGE, h as f32 - 2.0 * EDGE];
    let mut all = SIZES.into_iter().rev().map(|(times, zoom)| (Shape::large(times), zoom));
    all.find(|s| sides(*s).into_iter().zip(room).all(|(side, room)| side <= room))
}

/// Where the upper left corner of this one is.
fn place(size: Size, (w, h): (u32, u32), phone: bool) -> [f32; 2] {
    let ([wide, high], left) = (sides(size), if phone { 0.0 } else { LEFT });
    [left + ((w as f32 - left - wide) / 2.0).floor(), ((h as f32 - high) / 2.0).floor()]
}

impl LargeMap {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

impl Scene {
    /// Whether a right click shows it.
    pub(super) fn has_large_map(&self) -> bool {
        crate::options::on("large_map") && largest(self.ui.screen, self.ui.on_phone).is_some()
    }

    /// Before each picture: what has become of the view.
    pub(super) fn follow_large_map(&mut self) {
        match largest(self.ui.screen, self.ui.on_phone).filter(|_| self.large.wanted) {
            None => (self.large.wanted, self.large.open) = (false, None),
            Some(size) if self.large.open.as_ref().is_none_or(|l| l.size != size) => {
                self.large.open = Some(Large { map: Minimap::new(size.0), size });
            }
            Some(_) => {}
        }
    }

    /// Opens it, or closes it.
    pub(super) fn enlarge_map(&mut self) {
        self.large.wanted = !self.large.wanted;
    }

    /// False: there is none.
    pub fn close_large_map(&mut self) -> bool {
        self.large.open = None;
        std::mem::take(&mut self.large.wanted)
    }

    /// Two fingers on one of the maps open the large one or close it, and leave the land as it is.
    /// False: they are not on one.
    pub fn pinch_map(&mut self, (x, y): (f32, f32), by: f32) -> bool {
        if !self.touch_ui || self.ui.on_phone || !crate::options::on("large_map") || self.cell_on_map(x, y).is_none() {
            return false;
        }
        self.large.pinched += by;
        if self.large.pinched.abs() >= PINCH {
            self.large.wanted = std::mem::take(&mut self.large.pinched) > 0.0;
        }
        true
    }

    /// How wide and high the land is.
    pub(super) fn land_size(&self) -> (i32, i32) {
        let world = &self.session.game().world;
        (world.w, world.h)
    }

    /// The cell under a point of the large map, unless a page of the interface lies on it.
    pub(super) fn cell_on_large_map(&self, x: f32, y: f32) -> Option<Pos> {
        let large = self.large.open.as_ref()?;
        let [left, top] = place(large.size, self.ui.screen, self.ui.on_phone);
        let zoom = large.size.1 as f32;
        let at = large.map.shape.cell_at(self.land_size(), (x - left) / zoom, (y - top) / zoom);
        at.filter(|_| !self.ui.covers(x, y))
    }

    /// The same of the small one, too.
    pub(super) fn cell_on_map(&self, x: f32, y: f32) -> Option<Pos> {
        // (that of a phone has its fingers for itself)
        let small = || {
            let map = self.ui.map_shape();
            let there = x < map.w as f32 && y < map.h as f32;
            there.then(|| map.cell_at(self.land_size(), x, y)).flatten()
        };
        self.cell_on_large_map(x, y).or_else(|| small().filter(|_| !self.ui.on_phone))
    }

    /// Where a cell is on the maps that are open.
    pub(super) fn spots_on_maps(&self, p: Pos) -> impl Iterator<Item = [f32; 2]> + use<> {
        let large = self.large.open.as_ref().map(|l| {
            let ([left, top], [x, y]) = (place(l.size, self.ui.screen, self.ui.on_phone), l.map.shape.spot(self.land_size(), p));
            [left + x * l.size.1 as f32, top + y * l.size.1 as f32]
        });
        let small = (!self.ui.on_phone).then(|| self.ui.map_shape().spot(self.land_size(), p));
        small.into_iter().chain(large)
    }

    pub(super) fn draw_large_map(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        let Some(mut large) = self.large.open.take() else { return };
        let g = self.session.game();
        let shown = Shown {
            game: g,
            me: self.player,
            viewer: self.viewer(),
            fog: self.mil.fog.as_ref(),
            mask: self.ui.minimap_mask,
            live: crate::options::on("live_map"),
            numbered: self.numbered(),
            marks: crate::options::on("map_marks"),
            worn: &self.sprites.worn,
        };
        let others = || self.session.running().mixed().map(|m| m.people(GameId::S4)).unwrap_or_default();
        let shape = large.map.shape;
        let new = large.map.update(&shown, std::time::Instant::now(), others).map(|picture| picture.into_owned());
        let people = large.map.people(self.session.moment(), &shown, others);
        let size = (g.world.w, g.world.h);
        if let Some(picture) = new {
            let atlas = &mut self.sprites.atlas;
            match self.large.pictures.get(&(shape.w, shape.h)) {
                Some(sprite) => atlas.update(&gpu.queue, sprite, &picture),
                None => {
                    let sprite = atlas.add(&gpu.device, &gpu.queue, shape.w, shape.h, &picture, [0.0; 2]);
                    self.large.pictures.insert((shape.w, shape.h), sprite);
                }
            }
        }
        let ([left, top], zoom) = (place(large.size, (w, h), self.ui.on_phone), large.size.1 as f32);
        let at = |[x, y, w, h]: [f32; 4]| [left + x * zoom, top + y * zoom, w * zoom, h * zoom];
        if let Some(sprite) = self.large.pictures.get(&(shape.w, shape.h)) {
            self.ui_batch.push_rect(sprite, at([0.0, 0.0, shape.w as f32, shape.h as f32]), [255; 4]);
        }
        let white = self.white(gpu);
        // (somebody is as large as his cell, but never too small to be seen)
        let side = (shape.side() as f32 / size.0.max(1) as f32).max(1.5);
        for &([x, y], [r, g, b]) in people.iter() {
            self.ui_batch.push_rect(&white, at([x, y, side, side]), linear([r, g, b, 255]));
        }
        for line in shape.frame(size, self.minimap_view(w, h)) {
            self.ui_batch.push_rect(&white, at(line), [255; 4]);
        }
        self.large.open = Some(large);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fits_into_every_view() {
        for (view, wanted) in [((640, 480), None), ((800, 600), Some((2, 1))), ((1280, 720), Some((2, 2))), ((1920, 1080), Some((3, 2))), ((3840, 2160), Some((4, 2)))] {
            let size = largest(view, false);
            assert_eq!(size, wanted.map(|(times, zoom)| (Shape::large(times), zoom)), "{view:?}");
            let Some(size) = size else { continue };
            let ([x, y], [w, h]) = (place(size, view, false), sides(size));
            assert!(x >= LEFT && y >= EDGE, "{view:?}, {size:?}: {x}, {y}");
            assert!(x + w <= view.0 as f32 && y + h <= view.1 as f32, "{view:?}, {size:?}: {x}, {y}");
        }
    }

    #[test]
    fn a_phone_has_all_of_the_glass_for_it() {
        for view in [(697, 313), (560, 315), (640, 286)] {
            let size = largest(view, true).unwrap();
            let ([x, y], [w, h]) = (place(size, view, true), sides(size));
            assert!(x >= 0.0 && y >= 0.0 && x + w <= view.0 as f32 && y + h <= view.1 as f32, "{view:?}: {x}, {y}, {w}, {h}");
            assert!(h >= 0.9 * view.1 as f32, "{view:?}: {h}");
        }
    }
}
