// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws the land of Settlers I: triangles with ragged edges, made of a mask and a shade of
//! their ground ([`crate::look::Masked`]). It works on the same small texture of nodes as
//! [`crate::ground`].

use crate::look::Masked;
use wgpu::util::DeviceExt;

pub(crate) struct MaskedGround {
    land: wgpu::RenderPipeline,
    road: wgpu::RenderPipeline,
    wave: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    tables: wgpu::Buffer,
    /// Masks, grounds, which ground, waves.
    pictures: [wgpu::TextureView; 4],
}

/// Masks of the two triangles and of roads in three directions, by their slopes.
pub const MASKS: usize = 81 * 2 + 27;
/// Kinds of ground.
pub const KINDS: usize = 16;

impl MaskedGround {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        ground: &Masked,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(ground.masks.len() == MASKS, "{} masks", ground.masks.len());
        anyhow::ensure!(ground.choice.len() == MASKS * KINDS, "masks without ground");
        anyhow::ensure!(ground.waves.len() == 16, "{} waves", ground.waves.len());
        // All masks and all waves in layers of the same size.
        let most = |f: fn(&crate::look::Mask) -> u32, list: &[crate::look::Mask]| {
            list.iter().map(f).max().unwrap_or(1).max(1)
        };
        let (mw, mh) = (most(|m| m.width, &ground.masks), most(|m| m.height, &ground.masks));
        let layers = |list: &[crate::look::Mask], w: u32, h: u32, bytes: usize| {
            let mut out = vec![0; list.len() * (w * h) as usize * bytes];
            for (m, layer) in list.iter().zip(out.chunks_mut((w * h) as usize * bytes)) {
                let row = m.width as usize * bytes;
                for (from, to) in m.pixels.chunks(row.max(1)).zip(layer.chunks_mut(w as usize * bytes)) {
                    to[..row].copy_from_slice(from);
                }
            }
            out
        };
        let texture = |label, (w, h, layers): (u32, u32, u32), format, data: &[u8], array: bool| {
            device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(match array {
                        true => wgpu::TextureViewDimension::D2Array,
                        false => wgpu::TextureViewDimension::D2,
                    }),
                    ..Default::default()
                })
        };
        let (index, color) = (wgpu::TextureFormat::R8Uint, wgpu::TextureFormat::Rgba8Unorm);
        let [gw, gh] = ground.size;
        anyhow::ensure!(
            !ground.grounds.is_empty()
                && ground.grounds.iter().all(|g| g.len() == (gw * gh * 4) as usize),
            "ground pictures of wrong size"
        );
        let wave = &ground.waves[0];
        let same = |m: &crate::look::Mask| (m.width, m.height) == (wave.width, wave.height);
        anyhow::ensure!(ground.waves.iter().all(same), "waves of different sizes");
        let pictures = [
            texture("masks", (mw, mh, MASKS as u32), index, &layers(&ground.masks, mw, mh, 1), true),
            texture("grounds", (gw, gh, ground.grounds.len() as u32), color, &ground.grounds.concat(), true),
            texture("choice", (MASKS as u32, KINDS as u32, 1), index, &ground.choice, false),
            texture(
                "waves",
                (wave.width, wave.height, 16),
                color,
                &layers(&ground.waves, wave.width, wave.height, 4),
                true,
            ),
        ];
        let table: Vec<[i32; 4]> = ground
            .masks
            .iter()
            .chain([wave])
            .map(|m| [m.at[0], m.at[1], m.width as i32, m.height as i32])
            .collect();
        let tables = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ground masks"),
            contents: bytemuck::cast_slice(&table),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("masked.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let numbers = wgpu::TextureSampleType::Uint;
        let colors = wgpu::TextureSampleType::Float { filterable: false };
        let (flat, array) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("masked ground"),
            entries: &[
                entry(0, uniform),
                entry(1, uniform),
                entry(2, picture(numbers, flat)),
                entry(3, picture(numbers, array)),
                entry(4, picture(colors, array)),
                entry(5, picture(numbers, flat)),
                entry(6, picture(colors, array)),
            ],
        });
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("masked ground"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |vertex, fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Ok(Self {
            land: pipeline("land", "paint"),
            road: pipeline("road", "paint"),
            wave: pipeline("wave", "paint_wave"),
            layout,
            tables,
            pictures,
        })
    }

    pub fn bind(
        &self,
        device: &wgpu::Device,
        frame: &wgpu::Buffer,
        nodes: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.tables.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(nodes) },
        ];
        entries.extend(self.pictures.iter().enumerate().map(|(i, view)| wgpu::BindGroupEntry {
            binding: i as u32 + 3,
            resource: wgpu::BindingResource::TextureView(view),
        }));
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("masked ground"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// With its bind group set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, instances: u32) {
        for (pipeline, vertices) in [(&self.land, 12), (&self.wave, 6), (&self.road, 18)] {
            pass.set_pipeline(pipeline);
            pass.draw(0..vertices, 0..instances);
        }
    }
}
