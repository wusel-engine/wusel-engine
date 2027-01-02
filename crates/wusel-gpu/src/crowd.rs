// SPDX-License-Identifier: GPL-3.0-or-later

//! Very many small pictures that stay where they are: the woods of a large map, seen from afar.
//!
//! A view that shows a whole large map has half a million trees in it. Putting them all together
//! anew for every picture takes a tenth of a second, and nearly nothing about them changes. So they
//! stay on the card, row by row of the map. The card itself knows which picture of an animation it
//! is time for, and only the rows in which something has changed are sent to it again.
//!
//! The pictures are kept small, a quarter as wide and high as they are near, and smaller ones of
//! those: whatever is a few dots high on the screen is the mean of what it shows, and does not
//! flicker when the view moves.

use bytemuck::{Pod, Zeroable};
use std::ops::Range;

/// So many pixels of the land are one of the sheet (in the shader as well).
const SMALLER: u32 = 4;
/// Sizes of each picture on the sheet: each is half as large as the one before.
const LEVELS: u32 = 3;
/// What a picture's place on the sheet is a multiple of, so that no smaller size of it has a dot
/// in common with its neighbour.
const STEP: u32 = 1 << (LEVELS - 1);
const WIDE: u32 = 2048;
/// The sheet begins with so many rows and may have so many.
const ROWS: [u32; 2] = [1024, 4096];
/// Texels and rows of the table: two texels a picture.
const TABLE: [u32; 2] = [2048, 64];
/// So many pictures at most (they are counted with 16 bits), and in one animation.
const PICTURES: usize = (TABLE[0] * TABLE[1] / 2) as usize;
const FRAMES: usize = 0x1fff;
/// How they follow each other, beside their number (in the shader as well): once, or forwards and
/// backwards.
const ONCE: u32 = 1 << 31;
const TO_AND_FRO: u32 = 1 << 30;
/// Moves by the clock of the wind.
const IN_WIND: u32 = 1 << 29;
/// Rows of the map that lie together on the card.
const BAND: usize = 16;

/// Dots with light multiplied by their alpha.
type Dots = Vec<[f32; 4]>;

/// A picture as it is kept.
pub struct Small {
    /// Dots across and down, without those that keep it apart from others.
    size: [u32; 2],
    offset: [f32; 2],
    levels: [Vec<u8>; LEVELS as usize],
    mark: bool,
}

fn light() -> &'static [f32; 256] {
    static LIGHT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LIGHT.get_or_init(|| {
        std::array::from_fn(|c| {
            let c = c as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        })
    })
}

fn shown(light: f32) -> u8 {
    let c = if light <= 0.003_130_8 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}

impl Small {
    /// Of a picture with straight alpha, `scale` pixels of the land for one of its own and its
    /// top left corner at `offset` from its place.
    pub fn of((w, h): (u32, u32), rgba: &[u8], scale: f32, offset: [f32; 2]) -> Self {
        let times = ((SMALLER as f32 / scale).round() as u32).max(1);
        let size = [w.div_ceil(times).max(1), h.div_ceil(times).max(1)];
        let [wide, high] = room(size);
        let light = light();
        let mut dots: Dots = vec![[0.0; 4]; (wide * high) as usize];
        let share = 1.0 / (times * times) as f32;
        if w > 0 {
            for (y, row) in (0..h).zip(rgba.chunks_exact(w as usize * 4)) {
                for (x, p) in (0..w).zip(row.chunks_exact(4)).filter(|(_, p)| p[3] > 0) {
                    let a = f32::from(p[3]) / 255.0 * share;
                    let dot = &mut dots[(y / times * wide + x / times) as usize];
                    for (d, c) in dot.iter_mut().zip(&p[..3]) {
                        *d += light[usize::from(*c)] * a;
                    }
                    dot[3] += a;
                }
            }
        }
        let mut wide = wide as usize;
        let levels = std::array::from_fn(|level| {
            if level > 0 {
                let row = |y: usize| (0..wide / 2).map(move |x| (2 * y * wide + 2 * x, wide));
                let mean = |(at, wide): (usize, usize)| {
                    std::array::from_fn(|c| [at, at + 1, at + wide, at + wide + 1].iter().map(|i| dots[*i][c]).sum::<f32>() / 4.0)
                };
                dots = (0..dots.len() / wide / 2).flat_map(row).map(mean).collect();
                wide /= 2;
            }
            dots.iter().flat_map(|d| if d[3] == 0.0 { [0; 4] } else { [shown(d[0]), shown(d[1]), shown(d[2]), (d[3] * 255.0).round() as u8] }).collect()
        });
        Self { size, offset, levels, mark: false }
    }

    /// Something that tells where the land of somebody ends: it is seen from however far away, as
    /// one whole pixel of the screen at least.
    pub fn mark(self) -> Self {
        Self { mark: true, ..self }
    }
}

/// What a picture of this size takes on the sheet: at least one dot of the smallest size around it.
fn room(size: [u32; 2]) -> [u32; 2] {
    size.map(|s| s.next_multiple_of(STEP) + STEP)
}

/// Pictures that follow each other on the sheet: the first one and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Series(u32);

/// Grass and bushes in the wind: which of so many pictures is seen at that time of the wind's clock (14
/// a second). Forwards and backwards like [`One::to_and_fro`], three times as slow; then they stand still
/// for two to eight seconds, each for another time, so that no two keep the same beat.
pub fn sways(wind: u32, ahead: u32, count: usize) -> usize {
    let round = (2 * count as u32).saturating_sub(2).max(1);
    let rest = 28 + ahead % 83;
    let n = (wind.wrapping_add(ahead.wrapping_mul(17)) % (3 * round + rest) / 3).min(round);
    n.min(round - n) as usize
}

/// One of the crowd.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct One {
    at: [f32; 2],
    tint: [u8; 4],
    pictures: u32,
    since: u32,
}

impl One {
    /// Goes round and round, one picture a tick, `ahead` of the others.
    pub fn moving(at: [f32; 2], tint: [u8; 4], series: Series, ahead: u32) -> Self {
        Self { at, tint, pictures: series.0, since: ahead }
    }

    /// The same forwards and then backwards; the first and the last picture come once each time.
    pub fn to_and_fro(at: [f32; 2], tint: [u8; 4], series: Series, ahead: u32) -> Self {
        Self { at, tint, pictures: series.0 | TO_AND_FRO, since: ahead }
    }

    /// The same by the clock of the wind, whatever the speed of the match.
    pub fn in_wind(self) -> Self {
        Self { pictures: self.pictures | IN_WIND, ..self }
    }

    /// Begins at that tick and stays as its last picture is.
    pub fn once(at: [f32; 2], tint: [u8; 4], series: Series, begun: u32) -> Self {
        Self { at, tint, pictures: series.0 | ONCE, since: begun }
    }

    /// Always the same picture of the series, or its last one.
    pub fn still(at: [f32; 2], tint: [u8; 4], series: Series, picture: usize) -> Self {
        let (first, count) = (series.0 & 0xffff, series.0 >> 16);
        Self { at, tint, pictures: 1 << 16 | (first + (picture as u32).min(count.saturating_sub(1))), since: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: [[f32; 4]; 4],
    zoom: f32,
    tick: u32,
    wind: u32,
    pad: u32,
}

/// The sheet with the pictures, and what draws them.
pub struct Crowd {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    globals: wgpu::Buffer,
    table: wgpu::Texture,
    sheet: wgpu::Texture,
    sampler: wgpu::Sampler,
    bind: wgpu::BindGroup,
    /// Pictures there are, and where the next one goes: left, top, and how high its row is.
    count: usize,
    next: [u32; 3],
}

impl Crowd {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("crowd.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crowd globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let picture = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crowd"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX, uniform),
                entry(1, wgpu::ShaderStages::VERTEX, picture(false)),
                entry(2, wgpu::ShaderStages::VERTEX_FRAGMENT, picture(true)),
                entry(3, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("crowd"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("crowd"),
            layout: Some(&all),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<One>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4, 2 => Uint32, 3 => Uint32],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("crowd"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let table = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crowd table"),
            size: wgpu::Extent3d { width: TABLE[0], height: TABLE[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sheet = sheet(device, ROWS[0]);
        let bind = bind(device, &layout, &globals, &table, &sheet, &sampler);
        // (a dot of the smallest size stays free at the edge)
        Self { pipeline, layout, globals, table, sheet, sampler, bind, count: 0, next: [STEP, STEP, 0] }
    }

    /// Takes these pictures in, one animation; `None`: there is no more room.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[Small]) -> Option<Series> {
        let count = pictures.len().min(FRAMES);
        if count == 0 || self.count + count > PICTURES {
            return None;
        }
        let first = self.count;
        let mut table: Vec<[f32; 4]> = Vec::with_capacity(2 * count);
        for p in &pictures[..count] {
            let [x, y] = self.place(device, queue, room(p.size))?;
            for (level, dots) in (0..).zip(&p.levels) {
                let [w, h] = room(p.size).map(|s| s >> level);
                write(queue, &self.sheet, level, [x >> level, y >> level], [w, h], 4, dots);
            }
            table.push([x, y, p.size[0], p.size[1]].map(|v| v as f32));
            table.push([p.offset[0], p.offset[1], f32::from(u8::from(p.mark)), 0.0]);
        }
        // (row by row of the table)
        let (mut at, mut rest) = (2 * first as u32, &table[..]);
        while !rest.is_empty() {
            let (x, y) = (at % TABLE[0], at / TABLE[0]);
            let (now, later) = rest.split_at(rest.len().min((TABLE[0] - x) as usize));
            write(queue, &self.table, 0, [x, y], [now.len() as u32, 1], 16, bytemuck::cast_slice(now));
            (at, rest) = (at + now.len() as u32, later);
        }
        self.count += count;
        Some(Series((count as u32) << 16 | first as u32))
    }

    /// Free room on the sheet, which grows if there is none.
    fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, [w, h]: [u32; 2]) -> Option<[u32; 2]> {
        let [mut x, mut y, mut high] = self.next;
        if x + w > WIDE {
            (x, y, high) = (STEP, y + high, 0);
        }
        if x + w > WIDE || y + h > ROWS[1] {
            return None;
        }
        let old = self.sheet.height();
        if y + h > old {
            let new = (y + h).next_power_of_two();
            let larger = sheet(device, new);
            let mut enc = device.create_command_encoder(&Default::default());
            for level in 0..LEVELS {
                let whole = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
                let size = wgpu::Extent3d { width: WIDE >> level, height: old >> level, depth_or_array_layers: 1 };
                enc.copy_texture_to_texture(whole(&self.sheet), whole(&larger), size);
            }
            queue.submit([enc.finish()]);
            self.sheet = larger;
            self.bind = bind(device, &self.layout, &self.globals, &self.table, &self.sheet, &self.sampler);
        }
        self.next = [x + w, y, high.max(h)];
        Some([x, y])
    }

    /// Before the pass in which they are drawn. `zoom`: pixels of the screen for one of the land;
    /// `wind`: the clock of those [in the wind](One::in_wind).
    pub fn look(&self, queue: &wgpu::Queue, view: [[f32; 4]; 4], zoom: f32, tick: u32, wind: u32) {
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&Globals { view, zoom, tick, wind, pad: 0 }));
    }

    /// Those who stand in some rows of the map, from above to below.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, places: &Places, rows: Range<usize>) {
        let rows = rows.start..rows.end.min(places.rows.len());
        if rows.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        for (n, band) in places.bands.iter().enumerate().take(rows.end.div_ceil(BAND)).skip(rows.start / BAND) {
            let Some(buffer) = &band.buffer else { continue };
            let end = |row: usize| band.starts[row.saturating_sub(n * BAND).min(BAND)];
            let which = end(rows.start)..end(rows.end);
            if !which.is_empty() {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, which);
            }
        }
    }
}

fn sheet(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("crowd sheet"),
        size: wgpu::Extent3d { width: WIDE, height: rows, depth_or_array_layers: 1 },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    table: &wgpu::Texture,
    sheet: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let [table, sheet] = [table, sheet].map(|t| t.create_view(&Default::default()));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("crowd"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&table) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&sheet) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// `bytes`: of each texel.
fn write(queue: &wgpu::Queue, texture: &wgpu::Texture, mip_level: u32, [x, y]: [u32; 2], [width, height]: [u32; 2], bytes: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bytes), rows_per_image: Some(height) },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

/// Some rows of the map on the card.
#[derive(Default)]
struct Band {
    buffer: Option<wgpu::Buffer>,
    /// Where each of its rows begins, and the end.
    starts: [u32; BAND + 1],
    /// Rows that are other than on the card: from this one up to that one.
    other: Option<(usize, usize)>,
}

/// Where a crowd stands, by the rows of the map.
#[derive(Default)]
pub struct Places {
    rows: Vec<Vec<One>>,
    bands: Vec<Band>,
}

impl Places {
    /// For a map with so many rows: nobody is there.
    pub fn new(rows: usize) -> Self {
        Self { rows: vec![Vec::new(); rows], bands: (0..rows.div_ceil(BAND)).map(|_| Band::default()).collect() }
    }

    pub fn len(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(Vec::is_empty)
    }

    /// Everybody in a row, in the order they are drawn.
    pub fn set(&mut self, row: usize, all: Vec<One>) {
        let Some(old) = self.rows.get_mut(row).filter(|old| **old != all) else { return };
        // (one more or less, and all behind it move)
        let last = if old.len() == all.len() { row % BAND } else { BAND - 1 };
        *old = all;
        let other = &mut self.bands[row / BAND].other;
        *other = Some(other.map_or((row % BAND, last), |(a, b)| (a.min(row % BAND), b.max(last))));
    }

    /// Sends the card what is other than it was. Before the pass in which they are drawn.
    pub fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        for (band, rows) in self.bands.iter_mut().zip(self.rows.chunks(BAND)) {
            let Some((mut first, last)) = band.other.take() else { continue };
            let mut end = 0;
            for (n, start) in band.starts.iter_mut().enumerate() {
                *start = end;
                end += rows.get(n).map_or(0, |r| r.len() as u32);
            }
            const ONE: u64 = std::mem::size_of::<One>() as u64;
            let need = u64::from(end) * ONE;
            if band.buffer.as_ref().is_none_or(|b| b.size() < need) {
                first = 0;
                band.buffer = (need > 0).then(|| {
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("crowd"),
                        size: (need + need / 8).next_multiple_of(ONE * 64),
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                });
            }
            let last = if first == 0 { rows.len() } else { (last + 1).min(rows.len()) };
            let part = rows[first.min(last)..last].concat();
            if let Some(buffer) = band.buffer.as_ref().filter(|_| !part.is_empty()) {
                queue.write_buffer(buffer, u64::from(band.starts[first]) * ONE, bytemuck::cast_slice(&part));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::Gpu;

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    /// A picture 8×8 pixels large, all of it in one colour.
    fn plain(colour: [u8; 4]) -> Small {
        Small::of((8, 8), &colour.repeat(64), 1.0, [0.0; 2])
    }

    fn drawn(gpu: &Gpu, crowd: &Crowd, places: &Places, tick: u32, rows: Range<usize>) -> impl Fn(u32, u32) -> [u8; 3] + use<> {
        let size = (32, 16);
        crowd.look(&gpu.queue, crate::camera::Camera { center: [32.0, 16.0], zoom: 0.5 }.matrix(size.0, size.1), 0.5, tick, tick + 1);
        let all = crate::shot::pixels(gpu, FORMAT, size, |target, _, _| {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            crowd.draw(
                &mut enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                }),
                places,
                rows,
            );
            gpu.queue.submit([enc.finish()]);
        })
        .unwrap();
        move |x, y| std::array::from_fn(|c| all[((y * 32 + x) * 4) as usize + c])
    }

    #[test]
    fn small_pictures_have_the_same_light() {
        // white and black columns: half of the light, which is shown as 188
        let columns: Vec<u8> = (0..64).flat_map(|i| [if i % 2 == 0 { 255 } else { 0 }; 3].into_iter().chain([255])).collect();
        let s = Small::of((8, 8), &columns, 1.0, [0.0; 2]);
        assert_eq!((s.size, s.levels.each_ref().map(Vec::len)), ([2, 2], [256, 64, 16]));
        assert_eq!(s.levels[0][..12], [188, 188, 188, 255, 188, 188, 188, 255, 0, 0, 0, 0]);
        assert_eq!(s.levels[1][..8], [188, 188, 188, 255, 0, 0, 0, 0]);
        // half of it covered: half of the light and of the alpha
        let half: Vec<u8> = (0..64).flat_map(|i| if i % 8 < 2 || i % 8 > 5 { [255; 4] } else { [255, 255, 255, 0] }).collect();
        assert_eq!(Small::of((8, 8), &half, 1.0, [0.0; 2]).levels[0][..8], [188, 188, 188, 128, 188, 188, 188, 128]);
        // one that is stored twice as large as it is shown
        assert_eq!(Small::of((9, 8), &[9; 288], 0.5, [0.0; 2]).size, [2, 1]);
    }

    #[test]
    fn everybody_at_their_time_and_place() {
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no graphics adapter: skipped");
            return;
        };
        let (red, green, blue) = ([255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]);
        let mut crowd = Crowd::new(&gpu.device, FORMAT);
        let series = crowd.add(&gpu.device, &gpu.queue, &[red, green, blue].map(plain)).unwrap();
        let mut places = Places::new(20);
        let white = [255; 4];
        places.set(0, vec![One::moving([0.0, 0.0], white, series, 0), One::moving([16.0, 0.0], white, series, 1), One::once([32.0, 0.0], white, series, 10)]);
        // (behind the one before, and in another band)
        places.set(18, vec![One::still([0.0, 4.0], white, series, 1), One::still([48.0, 0.0], white, series, 9)]);
        places.send(&gpu.device, &gpu.queue);
        let all = |tick: u32, rows| {
            let at = drawn(&gpu, &crowd, &places, tick, rows);
            [at(1, 0), at(9, 1), at(17, 1), at(1, 3), at(25, 1)].map(|c| c.map(|v| u8::from(v > 128)))
        };
        let [r, g, b, no] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0; 3]];
        assert_eq!(all(12, 0..20), [r, g, b, g, b]);
        assert_eq!(all(11, 0..20), [b, r, g, g, b]);
        assert_eq!(all(99, 0..18), [r, g, b, r, no]);
        assert_eq!(all(99, 1..20), [no, no, no, g, b]);
        // one of them is gone, another has changed
        places.set(0, vec![One::moving([16.0, 0.0], white, series, 1)]);
        places.set(18, vec![One::still([0.0, 4.0], white, series, 0), One::still([48.0, 0.0], white, series, 9)]);
        places.send(&gpu.device, &gpu.queue);
        let at = drawn(&gpu, &crowd, &places, 12, 0..20);
        assert_eq!([at(1, 0), at(9, 1), at(17, 1), at(1, 3), at(25, 1)].map(|c| c.map(|v| u8::from(v > 128))), [no, g, no, r, b]);
        assert_eq!(places.len(), 3);

        // forwards and then backwards: red, green, blue, green
        places.set(0, vec![One::to_and_fro([0.0, 0.0], white, series, 0), One::to_and_fro([16.0, 0.0], white, series, 1)]);
        places.send(&gpu.device, &gpu.queue);
        let both = |places: &Places, tick: u32| {
            let at = drawn(&gpu, &crowd, places, tick, 0..18);
            [at(1, 0), at(9, 1)].map(|c| c.map(|v| u8::from(v > 128)))
        };
        assert_eq!([0, 1, 2, 3, 4].map(|tick| both(&places, tick)), [[r, g], [g, b], [b, g], [g, r], [r, g]]);

        // the wind has a clock of its own, here one ahead of the ticks, and grass rests in between
        places.set(0, vec![One::moving([0.0, 0.0], white, series, 0).in_wind(), One::to_and_fro([16.0, 0.0], white, series, 5).in_wind()]);
        places.send(&gpu.device, &gpu.queue);
        for tick in 0..60 {
            let of = |n: usize| [r, g, b][n];
            assert_eq!(both(&places, tick), [of((tick as usize + 1) % 3), of(sways(tick + 1, 5, 3))], "{tick}");
        }

        // half of these two is empty: one is as pale as it is small, the other is a mark
        let half: Vec<u8> = (0..16).flat_map(|i| [255, 255, 255, if i % 2 == 0 { 255 } else { 0 }]).collect();
        let pale = || Small::of((4, 4), &half, 1.0, [0.0; 2]);
        let series = crowd.add(&gpu.device, &gpu.queue, &[pale(), pale().mark()]).unwrap();
        places.set(18, Vec::new());
        places.set(0, vec![One::still([0.0, 0.0], white, series, 0), One::still([16.0, 0.0], white, series, 1)]);
        places.send(&gpu.device, &gpu.queue);
        let at = drawn(&gpu, &crowd, &places, 12, 0..20);
        let [pale, mark] = [at(0, 0), at(8, 0)].map(|c| i32::from(c[0]));
        // (their dot is larger than the pixel there, which has a share of what is beside it)
        assert!((pale - 145).abs() < 5 && (mark - 209).abs() < 5, "{pale} {mark}");
    }

    #[test]
    fn the_sheet_grows_until_it_is_full() {
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no graphics adapter: skipped");
            return;
        };
        let mut crowd = Crowd::new(&gpu.device, FORMAT);
        let first = crowd.add(&gpu.device, &gpu.queue, &[plain([255, 0, 0, 255])]).unwrap();
        // 512×512 dots each with what is around them: three beside each other, seven rows
        let large = || [Small::of((2048, 2048), &[], 1.0, [0.0; 2])];
        let many = (0..).take_while(|_| crowd.add(&gpu.device, &gpu.queue, &large()).is_some()).take(100).count();
        assert_eq!((many, crowd.sheet.height()), (21, ROWS[1]));
        // what was there before still is
        let mut places = Places::new(1);
        places.set(0, vec![One::still([0.0; 2], [255; 4], first, 0)]);
        places.send(&gpu.device, &gpu.queue);
        assert_eq!(drawn(&gpu, &crowd, &places, 0, 0..1)(1, 1), [255, 0, 0]);
    }
}
