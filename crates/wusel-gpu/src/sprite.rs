//! Texture atlas and an instanced sprite batch renderer.

use crate::fine::{Fine, FineStore};
use bytemuck::{Pod, Zeroable};

const PAGE: u32 = 4096;
/// A page begins with so many rows, 8 MB, and gets twice as many whenever it is
/// full: many a view has only some small pictures.
const ROWS: u32 = 512;

/// Where an image lives in the atlas, plus its draw offset.
#[derive(Clone, Copy, Debug)]
pub struct SpriteRef {
    pub page: u32,
    pub uv: [f32; 4],
    pub size: [f32; 2],
    /// Offset of the top-left corner from the anchor point (pixels).
    pub offset: [f32; 2],
    /// Drawn instead, from the atlas's store of finer pictures. The sizes
    /// above stay the original's.
    pub fine: Option<Fine>,
}

/// `SpriteRef::page` of a sprite that is only there as a finer picture.
pub const NO_PAGE: u32 = u32::MAX;
/// `Instance::layer` of ordinary sprites.
const ORDINARY: u32 = u32::MAX;

struct Page {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    /// Its height now. `SpriteRef::uv` is always for one of `PAGE`.
    rows: u32,
    // shelf packer state
    x: u32,
    y: u32,
    row_h: u32,
}

impl Page {
    fn has_room(&self, w: u32, h: u32) -> bool {
        let (w, h) = (w.clamp(1, PAGE) + 1, h.clamp(1, PAGE) + 1);
        let y = if self.x + w > PAGE { self.y + self.row_h } else { self.y };
        y + h <= PAGE
    }
}

/// Which pages have pictures that can be made again at any time ([`Atlas::add_loose`]).
#[derive(Default)]
struct Loose {
    /// The oldest first, the one that is being filled last.
    pages: Vec<usize>,
    /// The next one to fill.
    empty: Option<usize>,
}

impl Loose {
    /// So many pages of 64 MB, whatever is seen of a match.
    const MOST: usize = 4;

    /// The oldest page is given up for new pictures, before the last one is full.
    fn make_room(&mut self, nearly_full: bool) -> Option<usize> {
        if !nearly_full || self.empty.is_some() || self.pages.len() < Self::MOST {
            return None;
        }
        self.empty = Some(self.pages.remove(0));
        self.empty
    }
}

pub struct Atlas {
    pages: Vec<Page>,
    /// The page for pictures that stay.
    lasting: Option<usize>,
    loose: Loose,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    fine: Option<FineStore>,
}

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atlas page"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pages: Vec::new(),
            lasting: None,
            loose: Loose::default(),
            layout,
            sampler,
            fine: None,
        }
    }

    /// Keep finer pictures too, on up to `budget` bytes of the card. The
    /// `SpritePipeline` that draws them has to be made after this.
    pub fn with_fine(device: &wgpu::Device, budget: u64) -> Self {
        let mut atlas = Self::new(device);
        atlas.fine = Some(FineStore::new(device, budget));
        // a page to bind for batches without ordinary sprites
        atlas.lasting = Some(atlas.new_page(device));
        atlas
    }

    /// Finer pictures from now on, or none any more. Whoever draws from the atlas needs a new
    /// [`SpritePipeline`].
    pub fn set_fine(&mut self, store: Option<FineStore>) {
        self.fine = store;
    }

    pub fn fine(&mut self) -> Option<&mut FineStore> {
        self.fine.as_mut()
    }

    fn new_page(&mut self, device: &wgpu::Device) -> usize {
        let (texture, bind) = self.texture(device, ROWS);
        self.pages.push(Page { texture, bind, rows: ROWS, x: 0, y: 0, row_h: 0 });
        self.pages.len() - 1
    }

    /// The page gets room for this many rows.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, page: usize, rows: u32) {
        let old = self.pages[page].rows;
        let mut new = old;
        while new < rows.min(PAGE) {
            new *= 2;
        }
        if new == old {
            return;
        }
        let (texture, bind) = self.texture(device, new);
        let p = &mut self.pages[page];
        let mut enc = device.create_command_encoder(&Default::default());
        let size = wgpu::Extent3d { width: PAGE, height: old, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(p.texture.as_image_copy(), texture.as_image_copy(), size);
        queue.submit([enc.finish()]);
        (p.texture, p.bind, p.rows) = (texture, bind, new);
    }

    fn texture(&self, device: &wgpu::Device, rows: u32) -> (wgpu::Texture, wgpu::BindGroup) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas page"),
            size: wgpu::Extent3d {
                width: PAGE,
                height: rows,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        (texture, bind)
    }

    /// Overwrite the pixels of an existing sprite (same size).
    pub fn update(&self, queue: &wgpu::Queue, s: &SpriteRef, rgba: &[u8]) {
        let page = &self.pages[s.page as usize];
        let (x, y) = (
            (s.uv[0] * PAGE as f32).round() as u32,
            (s.uv[1] * PAGE as f32).round() as u32,
        );
        let (w, h) = (s.size[0] as u32, s.size[1] as u32);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &page.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Upload an RGBA8 image; `offset` is its top-left relative to the anchor.
    pub fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        w: u32,
        h: u32,
        rgba: &[u8],
        offset: [f32; 2],
    ) -> SpriteRef {
        let page = match self.lasting {
            Some(p) if self.pages[p].has_room(w, h) => p,
            _ => self.new_page(device),
        };
        self.lasting = Some(page);
        self.add_to(page, device, queue, (w, h), rgba, offset)
    }

    /// The same for a picture that can be made again: it goes with its page when
    /// [`Atlas::make_room`] says so.
    pub fn add_loose(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), rgba: &[u8], offset: [f32; 2]) -> SpriteRef {
        let page = match self.loose.pages.last() {
            Some(&p) if self.pages[p].has_room(size.0, size.1) => p,
            _ => {
                let p = self.loose.empty.take().unwrap_or_else(|| self.new_page(device));
                self.loose.pages.push(p);
                p
            }
        };
        self.add_to(page, device, queue, size, rgba, offset)
    }

    /// Between two frames: the page whose loose pictures are gone from now on, if there are
    /// too many of them.
    pub fn make_room(&mut self) -> Option<u32> {
        let nearly_full = self.loose.pages.last().is_some_and(|p| self.pages[*p].y > PAGE / 4 * 3);
        let gone = self.loose.make_room(nearly_full)?;
        let p = &mut self.pages[gone];
        (p.x, p.y, p.row_h) = (0, 0, 0);
        Some(gone as u32)
    }

    fn add_to(&mut self, page: usize, device: &wgpu::Device, queue: &wgpu::Queue, (w, h): (u32, u32), rgba: &[u8], offset: [f32; 2]) -> SpriteRef {
        let (pw, ph) = (w.clamp(1, PAGE) + 1, h.clamp(1, PAGE) + 1); // 1px gutter
        let p = &mut self.pages[page];
        if p.x + pw > PAGE {
            p.x = 0;
            p.y += p.row_h;
            p.row_h = 0;
        }
        let end = p.y + ph;
        if end > p.rows {
            self.grow(device, queue, page, end);
        }
        let p = &mut self.pages[page];
        let (x, y) = (p.x, p.y);
        if w > 0 && h > 0 {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &p.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        p.x += pw;
        p.row_h = p.row_h.max(ph);
        let s = PAGE as f32;
        SpriteRef {
            page: page as u32,
            uv: [
                x as f32 / s,
                y as f32 / s,
                (x + w) as f32 / s,
                (y + h) as f32 / s,
            ],
            size: [w as f32, h as f32],
            offset,
            fine: None,
        }
    }
}

impl SpriteRef {
    /// What is really drawn: the finer picture if there is one.
    fn drawn(&self) -> Drawn {
        match self.fine {
            Some(f) => Drawn { page: NO_PAGE, uv: f.uv, size: f.size, offset: f.offset, layer: f.layer, team: f.team },
            None => {
                Drawn { page: self.page, uv: self.uv, size: self.size, offset: self.offset, layer: ORDINARY, team: [0; 4] }
            }
        }
    }
}

struct Drawn {
    page: u32,
    uv: [f32; 4],
    size: [f32; 2],
    offset: [f32; 2],
    layer: u32,
    team: [u8; 4],
}

impl Drawn {
    fn instance(&self, pos: [f32; 2], size: [f32; 2], uv: [f32; 4], tint: [u8; 4]) -> (u32, Instance) {
        (self.page, Instance { pos, size, uv, tint, layer: self.layer, team: self.team })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub tint: [u8; 4],
    /// Layer of a finer picture, or `ORDINARY`.
    layer: u32,
    team: [u8; 4],
}

/// A tooth on the edge of a growing house: how wide and how high, in pixels of the original's
/// picture; and the height of the strips it is made of.
const TOOTH: [f32; 2] = [12.0, 6.0];
const TOOTH_ROW: f32 = 0.5;

/// Sprites queued for one frame, drawn in submission order.
#[derive(Default)]
pub struct Batch {
    items: Vec<(u32, Instance)>,
}

/// A colour as on screen (sRGB) as a tint: the shader multiplies in linear
/// light.
pub fn linear([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let one = |c: u8| {
        let v = c as f32 / 255.0;
        let l = if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        (l * 255.0).round() as u8
    };
    [one(r), one(g), one(b), a]
}

impl Batch {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Queue `s` with its anchor at world position `at`.
    pub fn push(&mut self, s: &SpriteRef, at: [f32; 2], tint: [u8; 4]) {
        self.push_scaled(s, at, 1.0, tint);
    }

    /// Queue `s` stretched over a rectangle (x, y, w, h), e.g. a 1×1 white sprite as a panel.
    /// `tint` is an sRGB colour (as on screen); the shader multiplies in
    /// linear light, so it is converted here.
    pub fn push_rect(&mut self, s: &SpriteRef, r: [f32; 4], tint: [u8; 4]) {
        let tint = linear(tint);
        let d = s.drawn();
        self.items.push(d.instance([r[0], r[1]], [r[2], r[3]], d.uv, tint));
    }

    /// Queue the part `cut` (x, y, width, height, in the original's pixels) of `s` stretched
    /// over the rectangle `r`. With a negative width or height it is mirrored.
    pub fn push_part(&mut self, s: &SpriteRef, cut: [f32; 4], r: [f32; 4], tint: [u8; 4]) {
        if r[2] <= 0.0 || r[3] <= 0.0 {
            return;
        }
        let d = s.drawn();
        let u = |x: f32| d.uv[0] + (d.uv[2] - d.uv[0]) * ((x - d.offset[0]) / d.size[0]).clamp(0.0, 1.0);
        let v = |y: f32| d.uv[1] + (d.uv[3] - d.uv[1]) * ((y - d.offset[1]) / d.size[1]).clamp(0.0, 1.0);
        let uv = [u(cut[0]), v(cut[1]), u(cut[0] + cut[2]), v(cut[1] + cut[3])];
        self.items.push(d.instance([r[0], r[1]], [r[2], r[3]], uv, linear(tint)));
    }

    /// Like `push`, cut to the columns `x0..x1` (clipped one-line texts).
    pub fn push_clipped(&mut self, s: &SpriteRef, at: [f32; 2], tint: [u8; 4], x0: f32, x1: f32) {
        let d = s.drawn();
        let pos = [at[0] + d.offset[0], at[1] + d.offset[1]];
        let (l, r) = (pos[0].max(x0), (pos[0] + d.size[0]).min(x1));
        if r <= l || d.size[0] <= 0.0 {
            return;
        }
        let du = (d.uv[2] - d.uv[0]) / d.size[0];
        let uv = [d.uv[0] + (l - pos[0]) * du, d.uv[1], d.uv[0] + (r - pos[0]) * du, d.uv[3]];
        self.items.push(d.instance([l, pos[1]], [r - l, d.size[1]], uv, tint));
    }

    /// Queue a part of `s` (x, y, w, h in the picture's pixels) with its top-left at `at`.
    pub fn push_cut(&mut self, s: &SpriteRef, [x, y, w, h]: [f32; 4], at: [f32; 2], tint: [u8; 4]) {
        let d = s.drawn();
        if d.size[0] <= 0.0 || d.size[1] <= 0.0 {
            return;
        }
        let (du, dv) = ((d.uv[2] - d.uv[0]) / d.size[0], (d.uv[3] - d.uv[1]) / d.size[1]);
        let uv = [d.uv[0] + x * du, d.uv[1] + y * dv, d.uv[0] + (x + w) * du, d.uv[1] + (y + h) * dv];
        self.items.push(d.instance(at, [w, h], uv, linear(tint)));
    }

    /// Like `push`, but only so many pixels of it from above.
    pub fn push_top(&mut self, s: &SpriteRef, at: [f32; 2], high: f32, tint: [u8; 4]) {
        let d = s.drawn();
        let shown = (high - d.offset[1]).min(d.size[1]);
        if shown <= 0.0 {
            return;
        }
        let end = d.uv[1] + (d.uv[3] - d.uv[1]) * shown / d.size[1];
        self.items.push(d.instance([at[0] + d.offset[0], at[1] + d.offset[1]], [d.size[0], shown], [d.uv[0], d.uv[1], d.uv[2], end], tint));
    }

    /// Queue `s` with its top-left at `at`, scaled by `k`.
    pub fn push_scaled(&mut self, s: &SpriteRef, at: [f32; 2], k: f32, tint: [u8; 4]) {
        let d = s.drawn();
        let pos = [at[0] + d.offset[0] * k, at[1] + d.offset[1] * k];
        self.items.push(d.instance(pos, [d.size[0] * k, d.size[1] * k], d.uv, tint));
    }

    /// Queue only the bottom `fraction` (0..1) of `s` (construction progress). Its upper edge
    /// has teeth, like the original's: a house does not grow with a straight cut.
    pub fn push_bottom(&mut self, s: &SpriteRef, at: [f32; 2], fraction: f32, tint: [u8; 4]) {
        let f = fraction.clamp(0.0, 1.0);
        if f <= 0.0 {
            return;
        }
        let d = s.drawn();
        // the original's height decides, a finer picture may lack its border
        let hidden = (s.size[1] * (1.0 - f)).floor();
        let edge = s.offset[1] + hidden;
        let mut part = |[x0, y0, x1, y1]: [f32; 4]| {
            let (x0, y0) = (x0.max(d.offset[0]), y0.max(d.offset[1]));
            let (x1, y1) = (x1.min(d.offset[0] + d.size[0]), y1.min(d.offset[1] + d.size[1]));
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            let u = |x: f32| d.uv[0] + (d.uv[2] - d.uv[0]) * (x - d.offset[0]) / d.size[0];
            let v = |y: f32| d.uv[1] + (d.uv[3] - d.uv[1]) * (y - d.offset[1]) / d.size[1];
            self.items.push(d.instance([at[0] + x0, at[1] + y0], [x1 - x0, y1 - y0], [u(x0), v(y0), u(x1), v(y1)], tint));
        };
        part([f32::NEG_INFINITY, edge, f32::INFINITY, f32::INFINITY]);
        let high = TOOTH[1].min(hidden);
        for tooth in 0..(s.size[0] / TOOTH[0]) as u32 {
            let middle = s.offset[0] + TOOTH[0] * (tooth as f32 + 0.5);
            for row in 0..(high / TOOTH_ROW) as u32 {
                let y = row as f32 * TOOTH_ROW;
                let half = TOOTH[0] / 2.0 * (1.0 - (y + TOOTH_ROW / 2.0) / high);
                part([middle - half, edge - y - TOOTH_ROW, middle + half, edge - y]);
            }
        }
    }

    /// Like [`Self::push_scaled`], only what lies below a line: `from` is its height in the
    /// sprite's own pixels, seen from its anchor (above it: negative).
    pub fn push_below(&mut self, s: &SpriteRef, at: [f32; 2], k: f32, from: f32, tint: [u8; 4]) {
        let d = s.drawn();
        let from = from.max(d.offset[1]);
        let left = d.offset[1] + d.size[1] - from;
        if left <= 0.0 {
            return;
        }
        let v0 = d.uv[3] - (d.uv[3] - d.uv[1]) * left / d.size[1];
        self.items.push(d.instance([at[0] + d.offset[0] * k, at[1] + from * k], [d.size[0] * k, left * k], [d.uv[0], v0, d.uv[2], d.uv[3]], tint));
    }
}

pub struct SpritePipeline {
    pipeline: wgpu::RenderPipeline,
    /// For pictures that are enlarged by any factor.
    even: bool,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
}

impl SpritePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, atlas: &Atlas) -> Self {
        Self::with(device, format, atlas, false)
    }

    /// For an interface that is drawn larger than its pictures are: all their pixels get the same
    /// size, whatever the factor.
    pub fn even(device: &wgpu::Device, format: wgpu::TextureFormat, atlas: &Atlas) -> Self {
        Self::with(device, format, atlas, true)
    }

    pub fn is_even(&self) -> bool {
        self.even
    }

    fn with(device: &wgpu::Device, format: wgpu::TextureFormat, atlas: &Atlas, even: bool) -> Self {
        let shader = device.create_shader_module(match atlas.fine {
            Some(_) => wgpu::include_wgsl!("fine.wgsl"),
            None => wgpu::include_wgsl!("sprite.wgsl"),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite globals"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glayout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &glayout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let mut layouts = vec![Some(&glayout), Some(&atlas.layout)];
        layouts.extend(atlas.fine.iter().map(|f| Some(f.layout())));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &layouts,
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Unorm8x4, 4 => Uint32, 5 => Unorm8x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if even { "fs_even" } else { "fs" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            even,
            globals,
            globals_bind,
            instances: None,
        }
    }

    /// Upload the batch; call before the render pass.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batch: &Batch,
        view: [[f32; 4]; 4],
    ) {
        queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&view));
        let data: Vec<Instance> = batch.items.iter().map(|(_, i)| *i).collect();
        let bytes = bytemuck::cast_slice::<_, u8>(&data);
        let need = (bytes.len() as u64).max(64);
        if self.instances.as_ref().is_none_or(|b| b.size() < need) {
            self.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprite instances"),
                size: need.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(self.instances.as_ref().unwrap(), 0, bytes);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, atlas: &Atlas, batch: &Batch) {
        self.draw_some(pass, atlas, batch, 0..batch.len());
    }

    /// Only some of the sprites, when something else is to be drawn between them.
    pub fn draw_some(&self, pass: &mut wgpu::RenderPass<'_>, atlas: &Atlas, batch: &Batch, which: std::ops::Range<usize>) {
        let Some(buf) = &self.instances else { return };
        if which.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(0, buf.slice(..));
        if let Some(f) = &atlas.fine {
            pass.set_bind_group(2, f.bind(), &[]);
        }
        let first = which.start as u32;
        for (page, range) in runs(batch.items[which].iter().map(|i| i.0)) {
            let Some(page) = atlas.pages.get(page as usize) else { continue };
            pass.set_bind_group(1, &page.bind, &[]);
            pass.draw(0..4, range.start + first..range.end + first);
        }
    }
}

/// Items that can be drawn at once: up to the next change of the page.
/// Finer pictures (`NO_PAGE`) go with any page.
fn runs(pages: impl Iterator<Item = u32>) -> Vec<(u32, std::ops::Range<u32>)> {
    let mut out: Vec<(u32, std::ops::Range<u32>)> = Vec::new();
    for (i, page) in (0u32..).zip(pages) {
        match out.last_mut() {
            Some((p, r)) if page == NO_PAGE || *p == NO_PAGE || *p == page => {
                r.end = i + 1;
                if *p == NO_PAGE {
                    *p = page;
                }
            }
            _ => out.push((page, i..i + 1)),
        }
    }
    if let Some((p, _)) = out.first_mut().filter(|(p, _)| *p == NO_PAGE) {
        *p = 0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::Gpu;

    const N: u32 = NO_PAGE;

    /// A picture of eight white and black columns, each enlarged `k` times: how light each column of
    /// the screen is.
    fn enlarged(k: f32, even: bool) -> Option<Vec<u8>> {
        let gpu = Gpu::new(None, Gpu::instance(None)).ok()?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join(format!("enlarged-{k}-{even}.png"));
        let size = ((8.0 * k) as u32, 4);
        crate::shot::render_to_png(&gpu, format, size, &path, |frame, w, h| {
            let mut atlas = Atlas::new(&gpu.device);
            let rgba: Vec<u8> = (0..32).flat_map(|i| [if i % 2 == 0 { 255 } else { 0 }; 3].into_iter().chain([255])).collect();
            // (a neighbour that must not be seen)
            atlas.add(&gpu.device, &gpu.queue, 8, 4, &[255; 128], [0.0; 2]);
            let sprite = atlas.add(&gpu.device, &gpu.queue, 8, 4, &rgba, [0.0; 2]);
            let mut pipe = if even { SpritePipeline::even } else { SpritePipeline::new }(&gpu.device, format, &atlas);
            let mut batch = Batch::default();
            batch.push(&sprite, [0.0; 2], [255; 4]);
            let view = crate::camera::Camera { center: [w as f32 / k / 2.0, h as f32 / k / 2.0], zoom: k }.matrix(w, h);
            pipe.prepare(&gpu.device, &gpu.queue, &batch, view);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: frame,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pipe.draw(&mut pass, &atlas, &batch);
            }
            gpu.queue.submit([enc.finish()]);
        })
        .unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).ok()?)).read_info().ok()?;
        let mut all = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut all).ok()?;
        Some(all[..4 * size.0 as usize].chunks(4).map(|p| p[0]).collect())
    }

    #[test]
    fn enlarged_pixels_are_all_as_large() {
        let (Some(once), Some(twice), Some(more)) = (enlarged(1.0, true), enlarged(2.0, true), enlarged(1.5, true)) else {
            eprintln!("no graphics adapter: skipped");
            return;
        };
        // whole numbers as without it
        assert_eq!(Some(once), enlarged(1.0, false));
        assert_eq!(Some(twice), enlarged(2.0, false));
        // one and a half: a whole pixel, and one that is shared with the neighbour
        let half = more[1];
        assert!((180..195).contains(&half), "half of the light: {more:?}");
        assert_eq!(more, [255, half, 0].repeat(4), "{more:?}");
    }

    #[test]
    fn finer_pictures_do_not_split_draw_calls() {
        let r = |v: &[u32]| runs(v.iter().copied());
        assert_eq!(r(&[]), []);
        assert_eq!(r(&[N, N]), [(0, 0..2)]);
        assert_eq!(r(&[N, 2, N, 2, 1, N, N]), [(2, 0..4), (1, 4..7)]);
        assert_eq!(r(&[1, 1, 0]), [(1, 0..2), (0, 2..3)]);
    }

    /// However many colours of settlers there are, the oldest pictures go.
    #[test]
    fn loose_pictures_have_so_many_pages() {
        let (mut l, mut made) = (Loose::default(), 0);
        for frame in 0..1000 {
            // a page is full after ten frames
            if frame % 10 == 0 {
                let p = l.empty.take().unwrap_or_else(|| {
                    made += 1;
                    made - 1
                });
                assert!(!l.pages.contains(&p), "still in use");
                l.pages.push(p);
            }
            let oldest = l.pages[0];
            if let Some(gone) = l.make_room(frame % 10 == 8) {
                assert_eq!(gone, oldest);
            }
        }
        assert_eq!(made, Loose::MOST);
    }

    #[test]
    fn half_built_houses_keep_their_height() {
        let mut s = SpriteRef { page: 0, uv: [0.0, 0.0, 1.0, 1.0], size: [40.0, 100.0], offset: [-20.0, -90.0], fine: None };
        let mut b = Batch::default();
        b.push_bottom(&s, [0.0, 0.0], 0.5, [255; 4]);
        let i: Vec<Instance> = b.items.drain(..).map(|i| i.1).collect();
        assert_eq!((i[0].pos, i[0].size, i[0].uv), ([-20.0, -40.0], [40.0, 50.0], [0.0, 0.5, 1.0, 1.0]));
        // three teeth from the left edge, each 12 wide at its foot and 6 high
        assert_eq!(i.len(), 1 + 3 * 12);
        let (foot, tip) = (i[1], i[12]);
        assert_eq!((foot.pos, foot.size), ([-19.75, -40.5], [11.5, 0.5]));
        assert_eq!((tip.pos, tip.size), ([-14.25, -46.0], [0.5, 0.5]));
        assert!((foot.uv[1] - 0.495).abs() < 1e-6 && (foot.uv[0] - 0.00625).abs() < 1e-6, "{:?}", foot.uv);
        // the finer picture lacks 20 empty rows at the top and 10 at the bottom
        s.fine = Some(Fine { layer: 3, uv: [0.0, 0.0, 0.5, 0.7], size: [30.0, 70.0], offset: [-15.0, -70.0], team: [0; 4] });
        b.push_bottom(&s, [0.0, 0.0], 0.5, [255; 4]);
        let i: Vec<Instance> = b.items.drain(..).map(|i| i.1).collect();
        assert_eq!((i[0].pos, i[0].size), ([-15.0, -40.0], [30.0, 40.0]));
        assert!((i[0].uv[1] - 0.3).abs() < 1e-6 && (i[0].uv[3] - 0.7).abs() < 1e-6);
        assert!(i.iter().all(|i| i.pos[0] >= -15.0 && i.pos[0] + i.size[0] <= 15.0));
        b.push_bottom(&s, [0.0, 0.0], 0.04, [255; 4]);
        assert!(b.items.is_empty(), "nothing is visible of the lowest rows");
        b.push_bottom(&s, [0.0, 0.0], 0.95, [255; 4]);
        assert_eq!((b.items.len(), b.items[0].1.pos, b.items[0].1.size), (1, [-15.0, -70.0], [30.0, 70.0]));
    }
}
