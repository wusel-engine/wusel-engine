//! Drawing the game at a lower resolution and scaling it up to the screen:
//! on phones and tablets the original GUI (drawn 1:1 in pixels) would be
//! tiny, so the game sees a screen about 600 pixels high (like the
//! original's smallest mode) and the picture is stretched to the display.
//! Screens and parts of a split screen that are less high get the same 600
//! pixels, made smaller: the original GUI would lack its lowest buttons.

use crate::gpu::Gpu;

const SHADER: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    // one triangle covering the screen
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Out;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, i.uv);
}

// How much sharper: 1 is as much again as a pixel differs from its neighbours.
override strength: f32 = 0.0;

// How far away the neighbours are, in pixels: as far as one dot of the pictures is large.
@group(0) @binding(2) var<uniform> reach: vec4<f32>;

fn beside(uv: vec2<f32>, step: vec2<f32>) -> vec3<f32> {
    return seen(textureSampleLevel(tex, samp, uv + step * reach.x / vec2<f32>(textureDimensions(tex)), 0.0));
}

// Nearly the brightness that is seen (the texture holds light).
fn seen(c: vec4<f32>) -> vec3<f32> {
    return sqrt(max(c.rgb, vec3<f32>(0.0)));
}

// Each pixel moves away from the mean of its four neighbours, but hardly beyond the darkest and
// the brightest of them: edges get steeper and have no bright or dark rim.
@fragment
fn sharper(i: Out) -> @location(0) vec4<f32> {
    let middle = textureLoad(tex, vec2<i32>(i.uv * vec2<f32>(textureDimensions(tex))), 0);
    let c = seen(middle);
    let n = beside(i.uv, vec2<f32>(0.0, -1.0));
    let s = beside(i.uv, vec2<f32>(0.0, 1.0));
    let w = beside(i.uv, vec2<f32>(-1.0, 0.0));
    let e = beside(i.uv, vec2<f32>(1.0, 0.0));
    let low = min(c, min(min(n, s), min(w, e)));
    let high = max(c, max(max(n, s), max(w, e)));
    let more = c + (c - (n + s + w + e) * 0.25) * strength;
    let over = (high - low) * 0.15 * strength;
    let result = clamp(more, max(low - over, vec3<f32>(0.0)), min(high + over, vec3<f32>(1.0)));
    return vec4<f32>(result * result, middle.a);
}
"#;

pub struct Upscale {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The uniform of the shader that sharpens.
    reach: Option<wgpu::Buffer>,
    target: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup, (u32, u32))>,
    format: wgpu::TextureFormat,
}

/// Logical height the game is drawn at on touch devices, and the least anywhere.
pub const LOGICAL_HEIGHT: f32 = 600.0;

/// The factor between screen pixels and game pixels for a screen this high.
pub fn factor(height: u32) -> f32 {
    let f = height.max(1) as f32 / LOGICAL_HEIGHT;
    if cfg!(target_os = "android") { f } else { f.min(1.0) }
}

/// The size of a screen, or a part of it, in game pixels.
pub fn game_size((w, h): (u32, u32), factor: f32) -> (u32, u32) {
    let of = |v: u32| ((v as f32 / factor).round() as u32).max(1);
    if factor == 1.0 { (w, h) } else { (of(w), of(h)) }
}

impl Upscale {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self::with(gpu, format, None)
    }

    /// Not to stretch a picture but to make it sharper: `target` gets the land, `draw` puts it
    /// where the interface comes upon it. `strength`: 1 is as much again as a pixel differs from
    /// its neighbours.
    pub fn sharper(gpu: &Gpu, format: wgpu::TextureFormat, strength: f32) -> Self {
        Self::with(gpu, format, Some(strength))
    }

    fn with(gpu: &Gpu, format: wgpu::TextureFormat, strength: Option<f32>) -> Self {
        let dev = &gpu.device;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("upscale"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let reach = strength.is_some().then(|| {
            dev.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sharpen"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let mut entries = vec![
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
        ];
        if reach.is_some() {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            });
        }
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("upscale"), entries: &entries });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("upscale"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("upscale"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if strength.is_some() { "sharper" } else { "fs" }),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &strength.map(|s| ("strength", f64::from(s))).into_iter().collect::<Vec<_>>(),
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("upscale"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            reach,
            target: None,
            format,
        }
    }

    /// How far away the neighbours are that a pixel is compared with, in pixels.
    pub fn reach(&self, gpu: &Gpu, pixels: f32) {
        if let Some(buffer) = &self.reach {
            let bytes: Vec<u8> = [pixels, 0.0, 0.0, 0.0].iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
            gpu.queue.write_buffer(buffer, 0, &bytes);
        }
    }

    /// The texture to draw the game into, `size` game pixels.
    pub fn target(&mut self, gpu: &Gpu, size: (u32, u32)) -> wgpu::TextureView {
        if self.target.as_ref().is_none_or(|t| t.3 != size) {
            let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("game (scaled)"),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.hold(gpu, tex, size);
        }
        self.target.as_ref().unwrap().1.clone()
    }

    fn hold(&mut self, gpu: &Gpu, tex: wgpu::Texture, size: (u32, u32)) {
        let view = tex.create_view(&Default::default());
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
        ];
        entries.extend(self.reach.as_ref().map(|b| wgpu::BindGroupEntry { binding: 2, resource: b.as_entire_binding() }));
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("upscale"),
            layout: &self.layout,
            entries: &entries,
        });
        self.target = Some((tex, view, bind, size));
    }

    /// The picture there is now, and its size.
    pub fn picture(&self) -> Option<(&wgpu::TextureView, (u32, u32))> {
        self.target.as_ref().map(|t| (&t.1, t.3))
    }

    /// These pixels (sRGB, no transparency) instead of a picture that is drawn.
    pub fn show(&mut self, gpu: &Gpu, (width, height): (u32, u32), rgba: &[u8]) {
        let format = if self.format.is_srgb() { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: Some(height) };
        gpu.queue.write_texture(texture.as_image_copy(), rgba, rows, size);
        self.hold(gpu, texture, (width, height));
    }

    /// Stretch the last drawn game picture over `frame`.
    pub fn present(&self, gpu: &Gpu, frame: &wgpu::TextureView) {
        self.present_to(gpu, frame, None);
    }

    /// The same, so many pixels further up; `size`: of the frame. What is below it is black.
    pub fn present_higher(&self, gpu: &Gpu, frame: &wgpu::TextureView, size: (u32, u32), up: f32) {
        self.present_to(gpu, frame, Some([0.0, -up.round(), size.0 as f32, size.1 as f32]));
    }

    fn present_to(&self, gpu: &Gpu, frame: &wgpu::TextureView, area: Option<[f32; 4]>) {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some([x, y, w, h]) = area {
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
            }
            self.draw(&mut pass);
        }
        gpu.queue.submit([enc.finish()]);
    }

    /// The last drawn game picture, over the whole viewport of a pass.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if let Some((_, _, bind, _)) = &self.target {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader and pipeline are valid and a picture can be stretched.
    #[test]
    fn stretches_a_picture() {
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut up = Upscale::new(&gpu, format);
        let _game = up.target(&gpu, (320, 180));
        let screen = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 640,
                height: 360,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        up.present(&gpu, &screen.create_view(&Default::default()));
        up.present_higher(&gpu, &screen.create_view(&Default::default()), (640, 360), 170.4);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// A handheld, a quarter of a television, a desktop.
    #[test]
    fn nothing_is_cut_off_on_small_screens() {
        for (screen, game) in [((640, 480), (800, 600)), ((960, 540), (1067, 600)), ((1920, 1080), (1920, 1080))] {
            assert_eq!(game_size(screen, factor(screen.1)), game);
        }
    }
}
