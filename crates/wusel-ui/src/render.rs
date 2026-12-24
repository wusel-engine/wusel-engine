//! Draws a [`List`] with wgpu: one pipeline, everything is a rectangle, and
//! a new batch only begins where another texture is needed.
//!
//! Small pictures and letters share the pages of an atlas. Large pictures
//! have a texture of their own, with smaller versions of themselves.

use crate::{
    draw::{Cmd, Color, Flat, List, Pic, WHITE},
    geom::Rect,
    text::Fonts,
};
use std::collections::HashMap;
use std::sync::LazyLock;
use wgpu::util::DeviceExt;

const PAGE: u32 = 2048;
/// Letters and small pictures are thrown away when so many pages are full.
const PAGES: usize = 4;
/// Pictures up to this size live in the atlas.
const SMALL: u32 = 160;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Quad {
    at: [f32; 4],
    uv: [f32; 4],
    clip: [f32; 4],
    form: [f32; 4],
    fill: Color,
    fill2: Color,
    rim: Color,
    kind: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: u16,
    index: u16,
    size: u16,
    outline: u8,
}

/// Where something is in the atlas, in pixels.
#[derive(Clone, Copy)]
struct Spot {
    page: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    /// From the origin of a letter to its upper left corner.
    dx: f32,
    dy: f32,
}

struct Page {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    x: u32,
    y: u32,
    row: u32,
}

struct Small {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    spot: Option<Spot>,
}

struct Large {
    bind: wgpu::BindGroup,
    w: u32,
    h: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum With {
    Any,
    Page(usize),
    Large(Pic),
}

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    srgb: bool,
    /// Seconds: mist drifts with it. Always 0: it stands still.
    pub time: f32,
    pages: Vec<Page>,
    glyphs: HashMap<GlyphKey, Option<Spot>>,
    small: HashMap<Pic, Small>,
    large: HashMap<Pic, Large>,
    quads: Vec<Quad>,
    buffer: Option<wgpu::Buffer>,
    batches: Vec<(With, u32, u32)>,
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Renderer {
        let shader = device.create_shader_module(wgpu::include_wgsl!("ui.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glayout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui globals"),
            layout: &glayout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui picture"),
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
            label: Some("ui"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&glayout), Some(&layout)],
            ..Default::default()
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
            4 => Unorm8x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Uint32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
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
        let mut r = Renderer {
            pipeline,
            layout,
            sampler,
            globals,
            globals_bind,
            srgb: format.is_srgb(),
            time: 0.0,
            pages: Vec::new(),
            glyphs: HashMap::new(),
            small: HashMap::new(),
            large: HashMap::new(),
            quads: Vec::new(),
            buffer: None,
            batches: Vec::new(),
        };
        r.new_page(device);
        r
    }

    fn bind(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui picture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    fn new_page(&mut self, device: &wgpu::Device) {
        let texture = texture(device, PAGE, PAGE, 1);
        let bind = self.bind(device, &texture.create_view(&Default::default()));
        self.pages.push(Page { texture, bind, x: 0, y: 0, row: 0 });
    }

    /// The pixels of a picture, straight sRGB with alpha.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic, w: u32, h: u32, rgba: &[u8]) {
        self.put(device, queue, pic, Ready::new(w, h, rgba));
    }

    /// The same with a picture that another thread has got ready.
    pub fn put(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic, ready: Ready) {
        self.remove(pic);
        let Ready { mut w, mut h, mut levels } = ready;
        if levels.is_empty() {
            return;
        }
        if w <= SMALL && h <= SMALL {
            self.small.insert(pic, Small { w, h, rgba: levels.swap_remove(0), spot: None });
            return;
        }
        let limit = device.limits().max_texture_dimension_2d;
        let skipped = levels.iter().enumerate().take_while(|(n, _)| (w.max(h) >> n) > limit).count();
        levels.drain(..skipped);
        (w, h) = ((w >> skipped).max(1), (h >> skipped).max(1));
        let tex = texture(device, w, h, levels.len() as u32);
        for (level, pixels) in levels.iter().enumerate() {
            write(queue, &tex, level as u32, (0, 0), ((w >> level).max(1), (h >> level).max(1)), pixels);
        }
        let bind = self.bind(device, &tex.create_view(&Default::default()));
        self.large.insert(pic, Large { bind, w, h });
    }

    /// A texture the application draws itself, such as a live map. Not
    /// transparent, or already multiplied with its alpha.
    pub fn set_view(&mut self, device: &wgpu::Device, pic: Pic, view: &wgpu::TextureView, w: u32, h: u32) {
        self.remove(pic);
        let bind = self.bind(device, view);
        self.large.insert(pic, Large { bind, w, h });
    }

    pub fn remove(&mut self, pic: Pic) {
        self.small.remove(&pic);
        self.large.remove(&pic);
    }

    pub fn knows(&self, pic: Pic) -> bool {
        self.small.contains_key(&pic) || self.large.contains_key(&pic)
    }

    /// Room in the atlas. `None` when it is full.
    fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> Option<Spot> {
        if w + 2 > PAGE || h + 2 > PAGE {
            return None;
        }
        loop {
            let n = self.pages.len() - 1;
            let p = &mut self.pages[n];
            if p.x + w + 2 > PAGE {
                (p.x, p.y, p.row) = (0, p.y + p.row, 0);
            }
            if p.y + h + 2 <= PAGE {
                // one empty pixel around everything
                let (x, y) = (p.x + 1, p.y + 1);
                p.x += w + 2;
                p.row = p.row.max(h + 2);
                let (fw, fh) = (w + 2, h + 2);
                let mut framed = vec![0; (fw * fh * 4) as usize];
                for r in 0..h {
                    let from = (r * w * 4) as usize;
                    let to = (((r + 1) * fw + 1) * 4) as usize;
                    framed[to..to + (w * 4) as usize].copy_from_slice(&rgba[from..from + (w * 4) as usize]);
                }
                write(queue, &p.texture, 0, (x - 1, y - 1), (fw, fh), &framed);
                return Some(Spot { page: n, x, y, w, h, dx: 0.0, dy: 0.0 });
            }
            if self.pages.len() >= PAGES {
                return None;
            }
            self.new_page(device);
        }
    }

    fn forget(&mut self) {
        self.glyphs.clear();
        self.small.values_mut().for_each(|s| s.spot = None);
        self.pages.truncate(1);
        for p in &mut self.pages {
            (p.x, p.y, p.row) = (0, 0, 0);
        }
    }

    /// Get everything ready for this list. `size`: of the target, in pixels.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), list: &List, fonts: &Fonts) {
        let mut srgb = [size.0 as f32, size.1 as f32, 0.0, 0.0];
        srgb[2] = self.srgb as u32 as f32;
        srgb[3] = self.time;
        queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&srgb));
        if !self.fill(device, queue, size, list, fonts) {
            // full of what is not needed any more
            self.forget();
            self.fill(device, queue, size, list, fonts);
        }
        let bytes: &[u8] = bytemuck::cast_slice(&self.quads);
        match &self.buffer {
            Some(b) if b.size() >= bytes.len() as u64 => queue.write_buffer(b, 0, bytes),
            _ if bytes.is_empty() => {}
            _ => {
                let mut room = bytes.to_vec();
                room.resize(bytes.len().next_power_of_two(), 0);
                self.buffer = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("ui quads"),
                    contents: &room,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                }));
            }
        }
    }

    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), list: &List, fonts: &Fonts) -> bool {
        self.quads.clear();
        self.batches.clear();
        let screen = Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32);
        let mut fits = true;
        list.each(|c, s| {
            let clip = s.clip.cut(&screen);
            if clip.is_empty() || s.alpha <= 0.0 {
                return;
            }
            match c {
                Cmd::Shape(x) => {
                    let at = s.rect(x.at);
                    let k = s.scale;
                    self.quad(
                        With::Any,
                        clip,
                        Quad {
                            form: [x.radius * k, if x.billow > 0.0 { x.billow } else { x.line } * k, x.soft * k, s.clip_radius],
                            kind: if x.billow > 0.0 { 4 } else { 0 },
                            fill: x.fill,
                            fill2: x.fill2,
                            rim: x.line_color,
                            ..quad(at, clip, s)
                        },
                        s.alpha,
                    );
                }
                Cmd::Line { from, to, width, color } => {
                    let corner = (from.0.min(to.0), from.1.min(to.1));
                    let at = s.rect(Rect::new(corner.0, corner.1, (from.0 - to.0).abs(), (from.1 - to.1).abs()));
                    let half = width * s.scale / 2.0;
                    // which of the two diagonals of its rectangle
                    let rises = f32::from((from.0 < to.0) != (from.1 < to.1));
                    let q = Quad { form: [half, rises, half, s.clip_radius], fill: *color, kind: 3, ..quad(at, clip, s) };
                    self.quad(With::Any, clip, q, s.alpha);
                }
                Cmd::Text { glyphs, color, outline } => {
                    let still = s.scale == 1.0;
                    for g in &list.glyphs[glyphs.start as usize..glyphs.end as usize] {
                        let key = GlyphKey { face: g.face, index: g.index, size: g.size, outline: outline.clamp(0.0, 30.0) as u8 };
                        let Some(spot) = self.glyph(device, queue, key, fonts, &mut fits) else { continue };
                        let (x, y) = (g.x + spot.dx, g.y + spot.dy);
                        let mut at = s.rect(Rect::new(x, y, spot.w as f32, spot.h as f32));
                        if still {
                            (at.x, at.y) = (at.x.round(), at.y.round());
                        }
                        let q = Quad { uv: part(&spot, FULL), fill: *color, kind: 2, ..quad(at, clip, s) };
                        self.quad(With::Page(spot.page), clip, q, s.alpha);
                    }
                }
                Cmd::Picture { pic, at, part, radius, tint } => {
                    self.piece(device, queue, *pic, s, clip, (*at, *part), *radius, *tint, &mut fits);
                }
                Cmd::Nine { pic, at, edge, scale, tint } => {
                    let Some((w, h)) = self.size(*pic) else { return };
                    // never wider than half of what it frames
                    let k = scale.min(at.w / (edge.left + edge.right).max(1.0)).min(at.h / (edge.top + edge.bottom).max(1.0));
                    let xs = [at.x, (at.x + edge.left * k).round(), (at.right() - edge.right * k).round(), at.right()];
                    let ys = [at.y, (at.y + edge.top * k).round(), (at.bottom() - edge.bottom * k).round(), at.bottom()];
                    let us = [0.0, edge.left / w, 1.0 - edge.right / w, 1.0];
                    let vs = [0.0, edge.top / h, 1.0 - edge.bottom / h, 1.0];
                    for j in 0..3 {
                        for i in 0..3 {
                            let r = Rect::new(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
                            let u = Rect::new(us[i], vs[j], us[i + 1] - us[i], vs[j + 1] - vs[j]);
                            if !r.is_empty() {
                                self.piece(device, queue, *pic, s, clip, (r, u), 0.0, *tint, &mut fits);
                            }
                        }
                    }
                }
                Cmd::Push(_) | Cmd::Pop => {}
            }
        });
        fits
    }

    fn size(&self, pic: Pic) -> Option<(f32, f32)> {
        let small = self.small.get(&pic).map(|s| (s.w as f32, s.h as f32));
        small.or_else(|| self.large.get(&pic).map(|l| (l.w as f32, l.h as f32)))
    }

    #[allow(clippy::too_many_arguments)]
    fn piece(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pic: Pic,
        s: &Flat,
        clip: Rect,
        (at, of): (Rect, Rect),
        radius: f32,
        tint: Color,
        fits: &mut bool,
    ) {
        let (with, uv) = if self.large.contains_key(&pic) {
            (With::Large(pic), [of.x, of.y, of.w, of.h])
        } else {
            let Some(x) = self.small.get(&pic) else { return };
            let spot = match x.spot {
                Some(s) => s,
                None => {
                    let (w, h, rgba) = (x.w, x.h, x.rgba.clone());
                    let Some(s) = self.place(device, queue, w, h, &rgba) else {
                        *fits = false;
                        return;
                    };
                    if let Some(x) = self.small.get_mut(&pic) {
                        x.spot = Some(s);
                    }
                    s
                }
            };
            (With::Page(spot.page), part(&spot, of))
        };
        let form = [radius * s.scale, 0.0, 0.0, s.clip_radius];
        let q = Quad { uv, form, fill: tint, kind: 1, ..quad(s.rect(at), clip, s) };
        self.quad(with, clip, q, s.alpha);
    }

    fn quad(&mut self, with: With, clip: Rect, mut q: Quad, alpha: f32) {
        let r = Rect::new(q.at[0], q.at[1], q.at[2], q.at[3]).grow(q.form[2] + 1.0);
        if r.cut(&clip).is_empty() {
            return;
        }
        for c in [&mut q.fill, &mut q.fill2, &mut q.rim] {
            c[3] = (c[3] as f32 * alpha).round() as u8;
        }
        self.quads.push(q);
        let n = self.quads.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.0 == with || with == With::Any || b.0 == With::Any => {
                b.2 = n;
                if b.0 == With::Any {
                    b.0 = with;
                }
            }
            _ => self.batches.push((with, n - 1, n)),
        }
    }

    fn glyph(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, k: GlyphKey, fonts: &Fonts, fits: &mut bool) -> Option<Spot> {
        if let Some(s) = self.glyphs.get(&k) {
            return *s;
        }
        let (m, mut cover) = fonts.font(k.face)?.rasterize_indexed(k.index, k.size as f32);
        let (mut w, mut h) = (m.width, m.height);
        if w == 0 || h == 0 {
            self.glyphs.insert(k, None);
            return None;
        }
        let o = k.outline as usize;
        if o > 0 {
            cover = thicker(&cover, w, h, o);
            (w, h) = (w + 2 * o, h + 2 * o);
        }
        // white, multiplied: every channel is what is covered
        let rgba: Vec<u8> = cover.iter().flat_map(|c| [encode(*c as f32 / 255.0), encode(*c as f32 / 255.0), encode(*c as f32 / 255.0), *c]).collect();
        let Some(mut s) = self.place(device, queue, w as u32, h as u32, &rgba) else {
            *fits = false;
            return None;
        };
        s.dx = m.xmin as f32 - o as f32;
        s.dy = -(m.ymin as f32 + m.height as f32) - o as f32;
        self.glyphs.insert(k, Some(s));
        Some(s)
    }

    /// Draw what was prepared, over what is there already.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(buffer) = self.buffer.as_ref().filter(|_| !self.quads.is_empty()) else { return };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (with, from, to) in &self.batches {
            let bind = match with {
                With::Any => &self.pages[0].bind,
                With::Page(n) => &self.pages[*n].bind,
                With::Large(p) => match self.large.get(p) {
                    Some(l) => &l.bind,
                    None => continue,
                },
            };
            pass.set_bind_group(1, bind, &[]);
            pass.draw(0..4, *from..*to);
        }
    }

    /// Rectangles and batches of the last list.
    pub fn count(&self) -> (usize, usize) {
        (self.quads.len(), self.batches.len())
    }
}

const FULL: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

fn quad(at: Rect, clip: Rect, s: &Flat) -> Quad {
    Quad {
        at: [at.x, at.y, at.w, at.h],
        uv: [0.0; 4],
        clip: [clip.x, clip.y, clip.w, clip.h],
        form: [0.0, 0.0, 0.0, s.clip_radius],
        fill: WHITE,
        fill2: [0; 4],
        rim: [0; 4],
        kind: 0,
    }
}

/// A picture as the card gets it: multiplied with its alpha, and a large one with all its smaller
/// versions. For a picture as large as the screen that takes long, but any thread can do it.
pub struct Ready {
    w: u32,
    h: u32,
    /// Each half as wide and high as the one before, the last one is a single point.
    levels: Vec<Vec<u8>>,
}

impl Ready {
    /// The pixels in straight sRGB with alpha.
    pub fn new(w: u32, h: u32, rgba: &[u8]) -> Self {
        let mut levels = Vec::new();
        let long = w as usize * h as usize * 4;
        if long > 0 && rgba.len() >= long {
            levels.push(premultiplied(&rgba[..long]));
            let (mut nw, mut nh) = (w, h);
            while w.max(h) > SMALL && nw.max(nh) > 1 {
                let half = halved(&levels[levels.len() - 1], nw, nh);
                levels.push(half.0);
                (nw, nh) = (half.1, half.2);
            }
        }
        Self { w, h, levels }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }
}

fn part(s: &Spot, of: Rect) -> [f32; 4] {
    let (w, h, k) = (s.w as f32, s.h as f32, 1.0 / PAGE as f32);
    [(s.x as f32 + of.x * w) * k, (s.y as f32 + of.y * h) * k, of.w * w * k, of.h * h * k]
}

fn texture(device: &wgpu::Device, w: u32, h: u32, levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui picture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write(queue: &wgpu::Queue, tex: &wgpu::Texture, level: u32, at: (u32, u32), (w, h): (u32, u32), rgba: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: level,
            origin: wgpu::Origin3d { x: at.0, y: at.1, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

fn decode(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The way back is looked up: this is done for every pixel of every picture
/// when the menu opens.
fn encode(c: f32) -> u8 {
    static ALL: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let code = |c: f32| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (0..=u16::MAX).map(|n| (code(f32::from(n) / 65535.0) * 255.0).round() as u8).collect()
    });
    // (a number that is too large for u16 becomes the largest)
    ALL[usize::from((c * 65535.0 + 0.5) as u16)]
}

fn light() -> &'static [f32; 256] {
    static ALL: LazyLock<[f32; 256]> = LazyLock::new(|| std::array::from_fn(|c| decode(c as u8)));
    &ALL
}

fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    let light = light();
    let mut out = rgba.to_vec();
    for p in out.chunks_exact_mut(4) {
        if p[3] == 0 {
            p.fill(0);
        } else if p[3] < 255 {
            let a = p[3] as f32 / 255.0;
            for c in &mut p[..3] {
                *c = encode(light[usize::from(*c)] * a);
            }
        }
    }
    out
}

/// Half as wide and high.
fn halved(rgba: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let light = light();
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4) as usize;
                for c in 0..3 {
                    sum[c] += light[rgba[i + c] as usize];
                }
                sum[3] += rgba[i + 3] as f32;
            }
            out.extend([encode(sum[0] / 4.0), encode(sum[1] / 4.0), encode(sum[2] / 4.0), (sum[3] / 4.0).round() as u8]);
        }
    }
    (out, nw, nh)
}

/// A letter with a rim of `o` pixels around it.
fn thicker(cover: &[u8], w: usize, h: usize, o: usize) -> Vec<u8> {
    let (nw, nh) = (w + 2 * o, h + 2 * o);
    let mut out = vec![0u8; nw * nh];
    let r = o as isize;
    for dy in -r..=r {
        for dx in -r..=r {
            let far = (o as f32 + 0.5 - (dx as f32).hypot(dy as f32)).clamp(0.0, 1.0);
            if far <= 0.0 {
                continue;
            }
            for y in 0..h {
                for x in 0..w {
                    let c = cover[y * w + x];
                    if c > 0 {
                        let i = (y as isize + r + dy) as usize * nw + (x as isize + r + dx) as usize;
                        out[i] = out[i].max((c as f32 * far) as u8);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_back() {
        for c in 0..=255 {
            assert_eq!(encode(decode(c)), c);
            assert_eq!(light()[usize::from(c)], decode(c));
        }
        let all: Vec<u8> = (0..=1000).map(|n| encode(n as f32 / 1000.0)).collect();
        assert!(all.is_sorted());
        assert_eq!((encode(-0.1), encode(1.1)), (0, 255));
    }

    #[test]
    fn a_large_picture_brings_its_smaller_versions() {
        let of = |w: u32, h: u32| Ready::new(w, h, &vec![255; (w * h * 4) as usize]);
        let sizes: Vec<_> = of(400, 3).levels.iter().map(Vec::len).collect();
        assert_eq!(sizes, [4800, 800, 400, 200, 100, 48, 24, 12, 4]);
        assert_eq!(of(SMALL, SMALL).levels.len(), 1);
        // nothing to show, and fewer points than it says
        assert!(of(0, 5).levels.is_empty() && Ready::new(9, 9, &[0; 9]).levels.is_empty());
    }

    #[test]
    fn half_a_picture() {
        let one = [200, 100, 50, 255];
        assert_eq!(premultiplied(&one), one);
        assert_eq!(premultiplied(&[200, 100, 50, 0]), [0; 4]);
        let (half, w, h) = halved(&one.repeat(12), 4, 3);
        assert_eq!((half, w, h), (one.repeat(2), 2, 1));
        // half black, half white: as bright as half the light
        assert_eq!(halved(&[0, 0, 0, 255, 255, 255, 255, 255], 2, 1).0, [188, 188, 188, 255]);
    }
}
