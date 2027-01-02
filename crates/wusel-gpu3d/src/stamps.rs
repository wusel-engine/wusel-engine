// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pictures of whole things, from all sides. What is far away is drawn as the one that shows
//! the side the viewer sees: two triangles instead of hundreds. They tell colours and directions,
//! so the light falls on them as on the thing itself.

use std::ops::Range;

use wusel_gpu::gpu::Gpu;
use wusel_model::Alpha;

use crate::Vec3;
use crate::draw::{ALONE, Count, DEPTH, FILTER, PICTURE, Renderer, STACK, UNIFORM, bind, buffers, depth, layout, uniform};
use crate::load::Loaded;

/// So many sides in a row and so many rows, as in `stamp.wgsl`.
const SIDES: u32 = 8;
/// They are painted so many times larger first, two to the power of this.
const LARGER: u32 = 2;
/// Sizes that are kept; the directions have one less and are half as large.
const SIZES: u32 = 5;
/// So many things share their textures, as in `stamp.wgsl`. They are made when there is something for them: a map has
/// few of all the things that there are.
const SHARED: usize = 16;
/// More things than this have no pictures.
const MOST: usize = 256;

const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const NORMAL: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Stamp {
    middle: Vec3,
    radius: f32,
}

/// What makes them.
pub(crate) struct Press {
    stamp: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    model_layout: wgpu::BindGroupLayout,
    halve_layout: wgpu::BindGroupLayout,
    pub(crate) layout: wgpu::BindGroupLayout,
}

/// The pictures of many things.
pub struct Stamps {
    /// How large they are, each way
    dots: u32,
    /// Of so many things
    count: usize,
    shared: Vec<Shared>,
}

/// Those of [`SHARED`] of them.
struct Shared {
    /// Colours and directions, a layer for each thing
    kept: [wgpu::Texture; 2],
    /// Their balls
    stamps: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// A mesh of a model, with the middle and the radius of a ball around it.
pub type Pressed<'a> = (&'a Loaded, usize, (Vec3, f32));

/// Where such pictures stand: number of the thing, and which of the world's places.
pub type Stood = (u32, Range<u32>);

impl Press {
    pub fn new(device: &wgpu::Device, material: &wgpu::BindGroupLayout, shader: &wgpu::ShaderModule) -> Press {
        let model_layout = layout(device, &[UNIFORM]);
        let halve_layout = layout(device, &[PICTURE, PICTURE, FILTER]);
        let make = |[vertex, fragment]: [&str; 2], layouts: &[Option<&wgpu::BindGroupLayout>], hides: bool| {
            let buffers = if hides { buffers(ALONE) } else { Vec::new() };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("3d stamps"),
                    bind_group_layouts: layouts,
                    immediate_size: 0,
                })),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOUR.into()), Some(NORMAL.into())],
                }),
                primitive: Default::default(),
                depth_stencil: hides.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Press {
            stamp: make(["vs_stamping", "fs_stamping"], &[Some(&model_layout), Some(material)], true),
            halve: make(["vs_halved", "fs_halved"], &[Some(&halve_layout)], false),
            layout: layout(device, &[UNIFORM, FILTER, STACK, STACK]),
            model_layout,
            halve_layout,
        }
    }
}

/// `usage` besides being looked at.
fn texture(device: &wgpu::Device, (size, sizes, layers): (u32, u32, u32), format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("3d stamps"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: sizes,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
    })
}

impl Renderer {
    /// Makes pictures of these, too, and tells the number of each one, as long as there is room for more.
    pub fn stamp(&self, gpu: &Gpu, stamps: &mut Stamps, of: &[Pressed]) -> Vec<Option<u32>> {
        let numbers = (0..of.len()).map(|i| Some(stamps.count + i).filter(|n| *n < MOST).map(|n| n as u32)).collect();
        let of = &of[..of.len().min(MOST - stamps.count)];
        if of.is_empty() {
            return numbers;
        }
        let (device, press) = (&gpu.device, &self.press);
        // A sheet for one thing after the other, with all its smaller sizes
        let side = SIDES * stamps.dots;
        let large = side << LARGER;
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let sheets = [COLOUR, NORMAL].map(|f| texture(device, (large, LARGER + SIZES, 1), f, drawn | wgpu::TextureUsages::COPY_SRC));
        let hidden = texture(device, (large, 1, 1), DEPTH, drawn).create_view(&Default::default());
        let sizes: Vec<[wgpu::TextureView; 2]> = (0..LARGER + SIZES)
            .map(|level| {
                sheets.each_ref().map(|sheet| {
                    sheet.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
            })
            .collect();
        let halves: Vec<_> = sizes
            .iter()
            .map(|[colour, normal]| {
                let view = wgpu::BindingResource::TextureView;
                bind(device, &press.halve_layout, vec![view(colour), view(normal), wgpu::BindingResource::Sampler(&self.stay)])
            })
            .collect();
        for (model, mesh, (middle, radius)) in of {
            let (number, layer) = (stamps.count / SHARED, stamps.count % SHARED);
            if number == stamps.shared.len() {
                stamps.shared.push(self.shared(gpu, side));
            }
            let Shared { kept, stamps: all, .. } = &stamps.shared[number];
            // (a little space around it, for the smaller sizes)
            let stamp = Stamp { middle: *middle, radius: radius * 1.05 };
            gpu.queue.write_buffer(all, (layer * size_of::<Stamp>()) as u64, bytemuck::bytes_of(&stamp));
            let buffer = uniform(device, size_of::<Stamp>());
            gpu.queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&stamp));
            let ball = bind(device, &press.model_layout, vec![buffer.as_entire_binding()]);
            let mut encoder = device.create_command_encoder(&Default::default());
            for (level, views) in sizes.iter().enumerate() {
                // (where nothing is there is no direction either)
                let empty = [wgpu::Color::TRANSPARENT, wgpu::Color { r: 0.5, g: 0.5, b: 0.5, a: 0.0 }];
                let targets = [0, 1].map(|i| {
                    Some(wgpu::RenderPassColorAttachment {
                        view: &views[i],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(empty[i]), store: wgpu::StoreOp::Store },
                    })
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("3d stamps"),
                    color_attachments: &targets,
                    depth_stencil_attachment: (level == 0).then(|| depth(&hidden, 0.0, wgpu::StoreOp::Discard)),
                    ..Default::default()
                });
                if level > 0 {
                    pass.set_pipeline(&press.halve);
                    pass.set_bind_group(0, &halves[level - 1], &[]);
                    pass.draw(0..3, 0..1);
                    continue;
                }
                pass.set_pipeline(&press.stamp);
                pass.set_bind_group(0, &ball, &[]);
                for thing in model.mesh(*mesh, 0..SIDES * SIDES, 0).filter(|t| t.material.alpha != Alpha::Blend) {
                    pass.set_bind_group(1, thing.material.bind(self.care.bumps), &[]);
                    pass.set_vertex_buffer(0, thing.mesh.vertices.slice(..));
                    pass.set_index_buffer(thing.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(thing.part, 0, thing.places);
                }
            }
            for ((sheet, kept), less) in sheets.iter().zip(kept).zip(0..) {
                for level in 0..SIZES - less {
                    let size = side >> (less + level);
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo { mip_level: LARGER + less + level, ..sheet.as_image_copy() },
                        wgpu::TexelCopyTextureInfo {
                            mip_level: level,
                            origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                            ..kept.as_image_copy()
                        },
                        wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                    );
                }
            }
            gpu.queue.submit([encoder.finish()]);
            stamps.count += 1;
        }
        numbers
    }

    /// Room for the next ones, `side` pixels each way.
    fn shared(&self, gpu: &Gpu, side: u32) -> Shared {
        let device = &gpu.device;
        let kept = [(COLOUR, 0), (NORMAL, 1)]
            .map(|(f, less)| texture(device, (side >> less, SIZES - less, SHARED as u32), f, wgpu::TextureUsages::COPY_DST));
        let stamps = uniform(device, SHARED * size_of::<Stamp>());
        let [colours, normals] = kept.each_ref().map(|t| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        });
        let resources = vec![
            stamps.as_entire_binding(),
            wgpu::BindingResource::Sampler(&self.stay),
            wgpu::BindingResource::TextureView(&colours),
            wgpu::BindingResource::TextureView(&normals),
        ];
        Shared { bind: bind(device, &self.press.layout, resources), kept, stamps }
    }
}

impl Stamps {
    /// None yet; all will be so large as `renderer` cares for.
    pub fn new(renderer: &Renderer) -> Stamps {
        Stamps { dots: renderer.care.stamps, count: 0, shared: Vec::new() }
    }

    /// Tells how much that is. (The places are bound already, as for everything that stands somewhere)
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, stood: &[Stood]) -> Count {
        let mut count = Count::default();
        let mut bound = None;
        for (number, places) in stood {
            let (shared, layer) = (*number as usize / SHARED, *number % SHARED as u32);
            if bound != Some(shared) {
                pass.set_bind_group(1, &self.shared[shared].bind, &[]);
                bound = Some(shared);
            }
            pass.draw(layer * 6..layer * 6 + 6, places.clone());
            count.one(6, places.len() as u32);
        }
        count
    }
}
