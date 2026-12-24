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

// How much sharper, 0 to 1.
override strength: f32 = 0.0;

// Nearly the brightness that is seen (the texture holds light).
fn seen(c: vec4<f32>) -> vec3<f32> {
    return sqrt(max(c.rgb, vec3<f32>(0.0)));
}

// Each pixel moves away from the mean of its four neighbours, but hardly beyond the darkest and
// the brightest of them: edges get steeper and have no bright or dark rim.
@fragment
fn sharper(i: Out) -> @location(0) vec4<f32> {
    let at = vec2<i32>(i.uv * vec2<f32>(textureDimensions(tex)));
    let last = vec2<i32>(textureDimensions(tex)) - 1;
    let middle = textureLoad(tex, at, 0);
    let c = seen(middle);
    let n = seen(textureLoad(tex, clamp(at + vec2<i32>(0, -1), vec2<i32>(0), last), 0));
    let s = seen(textureLoad(tex, clamp(at + vec2<i32>(0, 1), vec2<i32>(0), last), 0));
    let w = seen(textureLoad(tex, clamp(at + vec2<i32>(-1, 0), vec2<i32>(0), last), 0));
    let e = seen(textureLoad(tex, clamp(at + vec2<i32>(1, 0), vec2<i32>(0), last), 0));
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
    /// where the interface comes upon it. `strength`: 0 to 1.
    pub fn sharper(gpu: &Gpu, format: wgpu::TextureFormat, strength: f32) -> Self {
        Self::with(gpu, format, Some(strength))
    }

    fn with(gpu: &Gpu, format: wgpu::TextureFormat, strength: Option<f32>) -> Self {
        let dev = &gpu.device;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("upscale"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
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
            target: None,
            format,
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
            let view = tex.create_view(&Default::default());
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("upscale"),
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
            self.target = Some((tex, view, bind, size));
        }
        self.target.as_ref().unwrap().1.clone()
    }

    /// Stretch the last drawn game picture over `frame`.
    pub fn present(&self, gpu: &Gpu, frame: &wgpu::TextureView) {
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
