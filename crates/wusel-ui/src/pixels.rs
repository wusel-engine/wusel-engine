//! Pixels made ready for the card: multiplied with their alpha, and smaller
//! and smaller versions of a picture.

use crate::files::Large;
use std::sync::LazyLock;

pub fn decode(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The way back is looked up: this is done for every pixel of every picture
/// when the menu opens.
pub fn encode(c: f32) -> u8 {
    static ALL: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let code = |c: f32| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (0..=u16::MAX).map(|n| (code(f32::from(n) / 65535.0) * 255.0).round() as u8).collect()
    });
    // (a number that is too large for u16 becomes the largest)
    ALL[usize::from((c * 65535.0 + 0.5) as u16)]
}

fn light() -> &'static [f32; 256] {
    static ALL: LazyLock<[f32; 256]> = LazyLock::new(|| std::array::from_fn(|c| decode(c as u8)));
    &ALL
}

pub fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    let light = light();
    let mut out = rgba.to_vec();
    for p in out.chunks_exact_mut(4) {
        if p[3] == 0 {
            p.fill(0);
        } else if p[3] < 255 {
            let a = p[3] as f32 / 255.0;
            for c in &mut p[..3] {
                *c = encode(light[usize::from(*c)] * a);
            }
        }
    }
    out
}

/// Half as wide and high.
pub fn halved(rgba: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let light = light();
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4) as usize;
                for c in 0..3 {
                    sum[c] += light[rgba[i + c] as usize];
                }
                sum[3] += rgba[i + 3] as f32;
            }
            out.extend([encode(sum[0] / 4.0), encode(sum[1] / 4.0), encode(sum[2] / 4.0), (sum[3] / 4.0).round() as u8]);
        }
    }
    (out, nw, nh)
}

/// A picture with straight alpha and all smaller versions of it. It begins
/// with the first one that is not too large.
pub fn levels(w: u32, h: u32, rgba: &[u8], too_large: impl Fn(u32, u32) -> bool) -> Large {
    let (mut w, mut h) = (w, h);
    let mut pixels = premultiplied(rgba);
    while too_large(w, h) && (w > 1 || h > 1) {
        (pixels, w, h) = halved(&pixels, w, h);
    }
    let mut out = Large { w, h, levels: vec![pixels] };
    while w > 1 || h > 1 {
        let next;
        (next, w, h) = halved(&out.levels[out.levels.len() - 1], w, h);
        out.levels.push(next);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_back() {
        for c in 0..=255 {
            assert_eq!(encode(decode(c)), c);
            assert_eq!(light()[usize::from(c)], decode(c));
        }
        let all: Vec<u8> = (0..=1000).map(|n| encode(n as f32 / 1000.0)).collect();
        assert!(all.is_sorted());
        assert_eq!((encode(-0.1), encode(1.1)), (0, 255));
    }

    #[test]
    fn half_a_picture() {
        let one = [200, 100, 50, 255];
        assert_eq!(premultiplied(&one), one);
        assert_eq!(premultiplied(&[200, 100, 50, 0]), [0; 4]);
        let (half, w, h) = halved(&one.repeat(12), 4, 3);
        assert_eq!((half, w, h), (one.repeat(2), 2, 1));
        // half black, half white: as bright as half the light
        assert_eq!(halved(&[0, 0, 0, 255, 255, 255, 255, 255], 2, 1).0, [188, 188, 188, 255]);
    }
}
