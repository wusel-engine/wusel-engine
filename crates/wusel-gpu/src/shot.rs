//! Offscreen rendering: to a PNG (screenshots, tests, notifications), or to look at pieces of it.

use crate::gpu::Gpu;
use anyhow::Result;
use std::path::Path;

/// A picture as large as a window that nobody sees. What is drawn on it can be read.
pub struct Sheet {
    texture: wgpu::Texture,
}

impl Sheet {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, (width, height): (u32, u32)) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shot"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self { texture }
    }

    /// To draw on.
    pub fn view(&self) -> wgpu::TextureView {
        self.texture.create_view(&Default::default())
    }

    /// Red, green, blue and alpha of every pixel, line by line.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>> {
        let (w, h) = (self.texture.width(), self.texture.height());
        let row = (w * 4).div_ceil(256) * 256;
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shot readback"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map readback buffer"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        let data = buf.slice(..).get_mapped_range()?;
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let s = (y * row) as usize;
            pixels.extend_from_slice(&data[s..s + (w * 4) as usize]);
        }
        in_order(self.texture.format(), &mut pixels);
        Ok(pixels)
    }
}

pub fn render_to_png(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    (w, h): (u32, u32),
    path: &Path,
    draw: impl FnOnce(&wgpu::TextureView, u32, u32),
) -> Result<()> {
    let pixels = pixels(gpu, format, (w, h), draw)?;
    let file = std::io::BufWriter::new(create(path)?);
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&pixels)?;
    log::info!("wrote {}", path.display());
    Ok(())
}

/// What `draw` draws, line by line from the top: red, green, blue and alpha of each pixel.
pub fn pixels(gpu: &Gpu, format: wgpu::TextureFormat, (w, h): (u32, u32), draw: impl FnOnce(&wgpu::TextureView, u32, u32)) -> Result<Vec<u8>> {
    let sheet = Sheet::new(gpu, format, (w, h));
    draw(&sheet.view(), w, h);
    sheet.read(gpu)
}

/// (Many windows have blue first.)
fn in_order(format: wgpu::TextureFormat, pixels: &mut [u8]) {
    if matches!(format.remove_srgb_suffix(), wgpu::TextureFormat::Bgra8Unorm) {
        pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    }
}

/// A new file, with the folder it goes into if that is not there yet.
fn create(path: &Path) -> std::io::Result<std::fs::File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::File::create(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn red_stays_red() {
        use wgpu::TextureFormat::{Bgra8UnormSrgb, Rgba8UnormSrgb};
        for (format, expected) in [(Rgba8UnormSrgb, [1, 2, 3, 4, 5, 6, 7, 8]), (Bgra8UnormSrgb, [3, 2, 1, 4, 7, 6, 5, 8])] {
            let mut p = [1, 2, 3, 4, 5, 6, 7, 8];
            super::in_order(format, &mut p);
            assert_eq!(p, expected);
        }
    }

    #[test]
    fn the_first_picture_makes_its_folder() {
        let dir = std::env::temp_dir().join(format!("wusel-shot-{}", std::process::id()));
        let path = dir.join("screenshots").join("first.png");
        assert!(super::create(&path).is_ok() && path.is_file());
        assert!(super::create(&path).is_ok(), "the second one finds it");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
