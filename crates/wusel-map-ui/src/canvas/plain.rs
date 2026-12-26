// SPDX-License-Identifier: GPL-3.0-or-later

//! A canvas that needs no files of any game: ground in plain colours, lit by its slope, and
//! simple forms for what stands on it. For tests, for games whose files are missing, and as an
//! example of how to write one.

use super::{
    Canvas, Moment,
    dots::{Dot, Dots, Form},
    pass,
};
use crate::{
    eye::{Measure, Sight},
    look::{owner_color, terrain_colors},
};
use wusel_gpu::Gpu;
use wusel_map::{
    doc::{Document, Game, Layer, ThingKind},
    edit::Changed,
    grid::Hex,
    light,
    names::{ObjectKind, object_kind},
};

pub struct Plain {
    format: wgpu::TextureFormat,
    dots: Option<Dots>,
    game: Game,
    colors: Vec<[u8; 3]>,
    /// The finished colour of every point.
    ground: Vec<[u8; 3]>,
    /// By number of a name: what kind of object it is.
    kinds: Vec<Option<ObjectKind>>,
    highest: u16,
    made: Vec<Dot>,
}

impl Plain {
    pub fn new(format: wgpu::TextureFormat) -> Plain {
        Plain {
            format,
            dots: None,
            game: Game::S4,
            colors: Vec::new(),
            ground: Vec::new(),
            kinds: Vec::new(),
            highest: 0,
            made: Vec::new(),
        }
    }

    fn point(&self, doc: &Document, i: usize) -> [u8; 3] {
        let of = |l| self.colors.get(doc.get(l, i) as usize).copied().unwrap_or([128; 3]);
        let mut c = of(Layer::Ground);
        if doc.ground().has_triangles() {
            let b = of(Layer::Ground2);
            c = std::array::from_fn(|k| ((c[k] as u16 + b[k] as u16) / 2) as u8);
        }
        let lit = light::relative(doc, i);
        c.map(|c| (c as i32 * (256 + lit) / 256).clamp(0, 255) as u8)
    }
}

fn form(kind: ObjectKind) -> (Form, f32, f32, [u8; 4]) {
    match kind {
        ObjectKind::Tree => (Form::Tip, 0.42, 1.2, [28, 84, 34, 255]),
        ObjectKind::Stone => (Form::Disc, 0.42, 0.6, [150, 148, 142, 255]),
        ObjectKind::Plant | ObjectKind::Reed | ObjectKind::ShorePlant => (Form::Disc, 0.2, 0.35, [120, 176, 60, 255]),
        ObjectKind::DesertPlant => (Form::Disc, 0.2, 0.4, [90, 130, 60, 255]),
        ObjectKind::WaterPlant => (Form::Disc, 0.2, 0.3, [150, 200, 220, 255]),
        _ => (Form::Diamond, 0.3, 0.5, [196, 170, 130, 255]),
    }
}

impl Canvas for Plain {
    fn measure(&self) -> Measure {
        match self.game {
            Game::S2 => Measure { across: 56.0, down: 28.0, lift: 5.0 },
            Game::Widelands => Measure { across: 64.0, down: 32.0, lift: 5.0 },
            Game::S1 => Measure { across: 32.0, down: 20.0, lift: 4.0 },
            _ => Measure { across: 16.0, down: 9.0, lift: 1.0 },
        }
    }

    fn zoom(&self) -> std::ops::RangeInclusive<f32> {
        if self.measure().across > 30.0 { 0.06..=3.0 } else { 0.125..=6.0 }
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        if changed.whole {
            (self.game, self.colors) = (doc.ground(), terrain_colors(doc));
            self.ground = (0..doc.cells()).map(|i| self.point(doc, i)).collect();
            self.kinds.clear();
        } else if changed.has(Layer::Ground) || changed.has(Layer::Ground2) || changed.has(Layer::Height) {
            for &i in &changed.cells {
                let c = self.point(doc, i as usize);
                if let Some(g) = self.ground.get_mut(i as usize) {
                    *g = c;
                }
            }
        }
        for id in self.kinds.len()..doc.names().len() {
            let name = doc.names().get(id as u16);
            self.kinds.push((!name.is_empty()).then(|| object_kind(name)));
        }
        if changed.has(Layer::Height) {
            self.highest = doc.layer(Layer::Height).iter().copied().max().unwrap_or(0);
        }
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment) {
        let m = self.measure();
        let sight = Sight { doc: now.doc, grid: now.doc.grid(), measure: m, eye: now.eye, highest: self.highest };
        let (w, h) = (m.across * now.eye.zoom, m.down * now.eye.zoom);
        // nobody can see single points any more when they are this small
        let fine = (4.0 / w).ceil().max(1.0);
        // and on a large screen so many of them would take longer than a picture may
        let seen = now.eye.size.0 as f32 * now.eye.size.1 as f32 / (w * h);
        let step = fine.max((seen / 100_000.0).sqrt().ceil()) as i32;
        let wide = step as f32;
        // the side below is as high as the steepest slope
        let side = m.lift * now.eye.zoom * 8.0 * wide;
        let half = (w * wide * 0.5 + 0.5, h * wide * 0.667 + side);
        self.made.clear();
        let mut standing: Vec<(Hex, usize, (f32, f32))> = Vec::new();
        let objects = now.doc.layer(Layer::Object);
        let (ground, made) = (&self.ground, &mut self.made);
        sight.each(step, |p, i, at| {
            let [r, g, b] = ground.get(i).copied().unwrap_or_default();
            made.push(Dot::new(Form::Block, (at.0, at.1 + side), half, [r, g, b, 255]));
            if w >= 2.0 && objects.get(i).is_some_and(|o| *o != 0) {
                standing.push((p, i, at));
            }
        });
        for (_, i, at) in standing {
            let Some(kind) = self.kinds.get(objects[i] as usize).copied().flatten() else { continue };
            let (f, x, y, c) = form(kind);
            let half = (w * x, h * y);
            self.made.push(Dot::new(f, (at.0, at.1 - half.1 * 0.8), half, c));
        }
        for t in now.doc.things() {
            let Some(i) = sight.grid.index(t.x, t.y) else { continue };
            let at = sight.screen(sight.copy(i));
            let [r, g, b] = owner_color(t.owner);
            let (f, half) = match t.kind {
                ThingKind::Building => (Form::Square, (w * 1.3, h * 1.6)),
                ThingKind::Settler | ThingKind::Animal => (Form::Disc, (w * 0.25, h * 0.7)),
                ThingKind::Vehicle => (Form::Diamond, (w * 0.9, h * 0.9)),
                ThingKind::Goods => (Form::Square, (w * 0.3, h * 0.4)),
            };
            let at = (at.0, at.1 - half.1);
            self.made.push(Dot::new(f, at, (half.0 + 1.5, half.1 + 1.5), [20, 20, 20, 255]));
            self.made.push(Dot::new(f, at, half, [r, g, b, 255]));
        }
        let dots = self.dots.get_or_insert_with(|| Dots::new(gpu, self.format));
        dots.prepare(gpu, now.eye.size, &self.made);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        dots.draw(&mut pass(&mut encoder, target, true));
        gpu.queue.submit([encoder.finish()]);
    }
}
