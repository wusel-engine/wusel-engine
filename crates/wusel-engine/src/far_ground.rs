// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of Settlers IV from far away.
//!
//! Near, each cell of the map is two triangles with a piece of a picture. When a whole large map is
//! in view that is thirty million triangles of a dot or less, and two gigabytes on the card. From
//! there a cell is one dot of a picture instead: the mean of what is painted on it, with its light
//! and fog. The picture lies over a coarse net, which has the heights from it.

use crate::landscape::{CHUNK, Ground, Means};
use crate::gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use wusel_formats::map::Landscape;
use wusel_threads::pool;

/// Pixels of the screen for one of the land: only below this. A cell is no more than about two dots
/// wide and one dot high then.
pub(crate) const BELOW: f32 = 0.1;
/// Cells between two points of the net (in the shader as well, and how many points a row has).
const STEP: u32 = 4;
const POINTS: u32 = CHUNK / STEP + 1;
/// Smaller sizes of the picture, at most: the view never goes farther away than these are good for.
const LEVELS: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: [[f32; 4]; 4],
    last: [u32; 2],
    pad: [u32; 2],
}

pub(crate) struct FarGround {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    indices: wgpu::Buffer,
    /// The corners of the squares in view.
    corners: wgpu::Buffer,
    size: [u32; 2],
    /// Which version of the ground's pictures each square was painted with.
    painted: Vec<Option<u32>>,
}

impl FarGround {
    /// `None`: the map is too large for a picture on this card.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, land: &Landscape) -> Option<Self> {
        let size = [land.w, land.h];
        if size.iter().any(|s| *s < 2 || *s > device.limits().max_texture_dimension_2d) {
            return None;
        }
        let shader = device.create_shader_module(wgpu::include_wgsl!("far_ground.wgsl"));
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let globals = buffer("far ground globals", std::mem::size_of::<Globals>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let squares = land.w.div_ceil(CHUNK) * land.h.div_ceil(CHUNK);
        let corners = buffer("far ground squares", u64::from(squares) * 8, wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST);
        let net = net();
        let indices = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor { label: Some("far ground net"), contents: bytemuck::cast_slice(&net), usage: wgpu::BufferUsages::INDEX },
        );
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("far ground"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(
                    1,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("far ground"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("far ground"),
            layout: Some(&all),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Uint32x2],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("far ground"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: levels(size),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("far ground"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // (a cell is half as high as it is wide)
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("far ground"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        Some(Self { pipeline, globals, texture, bind, indices, corners, size, painted: vec![None; squares as usize] })
    }

    pub fn fits(&self, land: &Landscape) -> bool {
        self.size == [land.w, land.h]
    }

    /// Paints those of the squares (`which`: their numbers) again that have changed (`dirty`), or
    /// were painted with other pictures than `means`, which are of this `version`. Beside them: whether grounds go over
    /// into each other.
    pub fn paint(&mut self, gpu: &Gpu, land: &Landscape, which: Vec<usize>, dirty: &mut [bool], means: (&Means, bool), version: u32) {
        let mut todo = Vec::new();
        for n in which {
            if std::mem::take(&mut dirty[n]) || self.painted[n] != Some(version) {
                self.painted[n] = Some(version);
                todo.push(n as u32);
            }
        }
        let count = levels(self.size);
        let corner = |n: u32| [n % self.size[0].div_ceil(CHUNK) * CHUNK, n / self.size[0].div_ceil(CHUNK) * CHUNK];
        // (some at a time, so that they need not all be in memory)
        for some in todo.chunks(256) {
            let painted = pool::map(some.len(), |i| square(land, corner(some[i]), count, means));
            for (n, levels) in some.iter().zip(painted) {
                let at = corner(*n);
                for (mip_level, (dots, [width, height])) in (0..).zip(levels) {
                    let [x, y] = at.map(|v| v >> mip_level);
                    gpu.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &self.texture, mip_level, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
                        bytemuck::cast_slice(&dots),
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
                        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    );
                }
            }
        }
    }

    /// The squares in view, from the back to the front.
    pub fn draw(&self, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, which: impl Iterator<Item = usize>, view: [[f32; 4]; 4]) {
        let row = self.size[0].div_ceil(CHUNK);
        let corners: Vec<[u32; 2]> = which.map(|n| [n as u32 % row * CHUNK, n as u32 / row * CHUNK]).collect();
        if corners.is_empty() {
            return;
        }
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&Globals { view, last: self.size.map(|s| s - 1), pad: [0; 2] }));
        queue.write_buffer(&self.corners, 0, bytemuck::cast_slice(&corners));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..(self.indices.size() / 2) as u32, 0, 0..corners.len() as u32);
    }
}

/// Sizes of the picture: as many as leave whole dots.
fn levels(size: [u32; 2]) -> u32 {
    ((size[0] | size[1]).trailing_zeros() + 1).min(LEVELS)
}

/// The triangles between the points of one square, row by row.
fn net() -> Vec<u16> {
    let point = |x: u32, y: u32| (y * POINTS + x) as u16;
    let two = |x: u32, y: u32| {
        [point(x + 1, y + 1), point(x, y + 1), point(x, y), point(x + 1, y), point(x + 1, y + 1), point(x, y)]
    };
    (0..POINTS - 1).flat_map(|y| (0..POINTS - 1).flat_map(move |x| two(x, y))).collect()
}

/// Dots, and how many are beside and below each other.
type Level = (Vec<[u8; 4]>, [u32; 2]);

/// Paints one square of the map, in all sizes.
fn square(land: &Landscape, [x0, y0]: [u32; 2], count: u32, (means, soft): (&Means, bool)) -> Vec<Level> {
    let (w, h) = (CHUNK.min(land.w - x0), CHUNK.min(land.h - y0));
    let mut ground = Ground::new(land, means, soft);
    let mut dots = Vec::with_capacity((w * h) as usize);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let [r, g, b] = ground.cell(x, y);
            dots.push([r, g, b, land.tile(x, y).height]);
        }
    }
    let mut all: Vec<Level> = vec![(dots, [w, h])];
    while let Some((dots, [w, h])) = all.last().filter(|_| all.len() < count as usize) {
        let (w, h) = (*w, *h);
        let mean = |x: u32, y: u32| {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| dots[((2 * y + dy) * w + 2 * x + dx) as usize]);
            let high = four.iter().map(|d| u32::from(d[3])).sum::<u32>() / 4;
            let light = |c: usize| crate::landscape::shown(four.iter().map(|d| crate::landscape::light(d[c])).sum::<f32>() / 4.0);
            [light(0), light(1), light(2), high as u8]
        };
        let half = (0..h / 2).flat_map(|y| (0..w / 2).map(move |x| (x, y))).map(|(x, y)| mean(x, y)).collect();
        all.push((half, [w / 2, h / 2]));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_net() {
        assert_eq!([[4096, 4096], [1024, 768], [258, 64], [65, 64]].map(levels), [4, 4, 2, 1]);
        let net = net();
        assert_eq!((net.len(), net.iter().max()), (16 * 16 * 6, Some(&288)));
        assert_eq!(net[..6], [18, 17, 0, 1, 18, 0]);
    }
}
