// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts land and pictures on the screen and tells what is under the pointer.

use crate::eyes::{Eyes, terrains};
use crate::ground::Ground;
use crate::pictures::{Index, NONE, Pictures};
use crate::scene::{Land, ROW, Scene, WIDTH, Window};
use anyhow::Result;
use std::sync::Arc;
use wusel_formats_wl::Files;
use wusel_formats_wl::model::Data;
use wusel_gpu::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use wusel_gpu::{Camera, Gpu};
use wusel_wl::ground::MAX_HEIGHT;
use wusel_wl::{Id, State};

/// The highest pictures reach so far above their node.
const TALL: i32 = 260;
const WIDE: i32 = 130;

/// Which nodes may be in the picture.
pub fn window(camera: &Camera, size: (u32, u32)) -> Window {
    let half = [size.0 as f32 / 2.0 / camera.zoom, size.1 as f32 / 2.0 / camera.zoom];
    let x = |x: f32| (x / WIDTH as f32).floor() as i32;
    let y = |y: f32| (y / ROW as f32).floor() as i32;
    let left = x(camera.center[0] - half[0]) - WIDE / WIDTH - 1;
    let right = x(camera.center[0] + half[0]) + WIDE / WIDTH + 2;
    let top = y(camera.center[1] - half[1]) - 2;
    let highest = (i32::from(MAX_HEIGHT) * crate::scene::LIFT).max(TALL);
    let bottom = y(camera.center[1] + half[1] + highest as f32) + 1;
    Window { x: left, y: top, columns: (right - left + 1).max(1) as u32, rows: (bottom - top + 1).max(1) as u32 }
}

pub struct View {
    ground: Ground,
    pictures: Pictures,
    atlas: Atlas,
    pipeline: SpritePipeline,
    /// The same where a pixel of a picture is not a whole number of the screen's.
    between: SpritePipeline,
    is_between: bool,
    batch: Batch,
    white: SpriteRef,
    window: Window,
    /// What was drawn, for the pointer: pixels of the screen, node or thing.
    drawn: Vec<([f32; 4], Id)>,
    files: Arc<Files>,
    format: wgpu::TextureFormat,
    /// The kinds of ground there are pictures of.
    known: Vec<bool>,
    /// Pictures that are not there yet are waited for.
    pub patient: bool,
}

impl View {
    /// `colors`: see [`Index::new`].
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, files: Arc<Files>, state: &State, colors: &[[u8; 3]]) -> Result<View> {
        let index = Arc::new(Index::new(&state.data, &files, colors));
        Self::of(gpu, format, files, &state.data, index, &terrains(state))
    }

    /// For land without a match. `used`: which terrains it may have, by number.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat, files: Arc<Files>, data: &Data, index: Arc<Index>, used: &[bool]) -> Result<View> {
        let ground = Ground::new(gpu, format, &files, data, used)?;
        let mut atlas = Atlas::new(&gpu.device);
        let white = atlas.add(&gpu.device, &gpu.queue, 2, 2, &[255; 16], [0.0; 2]);
        let pipeline = SpritePipeline::new(&gpu.device, format, &atlas);
        let between = SpritePipeline::even(&gpu.device, format, &atlas);
        Ok(View {
            ground,
            pictures: Pictures::new(files.clone(), index),
            atlas,
            pipeline,
            between,
            is_between: false,
            batch: Batch::default(),
            white,
            window: Window { x: 0, y: 0, columns: 1, rows: 1 },
            drawn: Vec::new(),
            files,
            format,
            known: used.to_vec(),
            patient: false,
        })
    }

    /// After the land has changed: a map's script can bring a kind of ground that was nowhere
    /// before, and its pictures are read now.
    pub fn land_changed(&mut self, gpu: &Gpu, state: &State) -> Result<()> {
        let ground = &state.ground;
        if ground.size.points().all(|p| ground[p].terrains.iter().all(|t| self.known[usize::from(*t)])) {
            return Ok(());
        }
        // (what is not there any more may come back)
        let known: Vec<bool> = terrains(state).iter().zip(&self.known).map(|(a, b)| *a || *b).collect();
        self.ground = Ground::new(gpu, self.format, &self.files, &state.data, &known)?;
        self.known = known;
        Ok(())
    }

    pub fn index(&self) -> Arc<Index> {
        self.pictures.index.clone()
    }

    /// The colour of each terrain seen from far away.
    pub fn colors(&self) -> &[[u8; 3]] {
        &self.ground.colors
    }

    /// Before the render pass. `time` moves water, in milliseconds.
    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), land: &Land, scene: &Scene, camera: &Camera, time: u32) {
        // (the land too, else it glides below what stands on it)
        let camera = &camera.on_pixels(size);
        self.window = window(camera, size);
        self.ground.prepare(gpu, land, self.window, (camera.center, camera.zoom, size), time);
        self.fill(gpu, size, scene, camera);
        while self.patient && self.pictures.waiting() {
            self.pictures.take(true);
            self.fill(gpu, size, scene, camera);
        }
        // (there are pictures of once, twice and four times the size)
        self.is_between = camera.zoom > 1.0 && camera.zoom.log2().fract() != 0.0;
        let pipeline = if self.is_between { &mut self.between } else { &mut self.pipeline };
        pipeline.prepare(&gpu.device, &gpu.queue, &self.batch, camera.matrix(size.0, size.1));
    }

    fn fill(&mut self, gpu: &Gpu, size: (u32, u32), scene: &Scene, camera: &Camera) {
        self.pictures.take(false);
        self.batch.clear();
        self.drawn.clear();
        let zoom = camera.zoom;
        let half = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
        let mut bars = scene.bars.iter().peekable();
        for (i, s) in scene.sprites.iter().enumerate() {
            while let Some(b) = bars.next_if(|b| b.after <= i) {
                self.batch.push_rect(&self.white, b.rect, b.color);
            }
            if s.animation == NONE || s.part == 0 {
                continue;
            }
            let Some(p) = self.pictures.get(gpu, &mut self.atlas, s.animation, s.time, s.player, zoom) else { continue };
            // whole pixels of the screen, else everything trembles
            let at = camera.whole(s.place);
            let (offset, extent) = (p.sprite.offset.map(|v| v * p.size), p.sprite.size.map(|v| v * p.size));
            let rect = [(at[0] + offset[0] - camera.center[0]) * zoom + half[0], (at[1] + offset[1] - camera.center[1]) * zoom + half[1], extent[0] * zoom, extent[1] * zoom];
            if rect[0] > size.0 as f32 || rect[1] > size.1 as f32 || rect[0] + rect[2] < 0.0 || rect[1] + rect[3] < 0.0 {
                continue;
            }
            let tint = [255, 255, 255, s.alpha];
            if s.part >= 100 {
                self.batch.push_scaled(&p.sprite, at, p.size, tint);
            } else {
                let from = p.top + p.height * (1.0 - f32::from(s.part) / 100.0);
                self.batch.push_below(&p.sprite, at, p.size, from, tint);
            }
            if let Some(id) = s.id {
                self.drawn.push((rect, id));
            }
        }
        for b in bars {
            self.batch.push_rect(&self.white, b.rect, b.color);
        }
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass) {
        self.ground.draw(pass, self.window);
        let pipeline = if self.is_between { &self.between } else { &self.pipeline };
        pipeline.draw(pass, &self.atlas, &self.batch);
    }

    /// Only the land: another view draws what stands on it.
    pub fn paint_ground(&self, pass: &mut wgpu::RenderPass) {
        self.ground.draw(pass, self.window);
    }

    /// Whether pictures for the last [`Self::prepare`] are still to come.
    pub fn is_waiting(&self) -> bool {
        self.pictures.waiting()
    }

    /// The whole picture at once.
    pub fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), eyes: &Eyes, state: &State, camera: &Camera) {
        let scene = eyes.scene(state, window(camera, size), 0);
        self.draw_land(gpu, target, size, &eyes.land, &scene, camera, state.time);
    }

    /// The whole picture of land without a match.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_land(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), land: &Land, scene: &Scene, camera: &Camera, time: u32) {
        self.prepare(gpu, size, land, scene, camera, time);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("land"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.paint(&mut pass);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    /// The things whose pictures lie there, the topmost first.
    pub fn things_at(&self, [x, y]: [f32; 2]) -> impl Iterator<Item = Id> + '_ {
        let hit = move |r: &[f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
        self.drawn.iter().rev().filter(move |d| hit(&d.0)).map(|d| d.1)
    }
}

/// From the screen to land pixels.
pub fn land_at(camera: &Camera, size: (u32, u32), [x, y]: [f32; 2]) -> [f32; 2] {
    [camera.center[0] + (x - size.0 as f32 / 2.0) / camera.zoom, camera.center[1] + (y - size.1 as f32 / 2.0) / camera.zoom]
}
