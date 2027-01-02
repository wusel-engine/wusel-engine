// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws the ground: two triangles for every point, textured by the look,
//! shaded by the slope and the fog.
//!
//! The land is cut into chunks whose triangles are made when they first come
//! into view. Every point has a fixed place in its chunk, so a change of the
//! landscape (settlers tread paths all the time) replaces a few bytes. Heights
//! and fog are in a texture and never touch the triangles.

use crate::{
    enlarged::{Enlarged, Place},
    grid,
    land::{Changes, Tracker},
    look::{Ground, GroundTriangle, Look},
    scene::is_water,
};
use anyhow::{Result, ensure};
use bytemuck::{Pod, Zeroable};
use std::time::Instant;
use wusel_formats_s3::contents::Landscape;
use wusel_gpu::Camera;

/// Points along a side of a chunk.
const CHUNK: u32 = 32;
/// Vertices for one point: two triangles.
const PER_POINT: usize = 6;
/// So many changes make it cheaper to replace the whole chunk.
const MANY: usize = 200;
/// Added to the layer of triangles on open water; the shader knows it too.
const WATER: u32 = 0x10000;
/// Textures larger than this are cut; the numbers in a vertex end there.
const MAX_SIDE: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug, PartialEq)]
struct Vertex {
    point: [u16; 2],
    /// In sixteenths of a texture pixel.
    at: [u16; 2],
    layer: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: [[f32; 4]; 4],
    size: [i32; 2],
    texel: [f32; 2],
    /// Land pixels per step of height; the rest fills the buffer.
    step: [f32; 4],
}

struct Points {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
}

pub struct GroundRenderer {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    points_layout: wgpu::BindGroupLayout,
    points: Option<Points>,
    /// Sharp pixels as in the original, and smoothed for a view from far away.
    textures: [wgpu::BindGroup; 2],
    side: [u32; 2],
    /// Per layer: how its own pixels are enlarged in the common size.
    stretch: Vec<[f32; 2]>,
    size: (u32, u32),
    chunks: Vec<Option<wgpu::Buffer>>,
    visible: Vec<usize>,
    smooth: bool,
    /// The picture that is enlarged, and whether it is.
    enlarged: Enlarged,
    near: bool,
    /// Smooth near as well.
    pub soft: bool,
}

impl GroundRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        ground: &Ground,
    ) -> Result<Self> {
        let shader = device.create_shader_module(wgpu::include_wgsl!("ground.wgsl"));
        let points_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground points"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground textures"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[Some(&points_layout), Some(&texture_layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Uint16x2, 1 => Uint16x2, 2 => Uint32
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            // no depth and no culling: rows are drawn from the back to the
            // front, so hills cover what is behind them
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (view, side, stretch) = upload(device, queue, ground)?;
        let bind = |smooth: bool| {
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ground"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: if smooth { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                min_filter: if smooth { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                mipmap_filter: if smooth {
                    wgpu::MipmapFilterMode::Linear
                } else {
                    wgpu::MipmapFilterMode::Nearest
                },
                lod_max_clamp: if smooth { 32.0 } else { 0.0 },
                anisotropy_clamp: if smooth { 4 } else { 1 },
                ..Default::default()
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ground textures"),
                layout: &texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            })
        };
        Ok(Self {
            pipeline,
            globals,
            points_layout,
            points: None,
            textures: [bind(false), bind(true)],
            side,
            stretch,
            size: (0, 0),
            chunks: Vec::new(),
            visible: Vec::new(),
            smooth: false,
            enlarged: Enlarged::new(device, format),
            near: false,
            soft: false,
        })
    }

    /// Takes over the changes of the land and makes ready what is visible in
    /// `area` (left, top, right, bottom in land pixels), at most `until` then.
    /// False: more of it is to be done.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        look: &dyn Look,
        land: &Tracker,
        changes: &Changes,
        area: [f32; 4],
        view: [[f32; 4]; 4],
        zoom: f32,
        until: Option<Instant>,
    ) -> bool {
        self.visible.clear();
        self.near = false;
        if changes.all || changes.rows.is_some() || !changes.landscape.is_empty() || self.size != land.size() || until.is_some() {
            self.enlarged.forget();
        }
        if changes.all || self.size != land.size() {
            self.start(device, land);
            self.write_points(queue, land, 0..land.size().1);
        } else if let Some(rows) = &changes.rows {
            self.write_points(queue, land, rows.clone());
        }
        let (width, height) = self.size;
        if width < 2 || height < 2 {
            return true;
        }
        self.replace(queue, look, land, &changes.landscape);
        let soft = self.soft && zoom > 1.0;
        let most = device.limits().max_texture_dimension_2d;
        let place = Place::around(area, zoom);
        let near = soft && until.is_none() && place.size.0.max(place.size.1) <= most && one_for_one(look);
        let wanted = if near { place.area() } else { area };
        let columns = width.div_ceil(CHUNK);
        let (mut made, mut all) = (0, true);
        for index in 0..self.chunks.len() {
            let (cx, cy) = (index as u32 % columns, index as u32 / columns);
            let rows = cy as usize * CHUNK as usize..(cy as usize + 1) * CHUNK as usize + 1;
            if !touches(wanted, chunk_area(cx, cy, land.top_of(rows))) {
                continue;
            }
            if self.chunks[index].is_none() {
                if made > 0 && until.is_some_and(|until| Instant::now() >= until) {
                    all = false;
                    continue;
                }
                made += 1;
                let vertices = self.vertices(look, land, cx, cy);
                let bytes: &[u8] = bytemuck::cast_slice(&vertices);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ground chunk"),
                    size: bytes.len() as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buffer, 0, bytes);
                self.chunks[index] = Some(buffer);
            }
            self.visible.push(index);
        }
        self.smooth = zoom < 1.0 || soft && !near;
        let sheet = if near { self.enlarged.show(device, queue, place, area, zoom) } else { None };
        let globals = Globals {
            view: if near { own_size(&place) } else { view },
            size: [width as i32, height as i32],
            texel: self.side.map(|s| 1.0 / s as f32),
            step: [land.step(); 4],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        if let Some(sheet) = sheet {
            let mut enc = device.create_command_encoder(&Default::default());
            self.triangles(&mut enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ground at its own size"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &sheet,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            }));
            queue.submit([enc.finish()]);
        }
        self.near = near;
        all
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.near {
            self.enlarged.put(pass);
        } else {
            self.triangles(pass);
        }
    }

    fn triangles(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(points) = &self.points else { return };
        if self.visible.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &points.bind, &[]);
        pass.set_bind_group(1, &self.textures[self.smooth as usize], &[]);
        // rows from the back to the front; in a row of chunks from left to
        // right, because their edges lean to the left
        for &index in &self.visible {
            if let Some(buffer) = &self.chunks[index] {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..CHUNK * CHUNK * PER_POINT as u32, 0..1);
            }
        }
    }

    /// The land may have changed in any way since the last picture.
    pub fn forget(&mut self) {
        self.size = (0, 0);
    }

    /// Chunks in the picture and all that exist, for statistics.
    pub fn chunk_count(&self) -> (usize, usize) {
        (self.visible.len(), self.chunks.iter().flatten().count())
    }

    fn start(&mut self, device: &wgpu::Device, land: &Tracker) {
        self.size = land.size();
        let (width, height) = self.size;
        self.chunks.clear();
        self.points = None;
        let most = device.limits().max_texture_dimension_2d;
        if width < 2 || height < 2 || width > most || height > most {
            self.size = if width < 2 || height < 2 { self.size } else { (0, 0) };
            return;
        }
        let count = width.div_ceil(CHUNK) as usize * height.div_ceil(CHUNK) as usize;
        self.chunks.resize_with(count, || None);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground points"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground points"),
            layout: &self.points_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
            ],
        });
        self.points = Some(Points { texture, bind });
    }

    fn write_points(&self, queue: &wgpu::Queue, land: &Tracker, rows: std::ops::Range<u32>) {
        let Some(points) = &self.points else { return };
        let width = self.size.0;
        let data = &land.points()[(rows.start * width) as usize..(rows.end * width) as usize];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &points.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: rows.start, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 2),
                rows_per_image: None,
            },
            wgpu::Extent3d { width, height: rows.end - rows.start, depth_or_array_layers: 1 },
        );
    }

    /// Replaces the triangles around points that changed.
    fn replace(
        &mut self,
        queue: &wgpu::Queue,
        look: &dyn Look,
        land: &Tracker,
        changed: &[(u16, u16)],
    ) {
        // a point is a corner of its own triangles and of those of three others
        let mut places: Vec<(usize, u32)> = Vec::new();
        let columns = self.size.0.div_ceil(CHUNK);
        for &(x, y) in changed {
            for (dx, dy) in [(1, 1), (0, 1), (1, 0), (0, 0)] {
                let (Some(x), Some(y)) = ((x as u32).checked_sub(dx), (y as u32).checked_sub(dy))
                else {
                    continue;
                };
                let chunk = (y / CHUNK * columns + x / CHUNK) as usize;
                if self.chunks[chunk].is_some() {
                    places.push((chunk, y % CHUNK * CHUNK + x % CHUNK));
                }
            }
        }
        places.sort_unstable();
        places.dedup();
        for group in places.chunk_by(|a, b| a.0 == b.0) {
            let chunk = group[0].0;
            if group.len() > MANY {
                self.chunks[chunk] = None; // made again when it is visible
                continue;
            }
            let Some(buffer) = &self.chunks[chunk] else { continue };
            let (cx, cy) = (chunk as u32 % columns, chunk as u32 / columns);
            for &(_, place) in group {
                let (x, y) = (cx * CHUNK + place % CHUNK, cy * CHUNK + place / CHUNK);
                let vertices = self.point_vertices(look, land, x, y);
                let offset = place as usize * PER_POINT * size_of::<Vertex>();
                queue.write_buffer(buffer, offset as u64, bytemuck::cast_slice(&vertices));
            }
        }
    }

    fn vertices(&self, look: &dyn Look, land: &Tracker, cx: u32, cy: u32) -> Vec<Vertex> {
        let mut vertices = Vec::with_capacity((CHUNK * CHUNK) as usize * PER_POINT);
        for y in cy * CHUNK..(cy + 1) * CHUNK {
            for x in cx * CHUNK..(cx + 1) * CHUNK {
                vertices.extend(self.point_vertices(look, land, x, y));
            }
        }
        vertices
    }

    /// The triangles of a point; at the end of the map there are none, then
    /// all corners are the same.
    fn point_vertices(
        &self,
        look: &dyn Look,
        land: &Tracker,
        x: u32,
        y: u32,
    ) -> [Vertex; PER_POINT] {
        let mut vertices = [Vertex::default(); PER_POINT];
        let (width, height) = self.size;
        if x + 1 >= width || y + 1 >= height {
            return vertices;
        }
        let ground = |x: u32, y: u32| -> Landscape { land.landscape()[(y * width + x) as usize] };
        let up = [(x, y), (x, y + 1), (x + 1, y + 1)];
        let down = [(x, y), (x + 1, y + 1), (x + 1, y)];
        for (n, corners) in [up, down].into_iter().enumerate() {
            let what = GroundTriangle {
                x: x as i32,
                y: y as i32,
                up: n == 0,
                corners: corners.map(|(x, y)| ground(x, y)),
            };
            let Some(part) = look.ground_part(&what) else { continue };
            let Some(stretch) = self.stretch.get(part.texture as usize) else { continue };
            let water = what.corners.into_iter().all(is_water);
            let layer = part.texture as u32 | if water { WATER } else { 0 };
            for (i, (x, y)) in corners.into_iter().enumerate() {
                let at = [0, 1].map(|a| (part.at[i][a] * stretch[a] * 16.0).round() as u16);
                vertices[n * 3 + i] = Vertex { point: [x as u16, y as u16], at, layer };
            }
        }
        vertices
    }
}

/// Whether a pixel of the look's textures is as wide as one of the land: with finer ones the ground
/// would lose something at its own size.
fn one_for_one(look: &dyn Look) -> bool {
    let grass = GroundTriangle { x: 0, y: 0, up: true, corners: [Landscape::Grass; 3] };
    look.ground_part(&grass).is_some_and(|p| (p.at[2][0] - p.at[1][0]).abs() <= grid::POINT_WIDTH)
}

/// The view that shows these pixels of the land, each as one.
fn own_size(place: &Place) -> [[f32; 4]; 4] {
    let (width, height) = place.size;
    let center = [place.from[0] as f32 + width as f32 / 2.0, place.from[1] as f32 + height as f32 / 2.0];
    Camera { center, zoom: 1.0 }.matrix(width, height)
}

/// Where a chunk can appear: left, top, right, bottom.
fn chunk_area(cx: u32, cy: u32, lift: f32) -> [f32; 4] {
    let (x0, y0) = ((cx * CHUNK) as f32, (cy * CHUNK) as f32);
    let (x1, y1) = (x0 + CHUNK as f32, y0 + CHUNK as f32);
    let [left, bottom] = grid::to_land(x0, y1, 0.0);
    let [right, top] = grid::to_land(x1, y0, lift);
    [left, top, right, bottom]
}

fn touches(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

type Uploaded = (wgpu::TextureView, [u32; 2], Vec<[f32; 2]>);

/// All textures as layers of one, with smaller versions for the view from far
/// away. All get the size of the largest: smaller ones are repeated if they
/// fit, else stretched.
fn upload(device: &wgpu::Device, queue: &wgpu::Queue, ground: &Ground) -> Result<Uploaded> {
    let count = ground.textures.len() as u32;
    let most = device.limits().max_texture_array_layers;
    ensure!((1..=most).contains(&count), "{count} ground textures, at most {most} are possible");
    for t in &ground.textures {
        let bytes = t.width as usize * t.height as usize * 4;
        ensure!(t.rgba.len() == bytes, "a ground texture has the wrong size");
    }
    let side = |f: fn(&crate::look::GroundTexture) -> u32| {
        ground.textures.iter().map(f).max().unwrap_or(1).clamp(1, MAX_SIDE)
    };
    let (width, height) = (side(|t| t.width), side(|t| t.height));
    let levels = width.max(height).ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ground textures"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: count },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // not sRGB: the shader multiplies the colours as they are on the screen
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut stretch = Vec::with_capacity(count as usize);
    for (layer, t) in ground.textures.iter().enumerate() {
        if t.width == 0 || t.height == 0 {
            stretch.push([1.0; 2]);
            continue;
        }
        let repeats = |own: u32, all: u32| all % own == 0;
        let factor = |own, all| if repeats(own, all) { 1.0 } else { all as f32 / own as f32 };
        let scale = [factor(t.width, width), factor(t.height, height)];
        stretch.push(scale);
        let mut level = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            let from = (y as f32 / scale[1]) as u32 % t.height;
            for x in 0..width {
                let i = (from * t.width + (x as f32 / scale[0]) as u32 % t.width) as usize * 4;
                level.extend_from_slice(&t.rgba[i..i + 4]);
            }
        }
        let (mut w, mut h) = (width, height);
        for mip in 0..levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                &level,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            (level, w, h) = crate::pixels::half(&level, w, h);
        }
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    Ok((view, [width, height], stretch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_cover_their_points() {
        let area = chunk_area(1, 2, 10.0);
        for (x, y, h) in [(32, 64, 0), (63, 64, 10), (64, 96, 0), (32, 96, 5), (40, 80, 7)] {
            let [a, b] = grid::to_land(x as f32, y as f32, h as f32);
            assert!(area[0] <= a && a <= area[2] && area[1] <= b && b <= area[3]);
        }
        assert!(touches(area, area));
        assert!(!touches([0.0, 0.0, 1.0, 1.0], [2.0, 0.0, 3.0, 1.0]));
    }
}
