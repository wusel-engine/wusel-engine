// SPDX-License-Identifier: GPL-3.0-or-later

//! A picture of how trodden all the land is, and how much of that is paved, much finer than its net, and smaller ones of it for what
//! is far away. Roads come and go: only what lies around them is worked out again.

use wusel_gpu::gpu::Gpu;
use wusel_land::{Area, Land, Shape};

/// A picture is worked out again in squares of so many dots, or 2 to the power of `OWN`: so the first
/// smaller ones need nothing from beside it.
const SQUARE: i32 = 1 << OWN;
const OWN: usize = 3;

pub(crate) struct Roads {
    /// Its dots as if they were nodes, and how many there are for a field
    shape: Shape,
    pub per: i32,
    picture: wgpu::Texture,
    /// The smaller ones from an eighth on: what is made of them needs all of their dots
    small: Vec<Dots>,
}

#[derive(Default)]
struct Dots {
    wide: i32,
    /// How trodden, and how much paved
    all: Vec<[u8; 2]>,
}

impl Dots {
    fn high(&self) -> i32 {
        self.all.len() as i32 / self.wide.max(1)
    }

    /// One dot from four of these.
    fn four(&self, (column, row): (i32, i32)) -> [u8; 2] {
        let at = (row * 2 * self.wide + column * 2) as usize;
        let wide = self.wide as usize;
        [0, 1].map(|k| {
            let sum: u32 = [at, at + 1, at + wide, at + wide + 1].iter().map(|i| u32::from(self.all[*i][k])).sum();
            (sum / 4) as u8
        })
    }

    /// The same at half the size.
    fn half(&self) -> Dots {
        let (wide, high) = (self.wide / 2, self.high() / 2);
        let all = Area { from: [0; 2], to: [wide - 1, high - 1] };
        Dots { wide, all: all.all().map(|at| self.four(at)).collect() }
    }
}

/// Dots for a field: as many as show the edge of a road, if they are `large` times as large as usual.
fn dots(shape: &Shape, large: f32) -> i32 {
    let wanted = (shape.field / (0.2 * large)).ceil() as i32;
    wanted.min(8192 / shape.columns.max(shape.rows)).clamp(1, 24)
}

impl Roads {
    /// `large`: see [`crate::Care::dots`].
    pub fn new(gpu: &Gpu, land: &Land, large: f32) -> Roads {
        let per = dots(&land.shape, large);
        let shape = land.shape.finer(per);
        let size = [shape.columns, shape.rows];
        let sizes = size[0].min(size[1]).ilog2() + 1;
        let picture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d roads"),
            size: wgpu::Extent3d { width: size[0] as u32, height: size[1] as u32, depth_or_array_layers: 1 },
            mip_level_count: sizes,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let small = (OWN as u32..sizes).map(|i| {
            let [wide, high] = size.map(|n| n >> i);
            Dots { wide, all: vec![[0; 2]; (wide * high) as usize] }
        });
        let mut new = Roads { per, picture, small: small.collect(), shape };
        new.put(gpu, Area { from: [0; 2], to: size.map(|n| n - 1) }, land.roads(per));
        new
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.picture.create_view(&Default::default())
    }

    /// The land is trodden elsewhere between these nodes. Tells how many dots that were.
    pub fn renew(&mut self, gpu: &Gpu, land: &Land, area: Area) -> usize {
        let mut count = 0;
        for piece in self.shape.pieces(area.finer(self.per)) {
            let last = [self.shape.columns - 1, self.shape.rows - 1];
            let to = std::array::from_fn(|i| (piece.to[i] | (SQUARE - 1)).min(last[i]));
            let piece = Area { from: piece.from.map(|n| n & -SQUARE), to };
            let dots = land.roads_on(self.per, piece);
            count += dots.len();
            self.put(gpu, piece, dots);
        }
        count
    }

    /// `area` begins with a square, and ends with one or with the picture.
    fn put(&mut self, gpu: &Gpu, area: Area, dots: Vec<[u8; 2]>) {
        let mut dots = Dots { wide: area.size()[0], all: dots };
        let mut from = area.from;
        for size in 0..OWN {
            write(gpu, (&self.picture, size as u32, 0), from, (dots.wide, dots.high()), 2, bytemuck::cast_slice(&dots.all));
            dots = dots.half();
            from = from.map(|n| n / 2);
        }
        let mut area = Area { from, to: [from[0] + dots.wide - 1, from[1] + dots.high() - 1] };
        let mut size = OWN as u32;
        let mut rest = &mut self.small[..];
        while let Some((this, smaller)) = rest.split_first_mut().filter(|_| !area.size().contains(&0)) {
            for ((c, r), dot) in area.all().zip(&dots.all) {
                this.all[(r * this.wide + c) as usize] = *dot;
            }
            write(gpu, (&self.picture, size, 0), area.from, (dots.wide, dots.high()), 2, bytemuck::cast_slice(&dots.all));
            let Some(next) = smaller.first() else { break };
            let last = [next.wide - 1, next.high() - 1];
            area = Area { from: area.from.map(|n| n / 2), to: std::array::from_fn(|i| (area.to[i] / 2).min(last[i])) };
            dots = Dots { wide: area.size()[0], all: area.all().map(|at| this.four(at)).collect() };
            size += 1;
            rest = smaller;
        }
    }
}

/// Puts a part into a picture, its layer or smaller version; `each`: bytes of a dot.
pub(crate) fn write(
    gpu: &Gpu,
    (texture, size, layer): (&wgpu::Texture, u32, u32),
    [x, y]: [i32; 2],
    (wide, high): (i32, i32),
    each: u32,
    bytes: &[u8],
) {
    if wide <= 0 || high <= 0 {
        return;
    }
    let to = wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: size,
        origin: wgpu::Origin3d { x: x as u32, y: y as u32, z: layer },
        aspect: wgpu::TextureAspect::All,
    };
    let laid = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide as u32 * each), rows_per_image: None };
    let part = wgpu::Extent3d { width: wide as u32, height: high as u32, depth_or_array_layers: 1 };
    gpu.queue.write_texture(to, bytes, laid, part);
}
