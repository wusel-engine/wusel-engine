//! The option `large_map`: a sign at the small map shows it larger, over the match, and does all
//! that the small one does. Each press makes it larger, the last one closes it.

use std::collections::HashMap;

use wusel_game::grid::Pos;
use wusel_match::GameId;

use super::Scene;
use crate::gpu::Gpu;
use crate::minimap::{self, Minimap, SMALL, Shape, Shown};
use crate::sprite::{SpriteRef, linear};

/// Times as large as the small map: how many pixels of its own the picture has for each of the
/// small one's, and how large each of them is shown.
const SIZES: [(i32, i32); 5] = [(2, 1), (3, 1), (2, 2), (3, 2), (4, 2)];
/// Left of it is the panel.
const LEFT: f32 = 214.0;
/// Room to the edges of the view.
const EDGE: f32 = 4.0;
/// Fingers that go so many steps of the zoom apart on a map make it larger.
const PINCH: f32 = 3.0;

struct Large {
    map: Minimap,
    size: (i32, i32),
}

#[derive(Default)]
pub(super) struct LargeMap {
    /// 0: closed.
    step: usize,
    open: Option<Large>,
    pictures: HashMap<(u32, u32), SpriteRef>,
    pinched: f32,
}

fn sides((times, zoom): (i32, i32)) -> [f32; 2] {
    let shape = Shape::large(times);
    [(shape.w as i32 * zoom) as f32, (shape.h as i32 * zoom) as f32]
}

/// What a view has room for: one size beside the small map, and the largest.
fn steps((w, h): (u32, u32)) -> Vec<(i32, i32)> {
    let room = [w as f32 - LEFT - EDGE, h as f32 - 2.0 * EDGE];
    let fits = |s: &(i32, i32)| sides(*s).into_iter().zip(room).all(|(side, room)| side <= room);
    let mut all = SIZES.into_iter().filter(fits);
    let Some(first) = all.next() else { return Vec::new() };
    [first].into_iter().chain(all.last()).collect()
}

/// Where the upper left corner of this one is.
fn place(size: (i32, i32), (w, h): (u32, u32)) -> [f32; 2] {
    let [wide, high] = sides(size);
    match size {
        (2, 1) => [LEFT, EDGE],
        _ => [LEFT + ((w as f32 - LEFT - wide) / 2.0).floor(), ((h as f32 - high) / 2.0).floor()],
    }
}

impl Scene {
    /// Before each picture: whether there is a sign, and what has become of the view.
    pub(super) fn follow_large_map(&mut self) {
        let steps = steps(self.ui.screen);
        self.ui.map_sign(crate::options::on("large_map") && !steps.is_empty());
        if std::mem::take(&mut self.ui.enlarge) {
            self.enlarge_map();
        }
        let size = self.large.step.checked_sub(1).and_then(|i| steps.get(i).or(steps.last()));
        match size {
            None => (self.large.step, self.large.open) = (0, None),
            Some(&size) if self.large.open.as_ref().is_none_or(|l| l.size != size) => {
                self.large.open = Some(Large { map: Minimap::new(Shape::large(size.0)), size });
            }
            Some(_) => {}
        }
    }

    /// The next size, or none after the largest.
    pub(super) fn enlarge_map(&mut self) {
        self.large.step = (self.large.step + 1) % (steps(self.ui.screen).len() + 1);
    }

    /// False: there is none.
    pub fn close_large_map(&mut self) -> bool {
        self.large.open = None;
        std::mem::take(&mut self.large.step) > 0
    }

    /// Two fingers on one of the maps change its size, not that of the land. False: they are not
    /// on one.
    pub fn pinch_map(&mut self, (x, y): (f32, f32), by: f32) -> bool {
        if !self.touch_ui || !crate::options::on("large_map") || self.cell_on_map(x, y).is_none() {
            return false;
        }
        self.large.pinched += by;
        if self.large.pinched.abs() >= PINCH {
            let last = steps(self.ui.screen).len();
            self.large.step = match std::mem::take(&mut self.large.pinched) > 0.0 {
                true => (self.large.step + 1).min(last),
                false => self.large.step.saturating_sub(1),
            };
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
        let [left, top] = place(large.size, self.ui.screen);
        let zoom = large.size.1 as f32;
        let at = large.map.shape.cell_at(self.land_size(), (x - left) / zoom, (y - top) / zoom);
        at.filter(|_| !self.ui.covers(x, y))
    }

    /// The same of the small one, too.
    pub(super) fn cell_on_map(&self, x: f32, y: f32) -> Option<Pos> {
        let small = || {
            let there = x < minimap::W as f32 && y < minimap::H as f32;
            there.then(|| SMALL.cell_at(self.land_size(), x, y)).flatten()
        };
        self.cell_on_large_map(x, y).or_else(small)
    }

    /// Where a cell is on the maps that are open.
    pub(super) fn spots_on_maps(&self, p: Pos) -> impl Iterator<Item = [f32; 2]> + use<> {
        let large = self.large.open.as_ref().map(|l| {
            let ([left, top], [x, y]) = (place(l.size, self.ui.screen), l.map.shape.spot(self.land_size(), p));
            [left + x * l.size.1 as f32, top + y * l.size.1 as f32]
        });
        [SMALL.spot(self.land_size(), p)].into_iter().chain(large)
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
            worn: &self.sprites.worn,
        };
        let others = || self.session.running().mixed().map(|m| m.people(GameId::S4)).unwrap_or_default();
        let shape = large.map.shape;
        let new = large.map.update(&shown, std::time::Instant::now(), others).map(|picture| picture.into_owned());
        let people = if shown.live { minimap::people(shape, &shown, &others()) } else { Vec::new() };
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
        let ([left, top], zoom) = (place(large.size, (w, h)), large.size.1 as f32);
        let at = |[x, y, w, h]: [f32; 4]| [left + x * zoom, top + y * zoom, w * zoom, h * zoom];
        if let Some(sprite) = self.large.pictures.get(&(shape.w, shape.h)) {
            self.ui_batch.push_rect(sprite, at([0.0, 0.0, shape.w as f32, shape.h as f32]), [255; 4]);
        }
        let white = self.white(gpu);
        // (somebody is as large as his cell, but never too small to be seen)
        let side = (shape.side() as f32 / size.0.max(1) as f32).max(1.5);
        for ([x, y], [r, g, b]) in people {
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
        for (view, count) in [((640, 480), 0), ((800, 600), 1), ((1280, 720), 2), ((1920, 1080), 2), ((3840, 2160), 2)] {
            let steps = steps(view);
            assert_eq!(steps.len(), count, "{view:?}: {steps:?}");
            for size in steps {
                let ([x, y], [w, h]) = (place(size, view), sides(size));
                assert!(x >= LEFT && y >= EDGE, "{view:?}, {size:?}: {x}, {y}");
                assert!(x + w <= view.0 as f32 && y + h <= view.1 as f32, "{view:?}, {size:?}: {x}, {y}");
            }
        }
    }
}
