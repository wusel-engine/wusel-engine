// SPDX-License-Identifier: GPL-3.0-or-later

//! Work on decoded pictures that every look needs.

use crate::look::Image;

/// Bounding box of the visible pixels: left, top, right, bottom (the last two
/// just outside), relative to the picture's origin. `None` if it is empty.
pub fn bounds(image: &Image) -> Option<[i32; 4]> {
    let (w, h) = (image.width as usize, image.height as usize);
    let seen = |x: usize, y: usize| image.rgba[(y * w + x) * 4 + 3] > 0;
    let top = (0..h).find(|&y| (0..w).any(|x| seen(x, y)))?;
    let bottom = (0..h).rfind(|&y| (0..w).any(|x| seen(x, y)))? + 1;
    let left = (0..w).find(|&x| (top..bottom).any(|y| seen(x, y)))?;
    let right = (0..w).rfind(|&x| (top..bottom).any(|y| seen(x, y)))? + 1;
    let [ox, oy] = image.origin;
    Some([left as i32 - ox, top as i32 - oy, right as i32 - ox, bottom as i32 - oy])
}

/// Like [`bounds`], but without rows and columns that show only a few loose
/// pixels, such as a blade of grass: where the body of a building ends.
pub fn body(image: &Image) -> Option<[i32; 4]> {
    let (w, h) = (image.width as usize, image.height as usize);
    let seen = |x: usize, y: usize| image.rgba[(y * w + x) * 4 + 3] > 0;
    let row = |y: usize| (0..w).filter(|&x| seen(x, y)).count() * 12 > w;
    let column = |x: usize| (0..h).filter(|&y| seen(x, y)).count() * 12 > h;
    let (top, bottom) = ((0..h).find(|&y| row(y))?, (0..h).rfind(|&y| row(y))? + 1);
    let (left, right) = ((0..w).find(|&x| column(x))?, (0..w).rfind(|&x| column(x))? + 1);
    let [ox, oy] = image.origin;
    Some([left as i32 - ox, top as i32 - oy, right as i32 - ox, bottom as i32 - oy])
}

/// Is anything visible just below or around this point?
pub fn holds(image: &Image, [x, y]: [i32; 2]) -> bool {
    let [ox, oy] = image.origin;
    let seen = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && x < image.width as i32 && y < image.height as i32;
        inside && image.rgba[(y as usize * image.width as usize + x as usize) * 4 + 3] > 0
    };
    (0..12).any(|down| (-3..4).any(|side| seen(x + ox + side, y + oy + down)))
}

/// Where a flag can stand on a building: the middle of the roof, a little below
/// its highest point.
pub fn roof(image: &Image) -> Option<[i32; 2]> {
    let [_, top, _, bottom] = body(image)?;
    let w = image.width as usize;
    let y = (top + 10).min(bottom - 1) + image.origin[1];
    let row = image.rgba[y as usize * w * 4..][..w * 4].chunks_exact(4);
    let seen: Vec<usize> = row.enumerate().filter(|(_, p)| p[3] > 0).map(|(x, _)| x).collect();
    let middle = *seen.get(seen.len() / 2)?;
    Some([middle as i32 - image.origin[0], y - image.origin[1]])
}

/// Cuts off the empty border, so that a growing wall starts at its lower edge.
pub fn crop(image: &Image) -> Option<Image> {
    let [left, top, right, bottom] = bounds(image)?;
    let (x, y) = ((left + image.origin[0]) as usize, (top + image.origin[1]) as usize);
    let (w, h) = ((right - left) as usize, (bottom - top) as usize);
    let cut = |pixels: &[u8]| -> Vec<u8> {
        let row = |r| {
            let start = (r * image.width as usize + x) * 4;
            &pixels[start..start + w * 4]
        };
        (y..y + h).flat_map(row).copied().collect()
    };
    Some(Image {
        width: w as u32,
        height: h as u32,
        origin: [-left, -top],
        rgba: cut(&image.rgba),
        player: image.player.as_deref().map(cut),
    })
}

/// Brightness of a colour, 0-255.
pub fn brightness(p: &[u8]) -> u32 {
    (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8
}

fn mix(p: &mut [u8], to: [u32; 3], part: u32) {
    for (c, t) in p.iter_mut().zip(to) {
        *c = ((*c as u32 * (256 - part) + t * part) >> 8) as u8;
    }
}

/// Snow on everything that has sky above it: the upper edge of a tree and of
/// every branch that is brighter than what is above it.
pub fn snow(image: &mut Image) {
    let (w, h) = (image.width as usize, image.height as usize);
    let old = image.rgba.clone();
    let at = |x: usize, y: usize| &old[(y * w + x) * 4..][..4];
    let light = |x: usize, y: isize| -> u32 {
        // Outside is the bright sky, transparent as well.
        if y < 0 || at(x, y as usize)[3] < 128 { 255 } else { brightness(at(x, y as usize)) }
    };
    for x in 0..w {
        let mut cover = 0u32;
        for y in 0..h {
            let p = at(x, y);
            if p[3] < 128 {
                cover = 200;
                continue;
            }
            let here = brightness(p);
            let above = light(x, y as isize - 2);
            if here > above + 14 {
                cover = cover.max(150);
            }
            // Leaves become colder, their lit parts white.
            let white = [232, 240, 250].map(|c: u32| c * (200 + here.min(110) / 2) / 255);
            let part = cover.max((here * 5 / 4).min(120));
            let out = &mut image.rgba[(y * w + x) * 4..][..3];
            mix(out, white, part.min(235));
            cover = cover.saturating_sub(34);
        }
    }
}

/// Removes the colour of golden parts: a squad leader becomes a silver one.
pub fn silver(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        let [r, g, b] = [p[0] as i32, p[1] as i32, p[2] as i32];
        if r >= g && g > b && g * 10 > r * 6 && (r - b) * 10 > r * 3 {
            let l = brightness(p) * 9 / 8 + 12;
            mix(p, [l.min(255), (l + 4).min(255), (l + 12).min(255)], 230);
        }
    }
}

/// Cut stones in blue, from their darkest side to the light on their edges.
const GEMS: [(u32, [u32; 3]); 6] = [
    (0, [10, 16, 70]),
    (70, [20, 44, 140]),
    (120, [36, 96, 214]),
    (170, [92, 176, 255]),
    (215, [200, 236, 255]),
    (255, [255, 255, 255]),
];

/// Golden ore becomes gems; the baskets it lies in, straps, skin and hair stay as they are.
pub fn gems(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        let [r, g, b] = [p[0] as u32, p[1] as u32, p[2] as u32];
        let light = r.max(g);
        if light < 40 || g * 100 <= r * 85 || b * 100 >= light * 55 {
            continue;
        }
        let Some(n) = GEMS.iter().position(|step| light <= step.0) else { continue };
        let ((from, dark), (to, bright)) = (GEMS[n.max(1) - 1], GEMS[n.max(1)]);
        for c in 0..3 {
            p[c] = ((dark[c] * (to - light) + bright[c] * (light - from)) / (to - from)) as u8;
        }
    }
}

/// Dry leaves: everything green takes `to` as its lightest colour.
pub fn dry(image: &mut Image, to: [u32; 3]) {
    for p in image.rgba.chunks_exact_mut(4) {
        let [r, g, b] = [p[0] as i32, p[1] as i32, p[2] as i32];
        // Trunks and fruit stay as they are.
        let green = (g * 5 - r * 4).min((g - b) * 4).clamp(0, 256) as u32;
        let l = (brightness(p) * 2 + 20).min(255);
        mix(p, to.map(|c| c * l / 255), green.min(245));
    }
}

/// White fur: only the brightness stays, much lighter.
pub fn white(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        let l = (brightness(p) * 7 / 5 + 90).min(250);
        mix(p, [l, l, l * 31 / 32], 240);
    }
}

/// Takes the water out of a bucket: bluish pixels become dark wood.
pub fn empty_bucket(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        if p[3] > 0 && p[2] as i32 > p[0] as i32 + 8 {
            let l = brightness(p);
            [p[0], p[1], p[2]] = [30 + l / 5, 20 + l / 7, 12 + l / 9].map(|c| c.min(255) as u8);
        }
    }
}

/// Splits a picture that exists in several players' colours: pixels that
/// differ between `image` and `other` belong to the player. `white` is the
/// variant in white, or the brightest.
pub fn player_from_variants(image: &mut Image, other: &Image, white: &Image) {
    let shape = |i: &Image| (i.width, i.height, i.origin);
    let same = |i: &Image| shape(i) == shape(image);
    if !same(other) || !same(white) {
        return;
    }
    let mut player = vec![0; image.rgba.len()];
    let all = image.rgba.chunks_exact(4).zip(other.rgba.chunks_exact(4));
    for (((a, b), w), out) in all.zip(white.rgba.chunks_exact(4)).zip(player.chunks_exact_mut(4)) {
        let far = a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 24);
        if far && a[3] > 0 {
            let l = w[0].max(w[1]).max(w[2]);
            out.copy_from_slice(&[l, l, l, a[3]]);
        }
    }
    image.player = Some(player);
}

/// Lets a flag wave: the player's cloth moves up and down in columns, more so
/// far from the pole. `step`: 0-1.
pub fn wave(image: &mut Image, step: f32) {
    let Some(cloth) = image.player.clone() else { return };
    let (w, h) = (image.width as usize, image.height as usize);
    let old = image.rgba.clone();
    let is_cloth = |x: usize, y: usize| cloth[(y * w + x) * 4 + 3] > 0;
    let Some(pole) = (0..w).find(|&x| (0..h).any(|y| is_cloth(x, y))) else { return };
    let player = image.player.as_mut().expect("has a player layer");
    for x in pole..w {
        let far = (x - pole) as f32 / (w - pole) as f32;
        let phase = std::f32::consts::TAU * (step - far * 1.1);
        let lift = (phase.sin() * far.sqrt() * 4.5 - far * 3.0).round() as isize;
        // The slope of a fold is lit or in shade.
        let light = 1.0 + phase.cos() * 0.16 * far.sqrt();
        for y in 0..h {
            let i = (y * w + x) * 4;
            if is_cloth(x, y) {
                image.rgba[i..i + 4].fill(0);
                player[i..i + 4].fill(0);
            }
        }
        for y in 0..h {
            let (i, from) = ((y * w + x) * 4, y as isize + lift);
            if from < 0 || from as usize >= h || !is_cloth(x, from as usize) {
                continue;
            }
            let from = (from as usize * w + x) * 4;
            for n in 0..3 {
                image.rgba[i + n] = old[from + n];
                player[i + n] = (cloth[from + n] as f32 * light).min(255.0) as u8;
            }
            image.rgba[i + 3] = old[from + 3];
            player[i + 3] = cloth[from + 3];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, pixels: &[[u8; 4]]) -> Image {
        Image { width, height, origin: [1, 2], rgba: pixels.concat(), player: None }
    }

    #[test]
    fn crops_to_what_can_be_seen() {
        let (o, r) = ([0; 4], [200, 0, 0, 255]);
        let p = picture(3, 3, &[o, o, o, o, r, r, o, o, o]);
        assert_eq!(bounds(&p), Some([0, -1, 2, 0]));
        let c = crop(&p).unwrap();
        assert_eq!((c.width, c.height, c.origin), (2, 1, [0, 1]));
        assert_eq!(c.rgba, [r, r].concat());
        assert_eq!(bounds(&c), bounds(&p));
        assert_eq!(crop(&picture(1, 1, &[o])), None);
    }

    #[test]
    fn ore_becomes_gems_and_the_basket_stays() {
        // gold ore bright and dark, a strap, wicker, skin, black hair, nothing
        let stay = [[148, 134, 82, 255], [132, 81, 16, 255], [230, 180, 120, 255], [24, 24, 8, 255], [0; 4]];
        let ore = [[246, 230, 80, 255], [66, 65, 24, 255]];
        let mut p = picture(7, 1, &[&ore[..], &stay].concat());
        gems(&mut p);
        let now: Vec<_> = p.rgba.chunks(4).collect();
        for gem in &now[..2] {
            assert!(gem[2] > gem[1] && gem[1] > gem[0] || gem[2] == 255, "{gem:?}");
            assert_eq!(gem[3], 255);
        }
        assert!(now[0][0] > now[1][0] + 100, "light stays light");
        assert_eq!(now[2..].concat(), stay.concat());
    }

    #[test]
    fn finds_the_roof() {
        // A tower at the left of a wide yard.
        let pixel = |x: u32, y: u32| if y > 30 || (4..8).contains(&x) { [90, 80, 70, 255] } else { [0; 4] };
        let all: Vec<_> = (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).collect();
        let house = picture(40, 40, &all.iter().map(|&(x, y)| pixel(x, y)).collect::<Vec<_>>());
        let [x, y] = roof(&house).unwrap();
        assert_eq!([x, y], [6 - 1, body(&house).unwrap()[1] + 10]);
        assert!(holds(&house, [x, y]) && !holds(&house, [25, 5]));
        assert!(!holds(&house, [500, -500]));
    }

    #[test]
    fn finds_the_players_pixels() {
        let wood = [100, 60, 20, 255];
        let mut red = picture(3, 1, &[[240, 0, 0, 255], wood, [0; 4]]);
        let blue = picture(3, 1, &[[0, 0, 240, 255], wood, [0; 4]]);
        let white = picture(3, 1, &[[200, 210, 220, 255], wood, [0; 4]]);
        player_from_variants(&mut red, &blue, &white);
        assert_eq!(red.player.unwrap(), [[220, 220, 220, 255], [0; 4], [0; 4]].concat());
    }

    #[test]
    fn filters_keep_the_outline() {
        let (green, gold, blue) = ([20, 90, 20, 255], [200, 160, 40, 255], [40, 60, 200, 255]);
        let mut p = picture(2, 2, &[[0; 4], green, gold, blue]);
        let alpha = |p: &Image| p.rgba.chunks(4).map(|p| p[3]).collect::<Vec<_>>();
        let before = alpha(&p);
        for filter in [snow, silver, white, empty_bucket, |p: &mut Image| dry(p, [250, 220, 200])] {
            filter(&mut p);
            assert_eq!(alpha(&p), before);
        }
    }
}
