// SPDX-License-Identifier: GPL-3.0-or-later

//! Many small marks on the land in one go: the brush, tinted ground, starts, and on the plain
//! canvas the ground itself.

use super::cloth::Patch;
use wusel_gpu::Gpu;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Form {
    /// A piece of ground; those of all points fit together without gaps.
    Tile,
    Disc,
    Ring,
    Square,
    /// A triangle with its tip above.
    Tip,
    Diamond,
    /// A piece of ground with a side below it, for ground that falls to the front. What is
    /// nearer is drawn over it.
    Block,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Dot {
    /// The middle, in pixels of the screen.
    pub at: [f32; 2],
    /// Half of the width and height.
    pub half: [f32; 2],
    pub color: [u8; 4],
    form: u32,
}

impl Dot {
    pub fn new(form: Form, at: (f32, f32), half: (f32, f32), color: [u8; 4]) -> Dot {
        Dot { at: at.into(), half: half.into(), color, form: form as u32 }
    }
}

/// Instances of one form, and how many there are now.
#[derive(Default)]
struct Many {
    buffer: Option<wgpu::Buffer>,
    count: u32,
}

impl Many {
    fn fill<T: bytemuck::Pod>(&mut self, gpu: &Gpu, all: &[T]) {
        self.count = all.len() as u32;
        if all.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(all);
        let buffer = match self.buffer.take() {
            Some(b) if b.size() >= bytes.len() as u64 => b,
            _ => gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map marks"),
                // a little more, so that it does not grow with every point
                size: (bytes.len() as u64 * 3 / 2).next_multiple_of(4),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        gpu.queue.write_buffer(&buffer, 0, bytes);
        self.buffer = Some(buffer);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, corners: u32) {
        if let (Some(b), true) = (&self.buffer, self.count > 0) {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, b.slice(..));
            pass.draw(0..corners, 0..self.count);
        }
    }
}

pub struct Dots {
    pipelines: [wgpu::RenderPipeline; 2],
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    srgb: bool,
    dots: Many,
    cloth: Many,
    /// From one line of the cloth to the next, and where the land begins.
    lines: (f32, (f32, f32)),
}

impl Dots {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Dots {
        let d = &gpu.device;
        let globals = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map marks"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map marks"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map marks"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map marks"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let make = |shader: wgpu::ShaderModuleDescriptor<'_>, array_stride: usize, attributes: &[wgpu::VertexAttribute]| {
            let shader = d.create_shader_module(shader);
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("map marks"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: array_stride as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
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
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = [
            make(wgpu::include_wgsl!("dots.wgsl"), size_of::<Dot>(), &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4, 3 => Uint32]),
            make(
                wgpu::include_wgsl!("cloth.wgsl"),
                size_of::<Patch>(),
                &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Unorm8x4, 4 => Uint32],
            ),
        ];
        Dots { pipelines, globals, bind, srgb: format.is_srgb(), dots: Many::default(), cloth: Many::default(), lines: (1.0, (0.0, 0.0)) }
    }

    /// What lies below the marks, from now on; before [`Dots::prepare`]. `every`: pixels from one
    /// line of a weave to the next, `origin`: where the land begins on the screen.
    pub fn cover(&mut self, gpu: &Gpu, cloth: &[Patch], every: f32, origin: (f32, f32)) {
        self.lines = (every.max(1.0), origin);
        self.cloth.fill(gpu, cloth);
    }

    /// The marks for the next [`Dots::draw`], back to front.
    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), dots: &[Dot]) {
        let (every, origin) = self.lines;
        let globals = [size.0 as f32, size.1 as f32, f32::from(u8::from(self.srgb)), every, origin.0, origin.1, 0.0, 0.0];
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&globals));
        self.dots.fill(gpu, dots);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind, &[]);
        self.cloth.draw(pass, &self.pipelines[1], 6);
        self.dots.draw(pass, &self.pipelines[0], 4);
    }
}
