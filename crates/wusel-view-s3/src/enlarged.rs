// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground drawn at its own size, one pixel for one of the land, and that picture enlarged
//! smoothly. Smoothing the textures themselves would show thin lines at the edges of the
//! triangles: beside the part that lies on one of them a texture shows something else.

const SHADER: &str = r#"
// where the view begins in the picture, and how much of it it shows
@group(0) @binding(0) var<uniform> part: vec4<f32>;
@group(0) @binding(1) var ground: texture_2d<f32>;
@group(0) @binding(2) var between: sampler;

struct Out { @builtin(position) pos: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    // one triangle covering the view
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), part.xy + uv * part.zw);
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return textureSampleLevel(ground, between, i.at, 0.0);
}
"#;

/// Which pixels of the land a picture shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    /// The first one, left and top.
    pub from: [i32; 2],
    pub size: (u32, u32),
}

impl Place {
    /// For a view of `area` (left, top, right, bottom in land pixels), with one more on each side.
    /// The size does not depend on where the view is.
    pub fn around(area: [f32; 4], zoom: f32) -> Self {
        let size = [0, 1].map(|i| (shown(area, zoom, i).ceil() as u32).saturating_add(3));
        Self { from: [0, 1].map(|i| area[i].floor() as i32 - 1), size: size.into() }
    }

    /// Left, top, right, bottom in land pixels.
    pub fn area(&self) -> [f32; 4] {
        let [x, y] = self.from.map(|v| v as f32);
        [x, y, x + self.size.0 as f32, y + self.size.1 as f32]
    }

    /// Where a view of `area` begins in the picture and how much of it it shows; 1 is all of it.
    fn part(&self, area: [f32; 4], zoom: f32) -> [f32; 4] {
        let size = [self.size.0 as f32, self.size.1 as f32];
        let begin = [0, 1].map(|i| (area[i] - self.from[i] as f32) / size[i]);
        let share = [0, 1].map(|i| shown(area, zoom, i) / size[i]);
        [begin[0], begin[1], share[0], share[1]]
    }
}

/// Land pixels from one side of the view to the other (which has whole pixels: far from the
/// origin the corners are not exact enough).
fn shown(area: [f32; 4], zoom: f32, axis: usize) -> f32 {
    ((area[axis + 2] - area[axis]) * zoom).round().max(1.0) / zoom
}

struct Picture {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    place: Place,
    /// Shows the land as it is.
    good: bool,
}

pub struct Enlarged {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    part: wgpu::Buffer,
    format: wgpu::TextureFormat,
    picture: Option<Picture>,
}

impl Enlarged {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground enlarged"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground enlarged"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground enlarged"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground enlarged"),
            layout: Some(&all),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground enlarged"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let part = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground enlarged"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, layout, sampler, part, format, picture: None }
    }

    /// The land has changed.
    pub fn forget(&mut self) {
        if let Some(picture) = &mut self.picture {
            picture.good = false;
        }
    }

    /// The view shows `area` now. Returns where to draw the ground at its own size, unless the
    /// picture there is shows it already.
    pub fn show(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, place: Place, area: [f32; 4], zoom: f32) -> Option<wgpu::TextureView> {
        queue.write_buffer(&self.part, 0, bytemuck::cast_slice(&place.part(area, zoom)));
        if self.picture.as_ref().is_none_or(|p| p.place.size != place.size) {
            self.picture = Some(self.picture(device, place));
        }
        let picture = self.picture.as_mut()?;
        let good = picture.good && picture.place == place;
        (picture.place, picture.good) = (place, true);
        (!good).then(|| picture.view.clone())
    }

    fn picture(&self, device: &wgpu::Device, place: Place) -> Picture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground at its own size"),
            size: wgpu::Extent3d { width: place.size.0, height: place.size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground enlarged"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.part.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        Picture { view, bind, place, good: false }
    }

    /// The enlarged picture into the viewport of a pass.
    pub fn put(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(picture) = &self.picture {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &picture.bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wherever the view is, the picture has the same size, reaches beyond it on each side, and a
    /// pixel of the land appears where it is.
    #[test]
    fn the_picture_is_around_the_view() {
        for (width, height, zoom) in [(1280.0, 720.0, 1.25), (801.0, 601.0, 2.0), (2560.0, 1600.0, 3.7)] {
            let half = [width / 2.0 / zoom, height / 2.0 / zoom];
            let mut sizes = Vec::new();
            for i in 0..200 {
                let middle = [-300.0 + i as f32 * 61.3, 200.0 + i as f32 * 33.7];
                let area = [middle[0] - half[0], middle[1] - half[1], middle[0] + half[0], middle[1] + half[1]];
                let place = Place::around(area, zoom);
                sizes.push(place.size);
                let all = place.area();
                assert!(all[0] <= area[0] - 1.0 && all[1] <= area[1] - 1.0, "{area:?} {all:?}");
                assert!(all[2] >= area[2] + 0.9 && all[3] >= area[3] + 0.9, "{area:?} {all:?}");
                let part = place.part(area, zoom);
                let at = (part[0] + part[2] / 2.0) * place.size.0 as f32 + place.from[0] as f32;
                assert!((at - middle[0]).abs() < 0.01, "{at} {middle:?}");
            }
            sizes.dedup();
            assert_eq!(sizes.len(), 1, "{sizes:?}");
        }
    }
}
