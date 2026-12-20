//! Texture atlas and an instanced sprite batch renderer.

use bytemuck::{Pod, Zeroable};

const PAGE: u32 = 4096;

/// Where an image lives in the atlas, plus its draw offset.
#[derive(Clone, Copy, Debug)]
pub struct SpriteRef {
    pub page: u32,
    pub uv: [f32; 4],
    pub size: [f32; 2],
    /// Offset of the top-left corner from the anchor point (pixels).
    pub offset: [f32; 2],
}

struct Page {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    // shelf packer state
    x: u32,
    y: u32,
    row_h: u32,
}

pub struct Atlas {
    pages: Vec<Page>,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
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
            layout,
            sampler,
        }
    }

    fn new_page(&mut self, device: &wgpu::Device) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas page"),
            size: wgpu::Extent3d {
                width: PAGE,
                height: PAGE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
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
        self.pages.push(Page {
            texture,
            bind,
            x: 0,
            y: 0,
            row_h: 0,
        });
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
        let (pw, ph) = (w.clamp(1, PAGE) + 1, h.clamp(1, PAGE) + 1); // 1px gutter
        if self.pages.is_empty() {
            self.new_page(device);
        }
        let mut p = self.pages.last_mut().unwrap();
        if p.x + pw > PAGE {
            p.x = 0;
            p.y += p.row_h;
            p.row_h = 0;
        }
        if p.y + ph > PAGE {
            self.new_page(device);
            p = self.pages.last_mut().unwrap();
        }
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
            page: (self.pages.len() - 1) as u32,
            uv: [
                x as f32 / s,
                y as f32 / s,
                (x + w) as f32 / s,
                (y + h) as f32 / s,
            ],
            size: [w as f32, h as f32],
            offset,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub tint: [u8; 4],
}

/// Sprites queued for one frame, drawn in submission order.
#[derive(Default)]
pub struct Batch {
    items: Vec<(u32, Instance)>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Queue `s` with its anchor at world position `at`.
    pub fn push(&mut self, s: &SpriteRef, at: [f32; 2], tint: [u8; 4]) {
        let pos = [at[0] + s.offset[0], at[1] + s.offset[1]];
        self.items.push((
            s.page,
            Instance {
                pos,
                size: s.size,
                uv: s.uv,
                tint,
            },
        ));
    }

    /// Queue `s` stretched over a rectangle (x, y, w, h), e.g. a 1×1 white sprite as a panel.
    /// `tint` is an sRGB colour (as on screen); the shader multiplies in
    /// linear light, so it is converted here.
    pub fn push_rect(&mut self, s: &SpriteRef, r: [f32; 4], tint: [u8; 4]) {
        let lin = |c: u8| {
            let v = c as f32 / 255.0;
            let l = if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
            (l * 255.0).round() as u8
        };
        let tint = [lin(tint[0]), lin(tint[1]), lin(tint[2]), tint[3]];
        self.items.push((
            s.page,
            Instance {
                pos: [r[0], r[1]],
                size: [r[2], r[3]],
                uv: s.uv,
                tint,
            },
        ));
    }

    /// Like `push`, cut to the columns `x0..x1` (clipped one-line texts).
    pub fn push_clipped(&mut self, s: &SpriteRef, at: [f32; 2], tint: [u8; 4], x0: f32, x1: f32) {
        let pos = [at[0] + s.offset[0], at[1] + s.offset[1]];
        let (l, r) = (pos[0].max(x0), (pos[0] + s.size[0]).min(x1));
        if r <= l || s.size[0] <= 0.0 {
            return;
        }
        let du = (s.uv[2] - s.uv[0]) / s.size[0];
        self.items.push((
            s.page,
            Instance {
                pos: [l, pos[1]],
                size: [r - l, s.size[1]],
                uv: [s.uv[0] + (l - pos[0]) * du, s.uv[1], s.uv[0] + (r - pos[0]) * du, s.uv[3]],
                tint,
            },
        ));
    }

    /// Queue `s` with its top-left at `at`, scaled by `k`.
    pub fn push_scaled(&mut self, s: &SpriteRef, at: [f32; 2], k: f32, tint: [u8; 4]) {
        let pos = [at[0] + s.offset[0] * k, at[1] + s.offset[1] * k];
        self.items.push((
            s.page,
            Instance {
                pos,
                size: [s.size[0] * k, s.size[1] * k],
                uv: s.uv,
                tint,
            },
        ));
    }

    /// Queue only the bottom `fraction` (0..1) of `s` (construction progress).
    pub fn push_bottom(&mut self, s: &SpriteRef, at: [f32; 2], fraction: f32, tint: [u8; 4]) {
        let f = fraction.clamp(0.0, 1.0);
        if f <= 0.0 {
            return;
        }
        let cut = s.size[1] * (1.0 - f);
        let v0 = s.uv[3] - (s.uv[3] - s.uv[1]) * f;
        let pos = [at[0] + s.offset[0], at[1] + s.offset[1] + cut];
        self.items.push((
            s.page,
            Instance {
                pos,
                size: [s.size[0], s.size[1] * f],
                uv: [s.uv[0], v0, s.uv[2], s.uv[3]],
                tint,
            },
        ));
    }
}

pub struct SpritePipeline {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
}

impl SpritePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, atlas: &Atlas) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sprite.wgsl"));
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
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&glayout), Some(&atlas.layout)],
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
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Unorm8x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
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
        let Some(buf) = &self.instances else { return };
        if batch.items.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(0, buf.slice(..));
        let mut start = 0;
        while start < batch.items.len() {
            let page = batch.items[start].0;
            let mut end = start + 1;
            while end < batch.items.len() && batch.items[end].0 == page {
                end += 1;
            }
            pass.set_bind_group(1, &atlas.pages[page as usize].bind, &[]);
            pass.draw(0..4, start as u32..end as u32);
            start = end;
        }
    }
}
