//! The in-game minimap: a 160 × 160 parallelogram, minimap pixel (i, j)
//! at container pixel (95 + i − ⌊j/2⌋, 8 + j), drawn under the
//! see-through window of the frame (container 0).
//!
//! Like the original it renews itself bit by bit, a 64th at a time, so that no picture
//! of the game takes longer than the others; the frame of what the main view shows is
//! laid over it anew in every picture. With the option `live_map` the people are, too:
//! they are no part of the picture then ([`people`]), and the land and the borders
//! are renewed four times as often.
//!
//! The option `large_map` shows the same over the match, some times as large ([`Shape::large`]).

use std::borrow::Cow;
use std::time::{Duration, Instant};

use wusel_game::entity::{Entity, Kind};
use wusel_game::fog::Fog;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_match::mixed::{Somebody, What};
use wusel_players::Numbers;

use crate::disguise;
use crate::worn::Worn;

/// Where the parallelogram lies in its picture: pixel (0, 0) of the map at (x, y), `n` pixels a
/// side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    n: i32,
    x: i32,
    y: i32,
    pub w: u32,
    pub h: u32,
    /// It lies under the panel's frame and has none of its own.
    panel: bool,
}

pub const SMALL: Shape = Shape { n: 160, x: 95, y: 8, w: 281, h: 210, panel: true };
/// The frame that a large map has in its picture; the small one lies under the panel's.
const FRAME: i32 = 4;
/// Its colours from the outside in.
const GOLD: [[u8; 3]; FRAME as usize] = [[40, 28, 8], [214, 178, 84], [150, 112, 40], [40, 28, 8]];

impl Shape {
    /// So many times as large as the small one.
    pub const fn large(times: i32) -> Self {
        let n = SMALL.n * times;
        Self { n, x: 2 * FRAME + n / 2, y: FRAME, w: (4 * FRAME + n + n / 2) as u32, h: (2 * FRAME + n) as u32, panel: false }
    }

    /// The small one in so many halves of its size (option `panel_map`).
    pub const fn panel(halves: u32) -> Self {
        let Self { n, x, y, w, h, panel } = SMALL;
        let part = halves as i32;
        Self { n: n * part / 2, x: x * part / 2, y: y * part / 2, w: w * halves / 2, h: h * halves / 2, panel }
    }

    /// Pixels of the map's own from one end of a row to the other.
    pub fn side(self) -> i32 {
        self.n
    }

    /// Picture pixel of map pixel (i, j).
    fn screen(self, i: i32, j: i32) -> (i32, i32) {
        (self.x + i - j.div_euclid(2), self.y + j)
    }

    /// The picture pixel of a cell.
    fn screen_of(self, land: (i32, i32), p: Pos) -> (i32, i32) {
        let part = |v: i32, size: i32| v * self.n / size.max(1);
        self.screen(part(p.x, land.0), part(p.y, land.1))
    }

    /// Where a cell of a land of this size is, in the picture.
    pub fn spot(self, land: (i32, i32), p: Pos) -> [f32; 2] {
        let (x, y) = self.screen_of(land, p);
        [x as f32 + 0.5, y as f32 + 0.5]
    }

    /// The cell under a point of the picture.
    pub fn cell_at(self, land: (i32, i32), x: f32, y: f32) -> Option<Pos> {
        let (x, y, n) = (x.floor() as i32, y.floor() as i32, self.n);
        let j = y - self.y;
        let i = x - self.x - (n - j) / 2 + n / 2;
        let cell = |v: i32, size: i32| (v * size / n).min(size - 1);
        ((0..=n).contains(&j) && (0..=n).contains(&i)).then(|| Pos::new(cell(i, land.0), cell(j, land.1)))
    }

    /// An empty picture, with the frame of a large map around it.
    fn empty(self) -> Vec<u8> {
        let mut picture = vec![0; (self.w * self.h * 4) as usize];
        if self.panel {
            return picture;
        }
        for (at, pixel) in picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((at as u32 % self.w) as i32, (at as u32 / self.w) as i32);
            let j = y - self.y;
            let i = x - self.x + j.div_euclid(2);
            // how far inside of the outer edge
            let deep = [i, j, self.n - 1 - i, self.n - 1 - j].into_iter().min().unwrap_or(0) + FRAME;
            if deep >= 0 {
                let [r, g, b] = GOLD.get(deep as usize).copied().unwrap_or([9; 3]);
                pixel.copy_from_slice(&[r, g, b, 255]);
            }
        }
        picture
    }
}

/// `[MINIMAP_COLORS]`: own, allied, enemy military; civilians and
/// buildings.
const OWN: [u8; 3] = [255, 255, 255];
const ALLY: [u8; 3] = [255, 255, 0];
const FOE: [u8; 3] = [255, 47, 47];
const OTHER: [u8; 3] = [100, 190, 255];

/// Built-in base colour per ground type.
fn ground_color(g: u8) -> [u8; 3] {
    match g {
        0..=7 => {
            let k = g as i32;
            [0, (85 - 9 * k) as u8, (110 - 9 * k) as u8]
        }
        0x08 => [100, 90, 50],
        0x10 => [0, 100, 0],
        0x11 => [10, 80, 10],
        0x12 => [30, 100, 70],
        0x14 => [50, 80, 0],
        0x15 => [30, 80, 0],
        0x17 => [20, 70, 40],
        0x18 => [40, 80, 20],
        0x19 => [60, 100, 30],
        0x1C => [98, 90, 90],
        0x1D => [70, 60, 60],
        0x20 => [40, 40, 30],
        0x21 => [20, 60, 20],
        0x23 => [65, 70, 65],
        0x30 => [100, 90, 50],
        0x40 => [100, 70, 0],
        0x41 => [80, 70, 0],
        0x50 => [60, 0, 0],
        0x51 => [40, 50, 0],
        0x60 => [50, 70, 100],
        0x61 => [50, 80, 100],
        0x62 => [60, 70, 100],
        0x63 => [50, 50, 100],
        0x80 => [88, 92, 98],
        0x81 => [76, 80, 82],
        0x90 => [40, 25, 55],
        0x91 => [30, 45, 50],
        _ => [0, 0, 0],
    }
}

/// 16-bit (565) quantisation of the original's minimap surface.
fn q565(c: [i32; 3]) -> [u8; 3] {
    let q = |v: i32, bits: i32| {
        let m = (1 << bits) - 1;
        let v5 = v.clamp(0, 255) * m / 255;
        (v5 * 255 / m) as u8
    };
    [q(c[0], 5), q(c[1], 6), q(c[2], 5)]
}

/// The map is renewed in this many parts …
const PARTS: u32 = 64;
/// … in an order that spreads them over the map.
const NEXT: u32 = 11;
/// How long a part has: all of them take a second, however many pictures are drawn in it.
const PART_TIME: Duration = Duration::from_nanos(1_000_000_000 / PARTS as u64);
/// People of the other games in the match are looked up every so many parts.
const OTHERS: u32 = 8;

/// Something on a pixel that covers the land.
#[derive(Clone, Copy)]
struct Mark {
    /// The part it was last seen in.
    seen: u32,
    /// Somebody or a house: not covered by borders.
    object: bool,
}

/// What the small map shows, and to whom.
pub struct Shown<'a> {
    pub game: &'a Game,
    pub me: u8,
    /// Whose eyes it is seen with; `None`: the whole map is shown, to nobody who plays.
    pub viewer: Option<u8>,
    pub fog: Option<&'a Fog>,
    /// Filter groups: 1 buildings, 2 military, 4 civilians, 8 all of the countries.
    pub mask: u8,
    /// Without people and vehicles, which are drawn in every picture.
    pub live: bool,
    /// Everybody's number in their country.
    pub numbered: bool,
    pub worn: &'a Worn,
}

impl Shown<'_> {
    fn fog_at(&self, p: Pos) -> u8 {
        self.fog.map_or(0, |f| f.value(p))
    }

    /// The land under a pixel of a map `n` pixels wide: one sample cell.
    fn land(&self, n: i32, i: i32, j: i32) -> [u8; 3] {
        let w = &self.game.world;
        let cell = |v: i32, size: i32| ((v as f32 * (size as f32 / n as f32) + 0.5) as i32).min(size - 1);
        let p = Pos::new(cell(i, w.w), cell(j, w.h));
        let k = w.idx(p);
        let sh = w.shade[k];
        let d = 8 * (sh & 15) as i32 - 64;
        let mut c = ground_color(w.ground[k]).map(|v| v as i32 + d);
        if sh & 0x40 != 0 {
            let grey = (c[0] + c[1] + 2 * c[2]) / 4;
            c = [grey; 3];
        }
        match self.fog_at(p) {
            0 => {}
            7 => c = [9; 3],
            _ => c = c.map(|v| v / 2),
        }
        q565(c.map(|v| v.clamp(9, 255)))
    }

    /// What there is on a cell besides the land, only where currently visible: its colour,
    /// and whether it is somebody or a house (not a border).
    pub(crate) fn on(&self, p: Pos) -> Option<([u8; 3], bool)> {
        if self.fog_at(p) >= 3 {
            return None;
        }
        let g = self.game;
        let k = g.world.idx(p);
        let thing = Some(g.world.map_obj[k]).filter(|id| *id != 0);
        let thing = thing.and_then(|id| g.entities.get(id)).filter(|e| e.alive && e.owner > 0);
        let thing = thing.and_then(|e| {
            let what = self.what(e).filter(|what| !self.live || *what == What::Building)?;
            self.dot(what, e.owner)
        });
        if let Some(color) = thing {
            return Some((color, true));
        }
        let owner = g.world.owner[k];
        let border = owner > 0 && (self.mask & 8 != 0 || g.border_stone(p));
        border.then(|| (q565(self.worn.rgb(owner - 1).map(i32::from)), false))
    }

    /// What this player sees in somebody or a house: enemies in disguise are none.
    fn what(&self, e: &Entity) -> Option<What> {
        Some(match &e.kind {
            Kind::Settler(st) if wusel_game::military::warrior_type(st.stype) != 0 && !disguise::hides(self.game, e, self.viewer) => What::Soldier,
            Kind::Settler(_) => What::Civilian,
            Kind::Vehicle(_) => What::Soldier,
            Kind::Building(_) => What::Building,
            _ => return None,
        })
    }

    /// The colour of somebody or a house, unless the filter leaves them out.
    fn dot(&self, what: What, owner: u8) -> Option<[u8; 3]> {
        let (bit, color) = match what {
            What::Building => (1, OTHER),
            What::Civilian => (4, OTHER),
            What::Soldier if owner == self.me => (2, OWN),
            What::Soldier if self.game.alliance(owner) == self.game.alliance(self.me) => (2, ALLY),
            What::Soldier => (2, FOE),
        };
        (self.mask & bit != 0).then(|| q565(color.map(i32::from)))
    }
}

/// People and vehicles as they are now, soldiers last: where in the picture, and their colour.
pub fn people(shape: Shape, shown: &Shown, others: &[Somebody]) -> Vec<([f32; 2], [u8; 3])> {
    let g = shown.game;
    let own = g.entities.iter().filter(|e| e.alive && e.owner > 0).filter_map(|e| {
        let what = shown.what(e).filter(|what| *what != What::Building)?;
        // (who is in a house or aboard is not on the map)
        (g.world.inside(e.pos) && g.world.map_obj[g.world.idx(e.pos)] == e.id).then_some((what, e.owner, e.pos))
    });
    let others = others.iter().filter(|s| s.what != What::Building).map(|s| (s.what, s.player, s.at));
    let mut all: Vec<(bool, [f32; 2], [u8; 3])> = own
        .chain(others)
        .filter(|(_, _, at)| g.world.inside(*at) && shown.fog_at(*at) < 3)
        .filter_map(|(what, owner, at)| {
            let (x, y) = shape.screen_of((g.world.w, g.world.h), at);
            Some((what == What::Soldier, [x as f32, y as f32], shown.dot(what, owner)?))
        })
        .collect();
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|(_, at, color)| (at, color)).collect()
}

/// See the module.
pub struct Minimap {
    pub shape: Shape,
    /// RGBA: land and marks, without the numbers.
    picture: Vec<u8>,
    marks: Vec<Option<Mark>>,
    /// Parts renewed so far.
    parts: u32,
    due: Instant,
    /// What the whole of it was drawn for: another player, filter or map begins anew.
    drawn: Option<(u8, Option<u8>, u8, bool, bool, (i32, i32))>,
    numbers: Option<Numbers>,
}

impl Default for Minimap {
    fn default() -> Self {
        Self::new(SMALL)
    }
}

impl Minimap {
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            picture: shape.empty(),
            marks: vec![None; (shape.n * shape.n) as usize],
            parts: 0,
            due: Instant::now(),
            drawn: None,
            numbers: None,
        }
    }

    /// Renews what is due. `others`: who there is of the other games in the match. The new
    /// picture (RGBA), if there is one.
    pub fn update(&mut self, shown: &Shown, now: Instant, others: impl Fn() -> Vec<Somebody>) -> Option<Cow<'_, [u8]>> {
        let world = &shown.game.world;
        let n = self.shape.n;
        let part_time = if shown.live { PART_TIME / 4 } else { PART_TIME };
        let drawn = Some((shown.me, shown.viewer, shown.mask, shown.fog.is_some(), shown.live, (world.w, world.h)));
        // (somebody who looks away for a while has one round to catch up with, not all)
        let parts = if drawn != self.drawn {
            self.drawn = drawn;
            self.marks.fill(None);
            self.numbers = None;
            self.due = now;
            PARTS
        } else {
            let late = now.saturating_duration_since(self.due).as_nanos() / part_time.as_nanos();
            late.min(u128::from(PARTS)) as u32
        };
        if parts == 0 {
            return None;
        }
        self.due = if parts == PARTS { now } else { self.due + part_time * parts };
        let numbers = shown.numbered.then(|| self.numbers.take()).flatten();
        let round = self.parts / PARTS != (self.parts + parts) / PARTS;
        let mut changed = shown.numbered != numbers.is_some() || shown.numbered && round;
        // people of the other games are not on this one's map
        let often = if shown.live { 4 * OTHERS } else { OTHERS };
        if self.parts / often != (self.parts + parts) / often {
            let still = |s: &&Somebody| !shown.live || s.what == What::Building;
            for s in others().iter().filter(still).filter(|s| world.inside(s.at) && shown.fog_at(s.at) < 3) {
                if let Some(color) = shown.dot(s.what, s.player) {
                    changed |= self.mark(world, s.at, color, true);
                }
            }
        }
        for _ in 0..parts {
            let part = (self.parts.wrapping_mul(NEXT) % PARTS) as i32;
            let (px, py) = (part % 8, part / 8);
            for y in (py..world.h).step_by(8) {
                for x in (px..world.w).step_by(8) {
                    let p = Pos::new(x, y);
                    if let Some((color, object)) = shown.on(p) {
                        changed |= self.mark(world, p, color, object);
                    }
                }
            }
            for j in (py..n).step_by(8) {
                for i in (px..n).step_by(8) {
                    let mark = &mut self.marks[(j * n + i) as usize];
                    if mark.is_none_or(|m| self.parts.wrapping_sub(m.seen) >= PARTS) {
                        *mark = None;
                        changed |= self.put(i, j, shown.land(n, i, j));
                    }
                }
            }
            self.parts = self.parts.wrapping_add(1);
        }
        self.numbers = match numbers {
            Some(n) if !round => Some(n),
            _ => shown.numbered.then(|| self.numbers(shown)),
        };
        if !changed {
            return None;
        }
        Some(match &self.numbers {
            Some(numbers) => {
                let mut picture = self.picture.clone();
                numbers.write(&mut picture, |n| shown.worn.rgb(n - 1));
                picture.into()
            }
            None => self.picture.as_slice().into(),
        })
    }

    /// A pixel's colour; whether it is another one than before.
    fn put(&mut self, i: i32, j: i32, c: [u8; 3]) -> bool {
        let Shape { w, h, .. } = self.shape;
        let (x, y) = self.shape.screen(i, j);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return false;
        }
        let at = ((y as u32 * w + x as u32) * 4) as usize;
        let new = [c[0], c[1], c[2], 255];
        let pixel = &mut self.picture[at..at + 4];
        let changed = *pixel != new;
        pixel.copy_from_slice(&new);
        changed
    }

    fn mark(&mut self, world: &World, p: Pos, color: [u8; 3], object: bool) -> bool {
        let n = self.shape.n;
        let at = |v: i32, size: i32| ((v as f32 * (n as f32 / size as f32)).round() as i32).min(n - 1);
        let (i0, j0) = (at(p.x, world.w), at(p.y, world.h));
        // (on a large map a cell has several pixels)
        let (i1, j1) = ((n - 1) / world.w + 1, (n - 1) / world.h + 1);
        let mut changed = false;
        for (i, j) in (j0..(j0 + j1).min(n)).flat_map(|j| (i0..(i0 + i1).min(n)).map(move |i| (i, j))) {
            let mark = &mut self.marks[(j * n + i) as usize];
            // whoever was seen on this pixel in this round stays on top of borders
            if !object && mark.is_some_and(|m| m.object && self.parts.wrapping_sub(m.seen) < PARTS) {
                continue;
            }
            *mark = Some(Mark { seen: self.parts, object });
            changed |= self.put(i, j, color);
        }
        changed
    }

    fn numbers(&self, shown: &Shown) -> Numbers {
        let (w, shape) = (&shown.game.world, self.shape);
        let n = shape.n;
        let mut numbers = Numbers::new(shape.w, shape.h, false);
        for (i, j) in (0..n).flat_map(|j| (0..n).map(move |i| (i, j))) {
            let cell = |v: i32, size: i32| (v * size / n).min(size - 1);
            let p = Pos::new(cell(i, w.w), cell(j, w.h));
            let (x, y) = shape.screen(i, j);
            if shown.fog_at(p) < 7 && x >= 0 && y >= 0 && x < shape.w as i32 && y < shape.h as i32 {
                numbers.add(w.owner[w.idx(p)], x as u32, y as u32);
            }
        }
        numbers
    }
}

impl Shape {
    /// The white frame of what the main view shows, as four lines (x, y, width, height) in
    /// container pixels, cut off at the edges of the map. `view`: its top-left in cells
    /// (sheared column, row) and its size in cells.
    pub fn frame(self, (w, h): (i32, i32), ([sx, sy], [vw, vh]): ([f32; 2], [f32; 2])) -> [[f32; 4]; 4] {
        let Self { n, x, y, .. } = self;
        let gs = [n as f32 / w as f32, n as f32 / h as f32];
        let (c0, r0) = ((sx * gs[0]) as i32, (sy * gs[1]) as i32);
        let (c1, r1) = (c0 + (vw * gs[0]) as i32, r0 + (vh * gs[1]) as i32);
        // row r reaches from column −⌊r/2⌋ to n − 1 − ⌊r/2⌋
        let row = |r: i32| {
            let (from, to) = (c0.max(-r.div_euclid(2)), c1.min(n - 1 - r.div_euclid(2)));
            let there = (0..n).contains(&r) && to >= from;
            [x + from, y + r, if there { to - from + 1 } else { 0 }, 1]
        };
        let column = |c: i32| {
            let (from, to) = (r0.max(-2 * c).max(0), r1.min(2 * (n - 1 - c) + 1).min(n - 1));
            [x + c, y + from, 1, (to - from + 1).max(0)]
        };
        [row(r0), row(r1), column(c0), column(c1)].map(|line| line.map(|v| v as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: i32 = SMALL.n;

    /// The frame, pixel by pixel, against the test for each of them.
    #[test]
    fn the_frame_ends_at_the_edges() {
        for view in [([10.0, 20.0], [60.0, 40.0]), ([-90.0, 100.0], [80.0, 200.0]), ([200.0, -10.0], [90.0, 60.0]), ([-300.0, 0.0], [20.0, 20.0])] {
            let gs = N as f32 / 256.0;
            let (c0, r0) = ((view.0[0] * gs) as i32, (view.0[1] * gs) as i32);
            let (c1, r1) = (c0 + (view.1[0] * gs) as i32, r0 + (view.1[1] * gs) as i32);
            let mut there = std::collections::BTreeSet::new();
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let edge = r == r0 || r == r1 || c == c0 || c == c1;
                    if edge && (0..N).contains(&r) && (0..N).contains(&(c + r.div_euclid(2))) {
                        there.insert((SMALL.x + c, SMALL.y + r));
                    }
                }
            }
            let mut drawn = std::collections::BTreeSet::new();
            for [x, y, w, h] in SMALL.frame((256, 256), view).map(|l| l.map(|v| v as i32)) {
                drawn.extend((y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y))));
            }
            assert_eq!(drawn, there, "{view:?}");
        }
    }

    /// The map lies inside of its frame, whatever its size, and a point of the picture is the cell
    /// that is drawn there.
    #[test]
    fn a_large_map_has_a_frame() {
        for shape in [1, 2, 3, 4].map(Shape::large) {
            let picture = shape.empty();
            let at = |x: i32, y: i32| &picture[((y * shape.w as i32 + x) * 4) as usize..][..4];
            for (i, j) in [(0, 0), (shape.n - 1, 0), (0, shape.n - 1), (shape.n - 1, shape.n - 1), (7, 90)] {
                let (x, y) = shape.screen(i, j);
                assert_eq!(at(x, y), [9, 9, 9, 255], "{shape:?}: {i}, {j}");
                if i == 0 {
                    assert_eq!(at(x - 2, y)[..3], GOLD[2], "{shape:?}: beside {j}");
                    assert_eq!(at(x - FRAME, y)[..3], GOLD[0], "{shape:?}: beside {j}");
                }
            }
            assert_eq!(at(0, 0)[3], 0);
            for p in [(0, 0), (319, 0), (0, 319), (160, 160), (37, 250)].map(|(x, y)| Pos::new(x, y)) {
                let [x, y] = shape.spot((320, 320), p);
                let found = shape.cell_at((320, 320), x, y).unwrap();
                assert!((found.x - p.x).abs() <= 3 && (found.y - p.y).abs() <= 3, "{shape:?}: {p:?} is {found:?}");
            }
        }
    }
}
