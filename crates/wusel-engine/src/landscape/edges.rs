//! Ragged edges between two grounds. The game's pictures for a triangle where grounds meet are cut off at its
//! sides, and next to each other they rarely fit: seen from near there are straight cuts everywhere. So these
//! triangles are drawn a second time over the land: along a cut the picture goes over into the one beside it in an
//! uneven line, and around a point where several are cut there is the point's own ground. Everywhere else the land
//! is as it was, and costs nothing more.

use super::*;

/// A corner of such a triangle. Places on a page are in sixteenths of it (see [`sixteenths`]); those of a ground
/// that covers a whole page follow from the point of the map.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Edge {
    pos: [f32; 2],
    uv: [f32; 2],
    page: u32,
    diffuse: [f32; 3],
    spec: [f32; 3],
    /// The point of the map.
    at: [u16; 2],
    /// Where the pictures of the three triangles beside this one are read (beside the edge opposite of each corner),
    /// then where each corner's own ground is.
    places: [[u8; 2]; 6],
    /// Their pages, as [`Vertex::page`]. [`CUT`] more: the picture does not go on in this triangle.
    pages: [u16; 6],
    /// Which corner it is, and which of a quad's two triangles; the rest is free.
    marks: [u8; 4],
}

const CUT: u16 = 1 << 15;

/// How much there is to see of the edges: from far away a triangle is a few pixels, and they only cost time there.
pub(super) fn seen(zoom: f32) -> f32 {
    ((zoom - 0.25) / 0.15).clamp(0.0, 1.0)
}

pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 13] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Float32x3,
    4 => Float32x3, 5 => Uint16x2, 6 => Uint8x4, 7 => Uint8x4, 8 => Uint8x4, 9 => Uint16x2, 10 => Uint16x2, 11 => Uint16x2, 12 => Uint8x4];

/// The noise is a picture of this many dots, over eight points of the map; then it begins anew.
const NOISE: u32 = 512;
/// It is there in so many sizes, each half as large as the one before, for the waves from farther away.
const SIZES: u32 = 7;

/// Uneven from 0 to 1, in three sizes one over the other, and that twice: one in red, one in green. Made once,
/// as the card would need long for it at each dot of the screen.
fn noise_dots() -> Vec<u8> {
    let chance = |x: u32, y: u32, seed: u32| {
        let h = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263)).wrapping_add(seed.wrapping_mul(0x7fff_ffff));
        let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    // (`many`: waves over the whole picture, the last one goes over into the first)
    let waves = |x: u32, y: u32, many: u32, seed: u32| {
        let [(x, fx), (y, fy)] = [x, y].map(|c| {
            let at = (c as f32 + 0.5) * many as f32 / NOISE as f32;
            let f = at.fract();
            (at as u32, f * f * (3.0 - 2.0 * f))
        });
        let row = |y: u32| chance(x, y % many, seed) * (1.0 - fx) + chance((x + 1) % many, y % many, seed) * fx;
        row(y) * (1.0 - fy) + row(y + 1) * fy
    };
    let dot = |x, y, seed| waves(x, y, 34, seed) * 0.55 + waves(x, y, 78, seed + 7) * 0.3 + waves(x, y, 168, seed + 13) * 0.15;
    let mut all: Vec<u8> = (0..NOISE * NOISE).flat_map(|n| [1, 3].map(|seed| (dot(n % NOISE, n / NOISE, seed) * 255.0).round() as u8)).collect();
    let mut last = 0;
    for wide in (1..SIZES).map(|n| (NOISE >> n) as usize) {
        let from = all.len();
        for i in 0..wide * wide * 2 {
            let at = last + (i / 2 / wide * wide * 2 + i / 2 % wide) * 4 + i % 2;
            let four = [0, 2, wide * 4, wide * 4 + 2].map(|n| u32::from(all[at + n]));
            all.push((four.iter().sum::<u32>() / 4) as u8);
        }
        last = from;
    }
    all
}

pub(super) fn noise(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    static DOTS: OnceLock<Vec<u8>> = OnceLock::new();
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("noise of the edges"),
            size: wgpu::Extent3d { width: NOISE, height: NOISE, depth_or_array_layers: 1 },
            mip_level_count: SIZES,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        DOTS.get_or_init(noise_dots),
    );
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
    let picture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[entry(0, picture), entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    });
    (layout, group)
}

/// A place on a page as it is kept: from half a page before it to more than one behind it.
fn sixteenths(uv: [f32; 2]) -> [u8; 2] {
    uv.map(|c| (c * 16.0 + 8.0) as u8)
}

/// A triangle of the map with its picture.
#[derive(Clone, Copy)]
struct Piece {
    pts: [(u32, u32); 3],
    page: u8,
    uvs: [[f32; 2]; 3],
    cell: u8,
}

impl Piece {
    fn new(land: &Landscape, x: i32, y: i32, which: usize) -> Option<Self> {
        if x < 0 || y < 0 || x >= land.w as i32 - 1 || y >= land.h as i32 - 1 {
            return None;
        }
        let (pts, odd) = triangles(x as u32, y as u32)[which];
        let (page, uvs, cell) = look(land, x as u32, pts, odd);
        Some(Self { pts, page, uvs, cell })
    }

    fn name(&self) -> u16 {
        u16::from(self.page) | u16::from(self.cell) << 8
    }

    /// Where this picture is read at the corners of a triangle beside it, and at the edge opposite of its
    /// corner `third` whether it is the same one going on.
    fn seen_from(&self, other: &Self, third: usize) -> ([[f32; 2]; 3], bool) {
        let far = (0..3).find(|&n| !other.pts.contains(&self.pts[n])).unwrap_or(0);
        let mut uvs = [[0.0; 2]; 3];
        for n in (0..3).filter(|&n| n != third) {
            uvs[n] = self.pts.iter().position(|p| *p == other.pts[n]).map_or([0.0; 2], |i| self.uvs[i]);
        }
        uvs[third] = if self.cell == 0 {
            planar_uv(other.pts[third].0, other.pts[third].1)
        } else {
            let c = [f32::from((self.cell - 1) % 4) / 4.0 + 0.125, f32::from((self.cell - 1) / 4) / 4.0 + 0.125];
            let (a, b) = (uvs[(third + 1) % 3], uvs[(third + 2) % 3]);
            // (beyond its rim there is nothing: there it is a mirror of itself)
            if self.uvs[far] == c { c } else { [a[0] + b[0] - self.uvs[far][0], a[1] + b[1] - self.uvs[far][1]] }
        };
        (uvs, self.name() == other.name() && uvs == other.uvs)
    }
}

/// The triangle beside one of a quad, at the edge opposite of its corner `third`.
fn beside(x: i32, y: i32, which: usize, third: usize) -> (i32, i32, usize) {
    let (dx, dy) = [[(-1, 0), (0, 0), (0, 1)], [(0, 0), (0, -1), (1, 0)]][which][third];
    (x + dx, y + dy, 1 - which)
}

/// The triangles of some quads, and at which of their edges the picture is cut off.
struct Pieces {
    /// The first quad, and how many there are in a row.
    from: [i32; 2],
    wide: i32,
    all: Vec<Option<Piece>>,
    cut: Vec<[bool; 3]>,
}

impl Pieces {
    /// Those of the quads from `from` on up to before `to`, and two more around them.
    fn new(land: &Landscape, from: [u32; 2], to: [u32; 2]) -> Self {
        let (from, to) = (from.map(|c| c as i32 - 2), to.map(|c| c as i32 + 2));
        let quads = (from[1]..to[1]).flat_map(|y| (from[0]..to[0]).map(move |x| (x, y)));
        let triangles = || quads.clone().flat_map(|(x, y)| [(x, y, 0), (x, y, 1)]);
        let all = triangles().map(|(x, y, which)| Piece::new(land, x, y, which)).collect();
        let mut here = Self { from, wide: to[0] - from[0], all, cut: Vec::new() };
        let cut = |(x, y, which)| {
            let Some(p) = here.at((x, y, which)) else { return [false; 3] };
            std::array::from_fn(|n| here.at(beside(x, y, which, n)).is_some_and(|b| {
                // (whole pages lie over the map: the same one always goes on)
                if b.cell == 0 && p.cell == 0 { b.page != p.page } else { !b.seen_from(p, n).1 }
            }))
        };
        here.cut = triangles().map(cut).collect();
        here
    }

    fn number(&self, (x, y, which): (i32, i32, usize)) -> Option<usize> {
        let (x, y) = (x - self.from[0], y - self.from[1]);
        (x >= 0 && x < self.wide && y >= 0).then(|| (y * self.wide + x) as usize * 2 + which)
    }

    fn at(&self, which: (i32, i32, usize)) -> Option<&Piece> {
        self.all.get(self.number(which)?)?.as_ref()
    }

    /// Pictures that do not fit meet at this point.
    fn is_rough(&self, at: (u32, u32)) -> bool {
        // (the triangles around it, one after the other)
        [(0, 0, 0), (0, 0, 1), (0, -1, 0), (-1, -1, 1), (-1, -1, 0), (-1, 0, 1)].iter().any(|&(dx, dy, which)| {
            let here = (at.0 as i32 + dx, at.1 as i32 + dy, which);
            let (Some(p), Some(n)) = (self.at(here), self.number(here)) else { return false };
            (0..3).any(|third| p.pts[third] != at && self.cut[n][third])
        })
    }
}

/// The picture of a ground of its own: seamless, or a hexagon around the point.
fn own_ground(t: u8, dark: bool, pts: [(u32, u32); 3], wedge: usize) -> (u16, [[f32; 2]; 3]) {
    let more = |page: u8| u16::from(if dark && page < 22 { page + 22 } else { page });
    match (landtex::big_tile_page(t), landtex::transition(t, t)) {
        (None, Some(tr)) => (more(tr.page) | u16::from(1 + tr.cell_y * 4 + tr.cell_x) << 8, wedge_uvs(tr.cell_x, tr.cell_y, wedge)),
        (page, _) => (more(page.unwrap_or(0)), pts.map(|(x, y)| planar_uv(x, y))),
    }
}

/// One map triangle, see [`triangles`]: nothing if it looks the same without. `soft`: the ground is, see [`soft::rows`].
fn triangle(land: &Landscape, near: &Pieces, (x, y): (u32, u32), which: usize, soft: bool, out: &mut Vec<Edge>) {
    let here = (x as i32, y as i32, which);
    let (Some(me), Some(number)) = (near.at(here), near.number(here)) else { return };
    let (pts, uvs, wedge) = (me.pts, me.uvs, triangles(x, y)[which].1);
    if !pts.iter().any(|&p| near.is_rough(p)) || soft && !pts.iter().any(|&p| soft::has_pictures(land, p)) {
        return;
    }
    let types = paths(pts.map(|(x, y)| ground_shown(land.tile(x, y))));
    let own: [_; 3] = std::array::from_fn(|n| own_ground(types[n], land.tile(pts[n].0, pts[n].1).dark_land(), pts, wedge[n]));
    let next: [_; 3] = std::array::from_fn(|n| match near.at(beside(here.0, here.1, which, n)) {
        Some(b) => (b.name() | if near.cut[number][n] { CUT } else { 0 }, b.seen_from(me, n).0),
        None => (me.name(), uvs),
    });
    let [a, b, c] = next;
    let [d, e, f] = own;
    let all = [a, b, c, d, e, f];
    for (n, &(px, py)) in pts.iter().enumerate() {
        let (diffuse, spec) = vertex_colours(land, px, py);
        out.push(Edge {
            pos: point_pos(px, py, land.tile(px, py).height),
            uv: uvs[n],
            page: u32::from(me.name()),
            diffuse,
            spec,
            at: [px as u16, py as u16],
            places: all.map(|(page, uvs)| if page >> 8 & 127 == 0 { [0; 2] } else { sixteenths(uvs[n]) }),
            pages: all.map(|a| a.0),
            marks: [n as u8, which as u8, 0, 0],
        });
    }
}

/// Those of some rows of a chunk, and behind which of them each row ends. `soft`: below [`soft::rows`], only where the
/// game's pictures are seen.
pub(super) fn rows(land: &Landscape, cx: u32, cy: u32, (first, end): (u32, u32), soft: bool) -> (Vec<Edge>, Vec<u32>) {
    let (mut all, mut ends) = (Vec::new(), Vec::new());
    let near = Pieces::new(land, [cx * CHUNK, cy * CHUNK + first], [(cx + 1) * CHUNK, cy * CHUNK + end]);
    for y in cy * CHUNK + first..cy * CHUNK + end {
        if y + 1 < land.h {
            for x in cx * CHUNK..((cx + 1) * CHUNK).min(land.w - 1) {
                (0..2).for_each(|which| triangle(land, &near, (x, y), which, soft, &mut all));
            }
        }
        ends.push(all.len() as u32);
    }
    (all, ends)
}

/// Triangles over those of a chunk, on the card.
pub(super) struct Edges {
    buffer: Option<wgpu::Buffer>,
    ends: Vec<u32>,
}

impl Edges {
    /// The corners of all of them, and behind which of these each row ends.
    pub(super) fn new<V: Pod>(device: &wgpu::Device, (all, ends): (Vec<V>, Vec<u32>)) -> Self {
        let buffer = (!all.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("landscape edges"),
                contents: bytemuck::cast_slice(&all),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            })
        });
        Self { buffer, ends }
    }

    /// Takes over new rows if they have as many triangles as before: mostly only the light has changed.
    pub(super) fn take<V: Pod>(&self, queue: &wgpu::Queue, runs: &[Run<V>]) -> bool {
        let end = |n: u32| if n == 0 { 0 } else { self.ends[n as usize - 1] };
        let fits = runs.iter().all(|(first, _, ends)| ends.iter().zip(*first..).all(|(e, n)| e + end(*first) == end(n + 1)));
        if let Some(buffer) = self.buffer.as_ref().filter(|_| fits) {
            for (first, verts, _) in runs.iter().filter(|r| !r.1.is_empty()) {
                queue.write_buffer(buffer, u64::from(end(*first)) * size_of::<V>() as u64, bytemuck::cast_slice(verts));
            }
        }
        fits
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(buffer) = &self.buffer {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.ends.last().copied().unwrap_or(0), 0..1);
        }
    }
}

/// The first of some rows, their corners, and behind which of these each row ends.
pub(super) type Run<V> = (u32, Vec<V>, Vec<u32>);

#[cfg(test)]
mod tests {
    use super::*;

    fn land(w: u32, h: u32, ground: impl Fn(u32, u32) -> u8) -> Landscape {
        let tile = |i: u32| Tile { terrain: ground(i % w, i / w), sub: 8, ..Tile::default() };
        Landscape { w, h, tiles: (0..w * h).map(tile).collect() }
    }

    #[test]
    fn only_where_grounds_meet() {
        for one in [GRASS, 48, 7, 32] {
            assert!(rows(&land(12, 12, |_, _| one), 0, 0, (0, CHUNK), false).0.is_empty(), "{one}");
        }
        // a beach in the grass: the quads with both, and those beside them at whose corners there is a cut
        let (all, ends) = rows(&land(12, 12, |x, _| if x < 6 { GRASS } else { 48 }), 0, 0, (0, CHUNK), false);
        assert_eq!(ends.len(), CHUNK as usize);
        assert!(!all.is_empty() && all.iter().all(|e| (4..=7).contains(&e.at[0])));
        assert!(all.iter().any(|e| e.pages[..3].iter().any(|p| p & CUT != 0)));
        // (the same rows alone are the same)
        let some = |run| bytemuck::cast_slice::<_, u8>(&rows(&land(12, 12, |x, _| if x < 6 { GRASS } else { 48 }), 0, 0, run, false).0).to_vec();
        assert_eq!([some((0, 4)), some((4, 64))].concat(), some((0, 64)));
    }

    /// What is told of a place is exactly where it was.
    #[test]
    fn places_are_kept() {
        for (x, y) in [(0, 0), (3, 1), (2, 3)] {
            for uv in (0..6).flat_map(|k| wedge_uvs(x, y, k)) {
                assert_eq!(sixteenths(uv).map(|c| (f32::from(c) - 8.0) / 16.0), uv);
            }
        }
        assert_eq!(size_of::<Edge>(), 76);
        let layout = ATTRIBUTES.iter().map(|a| a.format.size()).sum::<u64>();
        assert_eq!(layout, 76);
    }

    /// Two triangles with an edge in common: there they have the same place and light, and where the picture goes on,
    /// it is read at the same places from both sides. Everything else is a cut, and drawn over.
    #[test]
    fn neighbours_agree_at_their_edge() {
        let grounds = [GRASS, 17, 33, 32, 35, 48, 0, 1, 7, 96, DUSTY, PAVED, 20, 64];
        let (w, h) = (40, 40);
        let mut l = land(w, h, |x, y| grounds[((x / 3 + y / 2 * 5) % 14) as usize]);
        for (i, t) in l.tiles.iter_mut().enumerate() {
            (t.height, t.sub) = ((i * 7 % 31) as u8, (i * 5 % 16) as u8 | if i % 11 == 0 { 0x40 } else { 0 });
        }
        let corners = |x: i32, y: i32, which: usize| {
            let (pts, odd) = triangles(x as u32, y as u32)[which];
            let mut all = Vec::new();
            super::super::triangle(&l, x as u32, pts, odd, &mut all);
            (pts, all)
        };
        let near = Pieces::new(&l, [0, 0], [w, h]);
        let (mut on, mut cut) = ([0; 2], 0);
        for (x, y, which, third) in (1..38).flat_map(|y| (1..38).flat_map(move |x| (0..6).map(move |n| (x, y, n / 3, n % 3)))) {
            let here = (x, y, which);
            let other = beside(x, y, which, third);
            let ((pts, own), (others, theirs)) = (corners(x, y, which), corners(other.0, other.1, other.2));
            let me = near.at(here).unwrap();
            let goes_on = !near.cut[near.number(here).unwrap()][third];
            // (from the other side it is the same)
            let back = (0..3).find(|&n| !pts.contains(&others[n])).unwrap();
            assert_eq!(goes_on, !near.cut[near.number(other).unwrap()][back], "{here:?} {third}");
            for n in (0..3).filter(|&n| n != third) {
                let m = others.iter().position(|p| *p == pts[n]).expect("a corner of both");
                let (a, b) = (&own[n], &theirs[m]);
                assert_eq!((a.pos, a.diffuse, a.spec), (b.pos, b.diffuse, b.spec), "{here:?} {n}");
                if goes_on {
                    assert_eq!((a.page, a.uv), (b.page, b.uv), "{here:?} {n}");
                }
            }
            if goes_on { on[usize::from(me.cell > 0)] += 1 } else { cut += 1 }
        }
        assert!(on[0] > 100 && on[1] > 100 && cut > 100, "{on:?} {cut}");
    }

    /// Whatever changes: the rows that are told to be out of date are all that look different.
    #[test]
    fn what_changes_is_made_anew() {
        let (w, h) = (CHUNK + 20, CHUNK + 20);
        let mut now = land(w, h, |x, y| [GRASS, 48, 0, 32, 7][(x / 5 + y / 7) as usize % 5]);
        let all = |land: &Landscape| -> Vec<Vec<Vec<u8>>> {
            let chunk = |c: u32| (0..CHUNK).map(|y| bytemuck::cast_slice(&rows(land, c % 2, c / 2, (y, y + 1), false).0).to_vec()).collect();
            (0..4).map(chunk).collect()
        };
        let mut before = all(&now);
        for (x, y, terrain) in [(63, 63, GRASS), (64, 64, DUSTY), (66, 65, 0), (30, 30, 48), (61, 62, 32), (1, 1, 7), (83, 83, 0)] {
            let mut dirty = [Old::default(); 4];
            let at = (y * w + x) as usize;
            take_changes(&mut now, 2, [at].into_iter(), &mut |_| Tile { terrain, sub: 8, ..Tile::default() }, &mut dirty, &mut [false; 4]);
            let after = all(&now);
            for c in 0..4 {
                for row in 0..CHUNK as usize {
                    assert!(before[c][row] == after[c][row] || dirty[c].edges >> row & 1 == 1, "{x} {y}: chunk {c}, row {row}");
                }
            }
            before = after;
        }
    }
    /// Each size of the noise is the one before from farther away, and goes round like it.
    #[test]
    fn noise_from_farther_away() {
        let all = noise_dots();
        let sizes = (0..SIZES).map(|n| ((NOISE >> n) * (NOISE >> n) * 2) as usize);
        assert_eq!(all.len(), sizes.clone().sum::<usize>());
        let (first, mut from) = (&all[..(NOISE * NOISE * 2) as usize], 0);
        for (n, size) in sizes.enumerate() {
            let (wide, part) = ((NOISE >> n) as usize, 1 << n);
            for (x, y) in [(0, 0), (3, 1), (wide - 1, wide / 2), (2, wide - 1)] {
                let here = i32::from(all[from + (y * wide + x) * 2]);
                let dots = (0..part * part).map(|i| first[((y * part + i / part) * NOISE as usize + x * part + i % part) * 2] as usize);
                let mean = (dots.sum::<usize>() / (part * part)) as i32;
                assert!((here - mean).abs() <= 6, "{n}: {here} and not {mean} at {x} {y}");
            }
            from += size;
        }
    }
}
