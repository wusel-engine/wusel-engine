// SPDX-License-Identifier: GPL-3.0-or-later

//! Which ship or vehicle is at a point of the picture: whichever is seen there. They are much larger
//! than people, and a point in their middle says little about where they can be clicked.

use super::Scene;
use super::eye::Eye;
use wusel_formats::gfx::Image;
use wusel_game::entity::{Id, Kind};
use wusel_game::grid::{DIRS, Pos};
use wusel_game::vehicle::{is_armed, is_ship, vt};

/// A vehicle in the last picture (the flat one, with the game's own pictures).
pub(super) struct Hull {
    pub id: Id,
    /// The set and the number of its picture.
    pub set: u32,
    pub image: usize,
    /// Where its anchor is, in pixels of the land.
    pub at: [f32; 2],
}

/// So far beside something one may click, in pixels of the land: a few, and more of them from far away.
fn margin(zoom: f32) -> f32 {
    (8.0 / zoom.max(0.1)).clamp(4.0, 24.0)
}

/// Whether there is something of the picture no further than `margin` from `p` (pixels of the land from
/// its anchor). Its shadow is not a part of it.
fn touches(img: &Image, p: [f32; 2], margin: f32) -> bool {
    let k = if img.half_scale() { 2.0 } else { 1.0 };
    let (x, y, far) = (p[0] * k + img.left as f32, p[1] * k + img.top as f32, margin * k);
    let span = |v: f32, size: u32| (v - far).ceil().max(0.0) as u32..((v + far).floor() + 1.0).clamp(0.0, size as f32) as u32;
    span(y, img.height).any(|row| {
        span(x, img.width).any(|col| {
            let near = (col as f32 - x).powi(2) + (row as f32 - y).powi(2) <= far * far;
            near && img.rgba.get((row * img.width + col) as usize * 4 + 3).is_some_and(|a| *a > 200)
        })
    })
}

impl Scene {
    /// All vehicles that are seen at a point of the picture, and those that were drawn at all.
    pub(super) fn hulls_at(&mut self, px: f32, py: f32, (w, h): (u32, u32)) -> (Vec<Id>, Vec<Id>) {
        let Some((p, zoom)) = self.eye(w, h).on_land([px, py]) else { return Default::default() };
        let mut here = Vec::new();
        for hull in &self.hulls {
            let from = [p[0] - hull.at[0], p[1] - hull.at[1]];
            // (no picture is that large)
            if from.iter().any(|v| v.abs() > 400.0) {
                continue;
            }
            let image = self.sets.get(hull.set).and_then(|gfx| gfx.image(hull.image).ok());
            if image.is_some_and(|img| touches(&img, from, margin(zoom))) {
                here.push(hull.id);
            }
        }
        (here, self.hulls.iter().map(|h| h.id).collect())
    }

    /// Whether a point is at a ship, as far as its place and direction tell: where it is drawn otherwise
    /// than in the original.
    pub(super) fn along_ship(&self, eye: &Eye, id: Id, [x, y]: [f32; 2]) -> bool {
        let g = self.session.game();
        let Some((e, v)) = g.entities.get(id).zip(g.entities.vehicle(id)).filter(|s| is_ship(s.1.vtype)) else { return false };
        let (dx, dy) = DIRS[usize::from(v.dir) % 6];
        let hull = [-4, -2, 0, 2, 4].map(|k| (e.pos.offset(k * dx, k * dy), 12.0));
        let mast = [45.0, 80.0].map(|up| (e.pos, up));
        let mut spots = hull.into_iter().chain(mast).filter(|s| g.world.inside(s.0)).filter_map(|(p, up)| eye.spot(&g.world, p, up));
        spots.any(|(at, zoom)| (at[0] - x).powi(2) + (at[1] - y).powi(2) < (30.0 * zoom).powi(2))
    }

    /// The cell of a ship that an order to the selected is about, if the pointer is on its picture: an
    /// enemy's for those who can shoot at it, an own ferry for those who can go on board.
    pub(super) fn ship_meant(&mut self, x: f32, y: f32, size: (u32, u32)) -> Option<Pos> {
        let here = self.hulls_at(x, y, size).0;
        let g = self.session.game();
        let player = self.player;
        let chosen: Vec<u8> = self.mil.selected.iter().filter_map(|id| Some(g.entities.vehicle(*id)?.vtype)).collect();
        let (shoots, sails) = (chosen.iter().any(|v| is_armed(*v)), chosen.iter().any(|v| is_ship(*v)));
        let mut ships = here.into_iter().filter_map(|id| g.entities.get(id));
        let ship = ships.find(|e| match &e.kind {
            Kind::Vehicle(v) if !e.alive || !is_ship(v.vtype) => false,
            Kind::Vehicle(_) if g.enemies(player, e.owner) => shoots && self.mil.fog_at(e.pos) < 3,
            Kind::Vehicle(v) => !sails && v.vtype == vt::FERRY && v.ready() && g.takes_aboard(e.id, player),
            _ => false,
        });
        ship.map(|e| e.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ship_can_be_picked_wherever_it_is_seen() {
        // 10 × 4: a mast at the left, a shadow at the right; its anchor is at (2, 3)
        let mut rgba = vec![0; 10 * 4 * 4];
        for (x, y, a) in [(0, 0, 255), (0, 1, 255), (0, 2, 255), (9, 3, 128)] {
            rgba[(y * 10 + x) * 4 + 3] = a;
        }
        let mut img = Image { width: 10, height: 4, left: 2, top: 3, flags: 0, id: 0, rgba };
        assert!(touches(&img, [-2.0, -3.0], 0.0) && touches(&img, [-2.0, -1.0], 0.0));
        assert!(!touches(&img, [0.0, 0.0], 1.0), "nothing of it is there");
        assert!(touches(&img, [0.0, -1.0], 2.0) && touches(&img, [-4.0, -3.0], 2.0), "close beside it");
        assert!(!touches(&img, [7.0, 0.0], 2.0), "only its shadow");
        assert!(!touches(&img, [500.0, -500.0], 24.0) && !touches(&img, [-500.0, 500.0], 24.0));
        // drawn at half its size
        img.flags = 0x10;
        assert!(touches(&img, [-1.0, -1.5], 0.0) && !touches(&img, [-2.0, -3.0], 0.5));
        assert!(margin(1.0) < margin(0.5) && margin(4.0) == 4.0 && margin(0.01) == 24.0);
    }
}
