//! Textured landscape: two triangles per map quad, textures chosen per
//! triangle from the ground types of its corners.

use bytemuck::{Pod, Zeroable};
use wusel_formats::landtex::{self, LandTextures};
use wusel_formats::map::{Landscape, Tile};
use wgpu::util::DeviceExt;

/// Screen size of one map step at zoom 1.0: 24 px across, 12 px per
/// row, each height unit lifts 0.0515625·24 px.
pub const TILE_W: f32 = 24.0;
pub const TILE_H: f32 = 12.0;
pub const HEIGHT_PX: f32 = 0.0515625 * 24.0;

/// World pixel position of map point (x, y) with height h.
pub fn point_pos(x: u32, y: u32, h: u8) -> [f32; 2] {
    [
        (x as f32 - y as f32 * 0.5) * TILE_W,
        y as f32 * TILE_H - (h as f32 * HEIGHT_PX).floor(),
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    page: u32,
    /// Vertex colours in display (sRGB) space, 0..1: diffuse (multiplied
    /// with the texel) and specular (added).
    diffuse: [f32; 3],
    spec: [f32; 3],
}

/// Hexagon wedge corners inside a 64-px transition cell, in page units.
fn wedge_uvs(cx: u8, cy: u8, k: usize) -> [[f32; 2]; 3] {
    let (l, t) = (cx as f32 / 4.0, cy as f32 / 4.0);
    let c = [l + 0.125, t + 0.125];
    let tl = [l + 0.0625, t];
    let tr = [l + 0.1875, t];
    let r = [l + 0.25, t + 0.125];
    let br = [l + 0.1875, t + 0.25];
    let bl = [l + 0.0625, t + 0.25];
    let lf = [l, t + 0.125];
    match k {
        0 => [br, bl, c],
        1 => [c, bl, lf],
        2 => [c, lf, tl],
        3 => [tr, c, tl],
        4 => [r, c, tr],
        _ => [r, br, c],
    }
}

fn planar_uv(x: u32, y: u32) -> [f32; 2] {
    [
        (x as f32 - y as f32 * 0.5) / 8.0 + 1.0 / 16.0,
        y as f32 / 8.0,
    ]
}

/// One map triangle. `pts` are the map points in this order
/// (A: T3, T2, T1; B: T4, T3, T1); `odd_wedge[i]` is the wedge used when
/// point i is the odd one out.
fn triangle(
    land: &Landscape,
    quad_x: u32,
    pts: [(u32, u32); 3],
    odd_wedge: [usize; 3],
    out: &mut Vec<Vertex>,
) {
    let types = pts.map(|(x, y)| land.tile(x, y).terrain);
    let (mut page, uvs) = choose(types, quad_x, pts, odd_wedge);
    if pts.iter().any(|&(x, y)| land.tile(x, y).dark_land()) && page < 22 {
        page += 22;
    }
    for (i, &(x, y)) in pts.iter().enumerate() {
        let h = land.tile(x, y).height;
        let lit = vertex_colours(land, x, y);
        out.push(Vertex {
            pos: point_pos(x, y, h),
            uv: uvs[i],
            page: page as u32,
            diffuse: lit.0,
            spec: lit.1,
        });
    }
}

fn choose(
    t: [u8; 3],
    quad_x: u32,
    pts: [(u32, u32); 3],
    odd_wedge: [usize; 3],
) -> (u8, [[f32; 2]; 3]) {
    let planar = || pts.map(|(x, y)| planar_uv(x, y));
    let wedge = |pair: u8, single: u8, odd: usize| {
        landtex::transition(pair, single).map(|tr| {
            let cy = if tr.alt_row && quad_x % 2 == 1 {
                tr.cell_y + 1
            } else {
                tr.cell_y
            };
            (tr.page, wedge_uvs(tr.cell_x, cy, odd_wedge[odd]))
        })
    };
    if t[0] == t[1] && t[1] == t[2] {
        if let Some(p) = landtex::big_tile_page(t[0]) {
            return (p, planar());
        }
        if let Some(r) = wedge(t[0], t[0], 2) {
            return r;
        }
    } else {
        // exactly two equal, or (fallback) all different: try each point as the odd one
        for odd in 0..3 {
            let (a, b) = ((odd + 1) % 3, (odd + 2) % 3);
            if t[a] == t[b] || (t[0] != t[1] && t[1] != t[2] && t[0] != t[2]) {
                if let Some(r) = wedge(t[a], t[odd], odd) {
                    return r;
                }
            }
        }
    }
    // no texture rule: tile the first type that has a big tile, else grass
    let p = t
        .iter()
        .find_map(|&x| landtex::big_tile_page(x))
        .unwrap_or(0);
    (p, planar())
}

/// Fog shade s (0..255) of a steady fog value.
pub const FOG_SHADE: [u8; 8] = [255, 154, 95, 59, 32, 20, 9, 0];

/// Diffuse and specular vertex colours from the brightness index and the
/// displayed fog value (steady values).
fn vertex_colours(land: &Landscape, x: u32, y: u32) -> ([f32; 3], [f32; 3]) {
    let t = land.tile(x, y);
    let j = t.brightness() as usize;
    let fog = ((t.flags >> 3) & 7) as usize;
    const G: [u8; 8] = [0, 51, 76, 102, 127, 153, 178, 204];
    let base: [f32; 3] = match j {
        0 => [71.0, 36.0, 73.0],
        1..=7 => [G[j] as f32; 3],
        _ => [255.0; 3],
    };
    let diffuse = if fog == 0 {
        base
    } else {
        let m = (FOG_SHADE[fog] as f32).min(base[2]);
        base.map(|c| (c * m / 255.0).trunc())
    };
    const SPEC: [[f32; 3]; 7] = [
        [17.0, 0.0, 0.0],
        [26.0, 3.0, 0.0],
        [35.0, 12.0, 0.0],
        [44.0, 21.0, 0.0],
        [53.0, 30.0, 5.0],
        [61.0, 38.0, 14.0],
        [70.0, 47.0, 22.0],
    ];
    let spec = if j >= 9 {
        let k = 1.0 - fog as f32 / 7.0;
        SPEC[j - 9].map(|c| c * k)
    } else {
        [0.0; 3]
    };
    (diffuse.map(|c| c / 255.0), spec.map(|c| c / 255.0))
}

/// Cells per chunk side.
const CHUNK: u32 = 64;

struct Chunk {
    vbuf: wgpu::Buffer,
    count: u32,
    /// World-pixel bounds (x0, y0, x1, y1).
    bounds: [f32; 4],
}

/// The landscape in 64×64-cell chunks: only changed chunks are rebuilt and
/// only visible ones drawn.
pub struct LandscapeMesh {
    chunks: Vec<Chunk>,
    per_row: u32,
    #[allow(dead_code)]
    pub size: u32,
    /// The cells the chunks were built from (kept up to date per chunk as
    /// it is scanned).
    land: Landscape,
    /// Per chunk: the caller's change key when its cells were last scanned.
    scanned: Vec<u64>,
    /// Per chunk: a cell it is built from changed since it was built.
    dirty: Vec<bool>,
    /// Per chunk: scanned by the previous update (in or next to the view).
    near: Vec<bool>,
}

fn chunk_mesh(device: &wgpu::Device, land: &Landscape, cx: u32, cy: u32) -> Chunk {
    let s = land.size;
    let mut verts = Vec::with_capacity((CHUNK * CHUNK * 6) as usize);
    for y in cy * CHUNK..((cy + 1) * CHUNK).min(s - 1) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(s - 1) {
            // A (pointing up): odd T1→0, T3→2, T2→4; emitted T3, T2, T1
            triangle(
                land,
                x,
                [(x + 1, y + 1), (x, y + 1), (x, y)],
                [2, 4, 0],
                &mut verts,
            );
            // B (pointing down): odd T3→3, T1→5, T4→1; emitted T4, T3, T1
            triangle(
                land,
                x,
                [(x + 1, y), (x + 1, y + 1), (x, y)],
                [1, 3, 5],
                &mut verts,
            );
        }
    }
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for v in &verts {
        bounds[0] = bounds[0].min(v.pos[0]);
        bounds[1] = bounds[1].min(v.pos[1]);
        bounds[2] = bounds[2].max(v.pos[0]);
        bounds[3] = bounds[3].max(v.pos[1]);
    }
    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("landscape chunk"),
        contents: if verts.is_empty() {
            &[0u8; 32]
        } else {
            bytemuck::cast_slice(&verts)
        },
        usage: wgpu::BufferUsages::VERTEX,
    });
    Chunk {
        vbuf,
        count: verts.len() as u32,
        bounds,
    }
}

impl LandscapeMesh {
    pub fn new(device: &wgpu::Device, land: Landscape) -> Self {
        let s = land.size;
        let per_row = s.div_ceil(CHUNK);
        let chunks = (0..per_row * per_row)
            .map(|i| chunk_mesh(device, &land, i % per_row, i / per_row))
            .collect();
        let n = (per_row * per_row) as usize;
        Self {
            chunks,
            per_row,
            size: s,
            land,
            scanned: vec![UNSCANNED; n],
            dirty: vec![false; n],
            near: vec![false; n],
        }
    }

    /// Look at every chunk's cells again when it is next in view.
    pub fn rescan(&mut self) {
        self.scanned.fill(UNSCANNED);
    }

    /// Bring the chunks in view (`rect`, world pixels) up to date with the
    /// current cells (`tile(i)` per cell index). `key` changes whenever cells
    /// may have changed; chunks already scanned at an older key are scanned
    /// again only when `due` (the caller's throttle), chunks that just came
    /// near the view at once. Only the view's chunks and their right/lower
    /// neighbours (whose cells form the view chunks' border) are scanned:
    /// a full-map pass cost a phone several ms a frame in a busy game.
    /// Returns whether a throttled scan ran.
    pub fn update(&mut self, device: &wgpu::Device, rect: [f32; 4], key: u64, due: bool, mut tile: impl FnMut(usize) -> Tile) -> bool {
        let pr = self.per_row;
        let n = self.chunks.len();
        let visible: Vec<bool> = self.chunks.iter().map(|c| overlaps(c.bounds, rect)).collect();
        let mut near = vec![false; n];
        for i in (0..n).filter(|&i| visible[i]) {
            let (cx, cy) = (i as u32 % pr, i as u32 / pr);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if cx + dx < pr && cy + dy < pr {
                    near[((cy + dy) * pr + cx + dx) as usize] = true;
                }
            }
        }
        let mut throttled = false;
        for i in 0..n {
            if !near[i] || self.scanned[i] == key || !(due || !self.near[i] || self.scanned[i] == UNSCANNED) {
                continue;
            }
            throttled |= self.near[i] && self.scanned[i] != UNSCANNED;
            self.scanned[i] = key;
            let (cx, cy) = (i as u32 % pr, i as u32 / pr);
            let s = self.land.size;
            let cells = (cy * CHUNK..((cy + 1) * CHUNK).min(s))
                .flat_map(move |y| (cx * CHUNK..((cx + 1) * CHUNK).min(s)).map(move |x| (y * s + x) as usize));
            take_changes(&mut self.land, pr, cells, &mut tile, &mut self.dirty);
        }
        for i in 0..n {
            if visible[i] && self.dirty[i] {
                self.dirty[i] = false;
                let (cx, cy) = (i as u32 % pr, i as u32 / pr);
                self.chunks[i] = chunk_mesh(device, &self.land, cx, cy);
            }
        }
        self.near = near;
        throttled
    }
}

const UNSCANNED: u64 = u64::MAX;

fn overlaps(b: [f32; 4], r: [f32; 4]) -> bool {
    !(b[2] < r[0] || b[0] > r[2] || b[3] < r[1] || b[1] > r[3])
}

/// Copy the changed ones of `cells` into `land` and mark the chunks built
/// from them (`per_row`² chunks) in `dirty`.
fn take_changes(
    land: &mut Landscape,
    per_row: u32,
    cells: impl Iterator<Item = usize>,
    tile: &mut impl FnMut(usize) -> Tile,
    dirty: &mut [bool],
) {
    let s = land.size;
    let key = |t: &Tile| [t.height, t.terrain, t.sub, t.flags];
    for i in cells {
        let t = tile(i);
        let old = &mut land.tiles[i];
        if key(&t) != key(old) {
            *old = t;
            // a chunk reads its cells plus one row/column beyond them
            let (x, y) = (i as u32 % s, i as u32 / s);
            for cy in [y.saturating_sub(1) / CHUNK, y / CHUNK] {
                for cx in [x.saturating_sub(1) / CHUNK, x / CHUNK] {
                    dirty[(cy * per_row + cx) as usize] = true;
                }
            }
        }
    }
}

pub struct LandscapePipeline {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl LandscapePipeline {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        tex: &LandTextures,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("landscape.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let size = wgpu::Extent3d {
            width: tex.size,
            height: tex.size,
            depth_or_array_layers: tex.pages.len() as u32,
        };
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("landscape pages"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &tex.pages.concat(),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("landscape"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("landscape"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Float32x3, 4 => Float32x3],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            globals,
            bind,
        }
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &LandscapeMesh,
        view: [[f32; 4]; 4],
        visible: [f32; 4],
    ) {
        queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&view));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        for c in &mesh.chunks {
            let b = c.bounds;
            if c.count == 0
                || b[2] < visible[0]
                || b[0] > visible[2]
                || b[3] < visible[1]
                || b[1] > visible[3]
            {
                continue;
            }
            pass.set_vertex_buffer(0, c.vbuf.slice(..));
            pass.draw(0..c.count, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_cells_mark_their_chunks() {
        let size = 2 * CHUNK;
        let mut land = Landscape { size, tiles: vec![Tile::default(); (size * size) as usize] };
        let at = |x: u32, y: u32| (y * size + x) as usize;
        let changes = |land: &mut Landscape, raised: Vec<usize>| {
            let mut dirty = [false; 4];
            let mut tile = |i: usize| Tile { height: raised.contains(&i) as u8, ..Tile::default() };
            take_changes(land, 2, 0..(size * size) as usize, &mut tile, &mut dirty);
            dirty
        };
        assert_eq!(changes(&mut land, vec![]), [false; 4]);
        // inside chunk 0
        assert_eq!(changes(&mut land, vec![at(5, 5)]), [true, false, false, false]);
        // back to flat: chunk 0 again
        assert_eq!(changes(&mut land, vec![]), [true, false, false, false]);
        // the first cell of chunk 3 is the border of chunks 0, 1 and 2 too
        assert_eq!(changes(&mut land, vec![at(CHUNK, CHUNK)]), [true; 4]);
        assert_eq!(land.tiles[at(CHUNK, CHUNK)].height, 1);
        // unchanged: nothing to rebuild
        assert_eq!(changes(&mut land, vec![at(CHUNK, CHUNK)]), [false; 4]);
    }
}
