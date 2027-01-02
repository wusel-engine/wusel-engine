// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons that fingers get over the land, which have neither keys nor a second mouse button:
//! which ones there are, how large they are and where they go. Every game draws them with its own
//! frames and pictures; where it has none for a [`Symbol`], [`drawing`] makes one in its metal.

/// Left, top, width and height.
pub type Area = [i32; 4];

/// What a button is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// The match is computed a minute ahead.
    Minute,
    /// The land in its natural size.
    Zoom,
    /// What one finger does that is drawn over the land: moves it, or chooses with a box.
    Drag,
    /// Opens the three signals for allies, and closes them.
    Signals,
    Look,
    Attack,
    Help,
    /// Begins to write to the others in the match.
    Chat,
    /// One finger draws on the land, for allies.
    Draw,
}

/// What is to be seen on a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Symbol {
    /// An hourglass.
    Minute,
    /// A magnifying glass.
    Zoom,
    /// An open hand.
    Hand,
    /// Somebody in a box.
    Box,
    /// A horn.
    Signals,
    /// An eye.
    Look,
    /// Crossed swords.
    Attack,
    /// A shield.
    Help,
    /// What somebody says, in a bubble.
    Chat,
    /// A pencil.
    Draw,
}

impl Symbol {
    pub const ALL: [Self; 10] =
        [Self::Minute, Self::Zoom, Self::Hand, Self::Box, Self::Signals, Self::Look, Self::Attack, Self::Help, Self::Chat, Self::Draw];

    /// What stands below it, in the letters of the game: the same in all languages.
    pub fn note(self) -> &'static str {
        match self {
            Self::Minute => "+1",
            Self::Zoom => "1:1",
            _ => "",
        }
    }
}

/// One as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub key: Key,
    pub symbol: Symbol,
    /// In pixels of the window.
    pub at: Area,
    /// A finger rests on it: it is pressed down, and says its name.
    pub held: bool,
    /// What it stands for is on.
    pub lit: bool,
    pub name: String,
}

impl Button {
    /// The same in a view that begins at `x` and `y` and is drawn `k` times as large.
    pub fn within(mut self, [x, y]: [u32; 2], k: u32) -> Self {
        let k = k.max(1) as i32;
        let [left, top, w, h] = self.at;
        self.at = [(left - x as i32) / k, (top - y as i32) / k, w / k, h / k];
        self
    }
}

/// So wide are fingers, in millimetres.
pub const FINGER: f32 = 9.0;

/// Between two buttons, and between them and an edge: such a part of their width.
const GAP: i32 = 10;

/// Width and height of a button in a view of this size. `density`: pixels per millimetre, 0 if
/// nobody knows. `least`: so many pixels the game's own picture and frame need.
pub fn side(density: f32, (w, h): (f32, f32), least: f32) -> i32 {
    let finger = if density > 0.0 { FINGER * density } else { (h.min(1.6 * w) * 0.085).max(44.0) };
    // (five of them and the gaps fit into the narrowest view)
    finger.max(least).min(w / 5.7).max(1.0).ceil() as i32
}

/// Where they go: `row` in a row at the upper right, and `group` below them at the right edge, the
/// first one always at the same place, the others to its left when they are opened. `land`: the part
/// of the view that no panel covers.
pub fn places([x, y, w, h]: Area, side: i32, row: usize, group: usize) -> (Vec<Area>, Vec<Area>) {
    let gap = (side / GAP).max(2);
    let from_right = |n: usize| x + w - (n as i32 + 1) * (side + gap);
    let row = (0..row).rev().map(|n| [from_right(n), y + gap, side, side]).collect::<Vec<_>>();
    let above = if row.is_empty() { y + gap } else { y + side + 2 * gap };
    let top = (y + h * 36 / 100 - side / 2).max(above);
    let group = (0..group).map(|n| [from_right(n), top, side, side]).collect();
    (row, group)
}

/// The colours of a [`drawing`]: where the light falls, in between, in the shade, and the line
/// around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metal {
    pub light: [u8; 3],
    pub middle: [u8; 3],
    pub dark: [u8; 3],
    pub edge: [u8; 3],
}

/// A symbol as a small relief, the light from the upper left. Its width and height are `side`
/// pixels; four bytes for each.
pub fn drawing(symbol: Symbol, side: u32, metal: &Metal) -> Vec<u8> {
    const PARTS: u32 = 4;
    let pixel = 2.0 / side.max(1) as f32;
    let deep = (2.2 * pixel).max(0.09);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for at in (0..side * side).map(|n| (n % side, n / side)) {
        let mut sum = [0.0f32; 4];
        for part in 0..PARTS * PARTS {
            let of = |p: u32, part: u32| (p as f32 + (part as f32 + 0.5) / PARTS as f32) * pixel - 1.0;
            // (room for the line around it)
            let k = 1.0 + 1.6 * pixel;
            let (x, y) = (of(at.0, part % PARTS) * k, of(at.1, part / PARTS) * k);
            let d = shape(symbol, x, y);
            let color = if d <= 0.0 {
                let e = pixel / 2.0;
                let (dx, dy) = (shape(symbol, x + e, y) - shape(symbol, x - e, y), shape(symbol, x, y + e) - shape(symbol, x, y - e));
                let long = dx.hypot(dy).max(1e-6);
                // (its edges are round, the rest is flat and a little darker below)
                let round = (1.0 + d / deep).clamp(0.0, 1.0);
                let lit = -(0.6 * dx + 0.8 * dy) / long * round - 0.25 * y;
                let (to, part) = if lit > 0.0 { (metal.light, lit) } else { (metal.dark, -lit) };
                let part = part.min(1.0);
                std::array::from_fn(|i| f32::from(metal.middle[i]) * (1.0 - part) + f32::from(to[i]) * part)
            } else if d <= 1.4 * pixel {
                metal.edge.map(f32::from)
            } else {
                continue;
            };
            (0..3).for_each(|i| sum[i] += color[i]);
            sum[3] += 1.0;
        }
        let some = sum[3].max(1.0);
        out.extend([sum[0] / some, sum[1] / some, sum[2] / some, sum[3] * 255.0 / (PARTS * PARTS) as f32].map(|v| v.round() as u8));
    }
    out
}

/// Distance to the edge of a symbol, negative within. It goes from -1 to 1 both ways.
pub fn shape(symbol: Symbol, x: f32, y: f32) -> f32 {
    match symbol {
        Symbol::Minute => {
            let lids = slab(x, y.abs() - 0.84, 0.58, 0.1);
            // two glasses with their necks at each other
            let wide = 0.1 + 0.42 * (y.abs() / 0.6).clamp(0.0, 1.0).powf(0.8);
            let glass = (x.abs() - wide) * 0.8;
            let within = y.abs() - 0.78;
            let wall = (glass.abs() - 0.055).max(within);
            let below = (glass + 0.1).max(0.42 - y).max(within);
            let above = (glass + 0.1).max(-0.3 - y).max(y - 0.02);
            lids.min(wall).min(below).min(above)
        }
        Symbol::Zoom => {
            let ring = ((x + 0.24).hypot(y + 0.24) - 0.52).abs() - 0.11;
            let handle = line(x, y, [0.24, 0.24], [0.76, 0.76]) - 0.15;
            let glint = (((x + 0.24).hypot(y + 0.24) - 0.28).abs() - 0.05).max(x + 0.24).max(y + 0.24);
            ring.min(handle).min(glint)
        }
        Symbol::Hand => {
            let palm = slab(x + 0.04, y - 0.42, 0.42, 0.4);
            let finger = |at: f32, top: f32| line(x, y, [at, 0.2], [at * 1.12, top]) - 0.1;
            let thumb = line(x, y, [0.34, 0.6], [0.8, 0.12]) - 0.12;
            let fingers = [(-0.37, -0.52), (-0.13, -0.8), (0.12, -0.76), (0.34, -0.5)];
            fingers.into_iter().map(|(at, top)| finger(at, top)).fold(palm.min(thumb), f32::min)
        }
        Symbol::Box => {
            let line = slab(x, y, 0.88, 0.88).abs() - 0.07;
            let corners = line.max(0.42 - x.abs()).max(0.42 - y.abs());
            let head = x.hypot(y + 0.34) - 0.2;
            let body = (x.abs() - 0.16 - 0.2 * (y + 0.1)).max(-0.1 - y).max(y - 0.52) * 0.9;
            corners.min(head).min(body)
        }
        Symbol::Signals => {
            // bent, and wider and wider
            const STEPS: u8 = 24;
            let horn = (0..=STEPS).map(|n| {
                let t = f32::from(n) / f32::from(STEPS);
                let of = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
                (x - of(-0.86, -0.1, 0.56)).hypot(y - of(-0.12, 1.1, -0.32)) - (0.07 + 0.23 * t * t)
            });
            let bell = line(x, y, [0.24, -0.5], [0.86, -0.3]) - 0.09;
            horn.fold(bell, f32::min)
        }
        Symbol::Look => {
            let lens = x.hypot(y.abs() + 0.52) - 0.98;
            let hole = x.hypot(y) - 0.33;
            let pupil = x.hypot(y) - 0.18;
            lens.max(-hole).min(pupil)
        }
        Symbol::Attack => {
            let sword = |x: f32| {
                let blade = line(x, y, [-0.6, -0.62], [0.52, 0.5]) - 0.1;
                let guard = line(x, y, [0.12, 0.62], [0.64, 0.1]) - 0.08;
                let grip = line(x, y, [0.4, 0.38], [0.72, 0.7]) - 0.1;
                blade.min(guard).min(grip)
            };
            sword(x).min(sword(-x))
        }
        // with a cross
        Symbol::Help => {
            let side = (x.abs() + 0.35).hypot((y + 0.28).max(0.0)) - 1.02;
            let shield = side.max(-0.78 - y).max(x.abs() - 0.67);
            let cross = (x.abs() - 0.1).max((y + 0.12).abs() - 0.42).min(((y + 0.2).abs() - 0.1).max(x.abs() - 0.38));
            shield.max(-cross)
        }
        // with three lines in it
        Symbol::Chat => {
            let round = slab(x, y + 0.2, 0.62, 0.36) - 0.22;
            // (its tip, down to the left)
            let tip = line(x, y, [-0.34, 0.3], [-0.52, 0.78]) - 0.16 * (1.0 - (y - 0.3).clamp(0.0, 0.5));
            let row = |at: f32, to: f32| line(x, y, [-0.46, at], [to, at]) - 0.055;
            let words = row(-0.44, 0.46).min(row(-0.2, 0.46)).min(row(0.04, 0.1));
            round.min(tip).max(-words)
        }
        // its tip down to the left, and what it has drawn
        Symbol::Draw => {
            let (x0, y0) = (x + 0.7, y - 0.62);
            // (along it, from the tip on, and across)
            let (along, across) = ((x0 - y0) * std::f32::consts::FRAC_1_SQRT_2, ((x0 + y0) * std::f32::consts::FRAC_1_SQRT_2).abs());
            let wide = 0.06 + 0.2 * (along / 0.46).clamp(0.0, 1.0);
            let body = (across - wide).max(-along).max(along - 1.86) * 0.9;
            let ring = (along - 1.46).abs() - 0.055;
            let drawn = line(x, y, [-0.3, 0.8], [0.74, 0.8]) - 0.09;
            body.max(-ring).min(drawn)
        }
    }
}

/// Distance to a line.
pub fn line(x: f32, y: f32, [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (px, py, dx, dy) = (x - ax, y - ay, bx - ax, by - ay);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t)
}

/// Distance to a rectangle around the middle.
pub fn slab(x: f32, y: f32, w: f32, h: f32) -> f32 {
    let (dx, dy) = (x.abs() - w, y.abs() - h);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLD: Metal = Metal { light: [255, 240, 170], middle: [214, 160, 60], dark: [110, 66, 20], edge: [20, 12, 6] };

    /// They fill their pictures, their corners are empty, and they can be told apart.
    #[test]
    fn symbols() {
        let all = Symbol::ALL.map(|s| drawing(s, 48, &GOLD));
        for (i, a) in all.iter().enumerate() {
            let filled = a.chunks(4).filter(|p| p[3] > 128).count();
            assert!((500..1700).contains(&filled), "{:?}: {filled}", Symbol::ALL[i]);
            assert!(a[3] < 200 && a[a.len() - 1] < 200, "{:?}", Symbol::ALL[i]);
            for b in &all[i + 1..] {
                let other = a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a[3].abs_diff(b[3]) > 128).count();
                assert!(other > 250, "{:?}: {other}", Symbol::ALL[i]);
            }
        }
    }

    /// On phones and tablets, in whole views and small ones: wide enough, on the land, and not on
    /// each other.
    #[test]
    fn as_wide_as_a_finger() {
        let screens = [(2400, 1080, 15.7), (2000, 1200, 9.4), (1280, 720, 11.5), (2560, 1600, 11.8)];
        for (w, h, density) in screens {
            for land in [[0, 0, w, h], [0, 0, w / 2, h], [w / 2, h / 2, w / 2, h / 2], [250, 0, w - 250, h]] {
                let side = side(density, (land[2] as f32, land[3] as f32), 30.0);
                assert!(side as f32 >= FINGER * density, "{w}x{h} {land:?}: {side}");
                let (row, group) = places(land, side, 3, 5);
                let all: Vec<Area> = row.into_iter().chain(group).collect();
                for (n, a) in all.iter().enumerate() {
                    assert!(a[0] >= land[0] && a[1] >= land[1] && a[0] + a[2] <= land[0] + land[2] && a[1] + a[3] <= land[1] + land[3], "{land:?} {a:?}");
                    for b in &all[n + 1..] {
                        let apart = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                        assert!(apart, "{land:?}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn where_nobody_knows_how_large_the_screen_is() {
        assert_eq!(side(0.0, (1000.0, 400.0), 20.0), 44);
        assert_eq!(side(0.0, (1920.0, 1080.0), 20.0), 92);
        assert_eq!(side(0.0, (1000.0, 400.0), 60.0), 60);
    }
}
