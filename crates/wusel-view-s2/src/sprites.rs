// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures over the land: an atlas that is filled when a picture is needed for
//! the first time, and one draw call for all pictures of a frame.
//!
//! [`wusel_gpu::sprite`] is not used since pictures here have a layer in the
//! player's colour, must be drawn strictly one after another (so all atlas
//! pages are layers of one texture), and are enlarged in two ways.

use crate::look::{Image, Look, PictureId};
use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet};
use wusel_gpu::fine::{Fine, FineStore, Finer, InFiles, Maker};

/// Width and height of an atlas page.
const PAGE: u32 = 2048;
/// Transparent pixels between pictures.
const GAP: u32 = 2;
/// Shadow, drawn by darkening.
const SHADOW: u16 = 1;
/// Has a layer in the player's colour.
const PLAYER: u16 = 2;
/// With [`SHADOW`]: covers the ground with the tint.
const COLOURED: u16 = 4;
/// Is one of the finer pictures: its place is given in parts of the page.
const FINE: u16 = 8;

/// A picture in the atlas, without its empty border.
#[derive(Debug, Clone, Default)]
pub(crate) struct Entry {
    layer: u16,
    texels: [u16; 4],
    /// From the picture's origin to the top left corner, picture pixels.
    offset: [f32; 2],
    player: bool,
    /// One bit per pixel that is not transparent, row by row.
    mask: Vec<u8>,
}

impl Entry {
    /// Whether there is something at a pixel.
    fn solid(&self, x: usize, y: usize) -> bool {
        let [_, _, w, h] = self.texels.map(usize::from);
        let i = y * w + x;
        x < w && y < h && self.mask[i / 8] >> (i % 8) & 1 != 0
    }
}

/// A look's number and one of its pictures.
pub(crate) type Key = (usize, PictureId);

/// A picture as the graphics card gets it, without its empty border.
pub(crate) struct Ready {
    width: u32,
    height: u32,
    /// Its own colours, then the layer in the player's.
    layers: Vec<Vec<u8>>,
    offset: [f32; 2],
    mask: Vec<u8>,
}

/// Everything about a picture that needs no graphics card.
pub(crate) fn ready(look: &dyn Look, picture: PictureId) -> Option<Ready> {
    let image = look.image(picture)?;
    let bytes = image.width as usize * image.height as usize * 4;
    let layers = [Some(&image.rgba), image.player.as_ref()];
    if bytes == 0 || layers.iter().flatten().any(|l| l.len() != bytes) {
        log::warn!("picture of {}x{} with wrong size", image.width, image.height);
        return None;
    }
    let [left, top, w, h] = trim(&image);
    if w == 0 {
        return None;
    }
    let mut mask = vec![0u8; (w as usize * h as usize).div_ceil(8)];
    let mut cut = |pixels: &Vec<u8>| {
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for row in top..top + h {
            let start = (row * image.width + left) as usize * 4;
            for p in pixels[start..start + w as usize * 4].chunks_exact(4) {
                if p[3] > 0 {
                    let i = data.len() / 4;
                    mask[i / 8] |= 1 << (i % 8);
                }
                let a = p[3] as u32;
                let by = |c: u8| ((c as u32 * a + 127) / 255) as u8;
                data.extend([by(p[0]), by(p[1]), by(p[2]), p[3]]);
            }
        }
        data
    };
    let layers = layers.into_iter().flatten().map(&mut cut).collect();
    let offset = [(left as i32 - image.origin[0]) as f32, (top as i32 - image.origin[1]) as f32];
    Some(Ready { width: w, height: h, layers, offset, mask })
}

struct Shelf {
    layer: u32,
    y: u32,
    height: u32,
    x: u32,
}

/// Finds room for rectangles in pages.
#[derive(Default)]
struct Shelves {
    shelves: Vec<Shelf>,
    /// Pages, and the first free row of the last one.
    pages: u32,
    bottom: u32,
}

impl Shelves {
    /// Page and place for a picture, `None` if it is larger than a page.
    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32, u32)> {
        let (w, h) = (w + GAP, h + GAP);
        if w + GAP > PAGE || h + GAP > PAGE {
            return None;
        }
        let fits = |s: &&mut Shelf| s.height >= h && s.x + w <= PAGE;
        // Not a flat picture on a high shelf.
        let tight = |s: &&mut Shelf| s.height <= h + h / 4 + 4;
        let best = self.shelves.iter_mut().filter(fits).filter(tight).min_by_key(|s| s.height);
        if let Some(shelf) = best {
            let x = shelf.x;
            shelf.x += w;
            return Some((shelf.layer, x, shelf.y));
        }
        let height = h.div_ceil(8) * 8;
        if self.pages == 0 || self.bottom + height > PAGE {
            self.pages += 1;
            self.bottom = GAP;
        }
        let height = height.min(PAGE - self.bottom);
        let (layer, y) = (self.pages - 1, self.bottom);
        self.bottom += height;
        self.shelves.push(Shelf { layer, y, height, x: GAP + w });
        Some((layer, GAP, y))
    }
}

/// Removes empty rows and columns at the edges: many pictures of the original
/// are mostly empty. Returns the first column and row and the new size.
fn trim(image: &Image) -> [u32; 4] {
    let [mut left, mut top, mut right, mut bottom] = [image.width, image.height, 0, 0];
    let layers = [Some(&image.rgba), image.player.as_ref()];
    for (i, pixel) in layers.into_iter().flatten().flat_map(|l| l.chunks_exact(4).enumerate()) {
        if pixel[3] != 0 {
            let (x, y) = (i as u32 % image.width, i as u32 / image.width);
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), bottom.max(y + 1));
        }
    }
    if right == 0 { [0; 4] } else { [left, top, right - left, bottom - top] }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
struct Instance {
    at: [f32; 2],
    size: [f32; 2],
    texels: [u16; 4],
    layer: [u16; 2],
    tint: [u8; 4],
    player: [[u8; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    size: [f32; 2],
    smooth: u32,
    srgb: u32,
}

/// How to draw a picture.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Draw {
    /// Where its origin is, in pixels of the target.
    pub at: [f32; 2],
    /// Pixels of the target per picture pixel.
    pub scale: f32,
    pub shadow: bool,
    /// Instead of darkening, for a shadow.
    pub shadow_color: Option<[u8; 3]>,
    pub visible: f32,
    /// With alpha.
    pub tint: [u8; 4],
    /// Bright to dark, see [`crate::scene::Player::shades`].
    pub player: [[u8; 3]; 4],
    /// Whatever the caller wants to know when the picture is clicked.
    pub owner: u32,
}

/// A picture that can be hit: where its original is, without the hidden rows.
struct Behind {
    entry: u32,
    owner: u32,
    at: [f32; 2],
    size: [f32; 2],
    hidden: u16,
    shadow: bool,
}

/// Finer pictures for some of a look's.
struct Finest {
    from: Box<dyn Finer>,
    store: FineStore,
    /// For pictures in their own size and enlarged ones; and if any is made smaller.
    pipelines: [wgpu::RenderPipeline; 2],
    /// The largest one in the frame that is being put together: pixels of the target for one of
    /// the original's.
    scale: f32,
}

pub(crate) struct Sprites {
    shelves: Shelves,
    /// By look and picture. `None`: there is no such picture.
    known: HashMap<Key, Option<u32>>,
    entries: Vec<Entry>,
    texture: wgpu::Texture,
    layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    frame: wgpu::Buffer,
    /// For pictures in their own size and enlarged ones; and if any is made smaller.
    pipelines: [wgpu::RenderPipeline; 2],
    /// Who can make [`Self::finest`], as soon as there is something to show it could be for.
    maker: Option<Maker>,
    /// Some picture of the list is made smaller.
    smaller: bool,
    wanted: bool,
    finest: Option<Finest>,
    format: wgpu::TextureFormat,
    list: Vec<Instance>,
    /// For each instance.
    behind: Vec<Behind>,
    buffer: wgpu::Buffer,
    /// Nothing is drawn, only what is missing for it is written down.
    noted: Option<HashSet<Key>>,
}

fn new_texture(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sprite atlas"),
        size: wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn new_buffer(device: &wgpu::Device, instances: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprites"),
        size: (instances * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn new_bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame: &wgpu::Buffer,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sprites"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// `finer`: the layout of a store with finer pictures, if there is one.
fn new_pipelines(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::BindGroupLayout,
    finer: Option<&wgpu::BindGroupLayout>,
) -> [wgpu::RenderPipeline; 2] {
    let shader = device.create_shader_module(wgpu::include_wgsl!("sprites.wgsl"));
    let groups: Vec<_> = std::iter::once(layout).chain(finer).map(Some).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sprites"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    // (what is the same for all pixels of a picture is not asked for each of them)
    let options = |smaller: bool| [("SMALLER", smaller as u8 as f64), ("SRGB", format.is_srgb() as u8 as f64), ("PAGE", PAGE as f64)];
    [false, true].map(|smaller| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sprites"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("place"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32x2, 2 => Uint16x4, 3 => Uint16x2,
                    4 => Unorm8x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Unorm8x4,
                    8 => Unorm8x4
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(if finer.is_some() { "paint_finer" } else { "paint" }),
            compilation_options: wgpu::PipelineCompilationOptions { constants: &options(smaller), ..Default::default() },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    }))
}

impl Sprites {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                }),
                entry(1, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                }),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipelines = new_pipelines(device, format, &layout, None);
        // Two layers: with one, OpenGL would make a plain texture of it.
        let texture = new_texture(device, 2);
        Self {
            shelves: Shelves::default(),
            known: HashMap::new(),
            entries: Vec::new(),
            bind: new_bind(device, &layout, &frame, &texture, &sampler),
            texture,
            layout,
            sampler,
            frame,
            pipelines,
            smaller: false,
            maker: None,
            wanted: false,
            finest: None,
            format,
            list: Vec::new(),
            behind: Vec::new(),
            buffer: new_buffer(device, 4096),
            noted: None,
        }
    }

    /// From now on there may be finer pictures than those of the looks; `None`: no more.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        if maker.is_none() {
            (self.wanted, self.finest) = (false, None);
        }
        self.maker = maker;
    }

    /// Before the first picture of a frame.
    pub fn begin_finer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.finest.is_none() && std::mem::take(&mut self.wanted) {
            let made = self.maker.as_ref().and_then(|make| make(device));
            self.finest = made.map(|(from, budget)| {
                let store = FineStore::new(device, budget);
                let pipelines = new_pipelines(device, self.format, &self.layout, Some(store.layout()));
                Finest { from, store, pipelines, scale: 0.0 }
            });
            if self.finest.is_none() {
                self.maker = None;
            }
        }
        if let Some(f) = &mut self.finest {
            f.from.update(&mut f.store, device, queue, std::mem::take(&mut f.scale));
        }
    }

    /// The finer one of a picture, if it is there. `scale`: how large the original is drawn.
    pub fn finer(&mut self, which: InFiles, scale: f32, color: [u8; 3]) -> Option<Fine> {
        self.wanted = true;
        let f = self.finest.as_mut()?;
        f.scale = f.scale.max(scale);
        f.from.get(&mut f.store, which, color)
    }

    pub fn has_finer(&self) -> bool {
        self.maker.is_some()
    }

    /// Finer pictures are on their way.
    pub fn is_loading(&self) -> bool {
        self.finest.as_ref().map_or(self.wanted && self.maker.is_some(), |f| f.from.is_busy())
    }

    /// Nobody gets an entry from now on, until [`Self::missing`].
    pub fn only_note(&mut self) {
        self.noted = Some(HashSet::new());
    }

    /// The pictures of those entries that are not there yet.
    pub fn missing(&mut self) -> HashSet<Key> {
        self.noted.take().unwrap_or_default()
    }

    /// One of them; `None`: there is no such picture.
    pub fn put(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: Key, ready: Option<Ready>) -> Option<u32> {
        if let Some(&known) = self.known.get(&key) {
            return known;
        }
        let number = ready.and_then(|r| self.add(device, queue, r)).map(|e| {
            self.entries.push(e);
            self.entries.len() as u32 - 1
        });
        self.known.insert(key, number);
        number
    }

    /// Forgets the pictures of the last frame.
    pub fn clear(&mut self) {
        self.list.clear();
        self.behind.clear();
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Number of an entry; loads the picture the first time.
    pub fn entry(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: Key, look: &dyn Look) -> Option<u32> {
        let known = self.known.get(&key).copied();
        if let Some(noted) = &mut self.noted {
            if known.is_none() {
                noted.insert(key);
            }
            return None;
        }
        known.unwrap_or_else(|| self.put(device, queue, key, ready(look, key.1)))
    }

    fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ready: Ready) -> Option<Entry> {
        let Ready { width: w, height: h, layers, offset, mask } = ready;
        let player = layers.len() > 1;
        let double = if player { 2 * w + GAP } else { w };
        let Some((layer, x, y)) = self.shelves.place(double, h) else {
            log::warn!("picture of {w}x{h} is too large");
            return None;
        };
        if layer >= device.limits().max_texture_array_layers {
            log::warn!("no room for more pictures");
            return None;
        }
        let have = self.texture.depth_or_array_layers();
        if layer >= have {
            self.grow(device, queue, have * 2);
        }
        for (i, data) in layers.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: x + i as u32 * (w + GAP), y, z: layer },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        Some(Entry { layer: layer as u16, texels: [x, y, w, h].map(|v| v as u16), offset, player, mask })
    }

    /// A larger texture with the same pictures.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: u32) {
        let larger = new_texture(device, layers.min(device.limits().max_texture_array_layers));
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            larger.as_image_copy(),
            self.texture.size(),
        );
        queue.submit([encoder.finish()]);
        self.bind = new_bind(device, &self.layout, &self.frame, &larger, &self.sampler);
        self.texture = larger;
    }

    /// `finer`: the same picture with more detail, drawn instead.
    pub fn push(&mut self, entry: u32, draw: &Draw, finer: Option<Fine>) {
        let Some(e) = self.entries.get(entry as usize) else { return };
        let mut texels = e.texels;
        // Rows from the lower edge up.
        let hidden = (texels[3] as f32 * (1.0 - draw.visible)).round() as u16;
        let hidden = hidden.min(texels[3]);
        if hidden == texels[3] {
            return;
        }
        texels[1] += hidden;
        texels[3] -= hidden;
        let top = e.offset[1] + hidden as f32;
        let mut flags = 0;
        if draw.shadow {
            flags |= SHADOW;
        }
        let mut tint = draw.tint;
        if let (true, Some([r, g, b])) = (draw.shadow, draw.shadow_color) {
            flags |= COLOURED;
            tint = [r, g, b, tint[3]];
        }
        if e.player {
            flags |= PLAYER;
        }
        let at = [draw.at[0] + e.offset[0] * draw.scale, draw.at[1] + top * draw.scale];
        let size = [texels[2] as f32 * draw.scale, texels[3] as f32 * draw.scale];
        let own = Instance { at, size, texels, layer: [e.layer, flags], tint, player: draw.player.map(|[r, g, b]| [r, g, b, 255]) };
        self.list.push(match finer {
            None => own,
            // (it may end above the line up to which nothing is seen)
            Some(fine) => match fine_instance(&fine, draw, (hidden > 0).then_some(top)) {
                Some(i) => i,
                None => return,
            },
        });
        self.behind.push(Behind { entry, owner: draw.owner, at, size, hidden, shadow: draw.shadow });
    }

    /// The owner of the uppermost picture with a pixel at this place of the
    /// target. Shadows do not count.
    pub fn hit(&self, at: [f32; 2]) -> Option<u32> {
        let found = self.behind.iter().rev().find(|b| {
            let (x, y) = (at[0] - b.at[0], at[1] - b.at[1]);
            if b.shadow || x < 0.0 || y < 0.0 || x >= b.size[0] || y >= b.size[1] {
                return false;
            }
            let e = &self.entries[b.entry as usize];
            let column = x / b.size[0] * e.texels[2] as f32;
            let row = y / b.size[1] * (e.texels[3] - b.hidden) as f32;
            e.solid(column as usize, row as usize + b.hidden as usize)
        });
        found.map(|b| b.owner)
    }

    /// Before the render pass: sends the list.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        smooth: bool,
    ) {
        // (as `sprites.wgsl` sees it: more of the picture's pixels than of the target's)
        let smaller = |i: &Instance| [0, 1].into_iter().any(|k| i.texels[k + 2] as f32 > i.size[k] * 1.001);
        self.smaller = self.list.iter().any(|i| i.layer[1] & FINE == 0 && smaller(i));
        let frame = Frame {
            size: [size.0 as f32, size.1 as f32],
            smooth: smooth as u32,
            srgb: self.format.is_srgb() as u32,
        };
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let data: &[u8] = bytemuck::cast_slice(&self.list);
        if data.len() as u64 > self.buffer.size() {
            self.buffer = new_buffer(device, self.list.len().next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, data);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, pictures: std::ops::Range<u32>) {
        if pictures.is_empty() {
            return;
        }
        pass.set_pipeline(&self.finest.as_ref().map_or(&self.pipelines, |f| &f.pipelines)[self.smaller as usize]);
        pass.set_bind_group(0, &self.bind, &[]);
        if let Some(f) = &self.finest {
            pass.set_bind_group(1, f.store.bind(), &[]);
        }
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, pictures);
    }

    /// Bytes on the graphics card, for statistics.
    pub fn memory(&self) -> u64 {
        let finer = self.finest.as_ref().map_or(0, |f| f.store.bytes());
        self.texture.depth_or_array_layers() as u64 * (PAGE * PAGE * 4) as u64 + finer
    }
}

/// A finer picture as it is drawn; `from`: only what lies below this line, in pixels of the
/// original from its anchor.
fn fine_instance(fine: &Fine, draw: &Draw, from: Option<f32>) -> Option<Instance> {
    let [u0, v0, u1, v1] = fine.uv;
    let [w, h] = fine.size;
    let hidden = from.map_or(0.0, |line| (line - fine.offset[1]).max(0.0));
    if hidden >= h {
        return None;
    }
    let v0 = v0 + (v1 - v0) * hidden / h;
    let k = draw.scale;
    let coloured = if fine.team[3] > 0 { PLAYER } else { 0 };
    Some(Instance {
        at: [draw.at[0] + fine.offset[0] * k, draw.at[1] + (fine.offset[1] + hidden) * k],
        size: [w * k, (h - hidden) * k],
        texels: [u0, v0, u1, v1].map(|v| (v * f32::from(u16::MAX)).round() as u16),
        layer: [fine.layer as u16, FINE | coloured],
        tint: draw.tint,
        player: draw.player.map(|[r, g, b]| [r, g, b, 255]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finer_picture_grows_from_below_too() {
        let draw = Draw {
            at: [100.0, 200.0],
            scale: 2.0,
            shadow: false,
            shadow_color: None,
            visible: 1.0,
            tint: [255; 4],
            player: [[9; 3], [8; 3], [7; 3], [6; 3]],
            owner: 0,
        };
        let fine = Fine { layer: 3, uv: [0.0, 0.5, 0.25, 1.0], size: [20.0, 40.0], offset: [-10.0, -30.0], team: [1, 2, 3, 255] };
        let whole = fine_instance(&fine, &draw, None).unwrap();
        assert_eq!((whole.at, whole.size, whole.layer), ([80.0, 140.0], [40.0, 80.0], [3, FINE | PLAYER]));
        assert_eq!((whole.texels, whole.player[0]), ([0, 32768, 16384, 65535], [9, 9, 9, 255]));
        // the upper half is still missing
        let half = fine_instance(&fine, &draw, Some(-10.0)).unwrap();
        assert_eq!((half.at, half.size, half.texels[1]), ([80.0, 180.0], [40.0, 40.0], 49151));
        // the line lies above the picture, and below it
        assert_eq!(fine_instance(&fine, &draw, Some(-35.0)).unwrap().size, whole.size);
        assert!(fine_instance(&fine, &draw, Some(10.0)).is_none());
    }

    #[test]
    fn shelves_do_not_overlap() {
        let mut shelves = Shelves::default();
        let mut placed: Vec<[u32; 5]> = Vec::new();
        for i in 0..3000u32 {
            let (w, h) = (1 + i * 37 % 190, 1 + i * 53 % 170);
            let (layer, x, y) = shelves.place(w, h).unwrap();
            assert!(x >= GAP && y >= GAP && x + w + GAP <= PAGE && y + h + GAP <= PAGE);
            placed.push([layer, x, y, w, h]);
        }
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[..i] {
                let apart = a[0] != b[0]
                    || a[1] >= b[1] + b[3] + GAP
                    || b[1] >= a[1] + a[3] + GAP
                    || a[2] >= b[2] + b[4] + GAP
                    || b[2] >= a[2] + a[4] + GAP;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        let used: u32 = placed.iter().map(|p| p[3] * p[4]).sum();
        assert!(used as f32 > 0.6 * (shelves.pages * PAGE * PAGE) as f32);
        assert!(shelves.place(PAGE, 5).is_none());
    }

    #[test]
    fn empty_borders_go() {
        let mut rgba = vec![0; 5 * 4 * 4];
        rgba[(2 * 5 + 3) * 4 + 3] = 9;
        let mut image = Image { width: 5, height: 4, origin: [0, 0], rgba, player: None };
        assert_eq!(trim(&image), [3, 2, 1, 1]);
        let mut layer = vec![0; 5 * 4 * 4];
        layer[3] = 255;
        image.player = Some(layer);
        assert_eq!(trim(&image), [0, 0, 4, 3]);
        image.player = None;
        image.rgba.fill(0);
        assert_eq!(trim(&image), [0; 4]);
    }
}
