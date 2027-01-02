// SPDX-License-Identifier: GPL-3.0-or-later

//! What the flat picture draws on the land for whoever plays, in 3D: places for a building, pearls, the frame
//! round a house, the ways of soldiers and the signs above them. They are the same pictures, as large as what
//! stands around them, and always turned to whoever looks.

use super::eye::Eye;
use super::solid::{first, part, round, wayside};
use super::{Scene, Whose, frame_round, sites, stops};
use crate::gpu::Gpu;
use crate::sprite::SpriteRef;
use wusel_game::entity::{Id, Kind};
use wusel_game::grid::Pos;
use wusel_gpu::Camera;
use wusel_view_3d::fourth::Fourth;
use wusel_view_3d::pick::{Sight, Spot, Walls};

/// So many fields ahead somebody on their feet is shown the places for a building, and other marks: further
/// away they would lie on top of each other.
const HELP: f32 = 12.0;
const MARKS: f32 = 30.0;
/// Marks lie in front of the feet of whoever walks: they are smaller than from above, and at most so much larger
/// than in the interface.
const LESS: f32 = 0.35;
const MOST: f32 = 1.5;
/// What is so much smaller than in the middle is too far away to be told from the next one.
const FAR: f32 = 0.3;

/// Which of the marks are there for whoever looks.
pub(super) struct Shown<'a> {
    pub sight: Sight<'a, Fourth>,
    /// For somebody on their feet: what they do not see through
    walls: Option<Walls>,
    zoom: f32,
}

impl Shown<'_> {
    pub fn has(&self, spot: &Spot, own: Pos, far: f32) -> bool {
        let Some(walls) = &self.walls else { return !spot.hidden && spot.zoom > self.zoom * FAR };
        !spot.hidden && spot.ahead < far * self.sight.field() && !walls.hide(spot, (own.x as u16, own.y as u16))
    }

    /// How large it is drawn.
    fn size(&self, spot: &Spot) -> f32 {
        if self.walls.is_some() { (spot.zoom * LESS).min(MOST) } else { spot.zoom }
    }
}

/// Something to draw: how far ahead, which picture, where, how large, in which colour.
pub(super) type Mark = (f32, SpriteRef, [f32; 2], f32, [u8; 4]);

impl Scene {
    /// The land in 3D, and the marks on it.
    pub(super) fn solid_world(&mut self, gpu: &Gpu, w: u32, h: u32) {
        self.batch.clear();
        self.rows.clear();
        self.spots.follow(self.session.game());
        self.prepare_solid(gpu);
        let mut marks = self.ground_marks(gpu, (w, h));
        marks.extend(self.wall_marks(gpu, (w, h)));
        // (the nearest in front of all others, wherever one looks from)
        marks.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, sprite, at, size, tint) in marks {
            self.batch.push_scaled(&sprite, at, size, tint);
        }
        self.solid_ways(gpu, (w, h));
        self.solid_signs(gpu, (w, h));
        let k = self.enlarged;
        let screen = self.on_screen(w, h).1;
        let view = Camera { center: [screen.0 as f32 / k / 2.0, screen.1 as f32 / k / 2.0], zoom: k }.matrix(screen.0, screen.1);
        self.sprite_pipe.prepare(&gpu.device, &gpu.queue, &self.batch, view);
    }

    pub(super) fn shown(&self, size: (u32, u32)) -> Option<Shown<'_>> {
        let sight = self.solid.sight(size)?;
        let walls = self.solid.walks().then(|| sight.walls(MARKS * sight.field()));
        Some(Shown { sight, walls, zoom: self.camera.zoom })
    }

    /// Whatever lies on nodes.
    fn ground_marks(&mut self, gpu: &Gpu, size: (u32, u32)) -> Vec<Mark> {
        let planned = self.preview();
        // node, picture, how far it is shown, colour
        let mut all: Vec<(Pos, SpriteRef, f32, [u8; 4])> = Vec::new();
        self.place_marks(gpu, planned.map(|p| p.at), |p, sprite| all.push((p, sprite, HELP, [255; 4])));
        if let Some(ball) = self.trade_balls(gpu) {
            all.extend(self.trade_route.1.iter().map(|p| (*p, ball, MARKS, [255; 4])));
        }
        let (pearls, chosen) = (self.pearls(), self.ui.building_shown());
        if let Some(gfx) = self.sets.get(7) {
            for (p, picture) in pearls {
                let sprite = self.sprites.get(&gpu.device, &gpu.queue, gfx, picture, 0);
                all.extend(sprite.map(|s| (p, s, MARKS, [255; 4])));
            }
        }
        let house = chosen.and_then(|id| self.session.game().entities.get(id)).filter(|e| e.alive).map(|e| e.pos);
        if let Some(p) = house
            && let Some(frame) = frame_round(&mut self.sprites, &mut self.sets, gpu, [0.0; 2], (0, 0), [255; 4])
        {
            all.push((p, frame.sprite, MARKS, [255; 4]));
        }
        // (where it can stand it stands there as a house)
        if let Some(p) = planned.filter(|p| !p.fits()) {
            let whose = Whose::of(self.session.running(), &mut self.sprites);
            let mut draws = Vec::new();
            self.draw_preview(gpu, &whose, p, &mut draws);
            all.extend(draws.into_iter().map(|d| (p.at, d.sprite, MARKS, d.tint)));
        }
        let world = &self.session.game().world;
        all.retain(|m| world.inside(m.0));
        let Some(shown) = self.shown(size).filter(|_| !all.is_empty()) else { return Vec::new() };
        let mut marks = Vec::new();
        for (p, sprite, far, tint) in all {
            let spots = shown.sight.spots((p.x as u16, p.y as u16)).filter(|s| shown.has(s, p, far));
            marks.extend(spots.map(|s| (s.ahead, sprite, s.at, shown.size(&s), tint)));
        }
        marks
    }

    /// The way of the selected units and flags at their goals, as in the flat picture.
    fn solid_ways(&mut self, gpu: &Gpu, size: (u32, u32)) {
        let Some((ways, [flag, cloth, rim, dot], full)) = self.goals(gpu) else { return };
        let world = &self.session.game().world;
        let eye = Eye::new(&self.solid, self.over_land(size.0, size.1), size);
        let k = self.camera.zoom.max(1.0);
        for way in &ways {
            let line: Vec<_> = way.line.iter().map(|p| eye.point(*p)).collect();
            for part in line.split(Option::is_none).filter(|part| part.len() > 1) {
                let part: Vec<[f32; 2]> = part.iter().flatten().copied().collect();
                let dots = stops::dots(&part, k);
                let inside = |p: &&[f32; 2]| (-9.0..size.0 as f32 + 9.0).contains(&p[0]) && (-9.0..size.1 as f32 + 9.0).contains(&p[1]);
                dots.iter().filter(inside).for_each(|p| self.batch.push_scaled(&rim, *p, k, [0, 0, 0, 255]));
                dots.iter().filter(inside).for_each(|p| self.batch.push_scaled(&dot, *p, k, full));
            }
        }
        for p in ways.iter().flat_map(|way| &way.flags) {
            if let Some(at) = eye.place(world, *p, 0.0) {
                self.batch.push_scaled(&flag, at, k * stops::drawn::LARGE, [255; 4]);
                self.batch.push_scaled(&cloth, at, k * stops::drawn::LARGE, full);
            }
        }
    }

    /// The signs above the selected units.
    fn solid_signs(&mut self, gpu: &Gpu, size: (u32, u32)) {
        let signs = self.unit_signs();
        let Some(shown) = self.shown(size).filter(|_| !signs.is_empty()) else { return };
        let spots: Vec<(Spot, f32, [Option<usize>; 3])> = signs.into_iter().filter_map(|(id, signs)| {
            let (at, node) = self.whereabouts(id)?;
            let spot = first(shown.sight.over(at, 0.0), size).filter(|s| shown.has(s, node, MARKS))?;
            Some((spot, spot.zoom, signs))
        }).collect();
        drop(shown);
        let Some(gfx) = self.sets.get(7) else { return };
        for pass in 0..3 {
            for (spot, zoom, signs) in &spots {
                let sprite = signs[pass].and_then(|image| self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0));
                if let Some(sprite) = sprite {
                    self.batch.push_scaled(&sprite, spot.at, *zoom, [255; 4]);
                }
            }
        }
    }

    /// Column and row of somebody, also on the way to the next node, and that node.
    fn whereabouts(&self, id: Id) -> Option<([f32; 2], Pos)> {
        let g = self.session.game();
        let e = g.entities.get(id)?;
        let (from, to, start, ticks) = match &e.kind {
            Kind::Settler(s) => (s.from, s.vpos.unwrap_or(e.pos), s.step_start, u32::from(s.step_ticks)),
            Kind::Vehicle(v) => (v.from, e.pos, v.step_start, u32::from(v.step_ticks)),
            _ => return Some(([e.pos.x as f32, e.pos.y as f32], e.pos)),
        };
        Some((wayside(round(&g.world), from, to, part(self.tick_f(), start, ticks)), e.pos))
    }

    /// The places for the building that is chosen, and the way of the traders: node and picture of each.
    pub(super) fn place_marks(&mut self, gpu: &Gpu, planned: Option<Pos>, mut put: impl FnMut(Pos, SpriteRef)) {
        let palette = crate::table::site_colors().filter(|_| !self.markers.is_empty());
        if let Some(palette) = palette.filter(|p| self.site_dots.is_none_or(|d| d.0 != *p)) {
            let atlas = &mut self.sprites.atlas;
            let dots = std::array::from_fn(|step| {
                // (twice as large as on the land, for those who look closely)
                let side = 2 * sites::SIDE as u32;
                let dot = atlas.add(&gpu.device, &gpu.queue, side, side, &palette.picture(step, side), [0.0; 2]);
                SpriteRef { size: [sites::SIDE; 2], offset: [-sites::SIDE / 2.0; 2], ..dot }
            });
            self.site_dots = Some((palette, dots));
        }
        let dots = self.site_dots.filter(|_| palette.is_some()).map(|d| d.1);
        let Some(gfx) = self.sets.get(7) else { return };
        let mine = self.ui.selected_building.is_some_and(|b| (14..=18).contains(&b));
        for (&p, &level) in &self.markers {
            // (the one below the pointer is another one)
            let img = match (mine, planned == Some(p)) {
                (true, true) => 75,
                (true, false) => 74 + level as usize - 1,
                (false, true) => 18 + level as usize - 1,
                (false, false) => 10 + level as usize - 1,
            };
            let own = dots.map(|d| d[sites::step(f32::from(level.saturating_sub(1)) / 7.0)]);
            if let Some(sprite) = own.or_else(|| self.sprites.get(&gpu.device, &gpu.queue, gfx, img, 0)) {
                put(p, sprite);
            }
        }
    }

    /// Red balls: the way from the market place or port in the panel to its destination.
    pub(super) fn trade_balls(&mut self, gpu: &Gpu) -> Option<SpriteRef> {
        let gfx = self.sets.get(7).filter(|_| !self.trade_route.1.is_empty())?;
        self.sprites.get(&gpu.device, &gpu.queue, gfx, 17, 0)
    }
}
