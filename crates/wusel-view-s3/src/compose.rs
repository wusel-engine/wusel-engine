// SPDX-License-Identifier: GPL-3.0-or-later

//! One picture made from the parts of a thing, for menus: with it the interface shows the same
//! building, settler or good as the map, whichever look that comes from.

use crate::look::{Image, Look, Part, Parts};
use wusel_drawings::small::{self, Spell};
use wusel_formats_s3::picture::Picture;

/// Pixels fainter than this do not count when the size of a thing is measured.
const FAINT: u8 = 24;
/// How much larger than in the files a picture may become.
const LARGEST: f32 = 1.35;

/// The button of a miracle that The Settlers III does not have, by its name in the rules.
pub fn miracle(name: &str, height: u32) -> Option<Picture> {
    let button = small::spell(Spell::named(name)?, height)?.1.frame(0, 0).body.pixels;
    Some(Picture { width: button.width, height: button.height, rgba: button.rgba, ..Picture::default() })
}

struct Layer<'a> {
    part: &'a Part,
    image: Image,
    /// The part's top left corner and the size of its pixels in land pixels.
    corner: [f32; 2],
    /// Rows above this one are not visible.
    first: u32,
}

/// The parts, without shadows, as one picture of exactly `width` x `height` pixels: as large as
/// fits, in the middle. `None` if there is nothing to be seen.
pub fn fitted(look: &dyn Look, parts: &Parts, color: [u8; 3], width: u32, height: u32) -> Option<Picture> {
    let mut layers = Vec::new();
    for part in parts.list.iter().filter(|p| !p.shadow && p.alpha > 0.0 && p.scale > 0.0) {
        let Some(image) = look.image(part.picture).filter(|i| i.width > 0 && i.height > 0) else { continue };
        let corner = [0, 1].map(|a| part.at[a] - image.origin[a] as f32 * part.scale);
        let first = (image.height as f32 * (1.0 - part.visible)).round() as u32;
        let color = part.player_color.unwrap_or(color);
        let image = in_color(image, color, part.tint);
        layers.push(Layer { part, image, corner, first });
    }
    let bounds = layers.iter().filter_map(bounds).reduce(|a, b| {
        [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
    })?;
    let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
    let finest = layers.iter().map(|l| l.part.scale).fold(f32::MAX, f32::min);
    let zoom = (width as f32 / w).min(height as f32 / h).min(LARGEST / finest);
    // Land pixels per pixel of the result, and where its corner is.
    let step = 1.0 / zoom;
    let left = bounds[0] - (width as f32 * step - w) / 2.0;
    let top = bounds[1] - (height as f32 * step - h) / 2.0;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let from = [left + x as f32 * step, top + y as f32 * step];
            // Premultiplied.
            let mut all = [0.0f32; 4];
            for layer in &layers {
                let over = layer.average(from, step);
                let below = 1.0 - over[3];
                for (a, o) in all.iter_mut().zip(over) {
                    *a = *a * below + o;
                }
            }
            let alpha = all[3];
            if alpha < 1.0 / 255.0 {
                rgba.extend([0; 4]);
            } else {
                rgba.extend([0, 1, 2].map(|c| (all[c] / alpha).round().clamp(0.0, 255.0) as u8));
                rgba.push((alpha * 255.0).round().min(255.0) as u8);
            }
        }
    }
    Some(Picture { width, height, rgba, ..Picture::default() })
}

/// Width of the dark rim around the buildings on the buttons of the menus.
const RIM: u32 = 2;

/// The same as the game makes its buttons for buildings: small and crisp, without half
/// transparent pixels, in a black rim.
pub fn on_button(look: &dyn Look, parts: &Parts, color: [u8; 3], width: u32, height: u32) -> Option<Picture> {
    let small = fitted(look, parts, color, width.checked_sub(2 * RIM)?, height.checked_sub(2 * RIM)?)?;
    let (w, h) = (small.width as i32, small.height as i32);
    let any = |x: i32, y: i32| -> Option<&[u8]> {
        let inside = (0..w).contains(&x) && (0..h).contains(&y);
        inside.then(|| &small.rgba[((y * w + x) * 4) as usize..][..4]).filter(|p| p[3] >= 128)
    };
    // Crumbs that lie around the house are left out.
    let solid = |x: i32, y: i32| {
        let others = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).filter(|&(a, b)| any(x + a, y + b).is_some());
        any(x, y).filter(|_| others.count() > 2)
    };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let rim = RIM as i32;
    for (y, x) in (-rim..h + rim).flat_map(|y| (-rim..w + rim).map(move |x| (y, x))) {
        if let Some(p) = solid(x, y) {
            let around: Vec<_> = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(|(a, b)| solid(x + a, y + b)).collect();
            let sharp = |c: usize| {
                let own = p[c] as i32;
                let mean = around.iter().map(|q| q[c] as i32).sum::<i32>() / around.len().max(1) as i32;
                (own + if around.is_empty() { 0 } else { (own - mean) / 2 }).clamp(0, 255) as u8
            };
            rgba.extend([sharp(0), sharp(1), sharp(2), 255]);
        } else {
            let near = |(a, b): (i32, i32)| a * a + b * b <= rim * rim && solid(x + a, y + b).is_some();
            let dark = (-rim..=rim).flat_map(|b| (-rim..=rim).map(move |a| (a, b))).any(near);
            rgba.extend([0, 0, 0, if dark { 255 } else { 0 }]);
        }
    }
    Some(Picture { width, height, rgba, ..Picture::default() })
}

fn in_color(mut image: Image, color: [u8; 3], tint: [u8; 3]) -> Image {
    if let Some(player) = image.player.take() {
        for (p, over) in image.rgba.chunks_exact_mut(4).zip(player.chunks_exact(4)) {
            let a = over[3] as u32;
            for c in 0..3 {
                let own = over[c] as u32 * color[c] as u32 / 255;
                p[c] = ((p[c] as u32 * (255 - a) + own * a) / 255) as u8;
            }
            p[3] = p[3].max(over[3]);
        }
    }
    if tint != [255; 3] {
        for p in image.rgba.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] = (p[c] as u32 * tint[c] as u32 / 255) as u8;
            }
        }
    }
    image
}

/// Left, top, right and bottom of what is to be seen of a part.
fn bounds(layer: &Layer) -> Option<[f32; 4]> {
    let mut found: Option<[u32; 4]> = None;
    for y in layer.first..layer.image.height {
        for x in 0..layer.image.width {
            if layer.image.rgba[((y * layer.image.width + x) * 4 + 3) as usize] < FAINT {
                continue;
            }
            let f = found.get_or_insert([x, y, x + 1, y + 1]);
            *f = [f[0].min(x), f[1].min(y), f[2].max(x + 1), f[3].max(y + 1)];
        }
    }
    let [cx, cy] = layer.corner;
    let s = layer.part.scale;
    found.map(|[l, t, r, b]| [cx + l as f32 * s, cy + t as f32 * s, cx + r as f32 * s, cy + b as f32 * s])
}

impl Layer<'_> {
    /// The mean colour of a square of the land, `size` wide; premultiplied, alpha 0 to 1.
    fn average(&self, from: [f32; 2], size: f32) -> [f32; 4] {
        let image = &self.image;
        // In the picture's own pixels.
        let s = self.part.scale;
        let [x0, y0] = [0, 1].map(|a| (from[a] - self.corner[a]) / s);
        let [x1, y1] = [x0 + size / s, y0 + size / s];
        let mut sum = [0.0f32; 4];
        let rows = (y0.floor().max(self.first as f32) as u32)..(y1.ceil().clamp(0.0, image.height as f32) as u32);
        for y in rows {
            let high = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).max(0.0);
            let columns = (x0.floor().max(0.0) as u32)..(x1.ceil().clamp(0.0, image.width as f32) as u32);
            for x in columns {
                let wide = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).max(0.0);
                let at = ((y * image.width + x) * 4) as usize;
                let p = &image.rgba[at..at + 4];
                let weight = high * wide * p[3] as f32 / 255.0;
                for c in 0..3 {
                    sum[c] += p[c] as f32 * weight;
                }
                sum[3] += weight;
            }
        }
        let area = (x1 - x0) * (y1 - y0);
        sum.map(|v| v / area * self.part.alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::PictureId;

    /// Every picture is a square of its number's size, with a frame of nothing around it; the
    /// right half is the player's.
    struct Squares;

    impl Look for Squares {
        fn name(&self) -> &str {
            "squares"
        }
        fn image(&self, picture: PictureId) -> Option<Image> {
            let n = picture.0 as u32 + 4;
            let inside = |v: u32| (2..n - 2).contains(&v);
            let all = || (0..n).flat_map(move |y| (0..n).map(move |x| (x, y)));
            let rgba = all().flat_map(|(x, y)| [200, 100, 50, if inside(x) && inside(y) { 255 } else { 0 }]);
            let player = all().flat_map(|(x, y)| [255, 255, 255, if inside(x) && inside(y) && x >= n / 2 { 255 } else { 0 }]);
            Some(Image { width: n, height: n, origin: [0, 0], rgba: rgba.collect(), player: Some(player.collect()) })
        }
    }

    #[test]
    fn fills_the_place_and_keeps_the_middle() {
        let mut parts = Parts::default();
        parts.shadow(PictureId(400));
        parts.push(PictureId(40));
        let p = fitted(&Squares, &parts, [0, 0, 255], 30, 20).expect("a picture");
        assert_eq!((p.width, p.height, p.rgba.len()), (30, 20, 2400));
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&p.rgba[(y * 30 + x) * 4..][..4]).expect("four");
        assert_eq!(at(2, 10), [0; 4]);
        assert_eq!(at(7, 10), [200, 100, 50, 255]);
        assert_eq!(at(22, 10), [0, 0, 255, 255]);
        assert_eq!(at(28, 10), [0; 4]);
        assert_eq!(at(7, 0)[3], 255);
        assert_eq!(at(7, 19)[3], 255);
    }

    #[test]
    fn a_button_has_a_dark_rim() {
        let mut parts = Parts::default();
        parts.push(PictureId(40));
        let p = on_button(&Squares, &parts, [0, 0, 255], 34, 24).expect("a picture");
        assert_eq!((p.width, p.height, p.rgba.len()), (34, 24, 34 * 24 * 4));
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&p.rgba[(y * 34 + x) * 4..][..4]).expect("four");
        // The square is 20 wide in the middle.
        assert_eq!([at(4, 12), at(5, 12), at(6, 12), at(7, 12)], [[0; 4], [0, 0, 0, 255], [0, 0, 0, 255], [200, 100, 50, 255]]);
        assert_eq!([at(26, 12), at(27, 12), at(28, 12), at(29, 12)], [[0, 0, 255, 255], [0, 0, 0, 255], [0, 0, 0, 255], [0; 4]]);
        assert_eq!([at(12, 0), at(12, 1), at(12, 23)], [[0, 0, 0, 255]; 3]);
        assert!(p.rgba.chunks(4).all(|p| p[3] == 0 || p[3] == 255));
        assert!(on_button(&Squares, &parts, [0; 3], 3, 40).is_none());
    }

    #[test]
    fn small_things_stay_small() {
        let mut parts = Parts::default();
        parts.push(PictureId(4));
        let p = fitted(&Squares, &parts, [0; 3], 40, 40).expect("a picture");
        let seen = p.rgba.chunks(4).filter(|p| p[3] > 128).count();
        assert!((16..50).contains(&seen), "{seen}");
        assert!(fitted(&Squares, &Parts::default(), [0; 3], 40, 40).is_none());
    }
}
