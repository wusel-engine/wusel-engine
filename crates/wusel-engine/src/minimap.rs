//! The in-game minimap: a 160 × 160 parallelogram, minimap pixel (i, j)
//! at container pixel (95 + i − ⌊j/2⌋, 8 + j), drawn under the
//! see-through window of the frame (container 0).

use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_match::mixed::{Somebody, What};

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

pub struct Minimap;

impl Minimap {
    pub fn new() -> Self {
        Self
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

    /// Map cell under a container pixel (`IsInMinimap`).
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

    /// Render the minimap image (W×H RGBA) for player `me`. `view` is the
    /// main view's top-left in cells (sheared column, row) and its size in
    /// cells (columns, rows): the white view rectangle. `others`: who there is of the other
    /// games in the match. `numbered`: everybody's number in their country.
    pub fn render(
        &self,
        g: &Game,
        me: u8,
        fog: Option<&wusel_game::fog::Fog>,
        view: Option<([f32; 2], [f32; 2])>,
        mask: u8,
        others: &[Somebody],
        numbered: bool,
        worn: &crate::worn::Worn,
    ) -> Vec<u8> {
        let w = &g.world;
        let mut out = vec![0u8; (W * H * 4) as usize];
        let put = |out: &mut Vec<u8>, i: i32, j: i32, c: [u8; 3]| {
            let (x, y) = Self::screen(i, j);
            if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                let o = ((y as u32 * W + x as u32) * 4) as usize;
                out[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        };
        let fog_at = |p: Pos| fog.map_or(0, |f| f.value(p));
        // terrain: one sample cell per minimap pixel
        let gr = [w.w as f32 / N as f32, w.h as f32 / N as f32];
        for j in 0..N {
            let r = ((j as f32 * gr[1] + 0.5) as i32).min(w.h - 1);
            for i in 0..N {
                let col = ((i as f32 * gr[0] + 0.5) as i32).min(w.w - 1);
                let p = Pos::new(col, r);
                let k = w.idx(p);
                let base = ground_color(w.ground[k]);
                let sh = w.shade[k];
                let d = 8 * (sh & 15) as i32 - 64;
                let mut c = base.map(|v| v as i32 + d);
                if sh & 0x40 != 0 {
                    let grey = (c[0] + c[1] + 2 * c[2]) / 4;
                    c = [grey; 3];
                }
                match fog_at(p) {
                    0 => {}
                    7 => c = [9; 3],
                    _ => c = c.map(|v| v / 2),
                }
                let c = c.map(|v| v.clamp(9, 255));
                put(&mut out, i, j, q565(c));
            }
        }
        let mut numbers = wusel_players::Numbers::new(W, H, false);
        for (i, j) in (0..N).flat_map(|j| (0..N).map(move |i| (i, j))).filter(|_| numbered) {
            let cell = |v: i32, size: i32| (v * size / N).min(size - 1);
            let p = Pos::new(cell(i, w.w), cell(j, w.h));
            let (x, y) = Self::screen(i, j);
            if fog_at(p) < 7 && x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                numbers.add(w.owner[w.idx(p)], x as u32, y as u32);
            }
        }
        // objects and border lines, one pixel per cell, only where
        // currently visible
        let gs = [N as f32 / w.w as f32, N as f32 / w.h as f32];
        let my_alliance = g.alliance(me);
        let mut dots: Vec<(i32, i32, [u8; 3])> = Vec::new();
        for y in 0..w.h {
            for x in 0..w.w {
                let p = Pos::new(x, y);
                if fog_at(p) >= 3 {
                    continue;
                }
                let k = w.idx(p);
                let mut col = None;
                let id = w.map_obj[k];
                if id != 0 {
                    if let Some(e) = g.entities.get(id).filter(|e| e.alive && e.owner > 0) {
                        let kind = match &e.kind {
                            Kind::Settler(st) => {
                                Some(wusel_game::military::warrior_type(st.stype) != 0)
                            }
                            Kind::Vehicle(_) => Some(true),
                            Kind::Building(_) => Some(false),
                            _ => None,
                        };
                        // filter groups: 1 buildings, 2 military, 4 civilians
                        let military = kind.filter(|&m| {
                            let bit = match (&e.kind, m) {
                                (Kind::Building(_), _) => 1,
                                (_, true) => 2,
                                _ => 4,
                            };
                            mask & bit != 0
                        });
                        col = military.map(|military| if !military {
                            OTHER
                        } else if e.owner == me {
                            OWN
                        } else if g.alliance(e.owner) == my_alliance {
                            ALLY
                        } else {
                            FOE
                        });
                    }
                }
                let col_is_object = col.is_some();
                let owner = w.owner[k];
                if col.is_none() && owner > 0 {
                    let border = g.border_stone(p) || mask & 8 != 0;
                    if border {
                        col = Some(worn.rgb(owner - 1));
                    }
                }
                if let Some(c) = col {
                    let i = ((x as f32 * gs[0]).round() as i32).min(N - 1);
                    let j = ((y as f32 * gs[1]).round() as i32).min(N - 1);
                    // object dots stay on top of border/territory colours
                    // of other cells in the same pixel (their marks persist)
                    if id != 0 && col_is_object {
                        dots.push((i, j, c));
                    } else {
                        put(&mut out, i, j, q565(c.map(|v| v as i32)));
                    }
                }
            }
        }
        for s in others.iter().filter(|s| w.inside(s.at) && fog_at(s.at) < 3) {
            let bit = match s.what {
                What::Building => 1,
                What::Soldier => 2,
                What::Civilian => 4,
            };
            if mask & bit != 0 {
                let color = match s.what {
                    What::Soldier if g.alliance(s.player) == my_alliance => ALLY,
                    What::Soldier => FOE,
                    _ => OTHER,
                };
                let at = |v: i32, scale: f32| ((v as f32 * scale).round() as i32).min(N - 1);
                dots.push((at(s.at.x, gs[0]), at(s.at.y, gs[1]), color));
            }
        }
        for (i, j, c) in dots {
            put(&mut out, i, j, q565(c.map(|v| v as i32)));
        }
        numbers.write(&mut out, |n| worn.rgb(n - 1));
        // view rectangle, clipped to the parallelogram
        if let Some(([sx, sy], [vw, vh])) = view {
            let c0 = (sx * gs[0]) as i32;
            let r0 = (sy * gs[1]) as i32;
            let (rw, rh) = ((vw * gs[0]) as i32, (vh * gs[1]) as i32);
            let mut dot = |c: i32, r: i32| {
                // c is relative to surface x = 80; the row's minimap column
                let i = c + r.div_euclid(2);
                if (0..N).contains(&r) && (0..N).contains(&i) {
                    put(&mut out, i, r, [255, 255, 255]);
                }
            };
            for c in c0..=c0 + rw {
                dot(c, r0);
                dot(c, r0 + rh);
            }
            for r in r0..=r0 + rh {
                dot(c0, r);
                dot(c0 + rw, r);
            }
        }
        out
    }
}
