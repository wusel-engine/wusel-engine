// SPDX-License-Identifier: GPL-3.0-or-later

//! Ground with its water and grass on the card: [`wusel_land::Land`] tile by tile, only what is in
//! view and no finer than one sees, and again beyond the edge of a map that goes round. When the land
//! changes only what lies around that is worked out and told to the card again.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use wgpu::util::DeviceExt;
use wusel_gpu::gpu::Gpu;
use wusel_land::{Area, DEEP, Land, Net, SEA, Shape, Touched};
use wusel_model::Picture;

use crate::camera::Edges;
use crate::draw::{Count, Renderer, bind};
use crate::grass::Grass;
use crate::load::{self, Use};
use crate::pages::{self, Pages, Shown};
use crate::roads::{Roads, write};
use crate::shade::{self, Suns};
use crate::tiles::{self, Seen, Tile, Tiles};
use crate::{Vec3, View};

/// Kinds of ground that have pictures: those of [`wusel_land::LAYERS`], the ground below trees,
/// and a second kind of rock.
pub const PICTURES: usize = 12;

/// One kind of ground.
pub struct Paint {
    /// How it looks from where one sees a village. All of one size; its strokes lie from left to right
    pub paint: Picture,
    /// Units from one edge of that to the other, to the east and to the south
    pub across: [f32; 2],
    /// How it looks when one stands on it: only light and dark of it are used. Alpha: how high it is there
    pub colour: Arc<Picture>,
    /// How much that changes, from 0 to 1
    pub fine: f32,
    /// Red and green the slope to the right and up, blue how rough, alpha how open to the sky
    pub bumps: Arc<Picture>,
    /// Units from one edge of the picture to the other
    pub wide: f32,
    pub depth: f32,
    /// Is it the same from all sides? If not, it stands upright on slopes, as rock does
    pub turns: bool,
}

pub struct Look {
    pub kinds: [Paint; PICTURES],
    /// Colours of deep and of shallow water, and how fast one no longer sees the bed
    pub water: Vec3,
    pub shallow: Vec3,
    pub murky: f32,
    /// How much it glitters in the sun and foams at the shore: 1 for the sea, less for a moor
    pub lively: f32,
    /// Height of high grass; 0 for none
    pub grass: f32,
    /// Tufts on a unit close to the eye, and how far away the last ones stand
    pub tufts: f32,
    pub reach: f32,
    /// Patches, waves and ragged borders are so many times as large as they are for the fourth game
    pub large: f32,
    /// Does a meadow have small spots of bare earth? 0 for none, 1 for all there may be
    pub bald: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Told {
    layers: [[f32; 4]; PICTURES],
    paint: [[f32; 4]; PICTURES],
    grass: [f32; 4],
    water: [f32; 4],
    shallow: [f32; 4],
    grid: [f32; 4],
    net: [f32; 4],
    more: [f32; 4],
}

/// How large that is, for the test of the shaders.
#[cfg(test)]
pub(crate) const TOLD: usize = size_of::<Told>();

/// A tile that is drawn, as the shader wants it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Tiled {
    at: [f32; 4],
    own: pages::On,
    other: pages::On,
    more: [f32; 4],
}

/// Some tiles one after the other with the same net: 2 to the power of `cells` cells each way.
struct Run {
    cells: usize,
    copies: Range<u32>,
}

pub struct Terrain {
    land: Land,
    pub shape: Shape,
    /// Where it has changed and that is not seen yet
    changed: Vec<Touched>,
    /// Those that are closest to this place come first
    sorted: Option<[f32; 2]>,
    /// So many corners were worked out ahead of time where nobody looks
    ahead: usize,
    /// For so many pictures nobody has to look again whether any of it is in view: there was none
    rests: u8,
    /// Has the shape of the ground changed since somebody asked?
    new: bool,
    nets: Nets,
    roads: Roads,
    tiles: Tiles,
    pages: Pages,
    made: Made,
    pub(crate) bind: wgpu::BindGroup,
    /// The nets for tiles, and where in them the one for each number of cells is, last its edge
    net: (wgpu::Buffer, [[Range<u32>; 2]; NETS]),
    /// The water around the map
    sea: Option<(wgpu::Buffer, wgpu::Buffer)>,
    grass: Grass,
    /// See [`Look::large`]
    large: f32,
    /// How often the ground of the last picture had to become less sharp, so that there are enough pages
    sharp: i32,
    // What the next picture shows
    told: wgpu::Buffer,
    ground: Vec<Run>,
    water: Vec<Run>,
    /// What throws shadows into each picture of the sun
    shading: [Vec<Run>; shade::LAYERS],
}

/// What the shaders get: how the land is made, and all its pictures.
struct Made {
    told: wgpu::Buffer,
    pictures: Vec<wgpu::TextureView>,
}

impl Made {
    fn bind(&self, gpu: &Gpu, renderer: &Renderer) -> wgpu::BindGroup {
        let first = [self.told.as_entire_binding(), wgpu::BindingResource::Sampler(&renderer.repeat)];
        let resources = first.into_iter().chain(self.pictures.iter().map(wgpu::BindingResource::TextureView));
        bind(&gpu.device, &renderer.land_layout, resources.collect())
    }
}

/// Kinds of nets.
const NETS: usize = tiles::CELLS as usize + 1;
/// Tiles for a picture at most, those of the ground, the water and the shadows together.
const TILES: usize = 4096;
/// A dot of a page is at most so many times as large as a pixel.
const SHARP: f32 = 1.25;
/// So far from an eye in the world the water itself goes up and down with its waves, and no corners of its net are further
/// apart there; both for land as in the fourth game. Further away they are only painted.
const SWELL: (f32, f32) = (90.0, 1.5);

/// Nets that are fine enough for waves have at least 2 to the power of this cells for a field, each way. `field`: units
/// across one, for land as in the fourth game.
fn swelling(field: f32) -> i8 {
    (field / SWELL.1).log2().ceil() as i8
}

/// Of a tile of this size: 2 to the power of this cells each way. No net has enough for one larger than [`calm`].
fn rolls(size: i8, field: f32) -> i8 {
    (size + swelling(field)).clamp(0, tiles::CELLS)
}

/// The size of the largest tiles with such a net. Near the eye there are larger ones if the picture is small, or if
/// the ground is less sharp because there are not enough pages: their water is drawn in parts.
fn calm(field: f32) -> i8 {
    tiles::CELLS - swelling(field)
}

/// Fields from corner to corner in the coarsest of those nets.
fn lattice(field: f32) -> f32 {
    f32::from(-swelling(field)).exp2()
}

/// So many times what is far away gets less sharp before all of it does.
const FAR_LESS: i32 = 4;

/// The nets for tiles: numbers of corners as `spot_of` in the shader reads them.
fn nets() -> (Vec<u16>, [[Range<u32>; 2]; NETS]) {
    let mut all = Vec::new();
    let ranges = std::array::from_fn(|kind| {
        let n = 1u16 << kind;
        let at = |c: u16, r: u16| c + 64 * r;
        let from = all.len() as u32;
        for (r, c) in (0..n).flat_map(|r| (0..n).map(move |c| (r, c))) {
            let [a, b, d, e] = [at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1)];
            all.extend([a, d, e, a, e, b]);
        }
        let edge = all.len() as u32;
        for i in 0..n {
            for (a, b) in [
                (at(i, 0), at(i + 1, 0)),
                (at(i, n), at(i + 1, n)),
                (at(0, i), at(0, i + 1)),
                (at(n, i), at(n, i + 1)),
            ] {
                all.extend([a, b, b + 4096, a, b + 4096, a + 4096]);
            }
        }
        [from..edge, edge..all.len() as u32]
    });
    (all, ranges)
}

/// Corners of the net for a field each way: as many as show how the ground is between its nodes.
fn parts(field: f32) -> i32 {
    if field > 4.0 { 4 } else if field > 2.0 { 2 } else { 1 }
}

/// A number with half the bits.
fn short(number: f32) -> u16 {
    let bits = number.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    // (rounded; what is too small is nothing, and nothing here is too large)
    let small = (bits & 0x7fff_ffff) + 0x1000;
    if small < 0x3880_0000 { sign } else { sign | ((small - 0x3800_0000) >> 13) as u16 }
}

/// What the card knows about every corner of the land's net.
struct Nets {
    /// Corners for a field, each way
    parts: i32,
    /// Of ground and water
    heights: wgpu::Texture,
    faces: wgpu::Texture,
    /// How deep the water is, and how much it is a river
    depths: wgpu::Texture,
    mixes: wgpu::Texture,
}

impl Nets {
    fn new(gpu: &Gpu, net: &Net) -> Nets {
        let of_net = |name, format, layers: u32| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(name),
                size: wgpu::Extent3d { width: net.columns as u32, height: net.rows as u32, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        Nets {
            parts: net.parts,
            heights: of_net("3d heights", wgpu::TextureFormat::Rg32Float, 1),
            faces: of_net("3d faces", wgpu::TextureFormat::Rgba16Float, 1),
            depths: of_net("3d depths", wgpu::TextureFormat::Rg16Float, 1),
            mixes: of_net("3d mixes", wgpu::TextureFormat::Rgba8Unorm, 3),
        }
    }

    /// Tells the card only what grows and lies at these corners, as [`Net::mixes`] has it.
    fn paint(&self, gpu: &Gpu, area: Area, mixes: &[[u8; 12]]) {
        let [wide, high] = area.size();
        for layer in 0..3 {
            let mixes: Vec<[u8; 4]> = mixes.iter().map(|m| std::array::from_fn(|i| m[layer * 4 + i])).collect();
            write(gpu, (&self.mixes, 0, layer as u32), area.from, (wide, high), 4, bytemuck::cast_slice(&mixes));
        }
    }

    /// Tells the card about these corners; `heights` as [`Tiles::heights`] has them.
    fn write(&self, gpu: &Gpu, area: Area, net: &Net, heights: &[[f32; 2]]) {
        let [wide, high] = area.size();
        let put = |to, each, bytes: &[u8]| write(gpu, (to, 0, 0), area.from, (wide, high), each, bytes);
        put(&self.heights, 8, bytemuck::cast_slice(heights));
        let faces: Vec<[u16; 4]> = net.faces.iter().map(|f| f.map(short)).collect();
        put(&self.faces, 8, bytemuck::cast_slice(&faces));
        let depths: Vec<[u16; 2]> = net.heights.iter().zip(&net.faces).map(|([g, w], f)| [w - g, f[2]].map(short)).collect();
        put(&self.depths, 4, bytemuck::cast_slice(&depths));
        self.paint(gpu, area, &net.mixes);
    }
}

impl Renderer {
    pub fn terrain(&self, gpu: &Gpu, mut land: Land, look: &Look) -> Terrain {
        // (all of it is new)
        land.touched();
        let parts = parts(land.shape.field);
        let net = land.net(parts);
        let (columns, rows) = land.fields();
        let bright = |kind: &Paint| {
            let [r, g, b] = load::middle(&kind.colour);
            (0.3 * r + 0.6 * g + 0.1 * b).max(0.001)
        };
        let roads = Roads::new(gpu, &land, self.care.dots);
        let told = Told {
            layers: look.kinds.each_ref().map(|t| [1.0 / t.wide, t.depth, bright(t), f32::from(u8::from(t.turns))]),
            paint: look.kinds.each_ref().map(|t| [1.0 / t.across[0], 1.0 / t.across[1], t.fine, 0.0]),
            grass: [look.grass, look.reach * 0.25, look.reach, 0.022 * look.grass.sqrt()],
            water: [look.water[0], look.water[1], look.water[2], look.murky],
            shallow: [look.shallow[0], look.shallow[1], look.shallow[2], look.large],
            grid: [land.shape.field, land.shape.field * DEEP, columns as f32, rows as f32],
            net: [
                parts as f32,
                f32::from(u8::from(land.shape.round.is_some())),
                land.shape.round.unwrap_or(0) as f32,
                roads.per as f32,
            ],
            more: [look.lively, look.bald, lattice(land.shape.field / look.large), 0.0],
        };
        let told = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("3d land"),
            contents: bytemuck::bytes_of(&told),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let colours: Vec<_> = look.kinds.iter().map(|t| &*t.colour).collect();
        let bumps: Vec<_> = look.kinds.iter().map(|t| &*t.bumps).collect();
        let paints: Vec<_> = look.kinds.iter().map(|t| &t.paint).collect();
        let stack = |pictures: &[&Picture], usage| load::stack(gpu, pictures, usage, self.care.ground);
        let paints = stack(&paints, Use::Surface);
        let (colours, bumps) = (stack(&colours, Use::Surface), stack(&bumps, Use::Numbers));
        let mut tiles = Tiles::new(land.shape, (columns, rows), &net, 0.8);
        tiles.rough = self.care.nets;
        let of_land = Nets::new(gpu, &net);
        let all = Area { from: [0; 2], to: [net.columns - 1, net.rows - 1] };
        of_land.write(gpu, all, &net, &tiles.heights(all));
        let view = |of: &wgpu::Texture| of.create_view(&Default::default());
        let of_nets = [&of_land.heights, &of_land.faces, &of_land.mixes, &of_land.depths].map(view);
        let made = Made { told, pictures: [colours, bumps, paints, roads.view()].into_iter().chain(of_nets).collect() };
        let (corners, kinds) = nets();
        let sea = land.sea().map(|(corners, level)| {
            let vertices: Vec<[f32; 4]> = corners.iter().map(|[x, z]| [*x, level, *z, SEA]).collect();
            // From each side of the map to the far one
            let sides = (0..4u32).flat_map(|i| [i, (i + 1) % 4, (i + 1) % 4 + 4, i, (i + 1) % 4 + 4, i + 4]);
            (
                vertex_buffer(gpu, bytemuck::cast_slice(&vertices)),
                index_buffer(gpu, bytemuck::cast_slice(&sides.collect::<Vec<_>>())),
            )
        });
        let shape = land.shape;
        Terrain {
            bind: made.bind(gpu, self),
            made,
            shape,
            changed: Vec::new(),
            sorted: None,
            ahead: 0,
            rests: 0,
            new: true,
            nets: of_land,
            roads,
            tiles,
            pages: Pages::new(gpu, &self.pages),
            net: (index_buffer(gpu, bytemuck::cast_slice(&corners)), kinds),
            sea,
            grass: Grass::new(gpu, &land, if self.care.grass { look.grass } else { 0.0 }, look.reach, look.tufts),
            large: look.large,
            sharp: 0,
            told: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("3d land"),
                size: (TILES * size_of::<Tiled>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            ground: Vec::new(),
            water: Vec::new(),
            shading: Default::default(),
            land,
        }
    }
}

pub(crate) fn index_buffer(gpu: &Gpu, contents: &[u8]) -> wgpu::Buffer {
    let (label, usage) = (Some("3d land"), wgpu::BufferUsages::INDEX);
    gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents, usage })
}

pub(crate) fn vertex_buffer(gpu: &Gpu, contents: &[u8]) -> wgpu::Buffer {
    let (label, usage) = (Some("3d land"), wgpu::BufferUsages::VERTEX);
    gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents, usage })
}

/// The map itself or a repetition of it beyond its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// So many times further to the right and down
    pub copy: [i32; 2],
    /// How far that is, to the east and to the south
    pub moved: [f32; 2],
}

/// All repetitions of the map that lie within `far` of `x` and `z`. The first is the map itself if
/// that is among them.
pub fn rounds(shape: &Shape, [x, z]: [f32; 2], far: f32) -> Vec<Round> {
    let Some([right, down]) = shape.again() else { return vec![Round { copy: [0; 2], moved: [0.0; 2] }] };
    let mut all = Vec::new();
    // (a map leans to the left: its rows may begin outside of what is near)
    let lean = shape.rows as f32 * shape.field / 2.0;
    let rows = ((z - far) / down[1]).floor() as i32..=((z + far) / down[1]).floor() as i32;
    for j in rows {
        let from = x - far - down[0] * j as f32;
        let to = x + far - down[0] * j as f32 + lean;
        for i in (from / right[0]).floor() as i32..=(to / right[0]).floor() as i32 {
            let moved = [right[0] * i as f32 + down[0] * j as f32, down[1] * j as f32];
            all.push(Round { copy: [i, j], moved });
        }
    }
    all.sort_by_key(|r| r.copy != [0; 2]);
    all
}

/// Could these nodes be in the picture, or what they throw a shadow on?
fn shown(shape: &Shape, tiles: &Tiles, area: Area, (edges, rounds): (&Edges, &[Round])) -> bool {
    /// So much higher or lower than its middle an area may be, and so far falls its shadow
    const ROOM: f32 = 12.0;
    let [[a, b], [c, d]] = [area.from, area.to].map(|[column, row]| shape.place((column, row)));
    // (it leans to the left: the way from its upper right to its lower left corner is the longer one)
    let wide = (c - a + area.size()[1] as f32 * shape.field).hypot(d - b) / 2.0;
    let [x, z] = [(a + c) / 2.0, (b + d) / 2.0];
    let y = tiles.height([x, z]);
    rounds.iter().any(|round| edges.see([x + round.moved[0], y, z + round.moved[1]], wide + ROOM))
}

/// Puts tiles with the same net next to each other; the order stays as it is otherwise. The numbers
/// are where they lie in `told`.
fn runs(told: &mut Vec<Tiled>, tiles: impl Iterator<Item = (usize, Tiled)>) -> Vec<Run> {
    let mut kinds: [Vec<Tiled>; NETS] = Default::default();
    tiles.for_each(|(cells, tile)| kinds[cells].push(tile));
    let mut runs = Vec::new();
    for (cells, tiles) in kinds.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        let from = told.len();
        told.extend(tiles.iter().take(TILES - from));
        runs.push(Run { cells, copies: from as u32..told.len() as u32 });
    }
    runs
}

impl Terrain {
    /// From now on it is drawn by this one, on new `pages`.
    pub(crate) fn follow(&mut self, gpu: &Gpu, renderer: &Renderer, pages: Pages) {
        (self.bind, self.pages, self.sharp) = (self.made.bind(gpu, renderer), pages, 0);
        self.tiles.rough = renderer.care.nets;
        self.grass.on = renderer.care.grass;
    }

    /// The land as it is now.
    pub fn land(&self) -> &Land {
        &self.land
    }

    /// Changes the land. That is seen in the next picture, or if it is much, little by little.
    /// `change` is done twice, and the second time beside the pictures: grass grows on a land of its own.
    pub fn change<T>(&mut self, change: impl Fn(&mut Land) -> T + Send + 'static) -> T {
        let told = change(&mut self.land);
        self.changed.extend(self.land.touched());
        self.grass.follow(move |land| {
            change(land);
        });
        // (what is close to each other is done together)
        self.changed = Touched::gather(&self.changed);
        self.sorted = None;
        self.rests = 0;
        told
    }

    /// Has all that was changed been told to the card, and is it to be seen as it stays?
    pub fn settled(&self) -> bool {
        self.changed.is_empty() && !self.pages.coming && self.grass.settled()
    }

    /// Has the ground another shape than when this was asked last? Then it throws other shadows:
    /// [`Renderer::changed`].
    pub fn renewed(&mut self) -> bool {
        std::mem::take(&mut self.new)
    }

    /// Everything that was changed is told to the card now: for whoever has the time, before the first picture.
    pub fn settle(&mut self, gpu: &Gpu) {
        while !self.changed.is_empty() {
            self.renew(gpu, None, 1);
        }
    }

    /// After a jump to another time the whole map may be new. Whoever looks shall not have to wait for what is
    /// behind them: what is close to this place comes first.
    fn sort(&mut self, at: [f32; 2], rounds: &[Round]) {
        /// It is close enough to what it has been sorted for
        const NEAR: f32 = 10.0;
        let far = |[x, z]: [f32; 2]| (x - at[0]).hypot(z - at[1]);
        if self.changed.len() < 2 || self.sorted.is_some_and(|s| far(s) < NEAR) {
            return;
        }
        self.sorted = Some(at);
        self.changed.sort_by_cached_key(|touched| {
            let area = touched.area();
            let [x, z] = self.shape.place(((area.from[0] + area.to[0]) / 2, (area.from[1] + area.to[1]) / 2));
            let near = rounds.iter().map(|r| far([x + r.moved[0], z + r.moved[1]])).reduce(f32::min);
            (near.unwrap_or(0.0) * 16.0) as u32
        });
    }

    /// Works out how the land looks now where it has changed, not too much for one picture. Where it is not in
    /// this view that has time, and what changes there again in the meantime is done only once. `spread`: over how
    /// many times as many pictures.
    fn renew(&mut self, gpu: &Gpu, view: Option<(&Edges, &[Round])>, spread: usize) {
        /// Corners of the net; two milliseconds or so
        const MOST: usize = 600;
        /// Where nobody looks: so many together, and so many for each picture
        const UNSEEN: [usize; 2] = [200, 50];
        /// So many pictures later one looks again whether some of what waits has come into view: much may wait
        const RESTS: u8 = 6;
        /// Dots of roads that take as long as one corner
        const DOTS: usize = 48;
        /// Corners that only look different, for the same
        const LOOKS: usize = 8;
        let parts = self.nets.parts;
        let mut done = 0;
        self.ahead = self.ahead.saturating_sub(UNSEEN[1] / spread.min(2));
        self.rests = self.rests.saturating_sub(1);
        while !self.changed.is_empty() {
            let seen = |area| view.is_none_or(|view| shown(&self.shape, &self.tiles, area, view));
            let next = if self.rests > 0 && view.is_some() { None } else { self.changed.iter().position(|touched| seen(touched.area())) };
            if next.is_none() && self.rests == 0 {
                self.rests = RESTS;
            }
            let most = if next.is_some() { MOST / spread } else { UNSEEN[0] };
            if done >= most || next.is_none() && self.ahead > 0 {
                break;
            }
            let (at, before) = (next.unwrap_or(0), done);
            let touched = self.changed[at];
            let area = touched.area();
            let [columns, rows] = area.size();
            let much = match touched {
                Touched::Nodes(_) => (columns * parts) as usize * (rows * parts) as usize,
                Touched::Looks(_) => (columns * parts) as usize * (rows * parts) as usize / LOOKS,
                Touched::Roads(_) => (columns * rows) as usize * self.roads.per as usize * self.roads.per as usize / DOTS,
            };
            if done > 0 && done + much > most {
                break;
            }
            self.changed.remove(at);
            if much > most {
                self.changed.splice(at..at, area.halves().map(|half| touched.on(half)));
                continue;
            }
            // Fields on which the ground looks different
            let mut fields = area;
            match touched {
                Touched::Nodes(_) => {
                    self.new = true;
                    for piece in self.land.stirred(parts, area) {
                        let piece = self.tiles.whole_tiles(piece);
                        let net = self.land.part(parts, piece);
                        self.tiles.renew(piece, &net);
                        self.nets.write(gpu, piece, &net, &self.tiles.heights(piece));
                        done += net.heights.len();
                    }
                    fields.from = fields.from.map(|n| n - 1);
                }
                Touched::Looks(_) => {
                    for piece in self.land.stirred(parts, area) {
                        let looks = self.land.looks(parts, piece);
                        self.nets.paint(gpu, piece, &looks);
                        // (and what it takes to begin with one)
                        done += 6 + looks.len() / LOOKS;
                    }
                    fields.from = fields.from.map(|n| n - 1);
                }
                Touched::Roads(_) => done += self.roads.renew(gpu, &self.land, area) / DOTS,
            }
            let pieces = self.shape.pieces(fields);
            self.pages.change(|tile| {
                // (its page shows a little of its neighbours, and slopes reach a little further than fields)
                let (from, wide) = (tile.from(), tile.wide());
                let more = 0.04 * wide + 0.3;
                let on = |a: &Area, i: usize| from[i] - more < (a.to[i] + 1) as f32 && from[i] + wide + more > a.from[i] as f32;
                pieces.iter().any(|a| on(a, 0) && on(a, 1))
            });
            let ends = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, k)| {
                self.shape.place(([fields.from[0], fields.to[0] + 1][i], [fields.from[1], fields.to[1] + 1][k]))
            });
            let end = |i: usize, f: fn(f32, f32) -> f32| ends.iter().map(|e| e[i]).reduce(f).unwrap_or(0.0);
            let [x, z] = [0, 1].map(|i| [end(i, f32::min), end(i, f32::max)]);
            let place = [(x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0];
            self.grass.change(&self.shape, place, [(x[1] - x[0]) / 2.0, (z[1] - z[0]) / 2.0]);
            if next.is_none() {
                self.ahead += done - before;
            }
        }
    }

    /// Finds out what of it this view shows, paints ground that is new in it and lets grass grow
    /// there. It is seen at most `far` away, in a picture that counts as `high` pixels high.
    pub fn look(
        &mut self,
        gpu: &Gpu,
        renderer: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        suns: &Suns,
        (far, high): (f32, f32),
    ) {
        let (at, far) = view.reach(far);
        let rounds = rounds(&self.shape, [at[0], at[2]], far);
        self.sort([at[0], at[2]], &rounds);
        self.renew(gpu, Some((&view.edges(), &rounds)), renderer.care.parts as usize);
        let pixel = view.pixel(high);
        // (some room for larger ones behind them, and for those one has just turned away from)
        let most = self.pages.most() * 3 / 4;
        // What is near fills most of the picture: first what is far away gets less sharp, then all of it
        let near = 4.0 * (at[1] - self.tiles.height([at[0], at[2]])).max(2.0);
        let look = |step: i32| {
            let far_less = 0.1 * step.min(FAR_LESS) as f32;
            let sharp = renderer.care.dots * SHARP * 1.15f32.powi((step - FAR_LESS).max(0));
            self.tiles.seen(view, &rounds, pixel, far, pages::DOTS, |away| sharp * (away / near).max(1.0).powf(far_less))
        };
        // (it is about as sharp as in the last picture)
        let fit = |seen: &[Seen], most: usize| {
            let pages = seen.iter().filter(|s| s.dry).map(|s| pages::painted(s.tile, self.tiles.whole()));
            pages.collect::<HashSet<_>>().len() <= most
        };
        let mut seen = look(self.sharp);
        if !fit(&seen, most) {
            while !fit(&seen, most) && self.sharp < 60 {
                self.sharp += 1;
                seen = look(self.sharp);
            }
        } else {
            while self.sharp > 0 {
                let more = look(self.sharp - 1);
                // (with some room left, or the next picture would have to go back)
                if !fit(&more, most * 7 / 8) {
                    break;
                }
                self.sharp -= 1;
                seen = more;
            }
        }
        let moved = |tile: &Tile| rounds.iter().find(|r| r.copy == tile.copy).map_or([0.0; 2], |r| r.moved);
        let tiles = &self.tiles;
        let dry: Vec<Tile> = seen.iter().filter(|s| s.dry).map(|s| s.tile).collect();
        let shown = self.pages.show(
            gpu,
            encoder,
            &renderer.pages,
            [&renderer.frame_bind, &self.bind],
            (&dry, tiles.whole(), renderer.pace.part()),
            |tile| (moved(tile), tiles.dot(tile, pages::DOTS)),
        );
        let tiled = |tile: &Tile, cells: i8, (high, even): (f32, bool), shown: Option<&Shown>| {
            let step = tile.wide() / f32::from(cells).exp2();
            let ([x, z], [column, row]) = (moved(tile), tile.from());
            // (from field to field becomes from corner to corner)
            let on = |[u, v, field, page]: pages::On| [u, v, field * step, page];
            let [own, other] = shown.map_or([[0.0; 4]; 2], |s| [on(s.own), on(s.other)]);
            let more = [step, shown.map_or(1.0, |s| s.share), high, f32::from(u8::from(even))];
            (cells as usize, Tiled { at: [x, z, column, row], own, other, more })
        };
        let mut told = Vec::new();
        let ground = seen.iter().filter(|s| s.dry).zip(&shown);
        self.ground = runs(&mut told, ground.map(|(s, shown)| tiled(&s.tile, s.cells, (s.off, false), Some(shown))));
        let rolling = renderer.care.waves && view.eye[3] > 0.0;
        let field = self.shape.field / self.large;
        let mut water = Vec::new();
        for s in seen.iter().filter(|s| s.wet) {
            let level = (s.level.unwrap_or(0.0), s.level.is_some());
            if rolling && s.away < SWELL.0 * self.large {
                let parts = tiles.divided(&s.tile, calm(field));
                water.extend(parts.iter().map(|tile| tiled(tile, s.waves.max(rolls(tile.size, field)), level, None)));
            } else {
                water.push(tiled(&s.tile, s.waves, level, None));
            }
        }
        self.water = runs(&mut told, water.into_iter());
        self.shading = suns.all.map(|sun| {
            let tiles = if sun.new { tiles.shading(&sun.matrix, &rounds, sun.pixel) } else { Vec::new() };
            runs(&mut told, tiles.iter().map(|(tile, cells, off)| tiled(tile, *cells, (*off, false), None)))
        });
        gpu.queue.write_buffer(&self.told, 0, bytemuck::cast_slice(&told));
        self.grass.look(gpu, view, |place| self.tiles.height(place));
    }

    /// Tells how much that is, as all of these do.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run], edges: bool) -> Count {
        let mut count = Count::default();
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.told.slice(..));
        pass.set_index_buffer(self.net.0.slice(..), wgpu::IndexFormat::Uint16);
        for run in runs {
            let [net, edge] = &self.net.1[run.cells];
            let corners = net.start..if edges { edge.end } else { net.end };
            count.one(corners.len() as u32, run.copies.len() as u32);
            pass.draw_indexed(corners, 0, run.copies.clone());
        }
        count
    }

    pub(crate) fn draw_ground(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        pass.set_bind_group(2, &self.pages.bind, &[]);
        self.draw(pass, &self.ground, true)
    }

    /// For one of the pictures of the sun.
    pub(crate) fn draw_shade(&self, pass: &mut wgpu::RenderPass<'_>, picture: usize) -> Count {
        self.draw(pass, &self.shading[picture], false)
    }

    pub(crate) fn draw_water(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        self.draw(pass, &self.water, false)
    }

    /// The water beyond the edge of a map that ends.
    pub(crate) fn draw_sea(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        let mut count = Count::default();
        if let Some((vertices, indices)) = &self.sea {
            pass.set_bind_group(1, &self.bind, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..24, 0, 0..1);
            count.one(24, 1);
        }
        count
    }

    pub(crate) fn draw_grass(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        pass.set_bind_group(1, &self.bind, &[]);
        self.grass.draw(pass)
    }

    /// Triangles of the last picture: ground, water, grass.
    pub fn triangles(&self) -> [u32; 3] {
        let sum = |runs: &[Run]| runs.iter().map(|r| r.copies.len() as u32 * 2 << (2 * r.cells)).sum();
        [sum(&self.ground), sum(&self.water), self.grass.triangles()]
    }

    /// Tiles of the ground in the last picture, how many were painted for it, and how many weren't yet
    /// as sharp as they should be.
    pub fn painted(&self) -> [usize; 3] {
        [self.ground.iter().map(|r| r.copies.len()).sum(), self.pages.new, self.pages.lacking]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_numbers() {
        assert_eq!([0.0, 1.0, -0.5, 0.333, 1e-6].map(short), [0, 0x3c00, 0xb800, 0x3554, 0]);
    }

    #[test]
    fn nets_are_fine_enough_for_waves() {
        // (those of all games are among them, as large as they are for the fourth one: 1.5, 3.6 and 3.75)
        for field in [0.8f32, 1.5, 2.0, 3.6, 3.75, 4.3, 6.0] {
            assert!(lattice(field) * field <= SWELL.1, "{field}");
            // All have the same corners, whatever the size of the tile, if it isn't smaller than that
            for size in -swelling(field)..=calm(field) {
                assert_eq!(f32::from(size - rolls(size, field)).exp2(), lattice(field), "{field} {size}");
            }
            // One that is smaller is a single cell, and for a larger one no net is fine enough
            assert_eq!(rolls(-swelling(field) - 1, field), 0);
            assert!(f32::from(calm(field) + 1 - rolls(calm(field) + 1, field)).exp2() > lattice(field));
        }
        // (the shader has the same idea of how far that is needed)
        assert!(include_str!("land.wgsl").contains(&format!("const SWELL: f32 = {:.1};", SWELL.0)));
    }

    #[test]
    fn copies_fill_the_view() {
        let shape = Shape { columns: 10, rows: 8, field: 2.0, round: Some(4) };
        assert_eq!(rounds(&shape, [3.0, 3.0], 1.0)[0].moved, [0.0; 2]);
        let all = rounds(&shape, [105.0, -47.0], 30.0);
        // Every place near is on one of them
        for (dx, dz) in [(0.0, 0.0), (29.0, 0.0), (-29.0, 5.0), (0.0, 29.0), (20.0, -20.0)] {
            let on = all.iter().any(|m| {
                let [c, r] = shape.grid(105.0 + dx - m.moved[0], -47.0 + dz - m.moved[1]);
                (0.0..10.0).contains(&c) && (0.0..8.0).contains(&r)
            });
            assert!(on, "{dx} {dz}");
        }
    }
}
