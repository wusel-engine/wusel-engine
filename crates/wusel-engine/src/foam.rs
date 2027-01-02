// SPDX-License-Identifier: GPL-3.0-or-later

//! The foam on the sea of Settlers IV: how far its pictures reach, so that none lies beyond the edge of the map, and
//! soft sides for them. Each was cut out of a larger picture of the sea, and where foam lies at a side of it, it
//! ends in a straight line. In the HD graphics that is easy to see.

use crate::landscape::{TILE_H, TILE_W, point_pos};
use wusel_formats_hd::sprites::Sprite;

/// The pictures of all nine kinds of foam, one behind the other in the set of the land's objects.
const PICTURES: std::ops::Range<usize> = 1742..1850;

/// How far the pictures of each kind (`objects::WAVE_JOBS`) reach from their place: left, top, right, bottom.
const REACH: [[f32; 4]; 9] = [
    [-107.0, -49.0, 104.0, 47.0],
    [-55.0, -31.0, 63.0, 33.0],
    [-45.0, -27.0, 52.0, 33.0],
    [-45.0, -31.0, 53.0, 25.0],
    [-23.0, -9.0, 27.0, 11.0],
    [-10.0, -5.0, 16.0, 6.0],
    [-25.0, -10.0, 25.0, 10.0],
    [-25.0, -10.0, 25.0, 10.0],
    [-25.0, -10.0, 25.0, 10.0],
];

/// Over so many pixels of the game the foam fades away at the sides of its picture.
const SOFT: f32 = 12.0;

/// This picture is one of them.
pub(crate) fn is(set: u32, image: usize) -> bool {
    set == crate::objects::OBJECTS_SET && PICTURES.contains(&image)
}

/// The foam of this kind at a cell of a map, moved by `shift`, lies on the map as a whole.
pub(crate) fn within(kind: usize, (x, y): (i32, i32), shift: [f32; 2], [width, height]: [i32; 2]) -> bool {
    let (Some(reach), true) = (REACH.get(kind), x >= 0 && y >= 0) else { return false };
    let at = point_pos(x as u32, y as u32, 0);
    let [left, right] = [reach[0], reach[2]].map(|r| at[0] + shift[0] + r);
    let [top, bottom] = [reach[1], reach[3]].map(|r| at[1] + shift[1] + r);
    // (each row of the land begins half a cell further left than the one above it)
    let begins = |y: f32| -y / TILE_H * 0.5 * TILE_W;
    let wide = (width - 1) as f32 * TILE_W;
    top >= 0.0 && bottom <= (height - 1) as f32 * TILE_H && left >= begins(top) && right <= begins(bottom) + wide
}

/// Lets what there is in a picture fade away towards its sides. `detail`: its pixels for one of the game.
pub(crate) fn soften(rgba: &mut [u8], width: usize, detail: f32) {
    if width == 0 {
        return;
    }
    let (mut across, mut down) = (None, None);
    let wider = |of: &mut Option<(usize, usize)>, n: usize| {
        let (first, last) = of.unwrap_or((n, n));
        *of = Some((first.min(n), last.max(n)));
    };
    for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0) {
        wider(&mut across, i % width);
        wider(&mut down, i / width);
    }
    let (Some(across), Some(down)) = (across, down) else { return };
    let share = |n: usize, (first, last): (usize, usize)| {
        let over = ((last - first + 1) as f32 / 5.0).min(SOFT * detail);
        let t = ((n - first).min(last - n) as f32 + 1.0) / (over + 1.0);
        let t = t.min(1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for (i, p) in rgba.chunks_exact_mut(4).enumerate().filter(|(_, p)| p[3] > 0) {
        p[3] = (f32::from(p[3]) * share(i % width, across) * share(i / width, down)).round() as u8;
    }
}

/// The same for one of the HD graphics, with `levels` sizes.
pub(crate) fn soft(foam: &Sprite, levels: u32) -> wusel_formats_hd::Result<Sprite> {
    let mut p = foam.picture(None)?;
    soften(&mut p.rgba, p.width as usize, foam.place.detail);
    Ok(Sprite::made(&p, levels, foam.place))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{OBJECTS_SET, WAVE_JOBS, wave_job};
    use wusel_formats::gfx::GfxFile;

    #[test]
    fn none_beyond_the_edge_of_the_map() {
        for [w, h] in [[64, 64], [128, 40]] {
            let mut many = 0;
            for (x, y, ground) in (0..h).flat_map(|y| (0..w).flat_map(move |x| (1..=7).map(move |g| (x, y, g)))) {
                let Some((job, shift)) = wave_job(x, y, [w, h], ground) else { continue };
                let reach = REACH[WAVE_JOBS.iter().position(|j| *j == job).unwrap()];
                let at = point_pos(x as u32, y as u32, 0);
                // each corner of the picture as a point of the map
                for (right, down) in [(0, 1), (2, 1), (0, 3), (2, 3)] {
                    let [px, py] = [at[0] + shift[0] + reach[right], at[1] + shift[1] + reach[down]];
                    let row = py / TILE_H;
                    let column = px / TILE_W + row / 2.0;
                    let inside = |v: f32, size: i32| (-0.001..=size as f32 - 0.999).contains(&v);
                    assert!(inside(row, h) && inside(column, w), "{x} {y}, ground {ground}: {column} {row} of {w} {h}");
                }
                many += 1;
            }
            assert!(many > 50, "{many} on {w} {h}");
        }
    }

    #[test]
    fn close_to_the_edge_there_is_small_foam() {
        let size = [64, 64];
        // (32 is the middle)
        assert!((0..9).all(|kind| within(kind, (32, 32), [0.0; 2], size)));
        let fits = |x: i32| (0..9).filter(|&kind| within(kind, (x, 32), [0.0; 2], size)).count();
        assert_eq!([0, 63].map(fits), [0; 2]);
        assert!(fits(2) > 0 && fits(2) < 9 && fits(8) == 9);
        assert!(!within(0, (32, 2), [0.0; 2], size) && within(5, (32, 2), [0.0; 2], size));
        assert!(!within(0, (32, 61), [0.0; 2], size) && within(5, (32, 61), [0.0; 2], size));
    }

    #[test]
    fn foam_ends_softly() {
        // foam up to all sides of a picture that has an empty rim
        let (w, h) = (60, 40);
        let inside = |x: usize, y: usize| (2..w - 2).contains(&x) && (2..h - 2).contains(&y);
        let mut p: Vec<u8> = (0..w * h).flat_map(|i| [200, 220, 240, if inside(i % w, i / w) { 255 } else { 0 }]).collect();
        soften(&mut p, w, 1.0);
        let alpha = |x: usize, y: usize| p[(y * w + x) * 4 + 3];
        assert_eq!(alpha(w / 2, h / 2), 255);
        assert!([(2, 20), (w - 3, 20), (30, 2), (30, h - 3)].iter().all(|&(x, y)| alpha(x, y) < 20));
        assert!((2..w / 2).all(|x| alpha(x, 20) >= alpha(x - 1, 20)), "more and more of it");
        assert!((3..w - 2).all(|x| alpha(x, 20).abs_diff(alpha(x - 1, 20)) < 50), "no step");
        assert!(p.chunks_exact(4).all(|c| c[..3] == [200, 220, 240]));
        // nothing is nothing
        let mut none = vec![0; 64];
        soften(&mut none, 4, 1.0);
        soften(&mut none, 0, 1.0);
        assert_eq!(none, [0; 64]);
    }

    /// Needs the game.
    #[test]
    fn numbers_are_those_of_the_game() {
        let Some(root) = wusel_formats::install::find() else { return };
        let gfx = GfxFile::open(&wusel_formats::install::resolve(&root.join("Gfx")), OBJECTS_SET).unwrap();
        let mut all = Vec::new();
        for (job, reach) in WAVE_JOBS.into_iter().zip(REACH) {
            let images: Vec<usize> = (0..gfx.frame_count(job, 0)).filter_map(|n| gfx.frame(job, 0, n)).collect();
            for &image in &images {
                let p = gfx.image_for(image, 0).unwrap();
                let [l, t] = [p.left, p.top].map(|v| -v as f32);
                let own = [l, t, l + p.width as f32, t + p.height as f32];
                assert!(own[0] >= reach[0] && own[1] >= reach[1] && own[2] <= reach[2] && own[3] <= reach[3], "{job}: {own:?}");
            }
            all.extend(images);
        }
        all.sort_unstable();
        assert_eq!(all, PICTURES.collect::<Vec<_>>());
    }
}
