// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody has circled on the picture of a report: drawn into it, and in numbers.

use wusel_input::draw::Image;
pub use wusel_menu::Ring;

const COLOR: [u8; 3] = [226, 58, 44];

/// The picture with these lines on it.
pub fn on(i: &Image, all: &[Ring]) -> Image {
    let mut out = i.clone();
    let half = (i.h.min(i.w) as f32 / 400.0).max(1.25);
    // (a dark edge, so that they are seen on red roofs, too)
    for (half, color) in [(half * 1.9, [0; 3]), (half, COLOR)] {
        for line in all.iter().flat_map(|r| r.windows(2)) {
            let place = |p: (f32, f32)| (p.0 * i.w as f32, p.1 * i.h as f32);
            stroke(&mut out, place(line[0]), place(line[1]), half, color);
        }
    }
    out
}

/// A line with round ends, `half` its width.
fn stroke(i: &mut Image, a: (f32, f32), b: (f32, f32), half: f32, color: [u8; 3]) {
    let span = |a: f32, b: f32, most: u32| {
        let (from, to) = ((a.min(b) - half).floor().max(0.0), (a.max(b) + half).ceil().max(0.0));
        from as u32..(to as u32).min(most)
    };
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = (dx * dx + dy * dy).max(1e-6);
    for y in span(a.1, b.1, i.h) {
        for x in span(a.0, b.0, i.w) {
            let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
            if (px - t * dx).hypot(py - t * dy) <= half {
                let at = ((y * i.w + x) * 4) as usize;
                i.rgba[at..at + 3].copy_from_slice(&color);
            }
        }
    }
}

/// Left, top, right and bottom of each, in hundredths of the picture: `40 30 52 38, …`.
pub fn places(all: &[Ring]) -> Option<String> {
    let of = |r: &Ring| {
        let least = |f: fn(&(f32, f32)) -> f32| r.iter().map(f).fold(1.0, f32::min);
        let most = |f: fn(&(f32, f32)) -> f32| r.iter().map(f).fold(0.0, f32::max);
        [least(|p| p.0), least(|p| p.1), most(|p| p.0), most(|p| p.1)].map(|n| format!("{:.0}", n * 100.0)).join(" ")
    };
    let all: Vec<String> = all.iter().filter(|r| !r.is_empty()).map(of).collect();
    (!all.is_empty()).then(|| all.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_where_it_was_drawn() {
        let i = Image { w: 400, h: 200, rgba: vec![90; 400 * 200 * 4] };
        let ring = vec![(0.25, 0.5), (0.75, 0.5)];
        let o = on(&i, std::slice::from_ref(&ring));
        let at = |x: usize, y: usize| [0, 1, 2].map(|n| o.rgba[(y * 400 + x) * 4 + n]);
        assert_eq!((at(200, 100), at(200, 80), at(50, 100), at(350, 100)), (COLOR, [90; 3], [90; 3], [90; 3]));
        assert_eq!(on(&i, &[]).rgba, i.rgba);
        // also over the edge
        on(&i, &[vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]]);
        assert_eq!(places(&[ring, vec![(0.1, 0.9), (0.2, 0.8)]]).as_deref(), Some("25 50 75 50, 10 80 20 90"));
        assert_eq!(places(&[]), None);
    }
}
