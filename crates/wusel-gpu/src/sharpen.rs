//! The land of a match a bit sharper before the interface comes upon it: an option of Settlers IV.
//! Costs nothing while it is off.

use crate::gpu::Gpu;
use crate::upscale::Upscale;

#[derive(Default)]
pub struct Sharpen {
    /// How much, in percent.
    percent: f32,
    /// With what. It stays while the land is too far away to be made sharper: to build it again takes long enough to
    /// be seen as a jerk.
    pass: Option<Upscale>,
}

impl Sharpen {
    /// Where the land of a picture is drawn: into `frame` itself, or into a picture of the same
    /// size that `put` makes sharper. `percent`: how much, in this picture; `None`: never.
    pub fn land(&mut self, gpu: &Gpu, frame: &wgpu::TextureView, percent: Option<f32>) -> wgpu::TextureView {
        self.percent = percent.unwrap_or(0.0).max(0.0);
        if percent.is_none() {
            self.pass = None;
            return frame.clone();
        }
        let whole = frame.texture();
        let pass = self.pass.get_or_insert_with(|| Upscale::sharper(gpu, whole.format()));
        let land = pass.target(gpu, (whole.width(), whole.height()));
        if self.percent > 0.0 { land } else { frame.clone() }
    }

    /// The picture just begun is one for `put`.
    pub fn is_on(&self) -> bool {
        self.pass.is_some() && self.percent > 0.0
    }

    /// These parts (x, y, width, height) of the land, sharper, into `frame`. `dot`: how large one
    /// dot of the pictures is on the screen, in pixels. Neighbours of an enlarged picture are that
    /// far apart; pixels next to each other would be nearly the same.
    pub fn put(
        &self,
        gpu: &Gpu,
        frame: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        parts: impl IntoIterator<Item = [u32; 4]>,
        dot: f32,
    ) {
        let Some(sharper) = self.pass.as_ref().filter(|_| self.is_on()) else { return };
        sharper.reach(gpu, dot.max(1.0), self.percent / 100.0);
        let (w, h) = (frame.texture().width(), frame.texture().height());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sharpen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            for [x, y, pw, ph] in parts {
                // (a window can be partly outside while the screen changes its size)
                let (right, bottom) = ((x + pw).min(w), (y + ph).min(h));
                if x < right && y < bottom {
                    pass.set_scissor_rect(x, y, right - x, bottom - y);
                    sharper.draw(&mut pass);
                }
            }
        }
        gpu.queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A soft edge between grey and white, each shade `dot` pixels wide, as bytes of an sRGB
    /// picture: the first pixel of each shade.
    fn drawn(percent: i32, dot: u32) -> Option<Vec<u8>> {
        let gpu = Gpu::new(None, Gpu::instance(None)).ok()?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join(format!("sharpen-{percent}-{dot}.png"));
        let shades = [60u8, 60, 60, 60, 100, 180, 220, 220, 220, 220];
        crate::shot::render_to_png(&gpu, format, (10 * dot, 4), &path, |frame, w, h| {
            let mut sharpen = Sharpen::default();
            let land = sharpen.land(&gpu, frame, Some(percent as f32));
            let pass = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, load, draw: &dyn Fn(&mut wgpu::RenderPass)| {
                draw(&mut enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                }));
            };
            // columns of one colour each
            for (x, &shade) in shades.iter().enumerate() {
                let light = ((f64::from(shade) / 255.0 + 0.055) / 1.055).powf(2.4);
                let mut paint = Upscale::new(&gpu, format);
                let one = paint.target(&gpu, (1, 1));
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                pass(&mut enc, &one, wgpu::LoadOp::Clear(wgpu::Color { r: light, g: light, b: light, a: 1.0 }), &|_| {});
                pass(&mut enc, &land, wgpu::LoadOp::Load, &|pass| {
                    pass.set_viewport(x as f32 * dot as f32, 0.0, dot as f32, h as f32, 0.0, 1.0);
                    paint.draw(pass);
                });
                gpu.queue.submit([enc.finish()]);
            }
            sharpen.put(&gpu, frame, wgpu::LoadOp::Clear(wgpu::Color::BLACK), [[0, 0, w, h]], dot as f32);
        })
        .unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).ok()?)).read_info().ok()?;
        let mut all = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut all).ok()?;
        Some(all[..40 * dot as usize].chunks(4 * dot as usize).map(|p| p[0]).collect())
    }

    #[test]
    fn edges_get_steeper_without_a_rim() {
        let (Some(light), Some(strong)) = (drawn(40, 1), drawn(150, 1)) else {
            eprintln!("no graphics adapter: skipped");
            return;
        };
        // even places stay as they are, the step in the middle grows, and nothing leaves its range by much
        for row in [&light, &strong] {
            assert!(row[0].abs_diff(60) <= 1 && row[9].abs_diff(220) <= 1, "{row:?}");
            assert!(row.iter().all(|&v| (30..=250).contains(&v)), "{row:?}");
        }
        let step = |row: &[u8]| i32::from(row[5]) - i32::from(row[4]);
        assert!(step(&light) > 84 && step(&strong) > step(&light), "{light:?} {strong:?}");
        // enlarged, each dot changes as much
        for (percent, row) in [(40, &light), (150, &strong)] {
            let large = drawn(percent, 5).unwrap();
            assert!(large.iter().zip(row).all(|(a, b)| a.abs_diff(*b) <= 1), "{large:?} {row:?}");
        }
    }
}
