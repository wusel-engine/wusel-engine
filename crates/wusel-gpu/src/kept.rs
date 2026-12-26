// SPDX-License-Identifier: GPL-3.0-or-later

//! A picture that is kept from one frame to the next and laid over each of them: something small
//! over a match that changes seldom, and shall not cost what drawing it costs each time.

use crate::gpu::Gpu;

const SHADER: &str = r#"
@group(0) @binding(0) var kept: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // one triangle covering the screen
    return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(kept, vec2<i32>(at.xy), 0);
}
"#;

pub struct Kept {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    /// As large as the window.
    picture: Option<(wgpu::TextureView, wgpu::BindGroup, (u32, u32))>,
}

impl Kept {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let dev = &gpu.device;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("kept"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kept"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let all = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kept"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept"),
            layout: Some(&all),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout, format, picture: None }
    }

    /// It was made for a window of this size, and what was drawn is still there.
    pub fn fits(&self, size: (u32, u32)) -> bool {
        self.picture.as_ref().is_some_and(|p| p.2 == size)
    }

    /// An empty one to draw on, with colours that are multiplied by their alpha.
    pub fn begin(&mut self, gpu: &Gpu, size: (u32, u32)) -> wgpu::TextureView {
        if !self.fits(size) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kept"),
                size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kept"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.picture = Some((view, bind, size));
        }
        let view = &self.picture.as_ref().expect("made above").0;
        pass(gpu, view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), |_| {});
        view.clone()
    }

    /// Over a picture of the window: only these parts of it (x, y, width and height).
    pub fn lay(&self, gpu: &Gpu, target: &wgpu::TextureView, parts: &[[u32; 4]]) {
        let Some((_, bind, (w, h))) = &self.picture else { return };
        pass(gpu, target, wgpu::LoadOp::Load, |pass| {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            for &[x, y, wide, high] in parts {
                let (x, y) = (x.min(*w), y.min(*h));
                let (wide, high) = (wide.min(w - x), high.min(h - y));
                if wide > 0 && high > 0 {
                    pass.set_scissor_rect(x, y, wide, high);
                    pass.draw(0..3, 0..1);
                }
            }
        });
    }
}

fn pass(gpu: &Gpu, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, draw: impl FnOnce(&mut wgpu::RenderPass)) {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    draw(&mut enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("kept"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    }));
    gpu.queue.submit([enc.finish()]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::Sheet;

    #[test]
    fn only_its_part_and_through_it_what_is_below() {
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let (mut kept, size) = (Kept::new(&gpu, format), (8, 4));
        assert!(!kept.fits(size));
        let half = wgpu::Color { r: 0.0, g: 0.5, b: 0.0, a: 0.5 };
        pass(&gpu, &kept.begin(&gpu, size), wgpu::LoadOp::Clear(half), |_| {});
        assert!(kept.fits(size) && !kept.fits((4, 8)));
        let sheet = Sheet::new(&gpu, format, size);
        pass(&gpu, &sheet.view(), wgpu::LoadOp::Clear(wgpu::Color::RED), |_| {});
        // (one of them reaches out of the window)
        kept.lay(&gpu, &sheet.view(), &[[0, 0, 2, 1], [6, 2, 100, 100]]);
        let all = sheet.read(&gpu).unwrap();
        let at = |x: usize, y: usize| [all[(y * 8 + x) * 4], all[(y * 8 + x) * 4 + 1]].map(|v| (v as i32 + 1) / 32);
        assert_eq!([at(0, 0), at(1, 0), at(6, 2), at(7, 3)], [[4, 4]; 4]);
        assert_eq!([at(2, 0), at(0, 1), at(5, 3), at(7, 1)], [[8, 0]; 4]);
    }
}
