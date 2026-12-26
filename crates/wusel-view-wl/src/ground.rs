// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Draws the land: terrains with their soft edges, light and fog, roads.
//!
//! The shader builds the triangles from a small texture with one entry per
//! node, so a changed node is a few bytes, and only visible nodes are drawn.

use crate::scene::{Land, Node, ROW, WIDTH, Window};
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeSet, HashMap};
use wusel_formats_wl::Files;
use wusel_formats_wl::model::Data;
use wusel_formats_wl::sheet::Picture;
use wusel_gpu::Gpu;
use wusel_gpu::parts::{self, Parts};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    center: [f32; 2],
    scale: [f32; 2],
    first: [i32; 2],
    columns: i32,
    time: u32,
    map: [i32; 2],
    srgb: u32,
    pad: u32,
}

const TERRAINS: usize = 512;
const TRIBES: usize = 32;

pub(crate) struct Ground {
    pipelines: [wgpu::RenderPipeline; 3],
    layout: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    tables: wgpu::Buffer,
    pictures: [wgpu::TextureView; 3],
    samplers: [wgpu::Sampler; 2],
    srgb: bool,
    nodes: Option<Nodes>,
    /// The layer of the soft edge of each terrain: it creeps over those with a lower one.
    layers: Vec<u32>,
    /// The soft edges and the roads in the window.
    lists: [Parts; 2],
    /// The colour of each terrain seen from far away.
    pub colors: Vec<[u8; 3]>,
}

struct Nodes {
    size: (u16, u16),
    data: Vec<Node>,
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    /// What is drawn at each node besides the land: a bit for each of its six edges that a
    /// neighbour's ground creeps over, then one for each of its three roads.
    more: Vec<u16>,
    /// The window that the lists are made for; none: something has changed since.
    listed: Option<Window>,
}

impl Nodes {
    /// Looks again at the nodes of these rows and of those above and below them, whose edges they
    /// share.
    fn look(&mut self, layers: &[u32], changed: &[usize]) {
        if changed.is_empty() {
            return;
        }
        let (w, h) = (i32::from(self.size.0), i32::from(self.size.1));
        let at = |x: i32, y: i32| (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize;
        let rows: BTreeSet<i32> = changed.iter().flat_map(|&y| [-1, 0, 1].map(|d| (y as i32 + d).rem_euclid(h))).collect();
        for y in rows {
            let odd = y & 1;
            for x in 0..w {
                // The right (0) or the lower (1) triangle of a node, as in the shader.
                let terrain = |x, y, which: usize| u16::from_le_bytes(self.data[at(x, y)].terrains[which]) as usize;
                let own = [0, 1].map(|which| terrain(x, y, which));
                let others = [
                    own[1],
                    terrain(x + 1, y, 1),
                    terrain(x + odd, y - 1, 1),
                    own[0],
                    terrain(x - 1 + odd, y + 1, 0),
                    terrain(x - 1, y, 0),
                ];
                let layer = |terrain: usize| layers.get(terrain).copied().unwrap_or(0);
                let creeps = |i: usize| layer(own[i / 3]) < layer(others[i]);
                let roads = self.data[at(x, y)].roads;
                let edges = (0..6).map(|i| u16::from(creeps(i)) << i);
                let roads = (0..3).map(|i| u16::from(roads >> (i * 2) & 3 != 0) << (i + 6));
                self.more[at(x, y)] = edges.chain(roads).sum();
            }
        }
        self.listed = None;
    }
}

/// The same picture, half as large.
fn half(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (w2, h2) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(w2 * h2 * 4);
    for y in 0..h2 {
        for x in 0..w2 {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| u32::from(rgba[((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4 + c]);
                out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    out
}

struct Pile {
    size: (u32, u32),
    layers: Vec<Vec<u8>>,
    known: HashMap<String, u32>,
}

impl Pile {
    fn new(size: (u32, u32)) -> Pile {
        Pile { size, layers: Vec::new(), known: HashMap::new() }
    }

    fn add(&mut self, files: &Files, path: &str) -> Result<u32> {
        if let Some(n) = self.known.get(path) {
            return Ok(*n);
        }
        let p = Picture::read(files, path)?;
        let n = self.layers.len() as u32;
        self.layers.push(fit(p, self.size));
        self.known.insert(path.to_string(), n);
        Ok(n)
    }

    fn view(&self, gpu: &Gpu, label: &str) -> Result<wgpu::TextureView> {
        let (w, h) = self.size;
        let limit = gpu.device.limits().max_texture_array_layers as usize;
        anyhow::ensure!(self.layers.len() <= limit, "{} pictures of the ground, the graphics card takes {limit}", self.layers.len());
        let levels = 32 - w.min(h).leading_zeros();
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: self.layers.len().max(1) as u32 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Light works on the stored values.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (z, layer) in self.layers.iter().enumerate() {
            let (mut data, mut w, mut h) = (layer.clone(), w, h);
            for level in 0..levels {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                    &data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                    wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                );
                data = half(&data, w as usize, h as usize);
                (w, h) = ((w / 2).max(1), (h / 2).max(1));
            }
        }
        Ok(texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }))
    }
}

/// Pictures of another size are stretched.
fn fit(p: Picture, (w, h): (u32, u32)) -> Vec<u8> {
    if (p.width, p.height) == (w, h) {
        return p.rgba;
    }
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * p.height / h * p.width + x * p.width / w) * 4) as usize;
            out.extend_from_slice(&p.rgba[i..i + 4]);
        }
    }
    out
}

impl Ground {
    /// `used`: only these terrains, by number (they may change into others,
    /// see [`crate::eyes::terrains`]).
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, files: &Files, data: &Data, used: &[bool]) -> Result<Ground> {
        let mut terrains = [[0u32; 4]; TERRAINS];
        let mut colors = vec![[0; 3]; data.terrains.len()];
        let mut pile = Pile::new((64, 64));
        for (i, t) in data.terrains.iter().enumerate().filter(|(i, _)| used.get(*i).copied().unwrap_or(false)) {
            anyhow::ensure!(i < TERRAINS, "too many terrains");
            // (frames of one terrain have to follow each other)
            let first = pile.layers.len() as u32;
            for path in &t.textures {
                let paths = if path.contains('?') { files.numbered(path) } else { vec![path.clone()] };
                for path in paths {
                    pile.known.remove(&path);
                    pile.add(files, &path).with_context(|| format!("the ground '{}'", t.name))?;
                }
            }
            let count = pile.layers.len() as u32 - first;
            anyhow::ensure!(count > 0, "the ground '{}' has no picture", t.name);
            terrains[i] = [first, count, t.dither_layer, t.frame_time];
            let p = &pile.layers[first as usize];
            colors[i] = std::array::from_fn(|c| (p.iter().skip(c).step_by(4).map(|v| u32::from(*v)).sum::<u32>() / (p.len() as u32 / 4)) as u8);
        }
        let mut lanes = Pile::new((64, 16));
        let mut roads = [[0u32; 4]; TRIBES * 2];
        for (i, t) in data.tribes.iter().enumerate().take(TRIBES) {
            let mut row = |paths: &[String]| -> Result<[u32; 2]> {
                let first = lanes.layers.len() as u32;
                for p in paths {
                    lanes.known.remove(p);
                    lanes.add(files, p).with_context(|| format!("the roads of {}", t.descname))?;
                }
                Ok([first, paths.len() as u32])
            };
            let ([a, b], [c, d], [e, f]) = (row(&t.roads.normal)?, row(&t.roads.busy)?, row(&t.roads.waterway)?);
            roads[i * 2] = [a, b, c, d];
            roads[i * 2 + 1] = [e, f, e, f];
        }
        let mask = Picture::read(files, "world/pics/edge.png")?;
        let mut mask_pile = Pile::new((64, 64));
        mask_pile.layers.push(fit(mask, (64, 64)));
        let mask = mask_pile.view(gpu, "soft edges")?;
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("ground.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let array = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let numbers = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let filter = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[entry(0, uniform), entry(1, uniform), entry(2, numbers), entry(3, array), entry(4, array), entry(5, array), entry(6, filter), entry(7, filter)],
        });
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ground"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let part = [Some(parts::LAYOUT)];
        let pipeline = |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ground"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let tables = buffer("ground tables", (TERRAINS + TRIBES * 2) * 16);
        gpu.queue.write_buffer(&tables, 0, bytemuck::cast_slice(&terrains));
        gpu.queue.write_buffer(&tables, (TERRAINS * 16) as u64, bytemuck::cast_slice(&roads));
        Ok(Ground {
            pipelines: [pipeline("land", "paint_land", &[]), pipeline("edge", "paint_edge", &part), pipeline("roads", "paint_road", &part)],
            frame: buffer("ground frame", size_of::<Frame>()),
            tables,
            pictures: [pile.view(gpu, "ground")?, lanes.view(gpu, "roads")?, mask],
            samplers: [sampler(wgpu::AddressMode::Repeat), sampler(wgpu::AddressMode::ClampToEdge)],
            layout,
            srgb: format.is_srgb(),
            nodes: None,
            layers: terrains.iter().map(|t| t[2]).collect(),
            lists: [0..6, 6..9].map(|bits| Parts::new(device, bits)),
            colors,
        })
    }

    /// Before the render pass: sends what has changed in the window.
    pub fn prepare(&mut self, gpu: &Gpu, land: &Land, window: Window, (center, zoom, size): ([f32; 2], f32, (u32, u32)), time: u32) {
        let map = (land.size.w, land.size.h);
        if self.nodes.as_ref().is_none_or(|n| n.size != map) {
            self.nodes = Some(self.new_map(gpu, map));
        }
        let Some(nodes) = &mut self.nodes else { return };
        let width = usize::from(map.0);
        let mut changed = Vec::new();
        for y in 0..window.rows.min(u32::from(map.1)) {
            let y = (window.y + y as i32).rem_euclid(i32::from(map.1)) as usize;
            let (new, old) = (&land.nodes[y * width..(y + 1) * width], &mut nodes.data[y * width..(y + 1) * width]);
            let Some(first) = new.iter().zip(old.iter()).position(|(a, b)| a != b) else { continue };
            let last = new.iter().zip(old.iter()).rposition(|(a, b)| a != b).unwrap_or(first);
            // (light changes far more often than what lies there)
            if new.iter().zip(old.iter()).any(|(a, b)| (a.terrains, a.roads) != (b.terrains, b.roads)) {
                changed.push(y);
            }
            old[first..=last].copy_from_slice(&new[first..=last]);
            let mut to = nodes.texture.as_image_copy();
            to.origin = wgpu::Origin3d { x: first as u32 * 2, y: y as u32, z: 0 };
            let count = (last - first + 1) as u32;
            gpu.queue.write_texture(
                to,
                bytemuck::cast_slice(&new[first..=last]),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(count * 8), rows_per_image: None },
                wgpu::Extent3d { width: count * 2, height: 1, depth_or_array_layers: 1 },
            );
        }
        nodes.look(&self.layers, &changed);
        if nodes.listed != Some(window) {
            nodes.listed = Some(window);
            let wrap = |n: i32, size: u16| n.rem_euclid(i32::from(size)) as usize;
            let rows = (window.y..window.y + window.rows as i32).map(|y| (wrap(window.x, map.0), wrap(y, map.1)));
            parts::list(&mut self.lists, &nodes.more, width, window.columns, rows);
            self.lists.iter_mut().for_each(|l| l.send(&gpu.device, &gpu.queue));
        }
        let frame = Frame {
            center,
            scale: [2.0 * zoom / size.0 as f32, -2.0 * zoom / size.1 as f32],
            first: [window.x, window.y],
            columns: window.columns.max(1) as i32,
            time,
            map: [i32::from(map.0), i32::from(map.1)],
            srgb: self.srgb.into(),
            pad: 0,
        };
        gpu.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
    }

    fn new_map(&self, gpu: &Gpu, size: (u16, u16)) -> Nodes {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("land"),
            size: wgpu::Extent3d { width: u32::from(size.0) * 2, height: size.1.into(), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let nodes = texture.create_view(&Default::default());
        let view = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let sampler = |binding, s| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) };
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.tables.as_entire_binding() },
                view(2, &nodes),
                view(3, &self.pictures[0]),
                view(4, &self.pictures[1]),
                view(5, &self.pictures[2]),
                sampler(6, &self.samplers[0]),
                sampler(7, &self.samplers[1]),
            ],
        });
        // (what the card has at first: nothing but zeros)
        let count = usize::from(size.0) * usize::from(size.1);
        Nodes { size, data: vec![Node::default(); count], texture, bind, more: vec![0; count], listed: None }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, window: Window) {
        let Some(nodes) = &self.nodes else { return };
        pass.set_bind_group(0, &nodes.bind, &[]);
        let [land, edge, road] = &self.pipelines;
        if !wusel_gpu::tries(1) {
            pass.set_pipeline(land);
            pass.draw(0..6, 0..window.columns * window.rows);
        }
        if !wusel_gpu::tries(2) {
            let [edges, roads] = &self.lists;
            edges.draw(pass, edge, 3);
            roads.draw(pass, road, 6);
        }
    }
}

const _: () = assert!(WIDTH == 64 && ROW == 32, "ground.wgsl has them too");
