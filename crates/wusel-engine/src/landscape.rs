//! Textured landscape: two triangles per map quad, textures chosen per
//! triangle from the ground types of its corners.

use bytemuck::{Pod, Zeroable};
use std::sync::mpsc::{Receiver, TryRecvError};
use wusel_formats::landtex::{self, LandTextures};
use wusel_formats_hd::ground;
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
    let types = paths(pts.map(|(x, y)| shown(land.tile(x, y))));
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

/// The ground of a corner as it is drawn: paths only where somebody looks, in the fog
/// there is grass.
fn shown(t: Tile) -> u8 {
    let fog = usize::from((t.flags >> 3) & 7);
    if matches!(t.terrain, DUSTY | PAVED) && FOG_SHADE[fog] <= 59 { GRASS } else { t.terrain }
}

/// Both kinds of paths in one triangle: all of it is paved. There are no pictures in which
/// one runs into the other.
fn paths(t: [u8; 3]) -> [u8; 3] {
    if t.contains(&PAVED) { t.map(|g| if g == DUSTY { PAVED } else { g }) } else { t }
}

const GRASS: u8 = 16;
const DUSTY: u8 = 28;
const PAVED: u8 = 29;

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

/// So many chunks are ready at once, as many as a map of 1024×1024 has (about
/// a megabyte each). Larger land is built where somebody looks.
const KEPT: usize = 256;
/// So many chunks that have been in view before are looked at again in one picture. An ordinary view
/// has fewer. Far zoomed out there are hundreds: all at once would be a jolt, so they follow each
/// other without a pause.
const AT_ONCE: usize = 24;

struct Chunk {
    /// The triangles and their number; `None`: not built, or put away.
    mesh: Option<(wgpu::Buffer, u32)>,
    /// World-pixel bounds (x0, y0, x1, y1).
    bounds: [f32; 4],
    /// When it was last in view, as [`LandscapeMesh::time`] counts.
    seen: u64,
}

/// The landscape in 64×64-cell chunks: only changed chunks are rebuilt and
/// only visible ones drawn.
pub struct LandscapeMesh {
    chunks: Vec<Chunk>,
    per_row: u32,
    /// The cells the chunks were built from (kept up to date per chunk as
    /// it is scanned).
    land: Landscape,
    /// Per chunk: the caller's change key when its cells were last scanned.
    scanned: Vec<u64>,
    /// Per chunk: a cell it is built from changed since it was built.
    dirty: Vec<bool>,
    /// Per chunk: scanned by the previous update (in or next to the view).
    near: Vec<bool>,
    /// The chunk whose turn it is to be looked at again.
    turn: usize,
    /// Counts the views.
    time: u64,
}

/// What a chunk takes up, without its triangles.
fn chunk_bounds(land: &Landscape, cx: u32, cy: u32) -> [f32; 4] {
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let end = |c: u32, side: u32| ((c + 1) * CHUNK).min(side.saturating_sub(1));
    for y in cy * CHUNK..=end(cy, land.h) {
        for x in cx * CHUNK..=end(cx, land.w) {
            let [px, py] = point_pos(x, y, land.tile(x, y).height);
            bounds = [bounds[0].min(px), bounds[1].min(py), bounds[2].max(px), bounds[3].max(py)];
        }
    }
    bounds
}

fn chunk_mesh(device: &wgpu::Device, land: &Landscape, cx: u32, cy: u32) -> Chunk {
    let mut verts = Vec::with_capacity((CHUNK * CHUNK * 6) as usize);
    for y in cy * CHUNK..((cy + 1) * CHUNK).min(land.h - 1) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(land.w - 1) {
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
    Chunk { mesh: Some((vbuf, verts.len() as u32)), bounds, seen: 0 }
}

impl LandscapeMesh {
    pub fn new(device: &wgpu::Device, land: Landscape) -> Self {
        let per_row = land.w.div_ceil(CHUNK);
        let count = per_row * land.h.div_ceil(CHUNK);
        let chunk = |i: u32| {
            let (cx, cy) = (i % per_row, i / per_row);
            match count as usize <= KEPT {
                true => chunk_mesh(device, &land, cx, cy),
                false => Chunk { mesh: None, bounds: chunk_bounds(&land, cx, cy), seen: 0 },
            }
        };
        let chunks = (0..count).map(chunk).collect::<Vec<_>>();
        let n = chunks.len();
        Self {
            chunks,
            per_row,
            land,
            scanned: vec![UNSCANNED; n],
            dirty: vec![false; n],
            near: vec![false; n],
            turn: 0,
            time: 0,
        }
    }

    /// Take over these cells: for whoever knows what has changed. Then
    /// `rebuild` takes the place of `update`.
    pub fn change(&mut self, cells: impl Iterator<Item = usize>, mut tile: impl FnMut(usize) -> Tile) {
        take_changes(&mut self.land, self.per_row, cells, &mut tile, &mut self.dirty);
    }

    /// Look at every chunk's cells again when it is next in view.
    pub fn rescan(&mut self) {
        self.scanned.fill(UNSCANNED);
    }

    /// Bring the chunks in view (`parts` of the map, world pixels) up to date with the
    /// current cells (`tile(i)` per cell index). `key` changes whenever cells
    /// may have changed; chunks already scanned at an older key are scanned
    /// again only when `due` (the caller's throttle), chunks that just came
    /// near the view at once. Only the view's chunks and their right/lower
    /// neighbours (whose cells form the view chunks' border) are scanned:
    /// a full-map pass cost a phone several ms a frame in a busy game.
    /// Far zoomed out only [`AT_ONCE`] of them are in each picture, one after the other.
    /// Returns whether a throttled scan ran, and none is left.
    pub fn update(&mut self, device: &wgpu::Device, parts: &[[f32; 4]], key: u64, due: bool, mut tile: impl FnMut(usize) -> Tile) -> bool {
        let pr = self.per_row;
        let n = self.chunks.len();
        let rows = n as u32 / pr;
        let mut visible = vec![false; n];
        for &rect in parts {
            visible.iter_mut().zip(self.visible(rect)).for_each(|(v, here)| *v |= here);
        }
        let mut near = vec![false; n];
        for i in (0..n).filter(|&i| visible[i]) {
            let (cx, cy) = (i as u32 % pr, i as u32 / pr);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if cx + dx < pr && cy + dy < rows {
                    near[((cy + dy) * pr + cx + dx) as usize] = true;
                }
            }
        }
        let (mut scanned, mut next) = (0, None);
        // (each has its turn, also if the land changes from picture to picture)
        for i in (self.turn..n).chain(0..self.turn) {
            let again = self.near[i] && self.scanned[i] != UNSCANNED;
            if !near[i] || self.scanned[i] == key || again && !due {
                continue;
            }
            if again && scanned == AT_ONCE {
                next = next.or(Some(i));
                continue;
            }
            scanned += usize::from(again);
            self.scanned[i] = key;
            let (cx, cy) = (i as u32 % pr, i as u32 / pr);
            let (w, h) = (self.land.w, self.land.h);
            let cells = (cy * CHUNK..((cy + 1) * CHUNK).min(h))
                .flat_map(move |y| (cx * CHUNK..((cx + 1) * CHUNK).min(w)).map(move |x| (y * w + x) as usize));
            take_changes(&mut self.land, pr, cells, &mut tile, &mut self.dirty);
        }
        self.rebuild_these(device, &visible);
        self.near = near;
        self.turn = next.unwrap_or(0);
        scanned > 0 && next.is_none()
    }

    /// Build the chunks in view (`rect`, world pixels) again whose cells have
    /// changed.
    pub fn rebuild(&mut self, device: &wgpu::Device, rect: [f32; 4]) {
        let visible = self.visible(rect);
        self.rebuild_these(device, &visible);
    }

    fn visible(&self, rect: [f32; 4]) -> Vec<bool> {
        self.chunks.iter().map(|c| overlaps(c.bounds, rect)).collect()
    }

    fn rebuild_these(&mut self, device: &wgpu::Device, which: &[bool]) {
        self.time += 1;
        for i in (0..self.chunks.len()).filter(|&i| which[i]) {
            if self.dirty[i] || self.chunks[i].mesh.is_none() {
                self.dirty[i] = false;
                let (cx, cy) = (i as u32 % self.per_row, i as u32 / self.per_row);
                self.chunks[i] = chunk_mesh(device, &self.land, cx, cy);
            }
            self.chunks[i].seen = self.time;
        }
        let kept = self.chunks.iter().filter(|c| c.mesh.is_some()).count();
        if kept > KEPT {
            // those nobody has seen for the longest time go first
            let mut old: Vec<usize> = (0..self.chunks.len()).filter(|&i| !which[i] && self.chunks[i].mesh.is_some()).collect();
            old.sort_unstable_by_key(|&i| self.chunks[i].seen);
            old.into_iter().take(kept - KEPT).for_each(|i| self.chunks[i].mesh = None);
        }
    }
}

const UNSCANNED: u64 = u64::MAX;

fn overlaps(b: [f32; 4], r: [f32; 4]) -> bool {
    !(b[2] < r[0] || b[0] > r[2] || b[3] < r[1] || b[1] > r[3])
}

/// Copy the changed ones of `cells` into `land` and mark the chunks built
/// from them (`per_row` chunks a row) in `dirty`.
fn take_changes(
    land: &mut Landscape,
    per_row: u32,
    cells: impl Iterator<Item = usize>,
    tile: &mut impl FnMut(usize) -> Tile,
    dirty: &mut [bool],
) {
    let w = land.w;
    let key = |t: &Tile| [t.height, t.terrain, t.sub, t.flags];
    for i in cells {
        let t = tile(i);
        let old = &mut land.tiles[i];
        if key(&t) != key(old) {
            *old = t;
            // a chunk reads its cells plus one row/column beyond them
            let (x, y) = (i as u32 % w, i as u32 / w);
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
    layout: wgpu::BindGroupLayout,
    /// The original ground.
    plain: (Pages, wgpu::BindGroup),
    /// The set it is from, and the one the map says.
    texture_set: u32,
    of_map: u32,
    /// A set that cannot be read.
    missing: Option<u32>,
    /// The HD ground asked for, and its textures once they are loaded.
    look: Option<ground::Look>,
    fine: Option<(Pages, wgpu::BindGroup)>,
    /// Counts the changes of `plain` and `fine`.
    version: u32,
    /// The HD ground that was shown before the one there is now: people go to
    /// and fro between two.
    before: Option<(ground::Look, Pages)>,
    coming: Option<Receiver<Option<Vec<Vec<u8>>>>>,
    /// Levels of the HD ground's pages that are never seen, see `seen_at`.
    leave_out: u32,
}

/// The sets of ground: of most maps, and of "The New World" (the second mission CD and the one
/// after it).
const FIRST_SET: u32 = 2;
const NEW_WORLD: u32 = 41;

/// The installation has both.
pub fn sets_to_choose() -> bool {
    static BOTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BOTH.get_or_init(|| wusel_formats::install::find().is_some_and(|d| d.join(format!("Gfx/{NEW_WORLD}.gh6")).is_file()))
}

/// The pages of a ground on the card.
#[derive(Clone)]
struct Pages {
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl Pages {
    /// `pages`: each with its `levels`, as shown values (not sRGB: the shader works with those).
    /// Smaller levels go with smooth pixels; the original has neither.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: u32, levels: u32, pages: &[Vec<u8>]) -> Self {
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("landscape pages"),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: pages.len() as u32 },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pages.concat(),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let (filter, between) = match levels {
            1 => (wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest),
            _ => (wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear),
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("landscape"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: between,
            // The ground lies flat: a step down the map has half the pixels of one to the side.
            // Without this the size that is right for the one is far too soft for the other.
            anisotropy_clamp: if levels > 1 { 2 } else { 1 },
            ..Default::default()
        });
        Self { view, sampler }
    }

    fn bind(&self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout, globals: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }
}

/// Levels of the HD ground's pages. More would mix the hexagons of the
/// border pages, which lie side by side.
const HD_LEVELS: u32 = 5;

/// The HD ground's pages from the files, each with its smaller levels, but
/// without the first `leave_out` of them.
fn hd_pages(look: ground::Look, leave_out: u32) -> Option<Vec<Vec<u8>>> {
    let ground = ground::Ground::open(crate::hd::folder()?, look).map_err(|e| log::warn!("HD ground: {e}")).ok()?;
    let page = |n: usize| {
        let mut p = ground.page(n).map_err(|e| log::warn!("HD ground: {e}")).ok()?;
        ground::fill_gaps(n, &mut p);
        let mut bytes = Vec::new();
        for level in 0..HD_LEVELS {
            if level >= leave_out {
                bytes.extend_from_slice(&p.rgba);
            }
            p = p.half();
        }
        Some(bytes)
    };
    // four at a time
    let part = |first: usize| (first..landtex::PAGES).step_by(4).map(page).collect::<Option<Vec<_>>>();
    let parts: Vec<_> = std::thread::scope(|s| {
        let running = [0, 1, 2, 3].map(|first| s.spawn(move || part(first)));
        running.into_iter().map(|t| t.join().ok().flatten()).collect()
    });
    let mut parts: Vec<_> = parts.into_iter().collect::<Option<Vec<_>>>()?.into_iter().map(Vec::into_iter).collect();
    (0..landtex::PAGES).map(|n| parts[n % 4].next()).collect()
}

impl LandscapePipeline {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        tex: &LandTextures,
        texture_set: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("landscape.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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
        let pages = Pages::new(device, queue, tex.size, 1, &tex.pages);
        let bind = pages.bind(device, &layout, &globals);
        Self {
            pipeline,
            globals,
            layout,
            plain: (pages, bind),
            texture_set,
            of_map: texture_set,
            missing: None,
            look: None,
            fine: None,
            version: 0,
            before: None,
            coming: None,
            leave_out: 0,
        }
    }

    /// It is never seen closer than this. A page has 64 pixels for a step of the map: whoever
    /// shows at most half as many does without the first level, three quarters of the memory.
    /// Before the first `update`.
    pub fn seen_at(&mut self, zoom: f32) {
        self.leave_out = u32::from(zoom * TILE_W * 8.0 <= (ground::PAGE / 2) as f32);
    }

    /// The ground the player wants on every map (`ground_set`), else the map's own. Before
    /// `update`, once per frame.
    pub fn choose(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let set = match crate::options::value("ground_set") {
            1 => FIRST_SET,
            2 => NEW_WORLD,
            _ => self.of_map,
        };
        if set == self.texture_set || self.missing == Some(set) {
            return;
        }
        let gfx = wusel_formats::install::find().map(|d| d.join("Gfx")).unwrap_or_default();
        match landtex::LandTextures::open(&gfx, set, true) {
            Ok(t) => {
                let pages = Pages::new(device, queue, t.size, 1, &t.pages);
                let bind = pages.bind(device, &self.layout, &self.globals);
                (self.plain, self.texture_set) = ((pages, bind), set);
                self.version += 1;
            }
            Err(e) => {
                log::warn!("ground {set}: {e}");
                self.missing = Some(set);
            }
        }
    }

    /// Once per frame: the HD ground, if the player wants it (`hd_ground`)
    /// and has it. The original is drawn until it is loaded.
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let look = match crate::options::value("hd_ground") {
            _ if crate::hd::folder().is_none() => None,
            1 => Some(ground::Look::of_map(self.texture_set)),
            2 => Some(ground::Look::Lava),
            3 => Some(ground::Look::Snow),
            _ => None,
        };
        if look != self.look {
            if let (Some(look), Some((pages, _))) = (self.look, &self.fine) {
                self.before = Some((look, pages.clone()));
            }
            self.look = look;
            let known = self.before.as_ref().filter(|b| Some(b.0) == look).map(|b| b.1.clone());
            let missing = look.filter(|_| known.is_none() && !crate::hd::no_room());
            self.show(device, known);
            self.coming = missing.and_then(|look| {
                let (send, coming) = std::sync::mpsc::channel();
                let leave_out = self.leave_out;
                let load = move || drop(send.send(hd_pages(look, leave_out)));
                std::thread::Builder::new().name("hd-ground".into()).spawn(load).ok().map(|_| coming)
            });
        }
        match self.coming.as_ref().map(|c| c.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(Some(pages))) => {
                self.show(device, Some(Pages::new(device, queue, ground::PAGE >> self.leave_out, HD_LEVELS - self.leave_out, &pages)));
            }
            Some(_) => {}
        }
        self.coming = None;
    }

    fn show(&mut self, device: &wgpu::Device, pages: Option<Pages>) {
        self.fine = pages.map(|p| {
            let bind = p.bind(device, &self.layout, &self.globals);
            (p, bind)
        });
        self.version += 1;
    }

    /// Draw the ground of another view of the same split screen, from the
    /// same textures.
    pub fn follow(&mut self, device: &wgpu::Device, first: &LandscapePipeline) {
        if self.version != first.version {
            let pages = first.plain.0.clone();
            let bind = pages.bind(device, &self.layout, &self.globals);
            (self.plain, self.texture_set) = ((pages, bind), first.texture_set);
            self.show(device, first.fine.as_ref().map(|f| f.0.clone()));
            self.version = first.version;
        }
    }

    /// The HD ground is still being loaded.
    pub fn loading(&self) -> bool {
        self.coming.is_some()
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
        pass.set_bind_group(0, self.fine.as_ref().map_or(&self.plain.1, |f| &f.1), &[]);
        for c in &mesh.chunks {
            let Some((vbuf, count)) = c.mesh.as_ref().filter(|m| m.1 > 0 && overlaps(c.bounds, visible)) else { continue };
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_cells_mark_their_chunks() {
        let size = 2 * CHUNK;
        let mut land = Landscape { w: size, h: size, tiles: vec![Tile::default(); (size * size) as usize] };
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

    #[test]
    fn paths_that_meet_are_paved() {
        assert_eq!(paths([DUSTY, PAVED, DUSTY]), [PAVED; 3]);
        assert_eq!(paths([DUSTY, GRASS, PAVED]), [PAVED, GRASS, PAVED]);
        assert_eq!(paths([DUSTY, GRASS, DUSTY]), [DUSTY, GRASS, DUSTY]);
        // in the fog of war there are none
        let tile = |terrain, fog: u8| Tile { terrain, flags: fog << 3, ..Tile::default() };
        assert_eq!([0, 2, 3, 6].map(|fog| shown(tile(DUSTY, fog))), [DUSTY, DUSTY, GRASS, GRASS]);
        assert_eq!(shown(tile(48, 6)), 48);
    }
}
