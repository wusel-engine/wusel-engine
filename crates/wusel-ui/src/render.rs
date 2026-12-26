//! Draws a [`List`] with wgpu: one pipeline, everything is a rectangle, and
//! a new batch only begins where another texture is needed.
//!
//! Small pictures and letters share the pages of an atlas. Large pictures
//! have a texture of their own, with smaller versions of themselves.

use crate::{
    draw::{Cmd, Color, Flat, List, Made, Pic, WHITE},
    files::{Change, Large as Levels},
    geom::Rect,
    packed::SMALL,
    pixels::{self, encode},
    text::Fonts,
    ui::Ui,
};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const PAGE: u32 = 2048;
/// A page begins with so many rows (4 MB) and gets twice as many when they are full.
const ROWS: u32 = 512;
/// Letters and small pictures are thrown away when so many pages are full.
const PAGES: usize = 4;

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
    more: [f32; 4],
}

/// Added to a quad's kind, see the shader.
const LIGHT: u32 = 16;
const BEHIND: u32 = 32;
const JOINT: u32 = 64;
const DUSK: u32 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: u16,
    index: u16,
    size: u16,
    outline: u8,
    /// Not a rim but a soft ground.
    soft: bool,
    /// Empty pixels around it.
    pad: u8,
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
    /// What hides the piece that is made now.
    hidden: Option<Pic>,
    buffer: Option<wgpu::Buffer>,
    /// The texture, what hides it, and which quads.
    batches: Vec<(With, Option<Pic>, u32, u32)>,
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
            bind_group_layouts: &[Some(&glayout), Some(&layout), Some(&layout)],
            ..Default::default()
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
            4 => Unorm8x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Uint32,
            8 => Float32x4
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
            hidden: None,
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
        let texture = page(device, ROWS);
        let bind = self.bind(device, &texture.create_view(&Default::default()));
        self.pages.push(Page { texture, bind, x: 0, y: 0, row: 0 });
    }

    /// Twice as many rows for the last page.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(old) = self.pages.last() else { return };
        let size = old.texture.size();
        let texture = page(device, (size.height * 2).min(PAGE));
        let mut copy = device.create_command_encoder(&Default::default());
        copy.copy_texture_to_texture(old.texture.as_image_copy(), texture.as_image_copy(), size);
        queue.submit([copy.finish()]);
        let bind = self.bind(device, &texture.create_view(&Default::default()));
        if let Some(p) = self.pages.last_mut() {
            (p.texture, p.bind) = (texture, bind);
        }
    }

    /// The pixels of a picture, straight sRGB with alpha.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic, w: u32, h: u32, rgba: &[u8]) {
        self.remove(pic);
        let Some(rgba) = rgba.get(..w as usize * h as usize * 4).filter(|p| !p.is_empty()) else { return };
        match w.max(h) <= SMALL {
            true => self.set_ready(device, queue, pic, Levels { w, h, levels: vec![pixels::premultiplied(rgba)] }),
            false => self.set_ready(device, queue, pic, pixels::levels(w, h, rgba, |_, _| false)),
        }
    }

    /// The same for a picture that was made ready before, as in another thread.
    pub fn set_ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic, mut l: Levels) {
        self.remove(pic);
        if l.w.max(l.h) <= SMALL && !l.levels.is_empty() {
            self.small.insert(pic, Small { w: l.w, h: l.h, rgba: l.levels.swap_remove(0), spot: None });
            return;
        }
        // begin with the first one the card can take
        let limit = device.limits().max_texture_dimension_2d;
        let size = |n: usize| ((l.w >> n).max(1), (l.h >> n).max(1));
        let Some(first) = (0..l.levels.len()).find(|n| size(*n).0.max(size(*n).1) <= limit) else { return };
        let (w, h) = size(first);
        let tex = texture(device, w, h, (l.levels.len() - first) as u32);
        for (n, pixels) in l.levels.iter().enumerate().skip(first) {
            write(queue, &tex, (n - first) as u32, (0, 0), size(n), pixels);
        }
        let bind = self.bind(device, &tex.create_view(&Default::default()));
        self.large.insert(pic, Large { bind, w, h });
    }

    /// Every picture an interface has made or read since the last time, and
    /// away with those it does not need any more. After `Ui::paint`, which may
    /// make some. Whether there was anything.
    pub fn take_from(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ui: &mut Ui) -> bool {
        let mut new = false;
        for (pic, i) in ui.take_pictures() {
            self.set(device, queue, pic, i.w, i.h, &i.rgba);
            new = true;
        }
        for c in ui.take_large() {
            match c {
                Change::Set(pic, l) => self.set_ready(device, queue, pic, l),
                Change::Remove(pic) => self.remove(pic),
            }
            new = true;
        }
        new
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
            let end = p.y + h + 2;
            if end <= PAGE && end > p.texture.height() {
                self.grow(device, queue);
                continue;
            }
            if end <= PAGE {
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
        // the pages have their height only now
        for (with, _, from, to) in &self.batches {
            let With::Page(n) = with else { continue };
            let k = PAGE as f32 / self.pages[*n].texture.height() as f32;
            for q in &mut self.quads[*from as usize..*to as usize] {
                (q.uv[1], q.uv[3]) = (q.uv[1] * k, q.uv[3] * k);
            }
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
                        let key = GlyphKey { face: g.face, index: g.index, size: g.size, outline: outline.clamp(0.0, 30.0) as u8, soft: false, pad: 0 };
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
                Cmd::Letters { glyphs, top, high, made } => {
                    let glyphs = &list.glyphs[glyphs.start as usize..glyphs.end as usize];
                    self.letters(device, queue, fonts, glyphs, (*top, *high), made, clip, s, &mut fits);
                }
                Cmd::Picture { pic, at, part, radius, tint } => {
                    self.piece(device, queue, *pic, s, clip, (*at, *part), *radius, *tint, &mut fits);
                }
                Cmd::Sprite { pic, at, part, tint, light, behind } => {
                    // (what may be hidden waits for what hides it)
                    let hidden = match behind {
                        Some(b) if !self.large.contains_key(&b.pic) => return,
                        Some(b) => Some((b.pic, b.near / 255.0, [b.part.x, b.part.y, b.part.w, b.part.h])),
                        None => None,
                    };
                    let from = self.quads.len();
                    self.hidden = hidden.map(|h| h.0);
                    self.piece(device, queue, *pic, s, clip, (*at, *part), 0.0, *tint, &mut fits);
                    self.hidden = None;
                    for q in &mut self.quads[from..] {
                        if let Some((_, near, more)) = hidden {
                            (q.form[1], q.more, q.kind) = (near, more, q.kind | BEHIND);
                        }
                        q.kind |= if *light { LIGHT } else { 0 };
                    }
                }
                Cmd::Nine { pic, at, edge, scale, tint, tile } => {
                    let Some((w, h)) = tile.size.or_else(|| self.size(*pic)) else { return };
                    // never wider than half of what it frames
                    let k = scale.min(at.w / (edge.left + edge.right).max(1.0)).min(at.h / (edge.top + edge.bottom).max(1.0));
                    let own = |repeats: bool, from: f32| repeats.then_some((from, tile.joint * k));
                    let across = spans((at.x, at.right()), (edge.left, edge.right), w, k, own(tile.x, tile.from.0));
                    let down = spans((at.y, at.bottom()), (edge.top, edge.bottom), h, k, own(tile.y, tile.from.1));
                    let from = self.quads.len();
                    // which part of what is between the edges, 0 to 1
                    let inside = |all: &[Span], s: &Span| {
                        let (a, b) = (all[0].at.1, all[all.len() - 1].at.0);
                        let long = (b - a).max(1.0);
                        (s.at.0 >= a && s.at.1 <= b).then(|| ((s.at.0 - a) / long, (s.at.1 - s.at.0) / long))
                    };
                    for y in &down {
                        for x in &across {
                            let r = Rect::new(x.at.0, y.at.0, x.at.1 - x.at.0, y.at.1 - y.at.0);
                            let u = Rect::new(x.of.0, y.of.0, x.of.1 - x.of.0, y.of.1 - y.of.0);
                            if r.is_empty() {
                                continue;
                            }
                            let n = self.quads.len();
                            self.piece(device, queue, *pic, s, clip, (r, u), 0.0, *tint, &mut fits);
                            if x.soft > 0.0 || y.soft > 0.0 {
                                // how far it is there: from its left and upper edge on
                                let part = |soft: f32, size: f32| if soft > 0.0 { (0.0, size / soft) } else { (1.0, 0.0) };
                                let ((ax, bx), (ay, by)) = (part(x.soft, r.w), part(y.soft, r.h));
                                for q in &mut self.quads[n..] {
                                    (q.more, q.kind) = ([ax, ay, bx, by], q.kind | JOINT);
                                }
                            } else if tile.dusk > 0.0
                                && let (Some((ax, w)), Some((ay, h))) = (inside(&across, x), inside(&down, y))
                            {
                                for q in &mut self.quads[n..] {
                                    (q.form[1], q.more, q.kind) = (tile.dusk, [ax, ay, w, h], q.kind | DUSK);
                                }
                            }
                        }
                    }
                    if tile.light {
                        self.quads[from..].iter_mut().for_each(|q| q.kind |= LIGHT);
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
        let (n, hidden) = (self.quads.len() as u32, self.hidden);
        match self.batches.last_mut() {
            Some(b) if (b.0 == with || with == With::Any || b.0 == With::Any) && (hidden.is_none() || b.1.is_none() || b.1 == hidden) => {
                b.3 = n;
                b.1 = b.1.or(hidden);
                if b.0 == With::Any {
                    b.0 = with;
                }
            }
            _ => self.batches.push((with, hidden, n - 1, n)),
        }
    }

    /// Letters with a ground, edges and a colour that changes from top to
    /// bottom, one after the other for all of the line.
    #[allow(clippy::too_many_arguments)]
    fn letters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &Fonts,
        glyphs: &[crate::text::Glyph],
        (top, high): (f32, f32),
        x: &Made,
        clip: Rect,
        s: &Flat,
        fits: &mut bool,
    ) {
        let still = s.scale == 1.0;
        let place = |g: &crate::text::Glyph, spot: &Spot| {
            let mut at = s.rect(Rect::new(g.x + spot.dx, g.y + spot.dy, spot.w as f32, spot.h as f32));
            if still {
                (at.x, at.y) = (at.x.round(), at.y.round());
            }
            at
        };
        let key = |g: &crate::text::Glyph| GlyphKey { face: g.face, index: g.index, size: g.size, outline: 0, soft: false, pad: 0 };
        if x.halo >= 1.0 && x.halo_color[3] > 0 {
            for g in glyphs {
                let key = GlyphKey { outline: x.halo.clamp(1.0, 40.0) as u8, soft: true, ..key(g) };
                let Some(spot) = self.glyph(device, queue, key, fonts, fits) else { continue };
                let q = Quad { uv: part(&spot, FULL), fill: x.halo_color, kind: 2, ..quad(place(g, &spot), clip, s) };
                self.quad(With::Page(spot.page), clip, q, s.alpha);
            }
        }
        // the edges look at what is beside them: that has to be empty where a letter ends
        let wide = x.bevel.max(x.lip).max(0.0).min(20.0);
        let near = wide.ceil() + 1.0;
        let pad = if wide > 0.0 { (near * 2.0) as u8 } else { 0 };
        // (step to the upper left, outside or inside, colour)
        let edges = [(x.lip, 1.0, x.lip_color, true), (x.bevel, 0.0, x.upper, false), (-x.bevel, 0.0, x.lower, false)];
        for pass in 0..4 {
            let edge = match pass {
                0 => Some(edges[0]),
                1 => None,
                n => Some(edges[n - 1]),
            };
            if edge.is_some_and(|e| e.0 == 0.0 || e.2[3] == 0) {
                continue;
            }
            for g in glyphs {
                let Some(spot) = self.glyph(device, queue, GlyphKey { pad, ..key(g) }, fonts, fits) else { continue };
                let (w, h) = (spot.w as f32, spot.h as f32);
                let inside = if pad > 0 { near } else { 0.0 };
                let of = Rect::new(inside / w, inside / h, 1.0 - 2.0 * inside / w, 1.0 - 2.0 * inside / h);
                let at = place(g, &spot);
                let at = Rect::new(at.x + of.x * at.w, at.y + of.y * at.h, at.w * of.w, at.h * of.h);
                let q = Quad { uv: part(&spot, of), ..quad(at, clip, s) };
                let q = match edge {
                    Some((d, out, fill, _)) => Quad { form: [d, out, 0.0, s.clip_radius], fill, kind: 5, ..q },
                    None => {
                        let line = s.rect(Rect::new(0.0, top, 1.0, high.max(1.0)));
                        let more = [0.0, (at.y - line.y) / line.h, 0.0, at.h / line.h];
                        Quad { form: [0.0, x.middle, 0.0, s.clip_radius], fill: x.ink[0], fill2: x.ink[1], rim: x.ink[2], more, kind: 2, ..q }
                    }
                };
                self.quad(With::Page(spot.page), clip, q, s.alpha);
            }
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
        if k.soft {
            cover = halo(&cover, w, h, o);
        } else if o > 0 {
            cover = thicker(&cover, w, h, o);
        } else if k.pad > 0 {
            cover = padded(&cover, w, h, k.pad as usize);
        }
        let o = o.max(k.pad as usize);
        (w, h) = (w + 2 * o, h + 2 * o);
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
        let none = &self.pages[0].bind;
        pass.set_bind_group(2, none, &[]);
        for (with, hidden, from, to) in &self.batches {
            if let Some(l) = hidden.and_then(|p| self.large.get(&p)) {
                pass.set_bind_group(2, &l.bind, &[]);
            }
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

    /// Bytes of the pages with letters and small pictures, and how many pictures
    /// have a texture of their own.
    pub fn pages(&self) -> (usize, usize) {
        (self.pages.iter().map(|p| (PAGE * p.texture.height() * 4) as usize).sum(), self.large.len())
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
        more: [0.0; 4],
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

/// A page of the atlas, which can be copied into a larger one.
fn page(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui letters"),
        size: wgpu::Extent3d { width: PAGE, height: rows, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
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

/// A piece of a frame in one direction: from where to where, and which part of
/// the picture, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    at: (f32, f32),
    of: (f32, f32),
    /// It lies over the one before it, and becomes visible over so many pixels.
    soft: f32,
}

/// A frame in one direction: its edges as large as they are, `k` pixels of the
/// screen for one of the `size` of the picture, and what is between them stretched, or in its own
/// size from a place on (0 to 1), as often as there is room. The parts pass over into each other
/// over so many pixels of the screen.
fn spans((from, to): (f32, f32), (first, last): (f32, f32), size: f32, k: f32, own: Option<(f32, f32)>) -> Vec<Span> {
    let (a, b) = ((from + first * k).round(), (to - last * k).round());
    let (u, v) = (first / size, 1.0 - last / size);
    let long = (size - first - last) * k;
    let room = b - a;
    let (Some((begin, joint)), true) = (own, long >= 1.0 && room > 0.0) else {
        let all = [((from, a), (0.0, u)), ((a, b), (u, v)), ((b, to), (v, 1.0))];
        return all.map(|(at, of)| Span { at, of, soft: 0.0 }).to_vec();
    };
    // never what lies beside it: the pixels of the edges are others
    let near = 0.5 / size;
    let of = |x: f32| (u + (v - u) * (x / long).clamp(0.0, 1.0)).clamp((u + near).min(v), (v - near).max(u));
    let joint = joint.min(long / 3.0).min(room).round();
    let part = joint / k / size;
    // both ends go on as they do in the picture
    let mut out = vec![Span { at: (from, a + joint), of: (0.0, u + part), soft: 0.0 }];
    // cut off without a joint if it is long enough
    let mut at = if room <= long { begin * (long - room) } else { begin * (long - 2.0 * joint) };
    let mut x = a;
    while x < b && out.len() < 200 {
        let next = (x + long - at).round().max(x + 1.0).min(b);
        out.push(Span { at: (x, next), of: (of(at), of(at + next - x)), soft: joint });
        if next >= b {
            break;
        }
        (x, at) = ((next - joint).max(x + 1.0), 0.0);
    }
    out.push(Span { at: (b - joint, to), of: (v - part, 1.0), soft: joint });
    out
}

/// The same letter with `p` empty pixels around it.
fn padded(cover: &[u8], w: usize, h: usize, p: usize) -> Vec<u8> {
    let nw = w + 2 * p;
    let mut out = vec![0u8; nw * (h + 2 * p)];
    for y in 0..h {
        let to = (y + p) * nw + p;
        out[to..to + w].copy_from_slice(&cover[y * w..(y + 1) * w]);
    }
    out
}

/// A soft ground that ends `o` pixels around the letter.
fn halo(cover: &[u8], w: usize, h: usize, o: usize) -> Vec<u8> {
    let thick = (o / 3).max(1);
    let (tw, th) = (w + 2 * thick, h + 2 * thick);
    let mut all = padded(&thicker(cover, w, h, thick), tw, th, o - thick.min(o));
    let (nw, nh) = (w + 2 * o, h + 2 * o);
    let r = ((o - thick.min(o)) / 2).max(1);
    // twice the mean of the neighbours, across and down
    for _ in 0..2 {
        for (n, step, m, jump) in [(nw, 1, nh, nw), (nh, nw, nw, 1)] {
            for line in 0..m {
                let old: Vec<u32> = (0..n).map(|x| u32::from(all[line * jump + x * step])).collect();
                let mut sum: u32 = old[..r.min(n)].iter().sum();
                for x in 0..n {
                    sum += if x + r < n { old[x + r] } else { 0 };
                    sum -= if x > r { old[x - r - 1] } else { 0 };
                    all[line * jump + x * step] = (sum / (2 * r as u32 + 1)).min(255) as u8;
                }
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planks_are_cut_or_repeated() {
        // 20 at both ends, 100 between them, each pixel twice as large
        let of = |to: f32, begin: f32| spans((0.0, to), (20.0, 20.0), 140.0, 2.0, Some((begin, 0.0)));
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        let short = of(180.0, 0.5);
        assert_eq!(short.iter().map(|s| s.at).collect::<Vec<_>>(), [(0.0, 40.0), (40.0, 140.0), (140.0, 180.0)]);
        // half of the 200 between, from a quarter on
        assert!(near(short[1].of.0, 20.0 / 140.0 + 0.25 * 100.0 / 140.0) && near(short[1].of.1 - short[1].of.0, 50.0 / 140.0));
        let long = of(80.0 + 450.0, 0.5);
        assert_eq!(long.iter().map(|s| s.at).collect::<Vec<_>>(), [(0.0, 40.0), (40.0, 140.0), (140.0, 340.0), (340.0, 490.0), (490.0, 530.0)]);
        // (half a pixel is left out at both ends: the next one belongs to the edge)
        assert!(near(long[1].of.1, 119.5 / 140.0) && near(long[2].of.0, 20.5 / 140.0));
        let plain = spans((0.0, 100.0), (20.0, 20.0), 140.0, 1.0, None);
        assert_eq!(plain[1], Span { at: (20.0, 80.0), of: (20.0 / 140.0, 1.0 - 20.0 / 140.0), soft: 0.0 });
    }

    #[test]
    fn what_is_repeated_passes_over() {
        for (to, begin) in [(90.0, 0.3), (300.0, 0.0), (300.0, 0.9), (1000.0, 0.5), (45.0, 1.0), (39.0, 0.2)] {
            let all = spans((0.0, to), (20.0, 20.0), 140.0, 1.0, Some((begin, 24.0)));
            assert_eq!((all[0].at.0, all[0].of.0), (0.0, 0.0));
            assert_eq!((all[all.len() - 1].at.1, all[all.len() - 1].of.1), (to, 1.0));
            // each begins where the one before it still is, and is all there before that ends
            for w in all.windows(2) {
                assert!(w[1].at.0 + w[1].soft <= w[0].at.1.max(w[1].at.1) + 0.01 && w[1].at.0 <= w[0].at.1, "{to} {begin}: {all:?}");
            }
            for s in &all {
                let (wide, of) = (s.at.1 - s.at.0, (s.of.1 - s.of.0) * 140.0);
                assert!(to < 41.0 || (wide - of).abs() <= 1.6, "{to} {begin}: {s:?}");
            }
        }
    }

    #[test]
    fn a_ground_is_soft_and_ends() {
        let g = halo(&[255; 100], 10, 10, 9);
        assert_eq!(g.len(), 28 * 28);
        assert!(g[14 * 28 + 14] > 240 && g[14 * 28] < 30 && g[0] == 0, "{} {}", g[14 * 28 + 14], g[14 * 28]);
        let line: Vec<u8> = (0..14).map(|x| g[14 * 28 + x]).collect();
        assert!(line.windows(2).all(|w| w[0] <= w[1]), "{line:?}");
    }
}
