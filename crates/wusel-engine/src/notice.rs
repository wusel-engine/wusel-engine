//! A plain text screen that needs no game data: shown when the data is
//! missing (Android: the player still has to copy the install over). The
//! letters are as large as the window allows, whatever its resolution.

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use crate::text::{Align, TextRenderer};
use crate::upscale::Upscale;

/// The height of a line at the text's own size, and of an empty one.
const LINE: f32 = 26.0;
const GAP: f32 = 12.0;

/// The title is the first line.
fn template(line: usize) -> u8 {
    if line == 0 { 0 } else { 4 }
}

/// Break `lines` into rows of at most `room` (each with its template). Text without spaces
/// (Chinese, long folders) breaks between two letters.
fn wrap(lines: &[String], room: f32, mut width: impl FnMut(&str, u8) -> f32) -> Vec<(String, u8)> {
    let mut rows = Vec::new();
    for (n, l) in lines.iter().enumerate() {
        let (t, mut row) = (template(n), String::new());
        for word in l.split_inclusive(' ') {
            if width(&format!("{row}{}", word.trim_end()), t) > room && !row.is_empty() {
                rows.push((std::mem::take(&mut row).trim_end().to_string(), t));
            }
            if width(word.trim_end(), t) <= room {
                row += word;
                continue;
            }
            for c in word.chars() {
                if width(&format!("{row}{c}"), t) > room && !row.is_empty() {
                    rows.push((std::mem::take(&mut row), t));
                }
                row.push(c);
            }
        }
        rows.push((row.trim_end().to_string(), t));
    }
    rows
}

fn height(rows: &[(String, u8)]) -> f32 {
    rows.iter().map(|(r, _)| if r.is_empty() { GAP } else { LINE }).sum()
}

/// The largest scale at which everything fits into `w` × `h` (at least 1, at most a line in twelve
/// of the window's height), and the rows at that scale.
fn fit(lines: &[String], w: f32, h: f32, mut width: impl FnMut(&str, u8) -> f32) -> (f32, Vec<(String, u8)>) {
    let mut k = (h / 12.0 / LINE).max(1.0);
    loop {
        let rows = wrap(lines, w * 0.92 / k, &mut width);
        if k <= 1.0 || height(&rows) * k <= h * 0.94 {
            return (k, rows);
        }
        k = (k - 0.05).max(1.0);
    }
}

pub struct Notice {
    atlas: Atlas,
    pipe: SpritePipeline,
    batch: Batch,
    text: TextRenderer,
    pub lines: Vec<String>,
    pub ground: [f64; 4],
    /// What is seen behind the text instead of the ground, and what colour lies over that.
    pub behind: Option<(Upscale, [u8; 4])>,
    white: Option<SpriteRef>,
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
            ground: [0.05, 0.04, 0.03, 1.0],
            behind: None,
            white: None,
        })
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        let (dev, q) = (&gpu.device, &gpu.queue);
        self.batch.clear();
        if let Some((picture, over)) = &self.behind {
            picture.present(gpu, target);
            let atlas = &mut self.atlas;
            let white = self.white.get_or_insert_with(|| {
                let s = atlas.add(dev, q, 3, 3, &[255; 36], [0.0, 0.0]);
                let (u, v) = ((s.uv[0] + s.uv[2]) / 2.0, (s.uv[1] + s.uv[3]) / 2.0);
                SpriteRef { uv: [u, v, u, v], ..s }
            });
            self.batch.push_rect(white, [0.0, 0.0, w as f32, h as f32], *over);
        }
        let (k, rows) = fit(&self.lines, w as f32, h as f32, |s, t| self.text.line_width(s, t));
        let mut y = ((h as f32 - height(&rows) * k) / 2.0).max(8.0);
        for (row, t) in &rows {
            let lh = if row.is_empty() { GAP } else { LINE } * k;
            let rect = [0.0, y, w as f32, lh];
            self.text.draw_scaled(dev, q, &mut self.atlas, &mut self.batch, row, *t, rect, Align::Center, true, k);
            y += lh;
        }
        let view = Camera {
            center: [w as f32 / 2.0, h as f32 / 2.0],
            zoom: 1.0,
        }
        .matrix(w, h);
        self.pipe.prepare(dev, q, &self.batch, view);
        let [r, g, b, a] = self.ground;
        let load = if self.behind.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }) };
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("notice"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter eight pixels wide.
    fn even(s: &str, _: u8) -> f32 {
        s.chars().count() as f32 * 8.0
    }

    #[test]
    fn fills_a_phone_and_fits_a_small_window() {
        let words = "Copy the folder of the game to one of these places and come back here. ".repeat(4);
        let lines: Vec<String> = ["Not found", "", words.trim(), "", "/storage/emulated/0/WuselEngine", "Tap"].map(String::from).into();
        for (w, h) in [(2400.0, 1080.0), (1080.0, 2400.0), (3200.0, 1440.0), (1024.0, 768.0), (640.0, 480.0)] {
            let (k, rows) = fit(&lines, w, h, even);
            assert!(height(&rows) * k <= h, "{w}x{h}: too high at {k}");
            assert!(rows.iter().all(|(r, t)| even(r, *t) * k <= w), "{w}x{h}: too wide at {k}");
            // a phone's window is about 65 mm high or wide: a row of at least 4 mm
            assert!(w.min(h) < 1000.0 || LINE * k >= w.min(h) / 17.0, "{w}x{h}: only {k}");
            let all: String = rows.iter().map(|(r, _)| r.replace(' ', "")).collect();
            assert_eq!(all, lines.concat().replace(' ', ""), "{w}x{h}: words are missing");
        }
    }

    #[test]
    fn breaks_what_has_no_spaces() {
        let rows = wrap(&["Title".into(), "x".repeat(25)], 80.0, even);
        assert_eq!(rows.iter().map(|r| r.0.len()).collect::<Vec<_>>(), [5, 10, 10, 5]);
    }
}
