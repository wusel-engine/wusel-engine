// SPDX-License-Identifier: GPL-3.0-or-later

//! The land without anybody on it, drawn as in a match, for one or several
//! people at a screen.

use super::ground::Ground;
use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::table::{Land, open_land};
use anyhow::{Context, Result};
use wgpu::{TextureFormat, TextureView};
use wusel_gpu::layout::{Area, views};
use wusel_gpu::upscale::factor;
use wusel_map_ui::eye::Eye;
use wusel_match::Match;

/// Whose tribe the scene of Settlers IV is made for.
const PLAYER: u8 = 1;

/// What takes a while and can be made by somebody else.
pub enum Made {
    Four(Box<(Match, Parts)>),
    Other(Box<(Match, Box<dyn Land>)>),
}

impl Made {
    /// `ground`: the texture set of Settlers IV.
    pub fn new(gpu: &Gpu, format: TextureFormat, land: Match, ground: u32, views: usize) -> Result<Made> {
        if land.s4().is_some() {
            let parts = Parts::of_match(gpu, format, &land, PLAYER, ground, None)?;
            return Ok(Made::Four(Box::new((land, parts))));
        }
        let picture = open_land(gpu, format, &land, views)?;
        Ok(Made::Other(Box::new((land, picture))))
    }
}

enum What {
    Four(Box<Scene>),
    Other(Box<(Match, Box<dyn Land>)>),
}

fn running(what: &What) -> &Match {
    match what {
        What::Four(s) => s.session.running(),
        What::Other(b) => &b.0,
    }
}

pub struct Stage {
    what: What,
    pub ground: Ground,
}

impl Stage {
    pub fn new(made: Made) -> Result<Stage> {
        let what = match made {
            Made::Four(b) => {
                let (land, parts) = *b;
                let mut scene = Scene::of_parts(parts, Session::local(land, PLAYER), None, 1.0);
                scene.watch_only();
                What::Four(Box::new(scene))
            }
            Made::Other(b) => What::Other(b),
        };
        let ground = Ground::of(running(&what)).context("a match without land")?;
        Ok(Stage { what, ground })
    }

    pub fn land(&self) -> &Match {
        running(&self.what)
    }

    /// One picture for every one of `eyes`, side by side as [`views`] has them.
    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32), eyes: &[Eye], dt: f32) {
        match &mut self.what {
            What::Four(scene) => {
                // (in a low view its pixels are larger than those of the screen)
                let zoom = |eye: &Eye, h: u32| eye.zoom / factor(h).min(1.0);
                let views = || eyes.iter().zip(views(eyes.len(), size));
                scene.begin_frame(gpu, views().fold(0.01, |z, (e, a)| zoom(e, a.h).max(z)));
                for (n, (eye, Area { x, y, w, h })) in views().enumerate() {
                    scene.camera = Camera { center: eye.middle.into(), zoom: zoom(eye, h) };
                    scene.render_in(gpu, target, [x, y, w, h], n == 0);
                }
            }
            What::Other(b) => {
                let (land, picture) = &mut **b;
                let eyes: Vec<_> = eyes.iter().map(|e| (e.middle.into(), e.zoom)).collect();
                picture.look(land, &eyes, dt, 0.0, size);
                picture.render(gpu, target, size, land);
            }
        }
    }

    /// The whole land in one small picture, for the map in the corner. `count`:
    /// views there are at the screen.
    pub fn small(&mut self, gpu: &Gpu, format: TextureFormat, count: usize, (w, h): (u32, u32)) -> wgpu::Texture {
        let count = count.max(1);
        // the first of the views has the wanted size, and only that one is kept
        let mut size = (w, h);
        for _ in 0..40 {
            let first = views(count, size)[0];
            if first.w >= w && first.h >= h {
                break;
            }
            size = (size.0 + if first.w < w { w / 2 } else { 0 }, size.1 + if first.h < h { h / 2 } else { 0 });
        }
        let first = views(count, size)[0];
        let texture = |(width, height), more| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("small land"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: more,
                view_formats: &[],
            })
        };
        let [left, top, right, bottom] = self.ground.bounds();
        let middle = ((left + right) / 2.0, (top + bottom) / 2.0);
        let zoom = (w as f32 / (right - left)).min(h as f32 / (bottom - top));
        let eyes = vec![Eye { middle, zoom, size: first.size() }; count];
        let all = texture(size, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        self.render(gpu, &all.create_view(&Default::default()), size, &eyes, 0.0);
        let out = texture((w, h), wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let from = wgpu::Origin3d { x: first.x + (first.w - w.min(first.w)) / 2, y: first.y + (first.h - h.min(first.h)) / 2, z: 0 };
        enc.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { origin: from, ..all.as_image_copy() },
            out.as_image_copy(),
            wgpu::Extent3d { width: w.min(first.w), height: h.min(first.h), depth_or_array_layers: 1 },
        );
        gpu.queue.submit([enc.finish()]);
        out
    }
}
