//! Textured landscape: two triangles per map quad, textures chosen per
//! triangle from the ground types of its corners.

use bytemuck::{Pod, Zeroable};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};
use wusel_formats::landtex::{self, Drawn, LandTextures};
use wusel_formats_hd::{ground, picture::Picture};
use wusel_formats::map::{Landscape, Tile};
use wgpu::util::DeviceExt;
use wusel_threads::pool;
use crate::far_ground::FarGround;
use crate::gpu::Gpu;

mod edges;
mod soft;
mod waves;
use edges::Edges;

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
struct Globals {
    view: [[f32; 4]; 4],
    /// 1 if pixels are mixed with those beside them.
    smooth: f32,
    /// How much there is to see of the edges between grounds, see [`edges::seen`].
    edges: f32,
    /// Where the waves are, and how much there is to see of them: [`waves::moment`], [`waves::seen`].
    moment: f32,
    waves: f32,
    /// See [`soft::waters`].
    waters: [[f32; 4]; 16],
    /// The mean colour of the open sea, and of a dark one.
    seas: [[f32; 4]; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    /// The page, and times 256 the cell on it (from 1 on; 0: the whole page, which repeats).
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

/// The corners of a triangle, and the wedge used when each of them is the odd one out.
type Corners = ([(u32, u32); 3], [usize; 3]);

/// The two triangles of a quad: A (pointing up; odd T1→0, T3→2, T2→4) with T3, T2, T1, and
/// B (pointing down; odd T3→3, T1→5, T4→1) with T4, T3, T1.
fn triangles(x: u32, y: u32) -> [Corners; 2] {
    [([(x + 1, y + 1), (x, y + 1), (x, y)], [2, 4, 0]), ([(x + 1, y), (x + 1, y + 1), (x, y)], [1, 3, 5])]
}

/// The page of a triangle, where on it, and the cell with this place (see [`Vertex::page`]).
fn look(land: &Landscape, quad_x: u32, pts: [(u32, u32); 3], odd_wedge: [usize; 3]) -> (u8, [[f32; 2]; 3], u8) {
    let types = paths(pts.map(|(x, y)| ground_shown(land.tile(x, y))));
    let (page, uvs, cell) = choose(types, quad_x, pts, odd_wedge);
    let dark = page < 22 && pts.iter().any(|&(x, y)| land.tile(x, y).dark_land());
    (if dark { page + 22 } else { page }, uvs, cell)
}

/// One map triangle, see [`triangles`].
fn triangle(
    land: &Landscape,
    quad_x: u32,
    pts: [(u32, u32); 3],
    odd_wedge: [usize; 3],
    out: &mut Vec<Vertex>,
) {
    let (page, uvs, cell) = look(land, quad_x, pts, odd_wedge);
    for (i, &(x, y)) in pts.iter().enumerate() {
        let h = land.tile(x, y).height;
        let lit = vertex_colours(land, x, y);
        out.push(Vertex {
            pos: point_pos(x, y, h),
            uv: uvs[i],
            page: u32::from(page) | u32::from(cell) << 8,
            diffuse: lit.0,
            spec: lit.1,
        });
    }
}

/// The ground of a corner as it is drawn: paths only where somebody looks, in the fog
/// there is grass.
fn ground_shown(t: Tile) -> u8 {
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
) -> (u8, [[f32; 2]; 3], u8) {
    let planar = || pts.map(|(x, y)| planar_uv(x, y));
    // (both kinds of triangles name their corners clockwise)
    match landtex::picture(t, true) {
        Drawn::Seamless(page) => (page, planar(), 0),
        Drawn::Border(tr, odd) => {
            let cy = tr.cell_y + u8::from(tr.alt_row && quad_x % 2 == 1);
            (tr.page, wedge_uvs(tr.cell_x, cy, odd_wedge[odd]), 1 + cy * 4 + tr.cell_x)
        }
    }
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
pub(crate) const CHUNK: u32 = 64;

/// So many chunks are ready at once, as many as a map of 1024×1024 has (about
/// a megabyte each). Larger land is built where somebody looks.
const KEPT: usize = 256;
/// So many chunks that have been in view before are looked at again in one picture. An ordinary view
/// has fewer. Far zoomed out there are hundreds: all at once would be a jolt, so they follow each
/// other without a pause.
const AT_ONCE: usize = 24;

/// So many chunks are built for one picture while there is something else to show.
const BESIDES: usize = 32;

/// Whether the triangles of a part of the land are needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    All,
    /// Little by little: until they are there it is shown as from far away.
    Soon,
    /// It is seen from far away ([`LandscapePipeline::paint`]).
    Nothing,
}

/// What is out of date in a chunk's triangles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Old {
    /// One bit for each of its rows.
    rows: u64,
    /// The same for the edges between grounds ([`edges`]): these look farther around.
    edges: u64,
    /// The same for the waves, which look farther still.
    waves: u64,
    /// Some of it was higher or lower before.
    moved: bool,
    /// Some of it has become water, or is none any more.
    water: bool,
}

impl Old {
    fn is_there(self) -> bool {
        self.rows | self.edges | self.waves != 0
    }

    /// The rows that follow each other, first and behind the last.
    fn runs(mut rows: u64) -> Vec<(u32, u32)> {
        let (mut from, mut runs) = (0, Vec::new());
        while rows != 0 {
            let first = rows.trailing_zeros();
            let long = (rows >> first).trailing_ones();
            runs.push((from + first, from + first + long));
            from += first + long;
            rows = rows.checked_shr(first + long).unwrap_or(0);
        }
        runs
    }
}

struct Chunk {
    /// The triangles and their number, those of its edges, the soft ground over them, and the waves; `None`: not built,
    /// or put away.
    mesh: Option<(wgpu::Buffer, u32, Edges, Edges, Edges)>,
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
    /// Grounds go over into each other, see [`soft`], and there are waves on the water.
    soft: bool,
    /// Which water has waves, see [`waves::seas`]; empty: none.
    seas: Vec<bool>,
    /// Per chunk: the caller's change key when its cells were last scanned.
    scanned: Vec<u64>,
    /// Per chunk: which cells it is built from changed since it was built, and whether any did since it was
    /// painted as it looks from far away.
    dirty: Vec<Old>,
    dirty_far: Vec<bool>,
    /// All chunks that were wanted last are there.
    whole: bool,
    /// Per chunk: scanned by the previous update (in or next to the view).
    near: Vec<bool>,
    /// The chunk whose turn it is to be looked at again.
    turn: usize,
    /// Counts the views.
    time: u64,
    /// Where it looks different since somebody asked last, in world pixels.
    changed: Vec<[f32; 4]>,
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

/// The triangles of some rows of a chunk, and what they take up. Every cell has its place among those of the chunk.
fn rows(land: &Landscape, cx: u32, cy: u32, (first, end): (u32, u32)) -> (Vec<Vertex>, [f32; 4]) {
    let mut verts = Vec::with_capacity(((end - first) * CHUNK * 6) as usize);
    for y in cy * CHUNK + first..(cy * CHUNK + end).min(land.h - 1) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(land.w - 1) {
            for (pts, odd_wedge) in triangles(x, y) {
                triangle(land, x, pts, odd_wedge, &mut verts);
            }
        }
    }
    let bounds = verts.iter().fold(NOWHERE, |b, v| both(b, [v.pos[0], v.pos[1], v.pos[0], v.pos[1]]));
    (verts, bounds)
}

/// The soft ground over some rows of a chunk, if there is any.
fn soft_rows(land: &Landscape, cx: u32, cy: u32, run: (u32, u32), soft: bool) -> (Vec<soft::Soft>, Vec<u32>) {
    if soft { soft::rows(land, cx, cy, run) } else { (Vec::new(), vec![0; (run.1 - run.0) as usize]) }
}

/// What some rows of a chunk take up.
fn place_of(land: &Landscape, cx: u32, cy: u32, (first, end): (u32, u32)) -> [f32; 4] {
    let mut place = NOWHERE;
    for y in cy * CHUNK + first..=(cy * CHUNK + end).min(land.h - 1) {
        for x in cx * CHUNK..=((cx + 1) * CHUNK).min(land.w - 1) {
            let [px, py] = point_pos(x, y, land.tile(x, y).height);
            place = both(place, [px, py, px, py]);
        }
    }
    place
}

const NOWHERE: [f32; 4] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];

/// What both of them take up.
fn both(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn chunk_mesh(device: &wgpu::Device, land: &Landscape, cx: u32, cy: u32, soft: bool, seas: &[bool]) -> Chunk {
    let all = (0, CHUNK);
    let (verts, bounds) = rows(land, cx, cy, all);
    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("landscape chunk"),
        contents: if verts.is_empty() {
            &[0u8; 32]
        } else {
            bytemuck::cast_slice(&verts)
        },
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
    });
    let (edges, over) = (Edges::new(device, edges::rows(land, cx, cy, all, soft)), Edges::new(device, soft_rows(land, cx, cy, all, soft)));
    let waves = Edges::new(device, waves::rows(land, seas, cx, cy, all));
    Chunk { mesh: Some((vbuf, verts.len() as u32, edges, over, waves)), bounds, seen: 0 }
}

impl LandscapeMesh {
    /// `soft`: see [`LandscapePipeline::soft`].
    pub fn new(device: &wgpu::Device, land: Landscape, soft: bool) -> Self {
        let per_row = land.w.div_ceil(CHUNK);
        let count = per_row * land.h.div_ceil(CHUNK);
        let seas = if soft { waves::seas(&land) } else { Vec::new() };
        let chunk = |i: usize| {
            let (cx, cy) = (i as u32 % per_row, i as u32 / per_row);
            match count as usize <= KEPT {
                true => chunk_mesh(device, &land, cx, cy, soft, &seas),
                false => Chunk { mesh: None, bounds: chunk_bounds(&land, cx, cy), seen: 0 },
            }
        };
        let chunks = pool::map(count as usize, chunk);
        let n = chunks.len();
        Self {
            chunks,
            per_row,
            land,
            soft,
            seas,
            scanned: vec![UNSCANNED; n],
            dirty: vec![Old::default(); n],
            dirty_far: vec![false; n],
            whole: false,
            near: vec![false; n],
            turn: 0,
            time: 0,
            changed: Vec::new(),
        }
    }

    /// Whether grounds go over into each other ([`LandscapePipeline::soft`]), before `update` or `rebuild`: all is made
    /// anew if that is another than before.
    pub fn soften(&mut self, soft: bool) {
        if self.soft != soft {
            self.soft = soft;
            self.seas = if soft { waves::seas(&self.land) } else { Vec::new() };
            self.chunks.iter_mut().for_each(|c| c.mesh = None);
            self.dirty.fill(Old::default());
        }
    }

    /// Take over these cells: for whoever knows what has changed. Then
    /// `rebuild` takes the place of `update`.
    pub fn change(&mut self, cells: impl Iterator<Item = usize>, mut tile: impl FnMut(usize) -> Tile) {
        take_changes(&mut self.land, self.per_row, cells, &mut tile, &mut self.dirty, &mut self.dirty_far);
    }

    /// The places in view that look different since the last time.
    pub fn take_changed(&mut self) -> Vec<[f32; 4]> {
        std::mem::take(&mut self.changed)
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
    /// Returns whether a throttled scan ran, and none is left. `first`: what the first of the parts
    /// needs, the others need all.
    pub fn update(&mut self, gpu: &Gpu, parts: &[[f32; 4]], first: Needs, key: u64, due: bool, mut tile: impl FnMut(usize) -> Tile) -> bool {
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
            take_changes(&mut self.land, pr, cells, &mut tile, &mut self.dirty, &mut self.dirty_far);
        }
        self.time += 1;
        if first != Needs::All {
            let mut others = vec![false; n];
            for &rect in parts.iter().skip(1) {
                others.iter_mut().zip(self.visible(rect)).for_each(|(v, here)| *v |= here);
            }
            self.rebuild_these(gpu, &others, usize::MAX);
        }
        match first {
            Needs::All => self.rebuild_these(gpu, &visible, usize::MAX),
            Needs::Soon => self.rebuild_these(gpu, &visible, BESIDES),
            // (what has changed since is to be made anew anyway: whoever comes nearer sees the land as from
            // far away until then, and not as it once was)
            Needs::Nothing => {
                let old = self.chunks.iter_mut().zip(&mut self.dirty).filter(|(_, dirty)| dirty.is_there());
                // (which water is a sea is still to be looked at)
                old.for_each(|(chunk, dirty)| (chunk.mesh, *dirty) = (None, Old { water: dirty.water, ..Old::default() }));
            }
        }
        let there = |(chunk, wanted): (&Chunk, &bool)| !wanted || chunk.mesh.is_some();
        self.whole = self.chunks.iter().zip(&visible).all(there);
        self.near = near;
        self.turn = next.unwrap_or(0);
        scanned > 0 && next.is_none()
    }

    /// Build the chunks in view (`rect`, world pixels) again whose cells have
    /// changed.
    pub fn rebuild(&mut self, gpu: &Gpu, rect: [f32; 4]) {
        let visible = self.visible(rect);
        self.time += 1;
        self.rebuild_these(gpu, &visible, usize::MAX);
    }

    /// All triangles are there for what was in view in the last update.
    pub fn is_whole(&self) -> bool {
        self.whole
    }

    /// The chunks in this part, row by row.
    fn numbers(&self, rect: [f32; 4]) -> impl Iterator<Item = usize> {
        self.chunks.iter().enumerate().filter(move |(_, c)| overlaps(c.bounds, rect)).map(|(n, _)| n)
    }

    fn visible(&self, rect: [f32; 4]) -> Vec<bool> {
        self.chunks.iter().map(|c| overlaps(c.bounds, rect)).collect()
    }

    /// A lake may have become a part of the sea, or the other way round.
    fn look_at_seas(&mut self) {
        if !self.dirty.iter().any(|d| d.water) {
            return;
        }
        self.dirty.iter_mut().for_each(|d| d.water = false);
        if !self.soft {
            return;
        }
        let seas = waves::seas(&self.land);
        for (i, _) in seas.iter().zip(&self.seas).enumerate().filter(|(_, (now, before))| now != before) {
            waves_change(&self.land, self.per_row, i as u32, &mut self.dirty);
        }
        self.seas = seas;
    }

    /// At most so many of them. Those that are there get only the rows that are out of date: in a town somebody
    /// treads a path or the fog moves in every one of them all the time.
    fn rebuild_these(&mut self, gpu: &Gpu, which: &[bool], most: usize) {
        self.look_at_seas();
        let wanted = |i: &usize| which[*i];
        // (the missing ones first: others may change all the time)
        let missing = (0..self.chunks.len()).filter(wanted).filter(|&i| self.chunks[i].mesh.is_none());
        let changed = (0..self.chunks.len()).filter(wanted).filter(|&i| self.chunks[i].mesh.is_some() && self.dirty[i].is_there());
        let todo: Vec<usize> = missing.chain(changed).take(most).collect();
        enum Made {
            Whole(Chunk),
            Rows(Vec<(u32, Vec<Vertex>, [f32; 4])>, Vec<edges::Run<edges::Edge>>, Vec<edges::Run<soft::Soft>>, Vec<edges::Run<waves::Wave>>),
        }
        // (some at a time, so that they need not all be in memory twice)
        for some in todo.chunks(64) {
            let (land, per_row, chunks, dirty, soft, seas) = (&self.land, self.per_row, &self.chunks, &self.dirty, self.soft, &self.seas);
            let made = pool::map(some.len(), |n| {
                let (cx, cy) = (some[n] as u32 % per_row, some[n] as u32 / per_row);
                match chunks[some[n]].mesh.is_some() {
                    false => Made::Whole(chunk_mesh(&gpu.device, land, cx, cy, soft, seas)),
                    true => {
                        let old = dirty[some[n]];
                        let ground = Old::runs(old.rows).into_iter().map(|run| (run.0, rows(land, cx, cy, run))).map(|(y, (v, b))| (y, v, b));
                        let edges = Old::runs(old.edges).into_iter().map(|run| (run.0, edges::rows(land, cx, cy, run, soft))).map(|(y, (v, e))| (y, v, e));
                        // (shares change as far around as edges do)
                        let over = Old::runs(old.edges).into_iter().map(|run| (run.0, soft_rows(land, cx, cy, run, soft))).map(|(y, (v, e))| (y, v, e));
                        // (light and height change them, too)
                        let waves = Old::runs(old.rows | old.waves).into_iter().map(|run| (run.0, waves::rows(land, seas, cx, cy, run))).map(|(y, (v, e))| (y, v, e));
                        Made::Rows(ground.collect(), edges.collect(), over.collect(), waves.collect())
                    }
                }
            });
            for (&i, made) in some.iter().zip(made) {
                let old = std::mem::take(&mut self.dirty[i]);
                match made {
                    Made::Whole(chunk) => self.chunks[i] = chunk,
                    Made::Rows(runs, edges, over, waves) => {
                        let chunk = &mut self.chunks[i];
                        let wide = CHUNK.min(self.land.w - 1 - i as u32 % self.per_row * CHUNK);
                        let mut place = if old.moved { chunk.bounds } else { NOWHERE };
                        for (first, verts, bounds) in runs.iter().filter(|r| !r.1.is_empty()) {
                            let at = u64::from(first * wide * 6) * size_of::<Vertex>() as u64;
                            chunk.mesh.iter().for_each(|m| gpu.queue.write_buffer(&m.0, at, bytemuck::cast_slice(verts)));
                            place = both(place, *bounds);
                        }
                        let (cx, cy) = (i as u32 % self.per_row, i as u32 / self.per_row);
                        if let Some(m) = chunk.mesh.as_mut().filter(|m| !m.2.take(&gpu.queue, &edges)) {
                            m.2 = Edges::new(&gpu.device, edges::rows(&self.land, cx, cy, (0, CHUNK), self.soft));
                        }
                        if let Some(m) = chunk.mesh.as_mut().filter(|m| !m.3.take(&gpu.queue, &over)) {
                            m.3 = Edges::new(&gpu.device, soft_rows(&self.land, cx, cy, (0, CHUNK), self.soft));
                        }
                        if let Some(m) = chunk.mesh.as_mut().filter(|m| !m.4.take(&gpu.queue, &waves)) {
                            m.4 = Edges::new(&gpu.device, waves::rows(&self.land, &self.seas, cx, cy, (0, CHUNK)));
                        }
                        if old.edges != old.rows {
                            place = Old::runs(old.edges).into_iter().fold(place, |p, run| both(p, place_of(&self.land, cx, cy, run)));
                        }
                        if place != NOWHERE {
                            chunk.bounds = both(chunk.bounds, place);
                            self.changed.push(place);
                        }
                    }
                }
            }
        }
        (0..self.chunks.len()).filter(wanted).for_each(|i| self.chunks[i].seen = self.time);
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
/// from them (`per_row` chunks a row) in `dirty` and `far`.
fn take_changes(
    land: &mut Landscape,
    per_row: u32,
    cells: impl Iterator<Item = usize>,
    tile: &mut impl FnMut(usize) -> Tile,
    dirty: &mut [Old],
    far: &mut [bool],
) {
    let w = land.w;
    let key = |t: &Tile| [t.height, t.terrain, t.sub, t.flags];
    for i in cells {
        let t = tile(i);
        let old = &mut land.tiles[i];
        if key(&t) != key(old) {
            let moved = t.height != old.height;
            let other = ground_shown(t) != ground_shown(*old) || t.dark_land() != old.dark_land() || t.terrain != old.terrain;
            let (waves, water) = (waves::differ(t, *old), waves::is_water(t) != waves::is_water(*old));
            *old = t;
            // a chunk reads its cells plus one row/column beyond them
            let (x, y) = (i as u32 % w, i as u32 / w);
            for row in [y.saturating_sub(1), y] {
                for cx in [x.saturating_sub(1) / CHUNK, x / CHUNK] {
                    let n = (row / CHUNK * per_row + cx) as usize;
                    dirty[n].rows |= 1 << (row % CHUNK);
                    dirty[n].edges |= 1 << (row % CHUNK);
                    dirty[n].moved |= moved;
                    far[n] = true;
                }
            }
            // (an edge looks at the triangles beside those that meet at its corners, and the soft ground from far away
            // nearly as far)
            for row in (y.saturating_sub(3)..=(y + 2).min(land.h - 1)).filter(|_| other) {
                for cx in [x.saturating_sub(3) / CHUNK, (x + 2).min(w - 1) / CHUNK] {
                    let n = (row / CHUNK * per_row + cx) as usize;
                    dirty[n].edges |= 1 << (row % CHUNK);
                    far[n] = true;
                }
            }
            if waves {
                waves_change(land, per_row, i as u32, dirty);
                dirty[(y / CHUNK * per_row + x / CHUNK) as usize].water |= water;
            }
        }
    }
}

/// The waves around a cell are others than before.
fn waves_change(land: &Landscape, per_row: u32, cell: u32, dirty: &mut [Old]) {
    let ([top, bottom], across) = (waves::reach(cell / land.w, land.h), waves::reach(cell % land.w, land.w));
    for row in top..=bottom {
        for x in across {
            dirty[(row / CHUNK * per_row + x / CHUNK) as usize].waves |= 1 << (row % CHUNK);
        }
    }
}

pub struct LandscapePipeline {
    /// What it draws into.
    pub(crate) format: wgpu::TextureFormat,
    /// The land as it is drawn from far away, once somebody was there.
    far: Option<FarGround>,
    pipeline: wgpu::RenderPipeline,
    /// Draws the edges between grounds over it.
    edges: wgpu::RenderPipeline,
    /// Draws the soft ground over both, and whether somebody wants to see it.
    over: wgpu::RenderPipeline,
    soft: bool,
    /// Draws the waves over all of it.
    waves: wgpu::RenderPipeline,
    /// What makes them uneven.
    noise: wgpu::BindGroup,
    globals: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    /// The original ground.
    plain: (Pages, wgpu::BindGroup),
    /// Which one it is, and the one the map says.
    shown: ground::Look,
    of_map: ground::Look,
    /// What the player wants to see, of the originals or in HD.
    wanted: ground::Look,
    /// One that cannot be read.
    missing: Option<ground::Look>,
    /// The HD ground asked for, and its textures once they are loaded.
    look: Option<ground::Look>,
    fine: Option<(Pages, wgpu::BindGroup)>,
    /// Counts the changes of `plain` and `fine`.
    version: u32,
    /// The HD ground that was shown before the one there is now: people go to
    /// and fro between two.
    before: Option<(ground::Look, Pages)>,
    coming: Option<Receiver<Option<Pages>>>,
    /// Levels of the HD ground's pages that are never seen, see `seen_at`.
    leave_out: u32,
}

/// The installation has both sets of ground.
pub fn sets_to_choose() -> bool {
    static BOTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BOTH.get_or_init(|| wusel_formats::install::find().is_some_and(|d| d.join(format!("Gfx/{}.gh6", landtex::NEW_WORLD)).is_file()))
}

/// The originals' ground, from the folder `Gfx` of the game.
fn originals(gfx: &std::path::Path, look: ground::Look) -> wusel_formats::Result<LandTextures> {
    match look {
        ground::Look::Old => LandTextures::open(gfx, landtex::FIRST_SET, true),
        ground::Look::Lava => LandTextures::open(gfx, landtex::NEW_WORLD, true),
        ground::Look::Snow => LandTextures::new_world_with_snow(gfx, true),
    }
}

/// The pages of a ground on the card.
#[derive(Clone)]
struct Pages {
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// The same from far away.
    means: Arc<Means>,
    /// Pixels are mixed with those beside them.
    smooth: bool,
    /// See [`soft::waters`].
    waters: [[f32; 4]; 16],
    /// See [`Globals::seas`].
    seas: [[f32; 4]; 2],
}

/// Parts of a page side by side whose mean colour is known.
const PARTS: usize = 16;

/// The ground's pages from far away: the mean colours of small parts of each, as shown values.
pub(crate) struct Means(Vec<[[f32; 3]; PARTS * PARTS]>);

impl Means {
    /// `pages`: each `size` pixels wide and high, the first `size`² of what it has.
    fn of(size: u32, pages: &[Vec<u8>]) -> Self {
        Self(pool::map(pages.len(), |n| {
            let mut page = Picture { width: size, height: size, rgba: pages[n][..(size * size * 4) as usize].to_vec() };
            // (what lies between the hexagons is never seen)
            ground::fill_gaps(n, &mut page);
            let part = (size as usize / PARTS).max(1);
            std::array::from_fn(|i| {
                let (x0, y0) = (i % PARTS * part, i / PARTS * part);
                let mut sum = [0.0; 3];
                for y in y0..y0 + part {
                    for p in page.rgba[(y * size as usize + x0) * 4..][..part * 4].chunks_exact(4) {
                        (0..3).for_each(|c| sum[c] += light(p[c]));
                    }
                }
                sum.map(|s| f32::from(shown(s / (part * part) as f32)) / 255.0)
            })
        }))
    }

    fn at(&self, page: u8, [u, v]: [f32; 2]) -> [f32; 3] {
        let part = |c: f32| (c.rem_euclid(1.0) * PARTS as f32) as usize % PARTS;
        self.0.get(usize::from(page)).map_or([0.0; 3], |p| p[part(v) * PARTS + part(u)])
    }

    /// Of a whole page.
    fn page(&self, page: usize) -> [f32; 4] {
        let Some(parts) = self.0.get(page) else { return [0.0; 4] };
        let mean = |c: usize| parts.iter().map(|p| p[c]).sum::<f32>() / parts.len() as f32;
        [mean(0), mean(1), mean(2), 1.0]
    }

    /// Of a triangle on a page.
    fn triangle(&self, page: u8, uvs: [[f32; 2]; 3]) -> [f32; 3] {
        let middle: [f32; 2] = std::array::from_fn(|c| (uvs[0][c] + uvs[1][c] + uvs[2][c]) / 3.0);
        let mut sum = self.at(page, middle);
        for corner in uvs {
            let here = self.at(page, std::array::from_fn(|c| (corner[c] + middle[c]) / 2.0));
            (0..3).for_each(|c| sum[c] += here[c]);
        }
        sum.map(|s| s / 4.0)
    }
}

/// Linear light of a shown value.
pub(crate) fn light(shown: u8) -> f32 {
    static LIGHT: OnceLock<[f32; 256]> = OnceLock::new();
    LIGHT.get_or_init(|| {
        std::array::from_fn(|v| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
    })[usize::from(shown)]
}

/// The shown value of linear light.
pub(crate) fn shown(light: f32) -> u8 {
    const STEPS: usize = 8192;
    static SHOWN: OnceLock<Vec<u8>> = OnceLock::new();
    let all = SHOWN.get_or_init(|| {
        let of = |n: usize| {
            let l = n as f32 / STEPS as f32;
            let v = if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
            (v * 255.0).round() as u8
        };
        (0..=STEPS).map(of).collect()
    });
    all[((light * STEPS as f32).round() as usize).min(STEPS)]
}

/// Tells what colour the cells of a map have from far away.
pub(crate) struct Ground<'a> {
    land: &'a Landscape,
    means: &'a Means,
    /// Grounds go over into each other, see [`soft`].
    soft: bool,
    /// The light of each brightness and fog, once it has been asked for.
    lit: Vec<Option<Lit>>,
}

/// Diffuse and specular colour.
type Lit = ([f32; 3], [f32; 3]);

impl<'a> Ground<'a> {
    pub fn new(land: &'a Landscape, means: &'a Means, soft: bool) -> Self {
        Self { land, means, soft, lit: vec![None; 256] }
    }

    fn lit(&mut self, x: u32, y: u32) -> Lit {
        let t = self.land.tile(x, y);
        let n = usize::from(t.brightness() << 3 | (t.flags >> 3) & 7);
        *self.lit[n].get_or_insert_with(|| vertex_colours(self.land, x, y))
    }

    /// The two triangles between this point of the map and the next ones, as a shown colour.
    pub fn cell(&mut self, x: u32, y: u32) -> [u8; 3] {
        // (there are none beyond the last points)
        let (x, y) = (x.min(self.land.w - 2), y.min(self.land.h - 2));
        let mut sum = [0.0; 3];
        for (pts, odd_wedge) in triangles(x, y) {
            let (page, uvs, cell) = look(self.land, x, pts, odd_wedge);
            let between = (self.soft && cell > 0).then(|| soft::colour(self.land, self.means, pts)).flatten();
            let colour = between.unwrap_or_else(|| self.means.triangle(page, uvs));
            let lit = pts.map(|(x, y)| self.lit(x, y));
            for c in 0..3 {
                let (diffuse, spec) = lit.iter().fold((0.0, 0.0), |sum, l| (sum.0 + l.0[c] / 3.0, sum.1 + l.1[c] / 3.0));
                sum[c] += light_of((colour[c] * diffuse + spec).clamp(0.0, 1.0));
            }
        }
        sum.map(|s| shown(s / 2.0))
    }
}

fn light_of(shown: f32) -> f32 {
    light((shown * 255.0).round() as u8)
}

impl Pages {
    /// `pages`: each with its `levels`, as shown values (not sRGB: the shader works with those).
    /// Smaller levels go with smooth pixels; the original has neither.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: u32, levels: u32, pages: &[Vec<u8>]) -> Self {
        let means = Arc::new(Means::of(size, pages));
        // (the smaller levels are made of pages without gaps, the originals' have them still)
        let filled = |(n, page): (usize, &Vec<u8>)| {
            let mut page = Picture { width: size, height: size, rgba: page.clone() };
            ground::fill_gaps(n, &mut page);
            page.rgba
        };
        let pixels = match levels {
            1 => pages.iter().enumerate().flat_map(filled).collect(),
            _ => pages.concat(),
        };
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
            &pixels,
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
        let seas = soft::SEAS.map(|page| means.page(page));
        Self { view, sampler, means, smooth: levels > 1, waters: soft::waters(size, pages), seas }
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
        ground::repair(n, &mut p);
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
        let shader = device.create_shader_module(match std::env::var("WUSEL_TRY_SHADER") {
            Ok(p) => wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(std::fs::read_to_string(p).unwrap().into()) },
            Err(_) => wgpu::include_wgsl!("landscape.wgsl"),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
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
        let (noise_layout, noise) = edges::noise(device, queue);
        let pipeline = |label, [vs, fs]: [&str; 2], groups: &[Option<&wgpu::BindGroupLayout>], blend, size: usize, attributes: &[wgpu::VertexAttribute]| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: size as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let edges = pipeline("landscape edges", ["vs_edges", "fs_edges"], &[Some(&layout), Some(&noise_layout)], Some(wgpu::BlendState::ALPHA_BLENDING), size_of::<edges::Edge>(), &edges::ATTRIBUTES);
        let over = pipeline("soft ground", ["vs_soft", "fs_soft"], &[Some(&layout), Some(&noise_layout)], Some(wgpu::BlendState::ALPHA_BLENDING), size_of::<soft::Soft>(), &soft::ATTRIBUTES);
        let waves = pipeline("waves", ["vs_waves", "fs_waves"], &[Some(&layout), Some(&noise_layout)], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), size_of::<waves::Wave>(), &waves::ATTRIBUTES);
        let ground = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Float32x3, 4 => Float32x3];
        let pipeline = pipeline("landscape", ["vs", "fs"], &[Some(&layout)], None, size_of::<Vertex>(), &ground);
        let pages = Pages::new(device, queue, tex.size, 1, &tex.pages);
        let bind = pages.bind(device, &layout, &globals);
        Self {
            format,
            far: None,
            pipeline,
            edges,
            over,
            waves,
            soft: crate::options::on("ground_edges"),
            noise,
            globals,
            layout,
            plain: (pages, bind),
            shown: ground::Look::of_map(texture_set),
            of_map: ground::Look::of_map(texture_set),
            wanted: ground::Look::of_map(texture_set),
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

    /// Another ground of the originals instead of this one, for good.
    pub fn lay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tex: &LandTextures) {
        let pages = Pages::new(device, queue, tex.size, 1, &tex.pages);
        let bind = pages.bind(device, &self.layout, &self.globals);
        self.plain = (pages, bind);
        self.version += 1;
    }

    /// The ground the player wants on every map (`ground_set`), else the map's own: the originals', and
    /// what `update` loads in HD. Before that, once per frame.
    pub fn choose(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let look = match crate::options::value("ground_set") {
            1 => ground::Look::Old,
            2 => ground::Look::Lava,
            3 => ground::Look::Snow,
            _ => self.of_map,
        };
        self.wanted = look;
        if look == self.shown || self.missing == Some(look) {
            return;
        }
        let gfx = wusel_formats::install::find().map(|d| d.join("Gfx")).unwrap_or_default();
        match originals(&gfx, look) {
            Ok(t) => {
                self.lay(device, queue, &t);
                self.shown = look;
            }
            Err(e) => {
                log::warn!("ground {look:?}: {e}");
                self.missing = Some(look);
            }
        }
    }

    /// Once per frame: the HD ground, if the player wants it (`hd_ground`)
    /// and has it. The original is drawn until it is loaded.
    /// And the ground "Original" or "Wusel" (`ground_edges`).
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let soft = crate::options::on("ground_edges");
        if soft != self.soft {
            self.soft = soft;
            self.version += 1;
        }
        let look = (crate::options::on("hd_ground") && crate::hd::folder().is_some()).then_some(self.wanted);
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
                // (to put them on the card takes long, too)
                let (device, queue) = (device.clone(), queue.clone());
                let on_card = move |pages: Vec<Vec<u8>>| Pages::new(&device, &queue, ground::PAGE >> leave_out, HD_LEVELS - leave_out, &pages);
                let load = move || drop(send.send(hd_pages(look, leave_out).map(on_card)));
                std::thread::Builder::new().name("hd-ground".into()).spawn(load).ok().map(|_| coming)
            });
        }
        match self.coming.as_ref().map(|c| c.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(Some(pages))) => self.show(device, Some(pages)),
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
            (self.plain, self.shown, self.soft) = ((pages, bind), first.shown, first.soft);
            self.show(device, first.fine.as_ref().map(|f| f.0.clone()));
            self.version = first.version;
        }
    }

    /// Grounds go over into each other, as the player wants it: [`LandscapeMesh::soften`] has to know.
    pub fn soft(&self) -> bool {
        self.soft
    }

    /// There are waves, and so no foam of the originals. (Without a graphics card they would cost too much.)
    pub fn waves(&self) -> bool {
        self.soft && !crate::simple::on()
    }

    /// The ground of the originals that is shown.
    pub fn shown(&self) -> ground::Look {
        self.shown
    }

    /// Another number whenever the ground has other pictures.
    pub fn version(&self) -> u64 {
        self.version as u64
    }

    /// The HD ground is still being loaded.
    pub fn loading(&self) -> bool {
        self.coming.is_some()
    }

    /// Whether the land can be drawn as from far away. Before [`LandscapeMesh::update`].
    pub fn can_paint(&mut self, device: &wgpu::Device, mesh: &LandscapeMesh) -> bool {
        if !self.far.as_ref().is_some_and(|f| f.fits(&mesh.land)) {
            self.far = FarGround::new(device, self.format, &mesh.land);
        }
        self.far.is_some()
    }

    /// Paints what has changed in this part of a map that is seen from far away.
    pub fn paint(&mut self, gpu: &crate::gpu::Gpu, mesh: &mut LandscapeMesh, visible: [f32; 4]) {
        let means = self.fine.as_ref().map_or(&self.plain.0, |f| &f.0).means.clone();
        if let Some(far) = &mut self.far {
            let which: Vec<usize> = mesh.numbers(visible).collect();
            for &n in which.iter().filter(|&&n| mesh.dirty_far[n]) {
                let new = chunk_bounds(&mesh.land, n as u32 % mesh.per_row, n as u32 / mesh.per_row);
                // (a dot goes over into those around it, also in the picture's smallest size)
                let beside = |[l, t, r, b]: [f32; 4]| [l - 16.0 * TILE_W, t - 16.0 * TILE_H, r + 16.0 * TILE_W, b + 16.0 * TILE_H];
                mesh.changed.extend([mesh.chunks[n].bounds, new].map(beside));
            }
            far.paint(gpu, &mesh.land, which, &mut mesh.dirty_far, (&*means, mesh.soft), self.version);
        }
    }

    /// What [`Self::paint`] has painted.
    pub fn draw_painted(&self, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, mesh: &LandscapeMesh, view: [[f32; 4]; 4], visible: [f32; 4]) {
        if let Some(far) = &self.far {
            far.draw(queue, pass, mesh.numbers(visible), view);
        }
    }

    /// `zoom`: the pixels of the screen for one of the land. `clock`: the time of the waves in milliseconds; `None`: it
    /// is a land without them.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &LandscapeMesh,
        view: [[f32; 4]; 4],
        visible: [f32; 4],
        zoom: f32,
        clock: Option<f64>,
    ) {
        let (pages, bind) = self.fine.as_ref().unwrap_or(&self.plain);
        let clock = clock.filter(|_| mesh.soft && self.waves());
        let globals = Globals {
            view,
            smooth: f32::from(u8::from(pages.smooth)),
            edges: edges::seen(zoom),
            moment: clock.map_or(0.0, waves::moment),
            waves: clock.map_or(0.0, |_| waves::seen(zoom)),
            waters: pages.waters,
            seas: pages.seas,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        for c in &mesh.chunks {
            let Some((vbuf, count, ..)) = c.mesh.as_ref().filter(|m| m.1 > 0 && overlaps(c.bounds, visible)) else { continue };
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.draw(0..*count, 0..1);
        }
        let seen = || mesh.chunks.iter().filter(move |c| overlaps(c.bounds, visible)).filter_map(|c| c.mesh.as_ref());
        if globals.edges > 0.0 {
            pass.set_pipeline(&self.edges);
            pass.set_bind_group(1, &self.noise, &[]);
            seen().for_each(|m| m.2.draw(pass));
        }
        if mesh.soft {
            pass.set_pipeline(&self.over);
            pass.set_bind_group(1, &self.noise, &[]);
            seen().for_each(|m| m.3.draw(pass));
        }
        if globals.waves > 0.0 {
            pass.set_pipeline(&self.waves);
            pass.set_bind_group(1, &self.noise, &[]);
            seen().for_each(|m| m.4.draw(pass));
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
            let mut dirty = [Old::default(); 4];
            let mut tile = |i: usize| Tile { height: raised.contains(&i) as u8, ..Tile::default() };
            let mut far = [false; 4];
            take_changes(land, 2, 0..(size * size) as usize, &mut tile, &mut dirty, &mut far);
            assert_eq!(dirty.map(Old::is_there), far);
            assert!(dirty.iter().all(|d| d.moved == d.is_there()));
            dirty.map(|d| d.rows)
        };
        assert_eq!(changes(&mut land, vec![]), [0; 4]);
        // inside chunk 0: the triangles below it, and those of the row before
        assert_eq!(changes(&mut land, vec![at(5, 5)]), [0b11_0000, 0, 0, 0]);
        // back to flat: chunk 0 again
        assert_eq!(changes(&mut land, vec![]), [0b11_0000, 0, 0, 0]);
        // the first cell of chunk 3 is the border of chunks 0, 1 and 2 too
        assert_eq!(changes(&mut land, vec![at(CHUNK, CHUNK)]), [1 << 63, 1 << 63, 1, 1]);
        assert_eq!(land.tiles[at(CHUNK, CHUNK)].height, 1);
        // unchanged: nothing to rebuild
        assert_eq!(changes(&mut land, vec![at(CHUNK, CHUNK)]), [0; 4]);
    }

    #[test]
    fn rows_follow_each_other() {
        let runs = Old::runs;
        assert_eq!(runs(0), []);
        assert_eq!(runs(0b1101_1000), [(3, 5), (6, 8)]);
        assert_eq!(runs(1 | 1 << 63), [(0, 1), (63, 64)]);
        assert_eq!(runs(u64::MAX), [(0, 64)]);
    }

    /// Some rows of a chunk are the same triangles as in the whole of it, at the place where they are written.
    #[test]
    fn rows_have_their_place_in_the_chunk() {
        // (narrower and lower than two chunks)
        let (w, h) = (CHUNK + 20, CHUNK + 9);
        let tiles = (0..w * h).map(|i| Tile { height: (i * 7 % 31) as u8, terrain: [16, 48, 32][(i / 5 % 3) as usize], sub: (i % 16) as u8, flags: 0 }).collect();
        let land = Landscape { w, h, tiles };
        let bytes = |v: &[Vertex]| bytemuck::cast_slice::<_, u8>(v).to_vec();
        for (cx, cy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let whole = bytes(&rows(&land, cx, cy, (0, CHUNK)).0);
            let wide = CHUNK.min(w - 1 - cx * CHUNK);
            for run in [(0, 1), (3, 9), (7, 64), (63, 64)] {
                let some = bytes(&rows(&land, cx, cy, run).0);
                let at = (run.0 * wide * 6) as usize * size_of::<Vertex>();
                assert!(some.is_empty() || whole[at..][..some.len()] == some, "{cx} {cy} {run:?}");
                assert_eq!(some.is_empty(), cy * CHUNK + run.0 >= h - 1);
            }
        }
    }

    #[test]
    fn paths_that_meet_are_paved() {
        assert_eq!(paths([DUSTY, PAVED, DUSTY]), [PAVED; 3]);
        assert_eq!(paths([DUSTY, GRASS, PAVED]), [PAVED, GRASS, PAVED]);
        assert_eq!(paths([DUSTY, GRASS, DUSTY]), [DUSTY, GRASS, DUSTY]);
        // in the fog of war there are none
        let tile = |terrain, fog: u8| Tile { terrain, flags: fog << 3, ..Tile::default() };
        assert_eq!([0, 2, 3, 6].map(|fog| ground_shown(tile(DUSTY, fog))), [DUSTY, DUSTY, GRASS, GRASS]);
        assert_eq!(ground_shown(tile(48, 6)), 48);
    }

    /// From far away a cell has the colour of what is painted on it, in the same light.
    #[test]
    fn cells_have_the_colour_of_their_ground() {
        let size = 8u32;
        // every page in one colour, that of water half black and half white
        let page = |n: usize| {
            let dot = |i: usize| match n {
                4 => [if i % 2 == 0 { 0 } else { 255 }; 3],
                _ => [(n * 5) as u8; 3],
            };
            (0..256 * 256).flat_map(|i| dot(i).into_iter().chain([255])).collect::<Vec<u8>>()
        };
        let pages: Vec<Vec<u8>> = (0..landtex::PAGES).map(page).collect();
        let means = Means::of(256, &pages);
        let cell = |terrain: u8, sub: u8, fog: u8, at: (u32, u32)| {
            let tile = Tile { terrain, sub, flags: fog << 3, ..Tile::default() };
            let land = Landscape { w: size, h: size, tiles: vec![tile; (size * size) as usize] };
            Ground::new(&land, &means, false).cell(at.0, at.1)
        };
        // (8: as bright as the picture is)
        let (sand, water) = (48, 7);
        assert_eq!(cell(sand, 8, 0, (3, 3)), [35; 3]);
        assert_eq!(cell(sand, 8, 0, (7, 7)), [35; 3], "the last one is as the one before");
        assert_eq!(cell(sand, 8 | 0x40, 0, (1, 6)), [145; 3], "dark land has pages of its own");
        assert_eq!(cell(water, 8, 0, (0, 0)), [188; 3], "half of the light");
        assert_eq!(cell(sand, 8, 7, (3, 3)), [0; 3]);
        let [fog, light] = [1, 0].map(|fog| cell(water, 8, fog, (2, 2))[0]);
        assert!(fog < light && fog > 100, "{fog}");
        // the lightest slope: red is added to it
        let [r, g, b] = cell(sand, 15, 0, (3, 3));
        assert!(r > g && g > b && b > 35, "{r} {g} {b}");
    }
}
