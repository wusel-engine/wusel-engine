// SPDX-License-Identifier: GPL-3.0-or-later

//! The renderer: draws what stands where, every frame.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use wusel_gpu::gpu::Gpu;
use wusel_land::Shape;
use wusel_model::{Alpha, Hold};

use crate::care::Care;
use crate::clock::Clock;
use crate::pace::Pace;
use crate::land::{Terrain, Tiled};
use crate::load::{Album, Corner, Material, Mesh, Plain, Sort};
use crate::mist::Mist;
use crate::moving::{CUT, Moving, Stand};
use crate::crowd::Crowd;
use crate::pages::{Kit, Pages};
use crate::shade::{Sun, Suns};
use crate::smoke::{self, Smoke};
use crate::stamps::{Press, Stamps, Stood};
use crate::{Matrix, Vec3, View, noise, shade, tone};

/// Roots of amounts of light: finer steps where it is dark and smooth edges, without more bits than
/// the colours of the screen have, which are made from it once it is finished.
const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A mesh with a material, in as many places as wanted.
#[derive(Clone)]
pub struct Thing<'a> {
    pub mesh: &'a Mesh,
    /// Which of the mesh's indices
    pub part: Range<u32>,
    pub material: &'a Material,
    /// Which of the world's places
    pub places: Range<u32>,
    /// How coarse it may be lit: see [`crate::crowd::Level`]
    pub away: u8,
}

impl Thing<'_> {
    /// Is it the next part of the same mesh, in the same places, and moves with the wind in the same way?
    fn follows(&self, other: &Thing) -> bool {
        let same = std::ptr::eq(self.mesh, other.mesh) && self.places == other.places && self.away == other.away;
        same && self.part.start == other.part.end && self.material.sway == other.material.sway
    }
}

/// Where something stands. (There are many: as short as possible.)
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Place {
    pub at: Vec3,
    /// How much larger than its model it is
    pub size: f32,
    /// As in [`Matrix::place`]
    pub turn: f32,
    /// Times the material's colour: 128 leaves it as it is
    pub(crate) tint: [u8; 4],
}

impl Place {
    pub fn new(at: Vec3, turn: f32, size: f32) -> Place {
        Place { at, size, turn, tint: [128; 4] }
    }

    /// Something at a place in this one's own directions, in the world.
    pub fn on(&self, [x, y, z]: Vec3) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        let to = [x * c - z * s, y, x * s + z * c];
        std::array::from_fn(|i| self.at[i] + to[i] * self.size)
    }

    /// The other way round: a place in the world as something here has it in its own directions.
    pub fn under(&self, at: Vec3) -> Vec3 {
        self.within(std::array::from_fn(|i| at[i] - self.at[i]))
    }

    /// The same for a way.
    pub fn within(&self, [x, y, z]: Vec3) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        [x * c + z * s, y, z * c - x * s].map(|n| n / self.size)
    }

    /// In another colour; from 0 to less than 2.
    pub fn tinted(self, tint: Vec3) -> Place {
        let [r, g, b] = tint.map(|t| (t * 128.0).round() as u8);
        Place { tint: [r, g, b, 128], ..self }
    }

    /// Snow lies on it, wherever it is level. After its tint; what is somebody's has none.
    pub fn snowy(self) -> Place {
        let [r, g, b, _] = self.tint;
        // (see `snowy` in `draw.wgsl`)
        Place { tint: [r, g, b, 129], ..self }
    }

    /// Its leaves are dry: they have the colour of its tint, not their own green. After its tint, too.
    pub fn withered(self) -> Place {
        let [r, g, b, _] = self.tint;
        Place { tint: [r, g, b, 130], ..self }
    }
}

/// Amounts of light, not colours of a screen: twice as much is twice the number. A white
/// surface that gets 1 is white on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Where the sun is
    pub to: Vec3,
    pub sun: Vec3,
    /// The sky overhead, and what comes from there into the shade
    pub sky: Vec3,
    /// What comes back from the ground
    pub ground: Vec3,
    /// The sky at the horizon, and what everything fades to in the distance
    pub haze: Vec3,
    /// Where that begins and where nothing else is left. Only for an eye in the world
    pub fades: [f32; 2],
    /// How far from such an eye shadows are drawn
    pub reach: f32,
    /// From 0 to 1
    pub clouds: f32,
    /// 0: colours as in nature; 1: as on the pictures of the old games
    pub vivid: f32,
}

/// What is there.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub light: &'a Light,
    /// Seconds that have passed, for wind and waves
    pub time: f32,
    pub land: Option<&'a Terrain>,
    pub places: &'a [Place],
    pub things: &'a [Thing<'a>],
    /// What is so far away that a picture of it is enough: in this picture, then in each one of the sun
    pub stamps: Option<(&'a Stamps, &'a [Vec<Stood>; 1 + shade::LAYERS])>,
    pub suns: &'a Suns,
    /// What throws shadows into the picture: for each one of the sun that is new
    pub shading: [&'a [Thing<'a>]; shade::LAYERS],
    /// People, animals, and whatever else moves
    pub moving: Option<&'a Moving>,
    /// Smoke, fire, dust
    pub smoke: Option<&'a Smoke>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    matrix: Matrix,
    shade: [Matrix; shade::LAYERS],
    eye: [f32; 4],
    to: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    haze: [f32; 4],
    rays: [[f32; 4]; 3],
    mist: [f32; 4],
}

/// What the pictures of the sun are told.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lit {
    matrix: Matrix,
    /// Where the sun is, and the seconds that have passed
    to: [f32; 4],
}

/// How the finished picture is laid over the window.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Laid {
    /// So many pixels are drawn on
    part: [f32; 2],
    /// 1 if the picture is smaller than the window
    smaller: f32,
    rest: f32,
}

/// What is drawn on. Not larger than the picture: a card that draws in tiles empties and keeps all of
/// it, whatever is drawn.
struct Sheet {
    size: (u32, u32),
    /// With all samples of a pixel, if there is more than one
    colour: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    done: wgpu::TextureView,
    bind: wgpu::BindGroup,
    /// In the colours of the screen, if that is made of it before it is enlarged
    finished: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

pub struct Renderer {
    /// Close by, and lit as a whole
    solid: [wgpu::RenderPipeline; 2],
    cut: [wgpu::RenderPipeline; 2],
    /// What is partly in its owner's colour
    owned: wgpu::RenderPipeline,
    /// Leaves close by
    leaf: wgpu::RenderPipeline,
    /// And simple surfaces, without and with holes
    simple_solid: wgpu::RenderPipeline,
    simple_cut: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    stamps: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    shade_solid: wgpu::RenderPipeline,
    shade_cut: wgpu::RenderPipeline,
    shade_stamps: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    shade_ground: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    paint: wgpu::RenderPipeline,
    /// The same in two steps
    finish: [wgpu::RenderPipeline; 2],
    moved: MovedWays,
    smoke: wgpu::RenderPipeline,
    pub(crate) smoke_layout: wgpu::BindGroupLayout,
    pub(crate) moving_layout: wgpu::BindGroupLayout,
    pub(crate) material_layout: wgpu::BindGroupLayout,
    pub(crate) land_layout: wgpu::BindGroupLayout,
    pub(crate) pages: Kit,
    pub(crate) press: Press,
    paint_layout: wgpu::BindGroupLayout,
    pub(crate) repeat: wgpu::Sampler,
    /// The same, not as sharp at a flat angle
    pub(crate) simple: wgpu::Sampler,
    pub(crate) stay: wgpu::Sampler,
    pub(crate) plain: Plain,
    pub(crate) album: Album,
    frame: wgpu::Buffer,
    laid: wgpu::Buffer,
    pub(crate) frame_bind: wgpu::BindGroup,
    /// To make that anew
    kept: Kept,
    mist: Mist,
    /// For each picture of the sun: the picture and its matrix
    shades: [(wgpu::TextureView, wgpu::Buffer, wgpu::BindGroup); shade::LAYERS],
    /// As they were painted last
    painted: [Option<Sun>; shade::LAYERS],
    /// The coarse one so many pictures ago, and whether it would look different by now
    age: u32,
    old: bool,
    places: Option<wgpu::Buffer>,
    sheet: Option<Sheet>,
    /// The format of the pass that gets the picture, and the colours of the screen for it
    target: wgpu::TextureFormat,
    tones: Option<(f32, wgpu::TextureView)>,
    /// How large the picture is
    pub pace: Pace,
    /// As it was made
    pub care: Care,
    /// And with which care everything was loaded that it draws
    loaded: Care,
    /// Is the picture laid into somebody else's pass? Then its time ends with it, and [`Renderer::last`] is not needed
    pub guest: bool,
    /// Tells how long everything takes, if there is one
    pub clock: Option<Clock>,
    /// What is in the last picture, and in the pictures of the sun that were painted for it
    pub counts: [Count; 2],
}

/// How much there was to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// How many times the card was told to draw something: each costs the processor time
    pub calls: u32,
    pub triangles: u32,
}

impl Count {
    /// So many corners were drawn, in so many copies.
    pub(crate) fn one(&mut self, corners: u32, copies: u32) {
        (self.calls, self.triangles) = (self.calls + 1, self.triangles + corners / 3 * copies);
    }
}

impl std::ops::AddAssign for Count {
    fn add_assign(&mut self, other: Count) {
        (self.calls, self.triangles) = (self.calls + other.calls, self.triangles + other.triangles);
    }
}

/// How the last picture was drawn and what it took, for whoever measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// Which of [`Care::LEVELS`]
    pub level: Option<usize>,
    /// The part of the window's size, each way
    pub part: f32,
    /// Milliseconds the card took for the last picture it has told of
    pub card: f32,
    /// See [`Renderer::counts`]
    pub counts: [Count; 2],
}

impl std::fmt::Display for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Drawn { level, part, card, counts: [seen, dark] } = self;
        let level = level.map_or("?".to_owned(), |level| level.to_string());
        write!(f, "detail {level}, {:.0} %, {card:.1} ms, {} calls with {} triangles", part * 100.0, seen.calls, seen.triangles)?;
        write!(f, ", for the sun {} with {}", dark.calls, dark.triangles)
    }
}

/// A renderer that takes more or less care, for the same world: all that takes a while to make is there, so that a
/// thread may get it ready while pictures are drawn with the old one.
pub struct Next {
    pub renderer: Renderer,
    pages: Pages,
}

impl Next {
    /// See [`Renderer::with`].
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, care: Care) -> Next {
        let renderer = Renderer::with(gpu, format, care);
        Next { pages: Pages::new(gpu, &renderer.pages), renderer }
    }

    /// From now on this one draws everything that was made for `renderer`, if that [covers](Renderer::covers) its care.
    pub fn replace(self, gpu: &Gpu, renderer: &mut Renderer, terrain: &mut Terrain, crowd: &mut Crowd) {
        renderer.instead(gpu, self.renderer);
        terrain.follow(gpu, renderer, self.pages);
        crowd.follow(renderer);
    }
}

/// What every pipeline that draws the world gets besides the [`Frame`].
struct Kept {
    layout: wgpu::BindGroupLayout,
    shades: wgpu::TextureView,
    compare: wgpu::Sampler,
    noise: wgpu::TextureView,
}

impl Kept {
    fn bind(&self, device: &wgpu::Device, frame: &wgpu::Buffer, repeat: &wgpu::Sampler, mist: &Mist) -> wgpu::BindGroup {
        let known = mist.view();
        let resources = vec![
            frame.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.shades),
            wgpu::BindingResource::Sampler(&self.compare),
            wgpu::BindingResource::TextureView(&self.noise),
            wgpu::BindingResource::Sampler(repeat),
            wgpu::BindingResource::TextureView(&known),
        ];
        bind(device, &self.layout, resources)
    }
}

/// How what moves is drawn: close by, and lit as a whole.
struct MovedWays {
    dyed: [wgpu::RenderPipeline; 2],
    owned: wgpu::RenderPipeline,
    solid: [wgpu::RenderPipeline; 2],
    cut: [wgpu::RenderPipeline; 2],
    leaf: wgpu::RenderPipeline,
    /// What is only partly there
    grown: wgpu::RenderPipeline,
    shade_solid: wgpu::RenderPipeline,
    shade_cut: wgpu::RenderPipeline,
    shade_grown: wgpu::RenderPipeline,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

pub(crate) const PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
const CUBE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D3,
    multisampled: false,
};
pub(crate) const STACK: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2Array,
    multisampled: false,
};
/// Numbers that can only be read one by one
const LIST: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: false },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
const SHADES: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Depth,
    view_dimension: wgpu::TextureViewDimension::D2Array,
    multisampled: false,
};
pub(crate) const FILTER: wgpu::BindingType =
    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
const COMPARE: wgpu::BindingType =
    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison);
pub(crate) const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

/// Numbered from 0.
pub(crate) fn layout(device: &wgpu::Device, kinds: &[wgpu::BindingType]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = (0..).zip(kinds).map(|(i, kind)| entry(i, *kind)).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("3d"),
        entries: &entries,
    })
}

pub(crate) fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: Vec<wgpu::BindingResource>,
) -> wgpu::BindGroup {
    let entries = (0..).zip(resources);
    let entries = entries.map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("3d"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

pub(crate) fn uniform(device: &wgpu::Device, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("3d"),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// What a pipeline gets for its vertices: buffers, with the size of one entry, whether that is
/// for a whole copy, and its parts.
pub(crate) type Given<'a> = [Buffer<'a>];
type Buffer<'a> = (usize, bool, &'a [wgpu::VertexAttribute]);

const SHAPE: Buffer = (size_of::<Corner>(), false, &wgpu::vertex_attr_array![0 => Uint32x4, 1 => Uint32x4]);
const STANDS: Buffer = (size_of::<Place>(), true, &wgpu::vertex_attr_array![2 => Float32x4, 3 => Uint32x2]);
const MODEL: &Given = &[SHAPE, STANDS];
const MOVED: &Given = &[
    SHAPE,
    (size_of::<Stand>(), true, &wgpu::vertex_attr_array![2 => Float32x4, 3 => Uint32x4]),
    (size_of::<Hold>(), false, &wgpu::vertex_attr_array![4 => Uint32x2]),
];
/// A model that stands nowhere, only to be looked at
pub(crate) const ALONE: &Given = &[SHAPE];
/// Pictures of things: only where they stand, which is in the second buffer
const STAMPS: &Given = &[(0, false, &[]), STANDS];
const TILES: &Given = &[(
    size_of::<Tiled>(),
    true,
    &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
)];
const SEA: &Given = &[(16, false, &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32])];
const GRASS: &Given = &[(
    size_of::<wusel_land::Tuft>(),
    true,
    &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4],
)];

/// How a pipeline treats what it draws.
struct Way<'a> {
    given: &'a Given<'a>,
    vertex: &'a str,
    fragment: Option<&'a str>,
    /// Is it drawn on the picture of the sun?
    shade: bool,
    /// Does it hide what comes later?
    hides: bool,
    blend: Option<wgpu::BlendState>,
    /// Do holes make smooth edges?
    smooth: bool,
}

/// Something that is seen and hides what is behind it.
const SEEN: Way =
    Way { given: MODEL, vertex: "vs", fragment: None, shade: false, hides: true, blend: None, smooth: false };

pub(crate) fn buffers<'a>(given: &Given<'a>) -> Vec<Option<wgpu::VertexBufferLayout<'a>>> {
    let buffer = |(size, copy, attributes): &Buffer<'a>| {
        (!attributes.is_empty()).then_some(wgpu::VertexBufferLayout {
            array_stride: *size as u64,
            step_mode: if *copy { wgpu::VertexStepMode::Instance } else { wgpu::VertexStepMode::Vertex },
            attributes,
        })
    };
    given.iter().map(buffer).collect()
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layouts: &[&wgpu::BindGroupLayout],
    way: Way,
    samples: u32,
) -> wgpu::RenderPipeline {
    let buffers = buffers(way.given);
    let colour = [Some(wgpu::ColorTargetState {
        format: COLOUR,
        blend: way.blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let layouts: Vec<_> = layouts.iter().copied().map(Some).collect();
    let (constant, slope_scale) = match (way.shade, way.blend.is_some() && way.vertex == "vs") {
        // A little further from the sun, or everything would throw shadows on itself
        (true, _) => (2, 2.0),
        // What lies on the ground is a little nearer than it
        (_, true) => (8, 1.0),
        _ => (0, 0.0),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: way.fragment.or(Some(way.vertex)),
        layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d"),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        })),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(way.vertex),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        fragment: way.fragment.map(|name| wgpu::FragmentState {
            module: shader,
            entry_point: Some(name),
            compilation_options: Default::default(),
            targets: if way.shade { &[] } else { &colour },
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(way.hides),
            depth_compare: Some(if way.shade {
                wgpu::CompareFunction::LessEqual
            } else {
                wgpu::CompareFunction::GreaterEqual
            }),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant, slope_scale, clamp: 0.0 },
        }),
        multisample: wgpu::MultisampleState {
            count: if way.shade { 1 } else { samples },
            alpha_to_coverage_enabled: way.smooth && samples > 1,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

/// Of the finished picture before it is enlarged, for a target of this one.
fn finished(target: wgpu::TextureFormat) -> wgpu::TextureFormat {
    if target.is_srgb() { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm }
}

/// The pipeline that brings the finished picture to the caller.
fn painter(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    (fragment, format): (&str, wgpu::TextureFormat),
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("3d paint"),
        layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d paint"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        })),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_paint"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// All shaders with their names, each put together from its pieces.
const SHADERS: [(&str, &str); 5] = [
    ("3d", concat!(include_str!("common.wgsl"), include_str!("draw.wgsl"), include_str!("stamp.wgsl"))),
    ("3d land", concat!(include_str!("common.wgsl"), include_str!("net.wgsl"), include_str!("land.wgsl"))),
    ("3d pages", concat!(include_str!("common.wgsl"), include_str!("net.wgsl"), include_str!("page.wgsl"))),
    ("3d smoke", concat!(include_str!("common.wgsl"), include_str!("smoke.wgsl"))),
    ("3d paint", include_str!("paint.wgsl")),
];

impl Renderer {
    /// `format` of the pass that [`Renderer::paint`] gets. Takes as much care as the card has time for.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Renderer {
        Renderer::with(gpu, format, Care::of(gpu))
    }

    pub fn with(gpu: &Gpu, format: wgpu::TextureFormat, care: Care) -> Renderer {
        let device = &gpu.device;
        let [shader, land, page, puffs, painted] = SHADERS.map(|(label, text)| {
            let source = wgpu::ShaderSource::Wgsl(care.shader(text).into());
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source })
        });
        let frame_layout = layout(device, &[UNIFORM, SHADES, COMPARE, PICTURE, FILTER, PICTURE]);
        let shade_layout = layout(device, &[UNIFORM]);
        let material_layout = layout(
            device,
            &[UNIFORM, FILTER, PICTURE, PICTURE, PICTURE, PICTURE, PICTURE],
        );
        let paint_layout = layout(device, &[PICTURE, FILTER, UNIFORM, CUBE]);
        let land_layout = layout(device, &[UNIFORM, FILTER, STACK, STACK, STACK, PICTURE, LIST, PICTURE, STACK, PICTURE]);
        let world = [&frame_layout, &material_layout];
        let sun = [&shade_layout, &material_layout];
        let make = |layouts: &[&wgpu::BindGroupLayout], way| pipeline(device, &shader, layouts, way, care.samples);
        let shaded = |fragment| {
            make(&sun, Way { vertex: "vs_shade", fragment, shade: true, ..SEEN })
        };
        let moving_layout = layout(device, &[LIST, PICTURE, LIST]);
        let smoke_layout = layout(device, &[UNIFORM, PICTURE, FILTER]);
        let moved = |vertex, fragment, smooth| {
            let way = Way { given: MOVED, vertex, fragment: Some(fragment), smooth, ..SEEN };
            make(&[&frame_layout, &material_layout, &moving_layout], way)
        };
        let moved_shade = |vertex, fragment| {
            let way = Way { given: MOVED, vertex, fragment, shade: true, ..SEEN };
            make(&[&shade_layout, &material_layout, &moving_layout], way)
        };
        let moved = MovedWays {
            dyed: [moved("vs_dyed", "fs_dyed", false), moved("vs_whole_dyed", "fs_whole_dyed", false)],
            owned: moved("vs_owned_moved", "fs_owned", false),
            solid: [moved("vs_plain_moved", "fs_plain", false), moved("vs_whole_moved", "fs_whole", false)],
            cut: [moved("vs_plain_moved", "fs_plain_cut", true), moved("vs_whole_moved", "fs_whole_cut", true)],
            leaf: moved("vs_leaf_moved", "fs_leaf", true),
            grown: moved("vs_grown", "fs_grown", true),
            shade_solid: moved_shade("vs_shade_moved", None),
            shade_cut: moved_shade("vs_shade_moved", Some("fs_shade")),
            shade_grown: moved_shade("vs_shade_grown", Some("fs_shade_grown")),
        };
        let pages = Kit::new(device, &frame_layout, &land_layout, &page, &care);
        let press = Press::new(device, &material_layout, &shader);
        let on_land = [&frame_layout, &land_layout];
        let ground = Way { given: TILES, vertex: "vs_land", fragment: Some("fs_land"), ..SEEN };
        let shade_ground = Way { given: TILES, vertex: "vs_land_shade", shade: true, ..SEEN };
        let water = |given, vertex, fragment| Way {
            given,
            vertex,
            fragment: Some(fragment),
            hides: false,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..SEEN
        };
        let grass = Way { given: GRASS, vertex: "vs_grass", fragment: Some("fs_grass"), ..SEEN };
        let sampler = |mode, compare, sharp: u16| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("3d"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: match compare {
                    Some(_) => wgpu::MipmapFilterMode::Nearest,
                    None => wgpu::MipmapFilterMode::Linear,
                },
                // Ground seen at a flat angle stays sharp
                anisotropy_clamp: sharp.min(care.sharp),
                compare,
                ..Default::default()
            })
        };
        let stay = wgpu::AddressMode::ClampToEdge;
        let compare = sampler(stay, Some(wgpu::CompareFunction::LessEqual), 1);
        let pictures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d shade"),
            size: wgpu::Extent3d {
                width: care.shade,
                height: care.shade,
                depth_or_array_layers: shade::LAYERS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layer = |i: usize| {
            let picture = pictures.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let matrix = uniform(device, size_of::<Lit>());
            let bind = bind(device, &shade_layout, vec![matrix.as_entire_binding()]);
            (picture, matrix, bind)
        };
        let all = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let repeat = sampler(wgpu::AddressMode::Repeat, None, 8);
        let frame = uniform(device, size_of::<Frame>());
        let kept = Kept { layout: frame_layout.clone(), shades: all, compare, noise: noise::picture(gpu) };
        let mist = Mist::none(gpu);
        let frame_bind = kept.bind(device, &frame, &repeat, &mist);
        Renderer {
            solid: [
                make(&world, Way { fragment: Some("fs_solid"), ..SEEN }),
                make(&world, Way { vertex: "vs_whole", fragment: Some("fs_whole"), ..SEEN }),
            ],
            cut: [
                make(&world, Way { fragment: Some("fs_cut"), smooth: true, ..SEEN }),
                make(&world, Way { vertex: "vs_whole", fragment: Some("fs_whole_cut"), smooth: true, ..SEEN }),
            ],
            simple_solid: make(&world, Way { vertex: "vs_plain", fragment: Some("fs_plain"), ..SEEN }),
            simple_cut: make(&world, Way { vertex: "vs_plain", fragment: Some("fs_plain_cut"), smooth: true, ..SEEN }),
            owned: make(&world, Way { vertex: "vs_owned", fragment: Some("fs_owned"), ..SEEN }),
            leaf: make(&world, Way { vertex: "vs_leaf", fragment: Some("fs_leaf"), smooth: true, ..SEEN }),
            blend: make(
                &world,
                Way {
                    fragment: Some("fs_blend"),
                    hides: false,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    ..SEEN
                },
            ),
            stamps: make(
                &[&frame_layout, &press.layout],
                Way { given: STAMPS, vertex: "vs_stamp", fragment: Some("fs_stamp"), smooth: true, ..SEEN },
            ),
            sky: make(
                &[&frame_layout],
                Way { given: &[], vertex: "vs_sky", fragment: Some("fs_sky"), hides: false, ..SEEN },
            ),
            shade_solid: shaded(None),
            shade_cut: shaded(Some("fs_shade")),
            shade_stamps: make(
                &[&shade_layout, &press.layout],
                Way { given: STAMPS, vertex: "vs_stamp_shade", fragment: Some("fs_stamp_shade"), shade: true, ..SEEN },
            ),
            ground: pipeline(device, &land, &[&frame_layout, &land_layout, &pages.layout], ground, care.samples),
            shade_ground: pipeline(device, &land, &[&shade_layout, &land_layout], shade_ground, care.samples),
            water: pipeline(device, &land, &on_land, water(TILES, "vs_water", "fs_water"), care.samples),
            sea: pipeline(device, &land, &on_land, water(SEA, "vs_sea", "fs_sea"), care.samples),
            grass: pipeline(device, &land, &on_land, grass, care.samples),
            smoke: pipeline(device, &puffs, &[&frame_layout, &smoke_layout], water(smoke::GIVEN, "vs_puff", "fs_puff"), care.samples),
            smoke_layout,
            paint: painter(device, &painted, &paint_layout, ("fs_paint", format)),
            finish: [("fs_finish", finished(format)), ("fs_finished", format)].map(|way| painter(device, &painted, &paint_layout, way)),
            moved,
            moving_layout,
            material_layout,
            land_layout,
            pages,
            press,
            paint_layout,
            repeat,
            stay: sampler(stay, None, 1),
            simple: sampler(wgpu::AddressMode::Repeat, None, 2),
            plain: Plain::new(gpu),
            album: Album::default(),
            frame,
            laid: uniform(device, size_of::<Laid>()),
            frame_bind,
            kept,
            mist,
            shades: std::array::from_fn(layer),
            painted: [None; shade::LAYERS],
            age: 0,
            old: false,
            places: None,
            sheet: None,
            target: format,
            tones: None,
            pace: Pace::fixed(1.0),
            care,
            loaded: care,
            guest: false,
            clock: None,
            counts: [Count::default(); 2],
        }
    }

    /// Is what was loaded with this one, or with the one it came instead of, good enough for so much care? Then a new
    /// one can come instead of it, and nothing has to be loaded again: [`Next`].
    pub fn covers(&self, care: &Care) -> bool {
        self.loaded.covers(care)
    }

    pub fn drawn(&self) -> Drawn {
        Drawn { level: self.care.number(), part: self.pace.part(), card: self.pace.last, counts: self.counts }
    }

    /// `next` comes instead of this one.
    fn instead(&mut self, gpu: &Gpu, next: Renderer) {
        let old = std::mem::replace(self, next);
        (self.mist, self.album, self.loaded) = (old.mist, old.album, old.loaded);
        (self.tones, self.clock, self.guest) = (old.tones, old.clock, old.guest);
        self.frame_bind = self.kept.bind(&gpu.device, &self.frame, &self.repeat, &self.mist);
    }

    /// The pictures of the sun that this view needs.
    pub fn suns(&self, view: &View, light: &Light) -> Suns {
        /// While the world changes all the time, the coarse one is painted again after so many pictures.
        const OFTEN: u32 = 24;
        let [fine, coarse] = self.painted;
        // (one painted for the last picture may be good for this one, too)
        let fine = fine.filter(|sun| self.care.turns && sun.new);
        // (and that is when there is time for the coarse one)
        let coarse = coarse.filter(|_| !self.old || self.age < OFTEN || self.care.turns && fine.is_none());
        let suns = Suns::new(view, light.to, (light.reach, self.care.shade), self.care.wide, [fine, coarse]);
        if self.care.shadows { suns } else { suns.none() }
    }

    /// Something has changed in the world that throws shadows. Those of what is close are right in the
    /// next picture, the others soon.
    pub fn changed(&mut self) {
        self.old = true;
    }

    /// What the player knows of the land, for each node of it: 0 is black, 255 as bright as day. What
    /// changes does so little by little.
    pub fn known(&mut self, gpu: &Gpu, shape: &Shape, known: &[u8]) {
        if self.mist.fits(shape) {
            self.mist.tell(known);
            return;
        }
        self.mist = Mist::new(gpu, shape, known);
        self.frame_bind = self.kept.bind(&gpu.device, &self.frame, &self.repeat, &self.mist);
    }

    /// A picture begins, when the last one is handed over: tells how large it will be for a window of
    /// this size.
    pub fn begin(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, window: (u32, u32)) -> (u32, u32) {
        if let Some(clock) = &mut self.clock {
            clock.begin(encoder);
        }
        self.pace.decide(gpu);
        self.pace.part_of(window)
    }

    /// Draws the world for the next [`Renderer::paint`] into a window of this size.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        size: (u32, u32),
        view: &View,
        world: World,
    ) {
        let World { light, time, land, places, things, stamps, suns, shading, moving, smoke } = world;
        let four = |[x, y, z]: Vec3, w| [x, y, z, w];
        let [fine, coarse] = suns.all;
        let frame = Frame {
            matrix: view.matrix,
            shade: suns.all.map(|sun| sun.matrix),
            eye: view.eye,
            to: four(suns.to, light.fades[0]),
            sun: four(light.sun, light.fades[1]),
            sky: four(light.sky, fine.pixel),
            ground: four(light.ground, coarse.pixel),
            haze: four(light.haze, 1.0 / self.care.shade as f32),
            rays: {
                let [a, b, c] = view.rays;
                [four(a, time), four(b, light.clouds), four(c, view.clear)]
            },
            mist: self.mist.at(gpu, time),
        };
        gpu.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let part = self.pace.part_of(size);
        let laid = Laid {
            part: [part.0 as f32, part.1 as f32],
            smaller: f32::from(u8::from(part != size)),
            rest: 0.0,
        };
        gpu.queue.write_buffer(&self.laid, 0, bytemuck::bytes_of(&laid));
        for ((_, buffer, _), sun) in self.shades.iter().zip(&suns.all).filter(|(_, sun)| sun.new) {
            let lit = Lit { matrix: sun.matrix, to: four(suns.to, time) };
            gpu.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&lit));
        }
        self.age = self.age.saturating_add(1);
        self.painted[0] = Some(fine);
        if coarse.new {
            (self.painted[1], self.age, self.old) = (Some(coarse), 0, false);
        }
        self.write_places(gpu, places);
        let small = self.care.finished && part != size;
        if self.tones.as_ref().is_none_or(|(vivid, _)| *vivid != light.vivid) {
            self.tones = Some((light.vivid, tone::cube(gpu, light.vivid, self.target)));
            self.sheet = None;
        }
        if let Some((_, tones)) = &self.tones
            && self.sheet.as_ref().is_none_or(|s| s.size != part || s.finished.is_some() != small)
        {
            self.sheet = Some(self.sheet(gpu, part, tones, small));
        }
        let (Some(sheet), Some(places)) = (&self.sheet, &self.places) else { return };
        let bumps = self.care.bumps;
        self.pace.begin();
        let mut first = self.pace.first();
        let mut clock = self.clock.as_mut();
        if let Some(clock) = &mut clock {
            clock.between(encoder, "pages");
        }
        let (mut seen, mut dark) = (Count::default(), Count::default());
        for (i, (picture, _, bind)) in self.shades.iter().enumerate().filter(|(i, _)| suns.all[*i].new) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d shade"),
                depth_stencil_attachment: Some(depth(picture, 1.0, wgpu::StoreOp::Store)),
                timestamp_writes: first.take(),
                ..Default::default()
            });
            pass.set_bind_group(0, bind, &[]);
            pass.set_vertex_buffer(1, places.slice(..));
            dark += draw_dark(&mut pass, &self.shade_solid, (shading[i], bumps), |_| true);
            dark += draw(&mut pass, &self.shade_cut, (shading[i], bumps), |m, _| m.cut());
            if let Some(moving) = moving.filter(|_| i == 0)
                && moving.begin(&mut pass, 1)
            {
                let things = moving.things(1);
                dark += draw_dark(&mut pass, &self.moved.shade_solid, (&things, bumps), |away| away != CUT);
                dark += draw(&mut pass, &self.moved.shade_cut, (&things, bumps), |m, away| m.cut() && away != CUT);
                dark += draw(&mut pass, &self.moved.shade_grown, (&things, bumps), |m, away| m.alpha != Alpha::Blend && away == CUT);
                pass.set_vertex_buffer(1, places.slice(..));
            }
            if let Some((stamps, stood)) = stamps {
                pass.set_pipeline(&self.shade_stamps);
                dark += stamps.draw(&mut pass, &stood[1 + i]);
            }
            if let Some(land) = land {
                pass.set_pipeline(&self.shade_ground);
                dark += land.draw_shade(&mut pass, i);
            }
            drop(pass);
            if let Some(clock) = &mut clock {
                clock.between(encoder, if i == 0 { "shade" } else { "far-shade" });
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: sheet.colour.as_ref().unwrap_or(&sheet.done),
                depth_slice: None,
                resolve_target: sheet.colour.as_ref().map(|_| &sheet.done),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: if sheet.colour.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                },
            })],
            depth_stencil_attachment: Some(depth(&sheet.depth, 0.0, wgpu::StoreOp::Discard)),
            timestamp_writes: if self.guest && sheet.finished.is_none() { self.pace.both(first) } else { first },
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_bind, &[]);
        pass.set_vertex_buffer(1, places.slice(..));
        let mut mark = |pass: &mut _, name| {
            if let Some(clock) = &mut clock {
                clock.mark(pass, name);
            }
        };
        let [close, whole] = &self.solid;
        seen += draw(&mut pass, &self.simple_solid, (things, bumps), |m, away| m.alpha == Alpha::Solid && m.sort(bumps) == Sort::Simple && away < 2);
        seen += draw(&mut pass, close, (things, bumps), |m, away| m.alpha == Alpha::Solid && !matches!(m.sort(bumps), Sort::Simple | Sort::Owned) && away < 2);
        seen += draw(&mut pass, whole, (things, bumps), |m, away| m.alpha == Alpha::Solid && m.sort(bumps) != Sort::Owned && away > 1);
        seen += draw(&mut pass, &self.owned, (things, bumps), |m, _| m.sort(bumps) == Sort::Owned);
        mark(&mut pass, "solid");
        let [close, whole] = &self.cut;
        seen += draw(&mut pass, &self.leaf, (things, bumps), |m, away| m.cut() && m.sort(bumps) == Sort::Leaves && away < 1);
        seen += draw(&mut pass, &self.simple_cut, (things, bumps), |m, away| m.cut() && m.sort(bumps) == Sort::Simple && away < 1);
        seen += draw(&mut pass, close, (things, bumps), |m, away| m.cut() && m.sort(bumps) == Sort::Full && away < 1);
        seen += draw(&mut pass, whole, (things, bumps), |m, away| m.cut() && away > 0);
        mark(&mut pass, "leaves");
        if let Some(moving) = moving
            && moving.begin(&mut pass, 0)
        {
            let things = moving.things(0);
            let MovedWays { dyed, owned, solid, cut, leaf, grown, .. } = &self.moved;
            seen += draw(&mut pass, owned, (&things, bumps), |m, away| m.sort(bumps) == Sort::Owned && away != CUT);
            seen += draw(&mut pass, leaf, (&things, bumps), |m, away| m.sort(bumps) == Sort::Leaves && m.cut() && away == 0);
            seen += draw(&mut pass, grown, (&things, bumps), |m, away| m.alpha != Alpha::Blend && away == CUT);
            for (i, far) in [false, true].into_iter().enumerate() {
                let near = |away: u8| away != CUT && (away > 1) == far;
                seen += draw(&mut pass, &dyed[i], (&things, bumps), |m, away| m.sort(bumps) == Sort::Dyed && near(away));
                seen += draw(&mut pass, &solid[i], (&things, bumps), |m, away| m.alpha == Alpha::Solid && !matches!(m.sort(bumps), Sort::Dyed | Sort::Owned) && near(away));
                seen += draw(&mut pass, &cut[i], (&things, bumps), |m, away| {
                    m.cut() && m.sort(bumps) != Sort::Dyed && !(m.sort(bumps) == Sort::Leaves && away == 0) && near(away)
                });
            }
            pass.set_vertex_buffer(1, places.slice(..));
            mark(&mut pass, "moving");
        }
        if let Some((stamps, stood)) = stamps {
            pass.set_pipeline(&self.stamps);
            seen += stamps.draw(&mut pass, &stood[0]);
            mark(&mut pass, "stamps");
        }
        if let Some(land) = land {
            pass.set_pipeline(&self.grass);
            seen += land.draw_grass(&mut pass);
            mark(&mut pass, "grass");
            pass.set_pipeline(&self.ground);
            seen += land.draw_ground(&mut pass);
            mark(&mut pass, "ground");
        }
        pass.set_pipeline(&self.sky);
        pass.draw(0..3, 0..1);
        seen.one(3, 1);
        mark(&mut pass, "sky");
        if let Some(land) = land {
            pass.set_pipeline(&self.water);
            seen += land.draw_water(&mut pass);
            pass.set_pipeline(&self.sea);
            seen += land.draw_sea(&mut pass);
            mark(&mut pass, "water");
        }
        seen += draw(&mut pass, &self.blend, (things, bumps), |m, _| m.alpha == Alpha::Blend);
        if let Some(smoke) = smoke {
            pass.set_pipeline(&self.smoke);
            seen += smoke.draw(&mut pass);
            mark(&mut pass, "smoke");
        }
        drop(pass);
        self.counts = [seen, dark];
        if let Some((finished, _)) = &sheet.finished {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d finish"),
                color_attachments: &[Some(over(finished))],
                timestamp_writes: self.pace.last().filter(|_| self.guest),
                ..Default::default()
            });
            pass.set_pipeline(&self.finish[0]);
            pass.set_bind_group(0, &sheet.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(clock) = &mut clock {
            clock.between(encoder, "end");
            clock.end(encoder);
        }
        if self.guest {
            self.pace.end(encoder);
        }
    }

    /// For the pass that [`Renderer::paint`] is called in, so that its time counts for the size of the
    /// next pictures; [`Renderer::done`] has to follow. Without both the size stays as it is, unless
    /// [`Renderer::guest`] is set.
    pub fn last(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.pace.last().filter(|_| !self.guest)
    }

    /// The pass with [`Renderer::last`] is over.
    pub fn done(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.pace.end(encoder);
    }

    /// Lays the picture over the pass's viewport.
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(sheet) = &self.sheet {
            let (way, bind) = match &sheet.finished {
                Some((_, bind)) => (&self.finish[1], bind),
                None => (&self.paint, &sheet.bind),
            };
            pass.set_pipeline(way);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn write_places(&mut self, gpu: &Gpu, places: &[Place]) {
        let none = [Place::new([0.0; 3], 0.0, 0.0)];
        write(gpu, &mut self.places, "3d places", bytemuck::cast_slice(if places.is_empty() { &none } else { places }));
    }

    /// `small`: is it finished before it is enlarged?
    fn sheet(&self, gpu: &Gpu, size: (u32, u32), tones: &wgpu::TextureView, small: bool) -> Sheet {
        let texture = |format, sample_count, more| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("3d sheet"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let samples = self.care.samples;
        let done = texture(COLOUR, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let shown = |picture: &wgpu::TextureView| {
            let resources = vec![
                wgpu::BindingResource::TextureView(picture),
                wgpu::BindingResource::Sampler(&self.stay),
                self.laid.as_entire_binding(),
                wgpu::BindingResource::TextureView(tones),
            ];
            bind(&gpu.device, &self.paint_layout, resources)
        };
        let finished = small.then(|| {
            let picture = texture(finished(self.target), 1, wgpu::TextureUsages::TEXTURE_BINDING);
            let bind = shown(&picture);
            (picture, bind)
        });
        Sheet {
            size,
            // (nobody needs them once the picture is there: a card that draws in tiles has no memory for them)
            colour: (samples > 1).then(|| texture(COLOUR, samples, wgpu::TextureUsages::TRANSIENT_ATTACHMENT)),
            depth: texture(DEPTH, samples, wgpu::TextureUsages::TRANSIENT_ATTACHMENT),
            bind: shown(&done),
            done,
            finished,
        }
    }
}

/// Writes what stands where for a picture; the buffer becomes larger if it has to.
pub(crate) fn write(gpu: &Gpu, buffer: &mut Option<wgpu::Buffer>, label: &str, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let size = bytes.len() as u64;
    if buffer.as_ref().is_none_or(|b| b.size() < size) {
        *buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size.next_power_of_two(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buffer) = buffer {
        gpu.queue.write_buffer(buffer, 0, bytes);
    }
}

/// Something to draw on that is covered completely.
pub(crate) fn over(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Default::default() }
}

pub(crate) fn depth(
    view: &wgpu::TextureView,
    empty: f32,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    let load = wgpu::LoadOp::Clear(empty);
    let depth_ops = Some(wgpu::Operations { load, store });
    wgpu::RenderPassDepthStencilAttachment { view, depth_ops, stencil_ops: None }
}

/// All things of the `wanted` kind of material and coarseness. Tells how much that is.
fn draw(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    (things, bumps): (&[Thing], bool),
    wanted: impl Fn(&Material, u8) -> bool,
) -> Count {
    draw_each(pass, pipeline, bumps, things.iter().filter(|t| wanted(t.material, t.away)).cloned())
}

/// The shadows of all that is solid. They don't look like anything, so that parts of a mesh are drawn as one that
/// follow each other, whatever they are made of; only the wind has to move them the same way.
fn draw_dark(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    (things, bumps): (&[Thing], bool),
    wanted: impl Fn(u8) -> bool,
) -> Count {
    let mut things = things.iter().filter(|t| t.material.alpha == Alpha::Solid && wanted(t.away)).cloned().peekable();
    let whole = std::iter::from_fn(|| {
        let mut thing = things.next()?;
        while let Some(next) = things.next_if(|next| next.follows(&thing)) {
            thing.part.end = next.part.end;
        }
        Some(thing)
    });
    draw_each(pass, pipeline, bumps, whole)
}

/// With their `bumps` and all that, or without.
fn draw_each<'a>(
    pass: &mut wgpu::RenderPass<'_>,
    pipeline: &wgpu::RenderPipeline,
    bumps: bool,
    things: impl Iterator<Item = Thing<'a>>,
) -> Count {
    let (mut last, mut count): (Option<Thing>, _) = (None, Count::default());
    for thing in things {
        if last.is_none() {
            pass.set_pipeline(pipeline);
        }
        if last.as_ref().is_none_or(|l| !std::ptr::eq(l.material, thing.material)) {
            pass.set_bind_group(1, thing.material.bind(bumps), &[]);
        }
        if last.as_ref().is_none_or(|l| !std::ptr::eq(l.mesh, thing.mesh)) {
            pass.set_vertex_buffer(0, thing.mesh.vertices.slice(..));
            pass.set_index_buffer(thing.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(holds) = &thing.mesh.holds {
                pass.set_vertex_buffer(2, holds.slice(..));
            }
        }
        pass.draw_indexed(thing.part.clone(), 0, thing.places.clone());
        count.one(thing.part.len() as u32, thing.places.len() as u32);
        last = Some(thing);
    }
    count
}

#[cfg(test)]
mod tests {
    use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

    use super::*;

    #[test]
    fn all_copies_count() {
        let (mut all, mut one) = (Count::default(), Count::default());
        one.one(300, 20);
        one.one(6, 4);
        all += one;
        all += one;
        assert_eq!(all, Count { calls: 4, triangles: 2 * (2000 + 8) });
        let drawn = Drawn { level: Some(2), part: 0.6, card: 12.5, counts: [all, Count::default()] };
        assert_eq!(drawn.to_string(), "detail 2, 60 %, 12.5 ms, 4 calls with 4016 triangles, for the sun 0 with 0");
    }

    /// Needs no card: what is wrong in a shader is found here and not when somebody wants to see the land in 3D.
    #[test]
    fn every_shader_is_right_with_every_care() {
        // How large these are here
        let sizes = [
            ("3d", "Frame", size_of::<Frame>()),
            ("3d", "Shade", size_of::<Lit>()),
            ("3d land", "Frame", size_of::<Frame>()),
            ("3d land", "Look", crate::land::TOLD),
            ("3d land", "Shade", size_of::<Lit>()),
            ("3d pages", "Look", crate::land::TOLD),
            ("3d smoke", "Frame", size_of::<Frame>()),
            ("3d paint", "Laid", size_of::<Laid>()),
        ];
        // Nothing that not every card has, but numbers of half the bits that lie in others: wgpu has them everywhere
        let able = Capabilities::SHADER_FLOAT16_IN_FLOAT32;
        let mut wrong = Vec::new();
        for (level, care) in Care::LEVELS.iter().enumerate() {
            for (label, text) in SHADERS {
                let text = care.shader(text);
                let module = match wgpu::naga::front::wgsl::parse_str(&text) {
                    Ok(module) => module,
                    Err(error) => {
                        wrong.push(format!("{label}, level {level}: {}", error.emit_to_string(&text)));
                        continue;
                    }
                };
                if let Err(error) = Validator::new(ValidationFlags::all(), able).validate(&module) {
                    wrong.push(format!("{label}, level {level}: {}", error.emit_to_string(&text)));
                }
                for (_, name, size) in sizes.iter().filter(|(of, ..)| *of == label) {
                    let found = module.types.iter().find_map(|(_, t)| match t.inner {
                        wgpu::naga::TypeInner::Struct { span, .. } if t.name.as_deref() == Some(*name) => Some(span),
                        _ => None,
                    });
                    if found != Some(*size as u32) {
                        wrong.push(format!("{label}, level {level}: {name} has {found:?} bytes, here {size}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
