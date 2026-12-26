//! The mouse's pointer as a picture above everything else in the window, for screens on which
//! the system does not show the pointer it is given.

use crate::gpu::Gpu;

const SHADER: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
/// Left, top, right and bottom, from -1 to 1.
@group(0) @binding(1) var<uniform> place: vec4<f32>;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    var o: Out;
    o.pos = vec4<f32>(mix(place.xy, place.zw, corner), 0.0, 1.0);
    o.at = corner * vec2<f32>(textureDimensions(tex));
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return textureLoad(tex, vec2<i32>(i.at), 0);
}
"#;

/// A picture of a pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub size: (u32, u32),
    /// The pixel that points.
    pub hot: (u32, u32),
    pub rgba: Vec<u8>,
}

impl Picture {
    /// The same in another size, in percent. Whole times are exact.
    pub fn sized(&self, percent: u32) -> Self {
        self.of_size(percent, 100)
    }

    /// The same, `to` pixels for every `from`.
    pub fn of_size(&self, to: u32, from: u32) -> Self {
        let (whole, percent) = (from.max(1), to.max(1));
        if percent == whole {
            return self.clone();
        }
        let of = |v: u32| (v * percent / whole).max(1);
        let size = (of(self.size.0), of(self.size.1));
        // which pixels one lies on, and how much of each it covers
        let below = |v: u32, end: u32| {
            let (from, to) = (v * whole, (v + 1) * whole);
            (from / percent..to.div_ceil(percent).min(end)).map(move |p| (p, to.min((p + 1) * percent) - from.max(p * percent)))
        };
        let mut rgba = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let (mut sum, mut seen, mut all) = ([0u64; 3], 0u64, 0u64);
                for (sy, high) in below(y, self.size.1) {
                    for (sx, wide) in below(x, self.size.0) {
                        let p = &self.rgba[((sy * self.size.0 + sx) * 4) as usize..][..4];
                        let part = u64::from(high * wide);
                        for (s, c) in sum.iter_mut().zip(p) {
                            *s += u64::from(*c) * u64::from(p[3]) * part;
                        }
                        seen += u64::from(p[3]) * part;
                        all += part;
                    }
                }
                rgba.extend(sum.map(|s| s.checked_div(seen).unwrap_or(0) as u8));
                rgba.push(seen.checked_div(all).unwrap_or(0) as u8);
            }
        }
        Self { size, hot: (self.hot.0 * percent / whole, self.hot.1 * percent / whole), rgba }
    }

    /// An arrow, for those who have none.
    pub fn arrow() -> Self {
        // (`#` the edge, `.` the inside)
        const ROWS: [&str; 19] = [
            "#           ",
            "##          ",
            "#.#         ",
            "#..#        ",
            "#...#       ",
            "#....#      ",
            "#.....#     ",
            "#......#    ",
            "#.......#   ",
            "#........#  ",
            "#.........# ",
            "#......#####",
            "#...#..#    ",
            "#..##..#    ",
            "#.#  #..#   ",
            "##   #..#   ",
            "#     #..#  ",
            "      #..#  ",
            "       ##   ",
        ];
        let color = |c: u8| match c {
            b'#' => [0, 0, 0, 255],
            b'.' => [255; 4],
            _ => [0; 4],
        };
        let rgba = ROWS.iter().flat_map(|r| r.bytes()).flat_map(color).collect();
        Self { size: (ROWS[0].len() as u32, ROWS.len() as u32), hot: (0, 0), rgba }
    }
}

pub struct Pointer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    place: wgpu::Buffer,
    /// What is on the card.
    shown: Option<(Picture, wgpu::BindGroup)>,
}

impl Pointer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let dev = &gpu.device;
        let label = Some("pointer");
        let module =
            dev.create_shader_module(wgpu::ShaderModuleDescriptor { label, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let of_pipeline = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label,
            layout: Some(&of_pipeline),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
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
        let place = dev.create_buffer(&wgpu::BufferDescriptor {
            label,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, layout, place, shown: None }
    }

    /// Draws it over `frame`, a picture of `screen` pixels, so that it points at `at`.
    pub fn draw(&mut self, gpu: &Gpu, frame: &wgpu::TextureView, screen: (u32, u32), picture: &Picture, at: (f32, f32)) {
        if self.shown.as_ref().is_none_or(|(p, _)| p != picture) {
            self.shown = Some((picture.clone(), self.load(gpu, picture)));
        }
        let Some((_, bind)) = &self.shown else { return };
        let left = at.0.floor() - picture.hot.0 as f32;
        let top = at.1.floor() - picture.hot.1 as f32;
        let x = |v: f32| v / screen.0.max(1) as f32 * 2.0 - 1.0;
        let y = |v: f32| 1.0 - v / screen.1.max(1) as f32 * 2.0;
        let place = [x(left), y(top), x(left + picture.size.0 as f32), y(top + picture.size.1 as f32)];
        gpu.queue.write_buffer(&self.place, 0, bytemuck::cast_slice(&place));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pointer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..4, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }

    fn load(&self, gpu: &Gpu, picture: &Picture) -> wgpu::BindGroup {
        let size = wgpu::Extent3d { width: picture.size.0, height: picture.size.1, depth_or_array_layers: 1 };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pointer"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &picture.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(picture.size.0 * 4), rows_per_image: None },
            size,
        );
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pointer"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 1, resource: self.place.as_entire_binding() },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_times_are_exact() {
        let a = Picture::arrow();
        let b = a.sized(200);
        assert_eq!(b.size, (a.size.0 * 2, a.size.1 * 2));
        for y in 0..b.size.1 {
            for x in 0..b.size.0 {
                let of = |p: &Picture, x: u32, y: u32| p.rgba[((y * p.size.0 + x) * 4) as usize..][..4].to_vec();
                assert_eq!(of(&b, x, y)[3], of(&a, x / 2, y / 2)[3]);
                assert!(of(&b, x, y)[3] == 0 || of(&b, x, y) == of(&a, x / 2, y / 2));
            }
        }
        // the tip stays the tip
        assert_eq!(b.hot, (0, 0));
        assert_eq!(a.sized(100), a);
    }

    #[test]
    fn half_steps_are_smooth() {
        let one = Picture { size: (2, 1), hot: (1, 0), rgba: vec![255, 255, 255, 255, 0, 0, 0, 0] };
        let b = one.sized(150);
        assert_eq!((b.size, b.hot), ((3, 1), (1, 0)));
        // white, half of white, nothing: no dark edge
        assert_eq!(b.rgba, [255, 255, 255, 255, 255, 255, 255, 127, 0, 0, 0, 0]);
    }

    /// It is where it should be, and nothing else is touched.
    #[test]
    fn it_lies_over_the_picture() {
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut pointer = Pointer::new(&gpu, format);
        let path = std::env::temp_dir().join(format!("wusel-pointer-{}.png", std::process::id()));
        crate::shot::render_to_png(&gpu, format, (64, 48), &path, |view, w, h| {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::GREEN), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            gpu.queue.submit([enc.finish()]);
            pointer.draw(&gpu, view, (w, h), &Picture::arrow(), (20.0, 10.0));
        })
        .unwrap();
        let read = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap())).read_info();
        let mut read = read.unwrap();
        let mut rgba = vec![0; read.output_buffer_size()];
        let info = read.next_frame(&mut rgba).unwrap();
        std::fs::remove_file(&path).unwrap();
        let channels = info.color_type.samples();
        let at = |x: usize, y: usize| rgba[(y * 64 + x) * channels..][..3].to_vec();
        assert_eq!(at(20, 10), [0, 0, 0]);
        assert_eq!(at(21, 14), [255, 255, 255]);
        assert_eq!(at(19, 10), [0, 255, 0]);
        assert_eq!(at(22, 10), [0, 255, 0]);
    }
}
