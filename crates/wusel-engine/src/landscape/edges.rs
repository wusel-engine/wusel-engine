//! Ragged edges between two grounds. The game's pictures for a triangle where grounds meet are cut off at its
//! sides, and next to each other they rarely fit: seen from near there are straight cuts everywhere. So these
//! triangles are drawn a second time over the land: each corner's own ground goes over into the next one by
//! itself, in an uneven line. At the shore the game's own pictures stay, their cuts are only made uneven.
//! Everywhere else the land is as it was, and costs nothing more.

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
    /// Pictures that do not fit meet at this point; water and land do; which corner it is; which of a quad's two triangles.
    marks: [u8; 4],
}

const CUT: u16 = 1 << 15;

pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 13] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32, 3 => Float32x3,
    4 => Float32x3, 5 => Uint16x2, 6 => Uint8x4, 7 => Uint8x4, 8 => Uint8x4, 9 => Uint16x2, 10 => Uint16x2, 11 => Uint16x2, 12 => Uint8x4];

/// A place on a page as it is kept: from half a page before it to more than one behind it.
fn sixteenths(uv: [f32; 2]) -> [u8; 2] {
    uv.map(|c| (c * 16.0 + 8.0) as u8)
}

/// The triangles around a point, one after the other: which quad, and which of its two.
const AROUND: [(i32, i32, usize); 6] = [(0, 0, 0), (0, 0, 1), (0, -1, 0), (-1, -1, 1), (-1, -1, 0), (-1, 0, 1)];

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
fn beside(land: &Landscape, x: i32, y: i32, which: usize, third: usize) -> Option<Piece> {
    let (dx, dy) = [[(-1, 0), (0, 0), (0, 1)], [(0, 0), (0, -1), (1, 0)]][which][third];
    Piece::new(land, x + dx, y + dy, 1 - which)
}

/// Water and land meet at this point.
fn is_shore(land: &Landscape, (x, y): (u32, u32)) -> bool {
    let (mut water, mut dry) = (false, false);
    for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)] {
        let (x, y) = (x as i32 + dx, y as i32 + dy);
        if x >= 0 && y >= 0 && x < land.w as i32 && y < land.h as i32 {
            let t = land.tile(x as u32, y as u32).terrain;
            if t <= 7 || (96..=99).contains(&t) { water = true } else { dry = true }
        }
    }
    water && dry
}

/// Pictures that do not fit meet at this point.
fn is_rough(land: &Landscape, at: (u32, u32)) -> bool {
    AROUND.iter().any(|&(dx, dy, which)| {
        let (x, y) = (at.0 as i32 + dx, at.1 as i32 + dy);
        let Some(p) = Piece::new(land, x, y, which) else { return false };
        (0..3).filter(|&n| p.pts[n] != at).any(|n| beside(land, x, y, which, n).is_some_and(|b| !b.seen_from(&p, n).1))
    })
}

/// The picture of a ground of its own: seamless, or a hexagon around the point.
fn own_ground(t: u8, dark: bool, pts: [(u32, u32); 3], wedge: usize) -> (u16, [[f32; 2]; 3]) {
    let more = |page: u8| u16::from(if dark && page < 22 { page + 22 } else { page });
    match (landtex::big_tile_page(t), landtex::transition(t, t)) {
        (None, Some(tr)) => (more(tr.page) | u16::from(1 + tr.cell_y * 4 + tr.cell_x) << 8, wedge_uvs(tr.cell_x, tr.cell_y, wedge)),
        (page, _) => (more(page.unwrap_or(0)), pts.map(|(x, y)| planar_uv(x, y))),
    }
}

/// One map triangle, see [`triangles`]: nothing if it looks the same without.
fn triangle(land: &Landscape, (x, y): (u32, u32), which: usize, out: &mut Vec<Edge>) {
    let (pts, wedge) = triangles(x, y)[which];
    let (page, uvs, cell) = look(land, x, pts, wedge);
    let me = Piece { pts, page, uvs, cell };
    let types = paths(pts.map(|(x, y)| ground_shown(land.tile(x, y))));
    let own: [_; 3] = std::array::from_fn(|n| own_ground(types[n], land.tile(pts[n].0, pts[n].1).dark_land(), pts, wedge[n]));
    let shore = pts.map(|p| is_shore(land, p));
    // (only there the game's pictures are seen at all)
    let rough = if shore.contains(&true) { pts.map(|p| is_rough(land, p)) } else { [false; 3] };
    if own.iter().all(|o| *o == (me.name(), uvs)) && !rough.contains(&true) {
        return;
    }
    let next: [_; 3] = std::array::from_fn(|n| match beside(land, x as i32, y as i32, which, n) {
        Some(b) => {
            let (uvs, same) = b.seen_from(&me, n);
            (b.name() | if same { 0 } else { CUT }, uvs)
        }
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
            marks: [u8::from(rough[n]), u8::from(shore[n]), n as u8, which as u8],
        });
    }
}

/// Those of some rows of a chunk, and behind which of them each row ends.
pub(super) fn rows(land: &Landscape, cx: u32, cy: u32, (first, end): (u32, u32)) -> (Vec<Edge>, Vec<u32>) {
    let (mut all, mut ends) = (Vec::new(), Vec::new());
    for y in cy * CHUNK + first..cy * CHUNK + end {
        if y + 1 < land.h {
            for x in cx * CHUNK..((cx + 1) * CHUNK).min(land.w - 1) {
                (0..2).for_each(|which| triangle(land, (x, y), which, &mut all));
            }
        }
        ends.push(all.len() as u32);
    }
    (all, ends)
}

/// Those of a chunk on the card.
pub(super) struct Edges {
    buffer: Option<wgpu::Buffer>,
    ends: Vec<u32>,
}

impl Edges {
    pub(super) fn new(device: &wgpu::Device, land: &Landscape, cx: u32, cy: u32) -> Self {
        let (all, ends) = rows(land, cx, cy, (0, CHUNK));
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
    pub(super) fn take(&self, queue: &wgpu::Queue, runs: &[Run]) -> bool {
        let end = |n: u32| if n == 0 { 0 } else { self.ends[n as usize - 1] };
        let fits = runs.iter().all(|(first, _, ends)| ends.iter().zip(*first..).all(|(e, n)| e + end(*first) == end(n + 1)));
        if let Some(buffer) = self.buffer.as_ref().filter(|_| fits) {
            for (first, verts, _) in runs.iter().filter(|r| !r.1.is_empty()) {
                queue.write_buffer(buffer, u64::from(end(*first)) * size_of::<Edge>() as u64, bytemuck::cast_slice(verts));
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
pub(super) type Run = (u32, Vec<Edge>, Vec<u32>);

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
            assert!(rows(&land(12, 12, |_, _| one), 0, 0, (0, CHUNK)).0.is_empty(), "{one}");
        }
        // a line of rock in the grass: the quads to the left and right of it, two triangles each
        let (all, ends) = rows(&land(12, 12, |x, _| if x < 6 { GRASS } else { 32 }), 0, 0, (0, CHUNK));
        assert_eq!(ends.len(), CHUNK as usize);
        assert_eq!(all.len(), 11 * 6);
        assert!(all.iter().all(|e| (5..=6).contains(&e.at[0]) && e.marks[..2] == [0, 0]));
        // at the shore water and land are told
        let (all, _) = rows(&land(12, 12, |x, _| if x < 6 { 0 } else { 48 }), 0, 0, (0, CHUNK));
        assert!(all.iter().any(|e| e.marks[1] == 1));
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

    /// Whatever changes: the rows that are told to be out of date are all that look different.
    #[test]
    fn what_changes_is_made_anew() {
        let (w, h) = (CHUNK + 20, CHUNK + 20);
        let mut now = land(w, h, |x, y| [GRASS, 48, 0, 32, 7][(x / 5 + y / 7) as usize % 5]);
        let all = |land: &Landscape| -> Vec<Vec<Vec<u8>>> {
            let chunk = |c: u32| (0..CHUNK).map(|y| bytemuck::cast_slice(&rows(land, c % 2, c / 2, (y, y + 1)).0).to_vec()).collect();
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
}
