// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Draws the land: terrain with its light, the transitions between terrains,
//! moving water and lava, roads, and the fog over all of that.
//!
//! The shader builds the triangles from a small texture with one entry per
//! node, so scrolling beyond the edges costs nothing, a changed node is a few
//! bytes, and only visible nodes are drawn.

use crate::look::{Area, Ground, GroundPixels, Mapping};
use crate::masked::MaskedGround;
use crate::scene::{Edges, Land, RoadKind, neighbour};
use crate::view::Window;
use bytemuck::{Pod, Zeroable};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use wusel_formats_s2::bob::Direction;
use wusel_formats_s2::terrain::Kind;
use wusel_gpu::parts::{self, Parts};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    center: [f32; 2],
    scale: [f32; 2],
    first: [i32; 2],
    columns: i32,
    step: i32,
    map: [i32; 2],
    zoom: f32,
    smooth: u32,
    srgb: u32,
    indexed: u32,
    road_scale: f32,
    leaning: u32,
    cell: [i32; 2],
    shift: i32,
    wave: i32,
    soft_fog: u32,
    pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Terrain {
    /// Corners of the upright and the upside-down triangle: tip, left, right.
    corners: [[f32; 2]; 6],
    edge: [f32; 4],
    area: [f32; 4],
    repeat: [f32; 2],
    pad: [f32; 2],
    /// The terrains its edge is drawn over, one bit each.
    over: [u32; 2],
    /// 1: slopes do not change its light.
    even_light: u32,
    pad2: u32,
}

/// Milliseconds that a picture of the waves of Settlers I is shown.
const WAVE: u32 = 80;

/// Terrain numbers that fit into a map file.
const TERRAINS: usize = 64;

pub(crate) struct GroundRenderer {
    ground: Ground,
    /// Land, seams and roads: enlarged or in the pictures' own size, and made smaller. None in
    /// Settlers I.
    pipelines: Option<[[wgpu::RenderPipeline; 3]; 2]>,
    smaller: bool,
    layout: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    tables: wgpu::Buffer,
    /// Texture, colours, what the texture's numbers look like.
    pictures: [wgpu::TextureView; 3],
    /// Blends the colours of neighbours.
    between: wgpu::Sampler,
    steps: u32,
    /// 0: colours, 1: palette numbers and light table, 2: without the table, 3: colours for each
    /// brightness.
    indexed: u32,
    srgb: bool,
    nodes: Option<Nodes>,
    /// The seams (waves) and the roads in the window.
    lists: [Parts; 2],
    /// The ground of Settlers I, instead of all pipelines above.
    masked: Option<MaskedGround>,
}

/// The land as it is on the graphics card.
struct Nodes {
    width: u16,
    height: u16,
    data: Vec<[u8; 8]>,
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    /// What is drawn at each node besides the land: a bit for each of its three seams (in
    /// Settlers I the first for a wave), then one for each of its three roads.
    more: Vec<u16>,
    /// The terrains that the strip of each terrain is drawn over; none in Settlers I.
    over: Option<[u64; TERRAINS]>,
    /// The window that the lists are made for; none: something has changed since.
    listed: Option<Window>,
}

/// For [`Nodes::more`]: `own`, the terrains of the node; those of the nodes to the right and lower
/// left; the code of its roads.
fn more(over: Option<&[u64; TERRAINS]>, own: [u8; 2], east: [u8; 2], south_west: [u8; 2], roads: u8) -> u16 {
    let seams = match over {
        Some(over) => {
            let lies_over = |a: u8, b: u8| over[a as usize % TERRAINS] >> (b as usize % TERRAINS) & 1 == 1;
            let seams = [[own[0], own[1]], [own[1], east[0]], [own[0], south_west[1]]];
            seams.map(|[a, b]| lies_over(a, b) || lies_over(b, a))
        }
        // (as `masked.wgsl` sees it)
        None => [own.iter().any(|kind| kind & 15 <= crate::masked::LAST_WATER), false, false],
    };
    let roads = [roads % 5, roads / 5 % 5, roads / 25].map(|kind| kind != 0);
    (0..3).map(|i| (seams[i] as u16) << i | (roads[i] as u16) << (i + 3)).sum()
}

impl Nodes {
    /// Looks again at the nodes of these rows and of those above them, whose seams they share.
    fn look(&mut self, land: &Land, changed: &[u16]) {
        if changed.is_empty() {
            return;
        }
        let kinds = |x: i32, y: i32| {
            let (x, y) = land.wrap(x, y);
            let data = self.data[land.index(x, y)];
            [data[4], data[5]]
        };
        let height = self.height.max(1);
        let rows: BTreeSet<u16> = changed.iter().flat_map(|&y| [(y + height - 1) % height, y]).collect();
        for y in rows {
            for x in 0..self.width as i32 {
                let i = land.index(x as u16, y);
                let y = y as i32;
                let (sx, sy) = neighbour(x, y, Direction::SouthWest);
                self.more[i] = more(self.over.as_ref(), kinds(x, y), kinds(x + 1, y), kinds(sx, sy), self.data[i][3]);
            }
        }
        self.listed = None;
    }
}

/// So many parts of a land pixel tell the shader how far a node is lifted.
const LIFT_PARTS: f32 = 16.0;

/// What the shader needs to know of a node.
fn node_data(land: &Land, x: u16, y: u16) -> [u8; 8] {
    let i = land.index(x, y);
    let [t1, t2] = land.terrains[i];
    let roads = land.roads[i];
    let mut code = 0;
    if roads != [None; 3] {
        let mountain = |terrain: u8| {
            land.landscape.terrain(terrain).is_some_and(|t| t.kind == Kind::Mountain)
        };
        let of = |dir| {
            let (nx, ny) = neighbour(x as i32, y as i32, dir);
            let (nx, ny) = land.wrap(nx, ny);
            land.terrains[land.index(nx, ny)]
        };
        // The terrains on both sides of each road.
        let sides = [
            [of(Direction::NorthEast)[0], t2],
            [t2, t1],
            [t1, of(Direction::West)[1]],
        ];
        for dir in (0..3).rev() {
            let texture = match roads[dir] {
                None => 0,
                Some(RoadKind::Boat) => 3,
                Some(_) if sides[dir].into_iter().any(mountain) => 4,
                Some(kind) => kind as u8,
            };
            code = code * 5 + texture;
        }
    }
    let [low, high] = ((land.lift_of(i) * LIFT_PARTS).round() as u16).to_le_bytes();
    [land.heights[i], land.light[i].min(BRIGHTEST), land.fog[i] as u8, code, t1 & 63, t2 & 63, low, high]
}

fn rect(a: Area) -> [f32; 4] {
    [a.x, a.y, a.width, a.height]
}

/// The brightest that [`node_data`] sends.
const BRIGHTEST: u8 = 128;

/// Each number of a picture with those to its right, below it, and to the right of that.
fn with_neighbours(pixels: &[u8], width: usize) -> Vec<u8> {
    let height = pixels.len() / width;
    let at = |x: usize, y: usize| pixels[y.min(height - 1) * width + x.min(width - 1)];
    let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    all.flat_map(|(x, y)| [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]).collect()
}

/// What each number looks like: a row for each brightness, or only one without a light table,
/// for each palette. Number 0 is nothing.
fn lit_colors(palettes: &[[[u8; 3]; 256]], shades: Option<&[u8]>) -> (u32, Vec<u8>) {
    let rows = shades.map_or(1, |_| usize::from(BRIGHTEST) + 1);
    let one = |palette: &[[u8; 3]; 256], row: usize, n: usize| {
        let [r, g, b] = palette[shades.map_or(n, |s| usize::from(s[row * 256 + n]))];
        if n == 0 { [0; 4] } else { [r, g, b, 255] }
    };
    let all = palettes.iter().flat_map(|p| (0..rows).flat_map(move |row| (0..256).map(move |n| (p, row, n))));
    (rows as u32, all.flat_map(|(p, row, n)| one(p, row, n)).collect())
}

/// The brightness of level land.
const LEVEL: usize = 64;

/// The most that [`lit_pictures`] may take, in bytes.
const MOST_LIT: usize = 64 << 20;

static LITTLE_MEMORY: AtomicBool = AtomicBool::new(false);

/// This machine has little memory: the next grounds take less of it, and the card longer for them.
pub fn save_memory(yes: bool) {
    LITTLE_MEMORY.store(yes, Ordering::Relaxed);
}

/// The whole picture in each brightness, and then in that of level land once for each palette, so
/// that a pixel of the land needs one look instead of five. Returns the number of pictures, too;
/// none if colours move in other brightnesses (they do not in the light tables of the game).
fn lit_pictures(pixels: &[u8], palettes: &[[[u8; 3]; 256]], shades: &[u8], most: u32) -> Option<(u32, Vec<u8>)> {
    let rows = usize::from(BRIGHTEST) + 1;
    let layers = rows + palettes.len();
    if layers > most as usize || layers * pixels.len() * 4 > MOST_LIT {
        return None;
    }
    let (_, colors) = lit_colors(palettes, Some(shades));
    let row = |palette: usize, light: usize| &colors[(palette * rows + light) * 1024..][..1024];
    let still = |light: usize| (1..palettes.len()).all(|p| row(p, light) == row(0, light));
    if !(0..rows).filter(|light| *light != LEVEL).all(still) {
        return None;
    }
    let mut all = Vec::with_capacity(layers * pixels.len() * 4);
    let lit = (0..rows).map(|light| (0, light)).chain((0..palettes.len()).map(|p| (p, LEVEL)));
    for (palette, light) in lit {
        let (row, _) = row(palette, light).as_chunks::<4>();
        all.extend(pixels.iter().flat_map(|&n| row[usize::from(n)]));
    }
    Some((layers as u32, all))
}

/// How often a texture of this size fits around the map, as texture pixels per
/// land pixel.
fn repetition(size: f32, scale: f32, map: f32) -> f32 {
    (map / (size * scale).max(1.0)).round().max(1.0) * size / map
}

impl GroundRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        ground: Ground,
    ) -> anyhow::Result<Self> {
        let limit = device.limits().max_texture_dimension_2d;
        let (w, h) = (ground.width, ground.height);
        anyhow::ensure!(w > 0 && h > 0 && w <= limit && h <= limit, "ground picture of {w}x{h}");
        let count = w as usize * h as usize;
        let texture = |label, (w, h, layers): (u32, u32, u32), format, data: &[u8]| {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                texture.as_image_copy(),
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(data.len() as u32 / h / layers),
                    rows_per_image: Some(h),
                },
                size,
            );
            texture
        };
        let view = |t: wgpu::Texture, layers: bool| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(match layers {
                    true => wgpu::TextureViewDimension::D2Array,
                    false => wgpu::TextureViewDimension::D2,
                }),
                ..Default::default()
            })
        };
        // Without sRGB conversion: light and fog work on the stored values, as
        // in the original.
        let color = wgpu::TextureFormat::Rgba8Unorm;
        let numbers = wgpu::TextureFormat::Rgba8Uint;
        let (steps, indexed, pictures) = match &ground.pixels {
            GroundPixels::Indexed { pixels, palettes, shades } => {
                anyhow::ensure!(pixels.len() == count, "ground picture of wrong size");
                anyhow::ensure!(!palettes.is_empty(), "ground picture without palette");
                anyhow::ensure!(shades.as_ref().is_none_or(|s| s.len() == 0x10000), "light table of wrong size");
                let steps = palettes.len() as u32;
                let most = device.limits().max_texture_array_layers;
                let room = !LITTLE_MEMORY.load(Ordering::Relaxed);
                let lit = shades.as_ref().filter(|_| room).and_then(|shades| lit_pictures(pixels, palettes, shades, most));
                if let Some((layers, all)) = lit {
                    (steps, 3, [
                        view(texture("ground", (1, 1, 1), numbers, &[0; 4]), false),
                        view(texture("ground colours", (w, h, layers), color, &all), true),
                        view(texture("palettes", (1, 1, 1), color, &[0; 4]), true),
                    ])
                } else {
                    let kind = 2 - shades.is_some() as u32;
                    let (rows, colors) = lit_colors(palettes, shades.as_deref());
                    (steps, kind, [
                        view(texture("ground", (w, h, 1), numbers, &with_neighbours(pixels, w as usize)), false),
                        view(texture("ground colours", (1, 1, 1), color, &[0; 4]), true),
                        view(texture("palettes", (256, rows, steps), color, &colors), true),
                    ])
                }
            }
            GroundPixels::Rgba(layers) => {
                anyhow::ensure!(!layers.is_empty(), "ground without pictures");
                anyhow::ensure!(
                    layers.iter().all(|l| l.len() == count * 4),
                    "ground picture of wrong size"
                );
                let steps = layers.len() as u32;
                (steps, 0, [
                    view(texture("ground", (1, 1, 1), numbers, &[0; 4]), false),
                    view(texture("ground colours", (w, h, steps), color, &layers.concat()), true),
                    view(texture("palettes", (1, 1, 1), color, &[0; 4]), true),
                ])
            }
        };

        let shader = device.create_shader_module(wgpu::include_wgsl!("ground.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let (numbers, flat) = (wgpu::TextureSampleType::Uint, wgpu::TextureViewDimension::D2);
        let floats = wgpu::TextureSampleType::Float { filterable: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[
                entry(0, uniform),
                entry(1, uniform),
                entry(2, picture(numbers, flat)),
                entry(3, picture(numbers, flat)),
                entry(4, picture(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2Array)),
                entry(5, picture(floats, wgpu::TextureViewDimension::D2Array)),
                entry(6, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let part = [Some(parts::LAYOUT)];
        let repeats = ground.terrains.iter().any(|t| matches!(t.mapping, Mapping::Repeat { .. }));
        let same = [
            ("INDEXED", indexed as f64),
            ("REPEATS", repeats as u8 as f64),
            ("SRGB", format.is_srgb() as u8 as f64),
            ("WIDTH", w as f64),
            ("HEIGHT", h as f64),
        ];
        let pipeline = |name: &str, buffers: &[Option<wgpu::VertexBufferLayout>], smaller: bool| {
            let constants: Vec<_> = same.into_iter().chain([("SMALLER", smaller as u8 as f64)]).collect();
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("paint"),
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let all = |smaller| [pipeline("land", &[], smaller), pipeline("edge", &part, smaller), pipeline("road", &part, smaller)];
        let pipelines = ground.masked.is_none().then(|| [false, true].map(all));
        let masked = ground.masked.as_ref();
        let masked = masked.map(|m| MaskedGround::new(device, queue, format, m)).transpose()?;
        Ok(Self {
            masked,
            pipelines,
            smaller: false,
            layout,
            frame: buffer("ground frame", size_of::<Frame>()),
            between: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ground"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            tables: buffer("ground tables", TERRAINS * size_of::<Terrain>() + 64),
            pictures,
            steps,
            indexed,
            srgb: format.is_srgb(),
            nodes: None,
            lists: [0..3, 3..6].map(|bits| Parts::new(device, bits)),
            ground,
        })
    }

    pub fn ground(&self) -> &Ground {
        &self.ground
    }

    /// All of the land is sent again with the next picture.
    pub fn forget(&mut self) {
        self.nodes = None;
    }

    /// Sends what changed since the last call, if `rows` are given only in
    /// these. Returns the number of rows sent.
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, land: &Land, rows: Option<&[u16]>) -> usize {
        let (width, height) = (land.width, land.height);
        let known = |n: &Nodes| (n.width, n.height) == (width, height);
        let mut rows = rows;
        if !self.nodes.as_ref().is_some_and(known) {
            self.nodes = Some(self.new_map(device, queue, land));
            rows = None;
        }
        let Some(nodes) = &mut self.nodes else { return 0 };
        let mut sent = 0;
        let mut changed = Vec::new();
        let all = rows.map_or(0..height, |_| 0..0);
        for y in all.chain(rows.unwrap_or_default().iter().copied().filter(|y| *y < height)) {
            let start = y as usize * width as usize;
            let mut first = None;
            let mut other = false;
            let mut last = 0;
            for x in 0..width {
                let data = node_data(land, x, y);
                let old = &mut nodes.data[start + x as usize];
                if *old != data {
                    // (light changes far more often than roads and terrains)
                    other |= old[3..6] != data[3..6];
                    *old = data;
                    first.get_or_insert(x);
                    last = x;
                }
            }
            let Some(first) = first else { continue };
            if other {
                changed.push(y);
            }
            sent += 1;
            let row = &nodes.data[start + first as usize..=start + last as usize];
            let mut to = nodes.texture.as_image_copy();
            to.origin = wgpu::Origin3d { x: first as u32 * 2, y: y as u32, z: 0 };
            queue.write_texture(
                to,
                bytemuck::cast_slice(row),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row.len() as u32 * 8),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: row.len() as u32 * 2,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        }
        nodes.look(land, &changed);
        sent
    }

    fn new_map(&self, device: &wgpu::Device, queue: &wgpu::Queue, land: &Land) -> Nodes {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("land"),
            size: wgpu::Extent3d {
                width: land.width as u32 * 2,
                height: land.height as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let nodes_view = texture.create_view(&Default::default());
        let [indexes, colors, lit] = &self.pictures;
        let views = [&nodes_view, indexes, colors, lit];
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.tables.as_entire_binding() },
        ];
        entries.extend(views.into_iter().enumerate().map(|(i, view)| wgpu::BindGroupEntry {
            binding: i as u32 + 2,
            resource: wgpu::BindingResource::TextureView(view),
        }));
        entries.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.between) });
        let bind = |device: &wgpu::Device| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &self.layout,
            entries: &entries,
        });
        let bind = match &self.masked {
            Some(masked) => masked.bind(device, &self.frame, &nodes_view),
            None => bind(device),
        };
        queue.write_buffer(&self.tables, 0, &self.table_data(land));
        Nodes {
            width: land.width,
            height: land.height,
            // Not what any node can be, so that all are sent.
            data: vec![[255; 8]; land.width as usize * land.height as usize],
            texture,
            bind,
            more: vec![0; land.width as usize * land.height as usize],
            over: self.masked.is_none().then(|| self.over()),
            listed: None,
        }
    }

    /// See [`Nodes::over`]; unknown terrains look like the first one, as in [`Self::table_data`].
    fn over(&self) -> [u64; TERRAINS] {
        let one = |t: &crate::look::GroundTexture| if t.edge.is_some() { t.edge_over } else { 0 };
        let mut over = [self.ground.terrains.first().map_or(0, one); TERRAINS];
        for t in &self.ground.terrains {
            over[t.terrain as usize % TERRAINS] = one(t);
        }
        over
    }

    fn table_data(&self, land: &Land) -> Vec<u8> {
        let size = land.size();
        let one = |t: &crate::look::GroundTexture| {
            let mut out = Terrain {
                over: if t.edge.is_some() { [t.edge_over as u32, (t.edge_over >> 32) as u32] } else { [0; 2] },
                even_light: t.even_light as u32,
                edge: t.edge.map_or([0.0; 4], rect),
                ..Default::default()
            };
            match t.mapping {
                Mapping::Triangles { upright, upside_down } => {
                    out.corners[..3].copy_from_slice(&upright);
                    out.corners[3..].copy_from_slice(&upside_down);
                    let of = |i: usize, f: fn(f32, f32) -> f32| {
                        out.corners.iter().map(|c| c[i]).reduce(f).unwrap_or(0.0)
                    };
                    let (x, y) = (of(0, f32::min), of(1, f32::min));
                    out.area = [x, y, of(0, f32::max) - x, of(1, f32::max) - y];
                }
                Mapping::Repeat { area, scale } => {
                    out.area = rect(area);
                    out.repeat = [
                        repetition(area.width, scale, size[0]),
                        repetition(area.height, scale, size[1]),
                    ];
                }
            }
            out
        };
        // Unknown terrains look like the first one.
        let first = self.ground.terrains.first().map(one).unwrap_or_default();
        let mut terrains = [first; TERRAINS];
        for t in &self.ground.terrains {
            terrains[t.terrain as usize % TERRAINS] = one(t);
        }
        let mut data = bytemuck::cast_slice(&terrains).to_vec();
        data.extend(bytemuck::cast_slice::<_, u8>(&self.ground.roads.map(rect)));
        data
    }

    /// Before the render pass, after [`Self::update`]. `center` in land
    /// pixels.
    pub fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        land: &Land,
        window: &Window,
        (center, zoom, size): ([f32; 2], f32, (u32, u32)),
        (smooth, soft_fog): (bool, bool),
        time: u32,
    ) {
        let length = self.ground.length.max(1);
        let step = (time % length) as u64 * self.steps as u64 / length as u64;
        let frame = Frame {
            center,
            scale: [2.0 * zoom / size.0 as f32, -2.0 * zoom / size.1 as f32],
            first: [window.x, window.y],
            columns: window.columns.max(1) as i32,
            step: step as i32,
            map: [land.width as i32, land.height as i32],
            zoom,
            smooth: smooth as u32,
            srgb: self.srgb as u32,
            indexed: self.indexed,
            road_scale: self.ground.road_width / 6.0,
            leaning: (land.edges == Edges::Leaning) as u32,
            cell: [land.grid.width, land.grid.height],
            shift: land.shift as i32,
            wave: (time / WAVE % 16) as i32,
            soft_fog: soft_fog as u32,
            pad: [0; 3],
        };
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        self.smaller = zoom < 0.999;
        let Some(nodes) = self.nodes.as_mut().filter(|n| n.listed != Some(*window)) else { return };
        let rows = (window.y..window.y + window.rows as i32).map(|y| land.wrap(window.x, y)).map(|(x, y)| (x as usize, y as usize));
        parts::list(&mut self.lists, &nodes.more, land.width as usize, window.columns, rows);
        nodes.listed = Some(*window);
        self.lists.iter_mut().for_each(|l| l.send(device, queue));
    }

    /// `only_roads`: for the land of another game.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, window: &Window, only_roads: bool) {
        let Some(nodes) = &self.nodes else { return };
        pass.set_bind_group(0, &nodes.bind, &[]);
        let only_roads = only_roads && self.masked.is_none();
        // All seams (waves) over all terrains, all roads over all seams.
        let (land, steps) = match (&self.masked, &self.pipelines) {
            (Some(masked), _) => {
                let (land, [wave, road]) = masked.pipelines();
                (land, [(wave, 6), (road, 6)])
            }
            (_, Some(all)) => {
                let [land, edge, road] = &all[self.smaller as usize];
                (land, [(edge, 3), (road, 6)])
            }
            _ => return,
        };
        if !only_roads {
            pass.set_pipeline(land);
            pass.draw(0..6, 0..window.columns * window.rows);
        }
        for ((pipeline, vertices), list) in steps.into_iter().zip(&self.lists).skip(only_roads as usize) {
            list.draw(pass, pipeline, vertices);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats_s2::terrain::Landscape;

    #[test]
    fn roads_in_mountains() {
        let id = |kind| {
            let all = Landscape::Greenland.terrains();
            all.iter().find(|t| t.kind == kind).unwrap().id
        };
        let (land_id, mountain) = (id(Kind::Land), id(Kind::Mountain));
        let mut land = Land::new(Landscape::Greenland, 8, 8, land_id);
        let i = land.index(3, 3);
        land.roads[i] = [Some(RoadKind::Normal), Some(RoadKind::Upgraded), Some(RoadKind::Boat)];
        let codes = |land: &Land| {
            let c = node_data(land, 3, 3)[3];
            [c % 5, c / 5 % 5, c / 25]
        };
        assert_eq!(codes(&land), [1, 2, 3]);
        land.terrains[i][0] = mountain;
        assert_eq!(codes(&land), [1, 4, 3]);
        land.terrains[i] = [land_id, mountain];
        assert_eq!(codes(&land), [4, 4, 3]);
    }

    #[test]
    fn only_seams_and_roads_that_are_there_are_drawn() {
        // Terrain 1 lies over 0 and 2 over nothing: a seam only where the first two meet.
        let mut over = [0; TERRAINS];
        over[1] = 1;
        let parts = |own, east, south_west, roads| more(Some(&over), own, east, south_west, roads);
        assert_eq!(parts([0, 0], [0, 0], [0, 0], 0), 0);
        assert_eq!(parts([1, 1], [1, 1], [1, 1], 0), 0);
        assert_eq!(parts([0, 1], [1, 0], [2, 2], 0), 0b001);
        assert_eq!(parts([2, 1], [0, 1], [0, 1], 0), 0b010);
        assert_eq!(parts([0, 2], [0, 0], [0, 1], 1 + 5 * 4), 0b011_100);
        assert_eq!(parts([0, 0], [0, 0], [0, 0], 2 * 25), 0b100_000);
        // The Settlers I: a wave wherever one of the triangles is water.
        assert_eq!([[0, 9], [9, 3], [4, 4]].map(|own| more(None, own, [0, 0], [0, 0], 1)), [0b1001, 0b1001, 0b1000]);
    }

    #[test]
    fn pictures_in_each_brightness() {
        // Number 9 moves, and the light makes it 8 or 7 unless the land is level.
        let palettes: Vec<[[u8; 3]; 256]> = (0..3u8)
            .map(|step| std::array::from_fn(|n| if n == 9 { [100 + step; 3] } else { [n as u8; 3] }))
            .collect();
        let shade = |light: usize, n: usize| match n {
            9 if light < LEVEL => 7,
            9 if light > LEVEL => 8,
            n => n as u8,
        };
        let shades: Vec<u8> = (0..0x10000).map(|i| shade(i / 256, i % 256)).collect();
        let pixels = [0, 5, 9, 9];
        let (layers, all) = lit_pictures(&pixels, &palettes, &shades, 256).unwrap();
        assert_eq!((layers, all.len()), (132, 132 * 16));
        let (_, old) = lit_colors(&palettes, Some(&shades));
        for (light, step) in (0..=128).flat_map(|light| (0..3).map(move |step| (light, step))) {
            // (as `ground.wgsl` looks for it)
            let layer = if light == LEVEL { 129 + step } else { light };
            for (i, n) in pixels.into_iter().enumerate() {
                let before = &old[((step * 129 + light) * 256 + n as usize) * 4..][..4];
                assert_eq!(&all[layer * 16 + i * 4..][..4], before, "{n} at {light}, step {step}");
            }
        }
        // Too many, or one that moves in the dark.
        assert!(lit_pictures(&pixels, &palettes, &shades, 131).is_none());
        let moves: Vec<u8> = (0..0x10000).map(|i| (i % 256) as u8).collect();
        assert!(lit_pictures(&pixels, &palettes, &moves, 256).is_none());
    }

    #[test]
    fn the_short_way_to_light() {
        // As in the shaders: every value of a picture comes back.
        let short = |c: f32| {
            c * (0.071287565 + c * (0.03982481 + c * (3.0246589 + c * (-5.5085583 + c * (5.2700582 - c * 1.899747)))))
        };
        let back = |v: f32| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        for n in 0..=255u8 {
            let value = back(short(n as f32 / 255.0)) * 255.0;
            assert!((value - n as f32).abs() < 0.3, "{n}: {value}");
        }
        for shader in [include_str!("ground.wgsl"), include_str!("sprites.wgsl"), include_str!("masked.wgsl")] {
            assert!(shader.contains("c * (0.071287565 + c * (0.03982481 + c * (3.0246589 + c * (-5.5085583 + c * (5.2700582 - c * 1.899747)))))"));
        }
    }

    #[test]
    fn repeated_textures_fit_the_map() {
        for (size, scale) in [(256.0, 1.0), (256.0, 0.5), (100.0, 0.7), (9999.0, 1.0)] {
            let map = 64.0 * 56.0;
            let rounds = repetition(size, scale, map) * map / size;
            assert!((rounds - rounds.round()).abs() < 1e-3 && rounds >= 1.0);
        }
        assert_eq!(repetition(256.0, 0.5, 3584.0), 2.0);
    }
}
