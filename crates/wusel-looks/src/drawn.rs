// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pictures of our own for goods that the other game does not have.
//! They are described by a few strokes and painted at run time; replace them
//! by better drawings when there are some.

use crate::look::Image;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Drawing {
    Tongs,
    Crucible,
    Cleaver,
    RollingPin,
    Boat,
    /// A piece of a jetty, which goes on in any direction.
    Jetty,
}

impl Drawing {
    pub const ALL: [Self; 6] =
        [Self::Tongs, Self::Crucible, Self::Cleaver, Self::RollingPin, Self::Boat, Self::Jetty];
}

type Point = [f32; 2];

/// A thick line with round ends, lit from the upper left.
struct Stroke {
    from: Point,
    to: Point,
    /// Radius at both ends.
    radius: [f32; 2],
    color: [u8; 3],
}

const fn stroke(from: Point, to: Point, radius: [f32; 2], color: [u8; 3]) -> Stroke {
    Stroke { from, to, radius, color }
}

const IRON: [u8; 3] = [126, 128, 140];
const DARK_IRON: [u8; 3] = [66, 66, 76];
const STEEL: [u8; 3] = [178, 186, 200];
const WOOD: [u8; 3] = [168, 112, 60];
const LIGHT_WOOD: [u8; 3] = [204, 156, 96];
const DARK_WOOD: [u8; 3] = [104, 66, 36];

/// Width and height of the drawings; the origin is in the middle of the lower
/// third, as in the piles of goods.
const SIZE: [usize; 2] = [46, 34];
const ORIGIN: [i32; 2] = [23, 22];

fn strokes(what: Drawing) -> Vec<Stroke> {
    match what {
        // Two crossed legs with bent jaws.
        Drawing::Tongs => vec![
            stroke([8.0, 25.0], [26.0, 14.0], [1.5, 1.8], IRON),
            stroke([26.0, 14.0], [36.0, 13.0], [1.9, 1.7], IRON),
            stroke([36.0, 13.0], [39.0, 9.0], [1.7, 1.3], IRON),
            stroke([12.0, 28.0], [26.0, 11.0], [1.5, 1.8], STEEL),
            stroke([26.0, 11.0], [33.0, 6.0], [1.9, 1.7], STEEL),
            stroke([33.0, 6.0], [38.0, 6.5], [1.7, 1.3], STEEL),
            stroke([25.5, 13.0], [26.5, 13.0], [2.4, 2.4], DARK_IRON),
        ],
        // A flat pan with a handle on each side; its inside is dark.
        Drawing::Crucible => vec![
            stroke([7.0, 17.0], [12.0, 18.0], [1.8, 1.8], IRON),
            stroke([34.0, 18.0], [39.0, 17.0], [1.8, 1.8], IRON),
            stroke([17.0, 21.0], [29.0, 21.0], [6.5, 6.5], IRON),
            stroke([14.0, 17.5], [32.0, 17.5], [3.6, 3.6], STEEL),
            stroke([15.5, 17.8], [30.5, 17.8], [2.5, 2.5], [44, 38, 40]),
        ],
        // A broad blade: strokes side by side, the edge brighter.
        Drawing::Cleaver => vec![
            stroke([7.0, 27.0], [17.0, 20.5], [2.4, 2.2], WOOD),
            stroke([19.0, 17.0], [33.0, 8.0], [3.4, 3.4], IRON),
            stroke([20.5, 19.5], [34.5, 10.5], [3.4, 3.4], IRON),
            stroke([22.0, 22.0], [36.0, 13.0], [2.4, 2.4], STEEL),
        ],
        Drawing::RollingPin => vec![
            stroke([7.0, 26.0], [39.0, 9.0], [1.9, 1.9], DARK_WOOD),
            stroke([13.5, 22.5], [32.5, 12.5], [4.6, 4.6], LIGHT_WOOD),
        ],
        // Hull, dark inside, two benches.
        Drawing::Boat => vec![
            stroke([10.0, 21.0], [36.0, 17.0], [6.2, 5.4], DARK_WOOD),
            stroke([4.5, 17.5], [11.0, 20.0], [1.8, 5.0], DARK_WOOD),
            stroke([42.0, 12.0], [35.0, 16.5], [1.6, 4.8], DARK_WOOD),
            stroke([9.0, 18.0], [37.0, 14.0], [4.6, 4.0], WOOD),
            stroke([11.0, 18.0], [35.0, 14.6], [3.0, 2.6], [58, 38, 24]),
            stroke([18.0, 14.5], [18.5, 19.0], [1.2, 1.2], LIGHT_WOOD),
            stroke([28.0, 13.0], [28.5, 17.5], [1.2, 1.2], LIGHT_WOOD),
        ],
        Drawing::Jetty => jetty(),
    }
}

/// Planks on two beams, between two posts.
fn jetty() -> Vec<Stroke> {
    const FRESH: [u8; 3] = [186, 134, 78];
    const GREY: [u8; 3] = [150, 112, 72];
    // Half the length of each plank: the outer ones are shorter.
    const PLANKS: [(f32, [u8; 3]); 7] = [
        (4.5, FRESH),
        (6.5, LIGHT_WOOD),
        (8.0, WOOD),
        (8.5, LIGHT_WOOD),
        (8.0, GREY),
        (6.5, LIGHT_WOOD),
        (4.5, WOOD),
    ];
    let mut all = vec![
        stroke([8.0, 24.0], [35.0, 12.0], [1.6, 1.6], DARK_WOOD),
        stroke([13.0, 28.0], [40.0, 16.0], [1.6, 1.6], DARK_WOOD),
    ];
    all.extend(PLANKS.iter().enumerate().map(|(n, &(half, color))| {
        let (x, y) = (9.0 + n as f32 * 4.9, 24.6 - n as f32 * 1.55);
        let (dx, dy) = (half * 0.86, half * 0.62);
        stroke([x - dx, y - dy], [x + dx, y + dy], [2.0, 2.0], color)
    }));
    for (x, y) in [(7.0, 20.0), (39.0, 20.5)] {
        all.push(stroke([x, y + 3.0], [x, y - 5.0], [1.9, 1.7], DARK_WOOD));
        all.push(stroke([x - 0.3, y - 5.6], [x + 0.3, y - 5.6], [1.5, 1.5], LIGHT_WOOD));
    }
    all
}

/// How far inside a stroke a point is (negative: outside), and its light.
fn depth(s: &Stroke, p: Point) -> (f32, f32) {
    let (dx, dy) = (s.to[0] - s.from[0], s.to[1] - s.from[1]);
    let along = ((p[0] - s.from[0]) * dx + (p[1] - s.from[1]) * dy) / (dx * dx + dy * dy);
    let along = along.clamp(0.0, 1.0);
    let radius = s.radius[0] + (s.radius[1] - s.radius[0]) * along;
    let (ox, oy) = (p[0] - s.from[0] - dx * along, p[1] - s.from[1] - dy * along);
    // Round like a stick: bright above, dark below.
    let light = 1.0 - (ox * 0.35 + oy * 0.94) / radius * 0.45;
    (radius - (ox * ox + oy * oy).sqrt(), light)
}

/// Paints a drawing, or its shadow, which falls to the lower right.
pub fn paint(what: Drawing, shadow: Option<u8>) -> Image {
    const FINE: usize = 4;
    let strokes = strokes(what);
    let mut rgba = Vec::with_capacity(SIZE[0] * SIZE[1] * 4);
    for i in 0..SIZE[0] * SIZE[1] {
        let (x, y) = ((i % SIZE[0]) as f32, (i / SIZE[0]) as f32);
        let (mut color, mut hits) = ([0.0; 3], 0.0);
        for n in 0..FINE * FINE {
            let sub = |k: usize| (k as f32 + 0.5) / FINE as f32;
            let mut p = [x + sub(n % FINE), y + sub(n / FINE)];
            if shadow.is_some() {
                p = [p[0] - 2.5, p[1] - 2.0];
            }
            let hit = strokes.iter().rev().map(|s| (depth(s, p), s)).find(|h| h.0.0 > 0.0);
            if let Some(((inside, light), s)) = hit {
                // A dark outline, as pictures of that time have.
                let light = if inside < 0.6 { light * 0.55 } else { light };
                for c in 0..3 {
                    color[c] += (s.color[c] as f32 * light).min(255.0);
                }
                hits += 1.0;
            }
        }
        let cover = hits / (FINE * FINE) as f32;
        rgba.extend(match shadow {
            Some(dark) => [0, 0, 0, (cover * dark as f32) as u8],
            None => {
                let c = color.map(|c| if hits > 0.0 { (c / hits) as u8 } else { 0 });
                [c[0], c[1], c[2], (cover * 255.0) as u8]
            }
        });
    }
    Image { width: SIZE[0] as u32, height: SIZE[1] as u32, origin: ORIGIN, rgba, player: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::bounds;

    #[test]
    fn drawings_fill_their_frame_without_touching_it() {
        for what in Drawing::ALL {
            let [left, top, right, bottom] = bounds(&paint(what, None)).unwrap();
            assert!(right - left > 24 && bottom - top > 10, "{what:?}");
            assert!(left > -ORIGIN[0] && right < SIZE[0] as i32 - ORIGIN[0], "{what:?}");
            assert!(top > -ORIGIN[1] && bottom < SIZE[1] as i32 - ORIGIN[1], "{what:?}");
            let shadow = paint(what, Some(80));
            assert!(shadow.rgba.chunks(4).all(|p| p[3] <= 80));
        }
    }
}
