//! A plain text screen that needs no game data: shown when the data is
//! missing (Android: the player still has to copy the install over).

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::sprite::{Atlas, Batch, SpritePipeline};
use crate::text::{Align, TextRenderer};

pub struct Notice {
    atlas: Atlas,
    pipe: SpritePipeline,
    batch: Batch,
    text: TextRenderer,
    pub lines: Vec<String>,
}

impl Notice {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, lines: Vec<String>) -> anyhow::Result<Self> {
        let atlas = Atlas::new(&gpu.device);
        let pipe = SpritePipeline::new(&gpu.device, format, &atlas);
        Ok(Self {
            atlas,
            pipe,
            batch: Batch::default(),
            text: TextRenderer::new()?,
            lines,
        })
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        let (dev, q) = (&gpu.device, &gpu.queue);
        self.batch.clear();
        let lh = 26.0;
        let top = ((h as f32 - lh * self.lines.len() as f32) / 2.0).max(8.0);
        for (i, l) in self.lines.iter().enumerate() {
            let template = if i == 0 { 0 } else { 4 };
            self.text.draw(
                dev,
                q,
                &mut self.atlas,
                &mut self.batch,
                l,
                template,
                [0.0, top + i as f32 * lh, w as f32, lh],
                Align::Center,
                true,
                false,
            );
        }
        let view = Camera {
            center: [w as f32 / 2.0, h as f32 / 2.0],
            zoom: 1.0,
        }
        .matrix(w, h);
        self.pipe.prepare(dev, q, &self.batch, view);
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("notice"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.04,
                            b: 0.03,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.pipe.draw(&mut pass, &self.atlas, &self.batch);
        }
        q.submit([enc.finish()]);
    }
}
