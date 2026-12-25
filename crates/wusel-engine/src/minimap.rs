//! The in-game minimap: a 160 × 160 parallelogram, minimap pixel (i, j)
//! at container pixel (95 + i − ⌊j/2⌋, 8 + j), drawn under the
//! see-through window of the frame (container 0).
//!
//! Like the original it renews itself bit by bit, a 64th at a time, so that no picture
//! of the game takes longer than the others; the frame of what the main view shows is
//! laid over it anew in every picture.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use wusel_game::entity::Kind;
use wusel_game::fog::Fog;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_match::mixed::{Somebody, What};
use wusel_players::Numbers;

use crate::disguise;
use crate::worn::Worn;

pub const W: u32 = 281;
pub const H: u32 = 210;
/// Screen position of minimap pixel (0, 0) (2).
const OX: i32 = 95;
const OY: i32 = 8;
const N: i32 = 160;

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
    /// Everybody's number in their country.
    pub numbered: bool,
    pub worn: &'a Worn,
}

impl Shown<'_> {
    fn fog_at(&self, p: Pos) -> u8 {
        self.fog.map_or(0, |f| f.value(p))
    }

    /// The land under a minimap pixel: one sample cell.
    fn land(&self, i: i32, j: i32) -> [u8; 3] {
        let w = &self.game.world;
        let cell = |v: i32, size: i32| ((v as f32 * (size as f32 / N as f32) + 0.5) as i32).min(size - 1);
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
            let what = match &e.kind {
                Kind::Settler(st) if wusel_game::military::warrior_type(st.stype) != 0 && !disguise::hides(g, e, self.viewer) => What::Soldier,
                Kind::Settler(_) => What::Civilian,
                Kind::Vehicle(_) => What::Soldier,
                Kind::Building(_) => What::Building,
                _ => return None,
            };
            self.dot(what, e.owner)
        });
        if let Some(color) = thing {
            return Some((color, true));
        }
        let owner = g.world.owner[k];
        let border = owner > 0 && (self.mask & 8 != 0 || g.border_stone(p));
        border.then(|| (q565(self.worn.rgb(owner - 1).map(i32::from)), false))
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

/// See the module.
pub struct Minimap {
    /// W × H RGBA: land and marks, without the numbers.
    picture: Vec<u8>,
    marks: Vec<Option<Mark>>,
    /// Parts renewed so far.
    parts: u32,
    due: Instant,
    /// What the whole of it was drawn for: another player, filter or map begins anew.
    drawn: Option<(u8, Option<u8>, u8, bool, (i32, i32))>,
    numbers: Option<Numbers>,
}

impl Default for Minimap {
    fn default() -> Self {
        Self::new()
    }
}

impl Minimap {
    pub fn new() -> Self {
        Self {
            picture: vec![0; (W * H * 4) as usize],
            marks: vec![None; (N * N) as usize],
            parts: 0,
            due: Instant::now(),
            drawn: None,
            numbers: None,
        }
    }

    /// Container pixel of minimap pixel (i, j).
    fn screen(i: i32, j: i32) -> (i32, i32) {
        (OX + i - j.div_euclid(2), OY + j)
    }

    /// Where a cell is, in container pixels.
    pub fn spot(world: &World, p: Pos) -> [f32; 2] {
        let part = |v: i32, size: i32| v * N / size.max(1);
        let (x, y) = Self::screen(part(p.x, world.w), part(p.y, world.h));
        [x as f32 + 0.5, y as f32 + 0.5]
    }

    /// Map cell under a container pixel.
    pub fn cell_at(world: &World, px: f32, py: f32) -> Option<Pos> {
        let (x, y) = (px.floor() as i32, py.floor() as i32);
        let j = y - OY;
        if !(0..=N).contains(&j) {
            return None;
        }
        let i = x - OX - (N - j) / 2 + N / 2;
        if !(0..=N).contains(&i) {
            return None;
        }
        let cell = |v: i32, size: i32| (v * size / N).min(size - 1);
        Some(Pos::new(cell(i, world.w), cell(j, world.h)))
    }

    /// Renews what is due. `others`: who there is of the other games in the match. The new
    /// picture (W × H RGBA), if there is one.
    pub fn update(&mut self, shown: &Shown, now: Instant, others: impl Fn() -> Vec<Somebody>) -> Option<Cow<'_, [u8]>> {
        let world = &shown.game.world;
        let drawn = Some((shown.me, shown.viewer, shown.mask, shown.fog.is_some(), (world.w, world.h)));
        // (somebody who looks away for a while has one round to catch up with, not all)
        let parts = if drawn != self.drawn {
            self.drawn = drawn;
            self.marks.fill(None);
            self.numbers = None;
            self.due = now;
            PARTS
        } else {
            let late = now.saturating_duration_since(self.due).as_nanos() / PART_TIME.as_nanos();
            late.min(u128::from(PARTS)) as u32
        };
        if parts == 0 {
            return None;
        }
        self.due = if parts == PARTS { now } else { self.due + PART_TIME * parts };
        let numbers = shown.numbered.then(|| self.numbers.take()).flatten();
        let round = self.parts / PARTS != (self.parts + parts) / PARTS;
        let mut changed = shown.numbered != numbers.is_some() || shown.numbered && round;
        // people of the other games are not on this one's map
        if self.parts / OTHERS != (self.parts + parts) / OTHERS {
            for s in others().iter().filter(|s| world.inside(s.at) && shown.fog_at(s.at) < 3) {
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
            for j in (py..N).step_by(8) {
                for i in (px..N).step_by(8) {
                    let mark = &mut self.marks[(j * N + i) as usize];
                    if mark.is_none_or(|m| self.parts.wrapping_sub(m.seen) >= PARTS) {
                        *mark = None;
                        changed |= self.put(i, j, shown.land(i, j));
                    }
                }
            }
            self.parts = self.parts.wrapping_add(1);
        }
        self.numbers = match numbers {
            Some(n) if !round => Some(n),
            _ => shown.numbered.then(|| Self::numbers(shown)),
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
        let (x, y) = Self::screen(i, j);
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return false;
        }
        let at = ((y as u32 * W + x as u32) * 4) as usize;
        let new = [c[0], c[1], c[2], 255];
        let pixel = &mut self.picture[at..at + 4];
        let changed = *pixel != new;
        pixel.copy_from_slice(&new);
        changed
    }

    fn mark(&mut self, world: &World, p: Pos, color: [u8; 3], object: bool) -> bool {
        let at = |v: i32, size: i32| ((v as f32 * (N as f32 / size as f32)).round() as i32).min(N - 1);
        let (i, j) = (at(p.x, world.w), at(p.y, world.h));
        let mark = &mut self.marks[(j * N + i) as usize];
        // whoever was seen on this pixel in this round stays on top of borders
        if !object && mark.is_some_and(|m| m.object && self.parts.wrapping_sub(m.seen) < PARTS) {
            return false;
        }
        *mark = Some(Mark { seen: self.parts, object });
        self.put(i, j, color)
    }

    fn numbers(shown: &Shown) -> Numbers {
        let w = &shown.game.world;
        let mut numbers = Numbers::new(W, H, false);
        for (i, j) in (0..N).flat_map(|j| (0..N).map(move |i| (i, j))) {
            let cell = |v: i32, size: i32| (v * size / N).min(size - 1);
            let p = Pos::new(cell(i, w.w), cell(j, w.h));
            let (x, y) = Self::screen(i, j);
            if shown.fog_at(p) < 7 && x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                numbers.add(w.owner[w.idx(p)], x as u32, y as u32);
            }
        }
        numbers
    }

    /// The white frame of what the main view shows, as four lines (x, y, width, height) in
    /// container pixels, cut off at the edges of the map. `view`: its top-left in cells
    /// (sheared column, row) and its size in cells.
    pub fn frame((w, h): (i32, i32), ([sx, sy], [vw, vh]): ([f32; 2], [f32; 2])) -> [[f32; 4]; 4] {
        let gs = [N as f32 / w as f32, N as f32 / h as f32];
        let (c0, r0) = ((sx * gs[0]) as i32, (sy * gs[1]) as i32);
        let (c1, r1) = (c0 + (vw * gs[0]) as i32, r0 + (vh * gs[1]) as i32);
        // row r reaches from column −⌊r/2⌋ to N − 1 − ⌊r/2⌋
        let row = |r: i32| {
            let (from, to) = (c0.max(-r.div_euclid(2)), c1.min(N - 1 - r.div_euclid(2)));
            let there = (0..N).contains(&r) && to >= from;
            [OX + from, OY + r, if there { to - from + 1 } else { 0 }, 1]
        };
        let column = |c: i32| {
            let (from, to) = (r0.max(-2 * c).max(0), r1.min(2 * (N - 1 - c) + 1).min(N - 1));
            [OX + c, OY + from, 1, (to - from + 1).max(0)]
        };
        [row(r0), row(r1), column(c0), column(c1)].map(|line| line.map(|v| v as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                        there.insert((OX + c, OY + r));
                    }
                }
            }
            let mut drawn = std::collections::BTreeSet::new();
            for [x, y, w, h] in Minimap::frame((256, 256), view).map(|l| l.map(|v| v as i32)) {
                drawn.extend((y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y))));
            }
            assert_eq!(drawn, there, "{view:?}");
        }
    }
}
