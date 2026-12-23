// SPDX-License-Identifier: GPL-3.0-or-later

//! The land without anybody on it, drawn as in a match, for one or several
//! people at a screen. All of a large land at once can take longer than a frame
//! may; then its picture stays, and moves along with whoever looks around until
//! there is a new one.

use super::ground::Ground;
use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::table::{Land, open_land};
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use wgpu::{TextureFormat, TextureView};
use wusel_gpu::layout::{Area, views};
use wusel_gpu::upscale::factor;
use wusel_map_ui::eye::Eye;
use wusel_match::Match;
use wusel_ui::draw::{List, Pic, State, WHITE};
use wusel_ui::geom::Rect;
use wusel_ui::node::id;
use wusel_ui::render::Renderer;
use wusel_ui::text::Fonts;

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
            let parts = Parts::of_match(gpu, format, &land, PLAYER, ground, None, None)?;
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
    format: TextureFormat,
    /// How long it took to draw it the last time.
    cost: Duration,
    kept: Option<Kept>,
    paint: Option<Renderer>,
}

/// A frame has no more time than this for the land.
const SLOW: Duration = Duration::from_millis(10);
/// So often it is drawn for the same eyes: finer pictures come a little later.
const LOOKS: u32 = 4;
const LAND: Pic = id("choosing-ground");

/// The picture that stays.
struct Kept {
    view: TextureView,
    size: (u32, u32),
    eyes: Vec<Eye>,
    /// When it was drawn, and how often for these eyes.
    at: Instant,
    looks: u32,
}

impl Kept {
    /// Is it time for a new one?
    fn is_old(&self, eyes: &[Eye], cost: Duration, loading: bool) -> bool {
        let since = self.at.elapsed();
        if self.eyes == eyes {
            return (self.looks < LOOKS || loading) && since > cost * 4;
        }
        // (over the edge of land that goes on there, everything is somewhere else)
        let jumped = |(now, then): (&Eye, &Eye)| {
            let (x, y) = now.to_screen(then.middle);
            !(0.0..now.size.0 as f32).contains(&x) || !(0.0..now.size.1 as f32).contains(&y)
        };
        since > cost * 2 || eyes.iter().zip(&self.eyes).any(jumped)
    }
}

/// Where a picture of `size` belongs that shows what `then` has seen in the view `area`, now that
/// `now` looks there; and the part of the view it covers.
fn moved(now: &Eye, then: &Eye, area: Rect, size: (u32, u32)) -> (Rect, Rect) {
    let by = now.zoom / then.zoom;
    let (mut x, mut y) = now.to_screen(then.to_land((0.0, 0.0)));
    if by == 1.0 {
        (x, y) = (x.round(), y.round());
    }
    let seen = Rect::new(area.x + x, area.y + y, area.w * by, area.h * by);
    (Rect::new(seen.x - area.x * by, seen.y - area.y * by, size.0 as f32 * by, size.1 as f32 * by), area.cut(&seen))
}

impl Stage {
    pub fn new(made: Made, format: TextureFormat) -> Result<Stage> {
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
        Ok(Stage { what, ground, format, cost: Duration::ZERO, kept: None, paint: None })
    }

    pub fn land(&self) -> &Match {
        running(&self.what)
    }

    /// One picture for every one of `eyes`, side by side as [`views`] has them.
    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32), eyes: &[Eye], dt: f32, fonts: &Fonts) {
        if self.cost < SLOW {
            self.kept = None;
            self.cost = self.draw(gpu, target, size, eyes, dt);
            return;
        }
        let loading = matches!(&self.what, What::Four(s) if s.loading());
        let kept = self.kept.take().filter(|k| k.size == size && k.eyes.len() == eyes.len());
        let kept = match kept {
            Some(k) if !k.is_old(eyes, self.cost, loading) => k,
            old => {
                let looks = old.as_ref().filter(|k| k.eyes == eyes).map_or(0, |k| k.looks);
                let view = old.map_or_else(|| self.sheet(gpu, size), |k| k.view);
                self.cost = self.draw(gpu, &view, size, eyes, dt);
                Kept { view, size, eyes: eyes.to_vec(), at: Instant::now(), looks: looks + 1 }
            }
        };
        self.show(gpu, target, &kept, eyes, fonts);
        self.kept = Some(kept);
    }

    /// An empty picture that is drawn on, and shown later.
    fn sheet(&mut self, gpu: &Gpu, (width, height): (u32, u32)) -> TextureView {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept land"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let paint = self.paint.get_or_insert_with(|| Renderer::new(&gpu.device, self.format));
        paint.set_view(&gpu.device, LAND, &view, width, height);
        view
    }

    fn show(&mut self, gpu: &Gpu, target: &TextureView, kept: &Kept, eyes: &[Eye], fonts: &Fonts) {
        let Some(paint) = &mut self.paint else { return };
        let mut list = List::default();
        for ((now, then), a) in eyes.iter().zip(&kept.eyes).zip(views(eyes.len(), kept.size)) {
            let area = Rect::new(a.x as f32, a.y as f32, a.w as f32, a.h as f32);
            let (at, part) = moved(now, then, area, kept.size);
            if part.w > 0.0 && part.h > 0.0 {
                list.push(State { clip: Some(part), ..State::default() });
                list.picture(LAND, at, 0.0, WHITE);
                list.pop();
            }
        }
        paint.prepare(&gpu.device, &gpu.queue, kept.size, &list, fonts);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        paint.draw(&mut enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kept land"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        }));
        gpu.queue.submit([enc.finish()]);
    }

    /// Returns how long it took.
    fn draw(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32), eyes: &[Eye], dt: f32) -> Duration {
        let begun = Instant::now();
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
        begun.elapsed()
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
        self.draw(gpu, &all.create_view(&Default::default()), size, &eyes, 0.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_picture_moves_along() {
        let area = Rect::new(960.0, 0.0, 960.0, 540.0);
        let then = Eye { middle: (1000.0, 500.0), zoom: 0.5, size: (960, 540) };
        // the same eye: the whole picture lies where it was drawn
        assert_eq!(moved(&then, &then, area, (1920, 1080)), (Rect::new(0.0, 0.0, 1920.0, 1080.0), area));
        // to the right: the land goes to the left, and beside it nothing is known yet
        let right = Eye { middle: (1200.0, 500.0), ..then };
        let (at, part) = moved(&right, &then, area, (1920, 1080));
        assert_eq!((at.x, at.y, part), (-100.0, 0.0, Rect::new(960.0, 0.0, 860.0, 540.0)));
        // nearer: what was in the middle stays there
        let near = Eye { zoom: 1.0, ..then };
        let (at, part) = moved(&near, &then, area, (1920, 1080));
        let middle = (at.x + (960.0 + 480.0) * 2.0, at.y + 270.0 * 2.0);
        assert_eq!((middle, part), ((1440.0, 270.0), area));
    }
}
