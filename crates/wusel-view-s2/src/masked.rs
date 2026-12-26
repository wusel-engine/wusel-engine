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
    /// Tiles, which tile, waves.
    pictures: [wgpu::TextureView; 3],
}

/// Every mask with every ground it can lie on, side by side in one picture, so that a pixel of
/// the land needs one look instead of two. Each has one more pixel on all sides.
struct Tiles {
    /// Of one tile, and tiles in a row.
    size: [usize; 2],
    columns: usize,
    rows: usize,
    pixels: Vec<u8>,
    /// Instead of [`Masked::choice`]; [`NO_TILE`] is none.
    choice: Vec<u16>,
    /// The first of two more: the masks of the level triangles, for the waves at a shore.
    level: usize,
}

const NO_TILE: u16 = u16::MAX;

impl Tiles {
    fn new(ground: &Masked, [mw, mh]: [usize; 2], widest: usize) -> Self {
        let [gw, gh] = ground.size.map(|n| n as usize);
        // Mask and ground of each tile; without a ground those for the waves.
        let mut all: Vec<(usize, Option<usize>)> = Vec::new();
        let mut known = std::collections::HashMap::new();
        let mut tile = |mask: usize, of: u8| {
            if of as usize >= ground.grounds.len() {
                return NO_TILE;
            }
            *known.entry((mask, of)).or_insert_with(|| {
                all.push((mask, Some(of as usize)));
                all.len() as u16 - 1
            })
        };
        let choice = ground.choice.iter().enumerate().map(|(i, &of)| tile(i % MASKS, of)).collect();
        let level = all.len();
        all.extend([(LEVEL, None), (81 + LEVEL, None)]);

        let size = [mw + 2, mh + 2];
        let columns = (widest / size[0]).clamp(1, all.len());
        let rows = all.len().div_ceil(columns);
        let across = columns * size[0];
        let mut pixels = vec![0; across * rows * size[1] * 4];
        for (i, &(mask, of)) in all.iter().enumerate() {
            let (left, top) = (i % columns * size[0], i / columns * size[1]);
            let mask = &ground.masks[mask];
            let inside = |x: usize, y: usize| {
                let (x, y) = (x.wrapping_sub(1), y.wrapping_sub(1));
                x < mask.width as usize && y < mask.height as usize && mask.pixels[y * mask.width as usize + x] != 0
            };
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let to = ((top + y) * across + left + x) * 4;
                    if let Some(of) = of {
                        // (the ground goes on beneath higher masks, and all around)
                        let from = ((y + gh - 1) % gh * gw + (x + gw - 1) % gw) * 4;
                        pixels[to..to + 3].copy_from_slice(&ground.grounds[of][from..from + 3]);
                    }
                    pixels[to + 3] = inside(x, y) as u8 * 255;
                }
            }
        }
        Self { size, columns, rows, pixels, choice, level }
    }
}

/// The mask of level land, of both triangles.
const LEVEL: usize = 40;

/// A triangle around all pixels of a mask, as small as one with sides along the edges of its
/// hull can be, in pixels from the mask's top left corner.
fn triangle_around(mask: &crate::look::Mask) -> [[f32; 2]; 3] {
    let (w, h) = (mask.width as usize, mask.height as usize);
    // The corners of the first and the last pixel in each row are all that can lie on the hull.
    let mut points: Vec<[i64; 2]> = Vec::new();
    for (y, row) in mask.pixels.chunks(w.max(1)).take(h).enumerate() {
        let Some(first) = row.iter().position(|&p| p != 0) else { continue };
        let last = row.iter().rposition(|&p| p != 0).unwrap_or(first) + 1;
        points.extend([[first, y], [first, y + 1], [last, y], [last, y + 1]].map(|p| p.map(|n| n as i64)));
    }
    if points.is_empty() {
        return [[0.0; 2]; 3];
    }
    points.sort();
    points.dedup();
    let cross = |a: [i64; 2], b: [i64; 2]| a[0] * b[1] - a[1] * b[0];
    let way = |a: [i64; 2], b: [i64; 2]| [b[0] - a[0], b[1] - a[1]];
    let half = |points: &mut dyn Iterator<Item = [i64; 2]>| {
        let mut hull: Vec<[i64; 2]> = Vec::new();
        for p in points {
            while let [.., a, b] = hull[..] && cross(way(a, b), way(b, p)) <= 0 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
        hull
    };
    let mut hull = half(&mut points.iter().copied());
    hull.extend(half(&mut points.iter().rev().copied()));
    let sides: Vec<_> = (0..hull.len()).map(|i| (hull[i], way(hull[i], hull[(i + 1) % hull.len()]))).collect();
    // Where two sides meet that are made longer.
    let meet = |(a, u): ([i64; 2], [i64; 2]), (b, v): ([i64; 2], [i64; 2])| {
        let t = cross(way(a, b), v) as f64 / cross(u, v) as f64;
        [a[0] as f64 + u[0] as f64 * t, a[1] as f64 + u[1] as f64 * t]
    };
    // (whatever happens, the rectangle is within this one)
    let (right, bottom) = (w as f64 * 2.0, h as f64 * 2.0);
    let mut best = (right * bottom, [[0.0, 0.0], [right, 0.0], [0.0, bottom]]);
    for (i, &a) in sides.iter().enumerate() {
        for (j, &b) in sides.iter().enumerate().skip(i + 1).filter(|(_, b)| cross(a.1, b.1) > 0) {
            for &c in sides[j + 1..].iter().filter(|c| cross(b.1, c.1) > 0 && cross(c.1, a.1) > 0) {
                let t = [meet(a, b), meet(b, c), meet(c, a)];
                let twice = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
                if twice.abs() < best.0 {
                    best = (twice.abs(), t);
                }
            }
        }
    }
    best.1.map(|p| p.map(|n| n as f32))
}

/// Masks of the two triangles and of roads in three directions, by their slopes.
pub const MASKS: usize = 81 * 2 + 27;
/// Kinds of ground.
pub const KINDS: usize = 16;
/// The kinds up to this one are water.
pub const LAST_WATER: u8 = 3;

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
        let color = wgpu::TextureFormat::Rgba8Unorm;
        let [gw, gh] = ground.size;
        anyhow::ensure!(
            !ground.grounds.is_empty()
                && ground.grounds.iter().all(|g| g.len() == (gw * gh * 4) as usize),
            "ground pictures of wrong size"
        );
        let wave = &ground.waves[0];
        let same = |m: &crate::look::Mask| (m.width, m.height) == (wave.width, wave.height);
        anyhow::ensure!(ground.waves.iter().all(same), "waves of different sizes");
        let widest = device.limits().max_texture_dimension_2d;
        let tiles = Tiles::new(ground, [mw as usize, mh as usize], widest.min(2048) as usize);
        let (across, down) = (tiles.columns * tiles.size[0], tiles.rows * tiles.size[1]);
        anyhow::ensure!(down <= widest as usize, "too many pictures of the ground");
        let pictures = [
            texture("tiles", (across as u32, down as u32, 1), color, &tiles.pixels, false),
            texture("choice", (MASKS as u32, KINDS as u32, 1), wgpu::TextureFormat::R16Uint, bytemuck::cast_slice(&tiles.choice), false),
            texture(
                "waves",
                (wave.width, wave.height, 16),
                color,
                &layers(&ground.waves, wave.width, wave.height, 4),
                true,
            ),
        ];
        let mut table: Vec<[i32; 4]> = ground
            .masks
            .iter()
            .chain([wave])
            .map(|m| [m.at[0], m.at[1], m.width as i32, m.height as i32])
            .collect();
        table.push([tiles.size[0], tiles.size[1], tiles.columns, tiles.level].map(|n| n as i32));
        for mask in &ground.masks[..81 * 2] {
            let [[ax, ay], [bx, by], [cx, cy]] = triangle_around(mask);
            table.extend([[ax, ay, bx, by], [cx, cy, 0.0, 0.0]].map(|v| v.map(|n: f32| n.to_bits() as i32)));
        }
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
                entry(3, picture(colors, flat)),
                entry(4, picture(numbers, flat)),
                entry(5, picture(colors, array)),
            ],
        });
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("masked ground"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let part = [Some(wgpu::VertexBufferLayout {
            array_stride: 4,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Uint32],
        })];
        let pipeline = |vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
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
            land: pipeline("land", "paint", &[]),
            road: pipeline("road", "paint", &part),
            wave: pipeline("wave", "paint_wave", &part),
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

    /// The land, and then for the lists of what lies on it: the waves, the roads. With its bind
    /// group set.
    pub fn pipelines(&self) -> (&wgpu::RenderPipeline, [&wgpu::RenderPipeline; 2]) {
        (&self.land, [&self.wave, &self.road])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Mask;

    fn mask(rows: &[&str]) -> Mask {
        let pixels = rows.iter().flat_map(|r| r.bytes().map(|b| (b == b'#') as u8)).collect();
        Mask { width: rows[0].len() as u32, height: rows.len() as u32, at: [0; 2], pixels }
    }

    #[test]
    fn a_triangle_holds_all_of_its_mask() {
        let ragged = ["...##...", "..####..", ".#####..", "..######", "########"];
        let steep = ["#.......", "##......", ".##.....", "..###...", "...####."];
        let whole = ["####"; 3];
        for (rows, most) in [(&ragged[..], 60.0), (&steep[..], 30.0), (&whole[..], 24.1), (&["....", "...."][..], 0.0)] {
            let m = mask(rows);
            let [a, b, c] = triangle_around(&m);
            let cross = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let area = cross(a, b, c) / 2.0;
            assert!(area.abs() <= most, "{rows:?}: {area}");
            for i in (0..m.pixels.len()).filter(|&i| m.pixels[i] != 0) {
                let (x, y) = ((i % m.width as usize) as f32, (i / m.width as usize) as f32);
                for p in [[x, y], [x + 1.0, y], [x, y + 1.0], [x + 1.0, y + 1.0]] {
                    for (a, b) in [(a, b), (b, c), (c, a)] {
                        assert!(cross(a, b, p) * area.signum() >= -1e-3, "{rows:?}: {p:?} is outside");
                    }
                }
            }
        }
    }

    #[test]
    fn a_tile_is_a_mask_on_its_ground() {
        let flat = mask(&["#.", "##"]);
        let mut choice = vec![255; MASKS * KINDS];
        choice[LEVEL] = 1;
        choice[MASKS + LEVEL] = 1;
        choice[MASKS * 2 + 3] = 0;
        let one = |n: u8| (0..6).flat_map(|i| [n, i, 0, 255]).collect::<Vec<u8>>();
        let ground = Masked {
            masks: vec![flat; MASKS],
            grounds: vec![one(10), one(20)],
            size: [3, 2],
            choice,
            waves: Vec::new(),
            small: Vec::new(),
        };
        let tiles = Tiles::new(&ground, [2, 2], 9);
        // Two of the land, and two only with the mask of level land.
        assert_eq!((tiles.size, tiles.columns, tiles.rows, tiles.level), ([4, 4], 2, 2, 2));
        assert_eq!([LEVEL, MASKS + LEVEL, MASKS * 2 + 3, 0].map(|i| tiles.choice[i]), [0, 0, 1, NO_TILE]);
        let pixel = |tile: usize, x: usize, y: usize| {
            let at = ((tile / 2 * 4 + y + 1) * 8 + tile % 2 * 4 + x + 1) * 4;
            [tiles.pixels[at], tiles.pixels[at + 1], tiles.pixels[at + 3]]
        };
        assert_eq!([pixel(0, 0, 0), pixel(0, 1, 0), pixel(0, 1, 1), pixel(0, 2, 1)], [[20, 0, 255], [20, 1, 0], [20, 4, 255], [20, 5, 0]]);
        // The ground goes on beyond its own size, here in the border below.
        assert_eq!([pixel(1, 0, 2), pixel(1, 1, 2)], [[10, 0, 0], [10, 1, 0]]);
        assert_eq!([pixel(2, 0, 1), pixel(3, 1, 0)], [[0, 0, 255], [0, 0, 0]]);
    }
}
