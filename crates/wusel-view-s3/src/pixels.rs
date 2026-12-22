// SPDX-License-Identifier: GPL-3.0-or-later

//! Small helpers for pictures and colours.

/// Gives transparent pixels the colour of their neighbours, `steps` pixels
/// far, and leaves them transparent. A smoothed picture mixes neighbours, and
/// the black of empty pixels would become a dark line around everything.
/// `rgba` has 4 bytes per pixel.
pub fn spread_colors(rgba: &mut [u8], width: usize, steps: usize) {
    if width == 0 {
        return;
    }
    let count = rgba.len() / 4;
    let mut known: Vec<bool> = rgba.chunks_exact(4).map(|p| p[3] > 0).collect();
    let mut edge: Vec<usize> = (0..count).filter(|&i| known[i]).collect();
    for _ in 0..steps {
        let mut next = Vec::new();
        for &i in &edge {
            let (x, y) = (i % width, i / width);
            let around = [
                (x > 0).then(|| i - 1),
                (x + 1 < width).then_some(i + 1),
                (y > 0).then(|| i - width),
                (i + width < count).then_some(i + width),
            ];
            for n in around.into_iter().flatten() {
                if !known[n] {
                    known[n] = true;
                    rgba.copy_within(i * 4..i * 4 + 3, n * 4);
                    next.push(n);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        edge = next;
    }
}

/// Half the size: every pixel is the mean of four, weighted by their alpha.
/// Sides are rounded down but never become 0.
pub fn half(rgba: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut small = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = ((x * 2 + dx).min(width - 1), (y * 2 + dy).min(height - 1));
                let p = &rgba[(y * width + x) as usize * 4..][..4];
                for c in 0..3 {
                    sum[c] += p[c] as u32 * p[3] as u32;
                }
                sum[3] += p[3] as u32;
            }
            let weight = sum[3].max(1);
            let mean = |v: u32| ((v + weight / 2) / weight) as u8;
            small.extend([mean(sum[0]), mean(sum[1]), mean(sum[2]), ((sum[3] + 2) / 4) as u8]);
        }
    }
    (small, w, h)
}

/// From a value on the screen (0-1) to the amount of light.
pub fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_spread_but_stay_transparent() {
        let mut rgba = vec![0; 5 * 4];
        rgba[8..12].copy_from_slice(&[10, 20, 30, 255]);
        spread_colors(&mut rgba, 5, 1);
        assert_eq!(rgba[4..8], [10, 20, 30, 0]);
        assert_eq!(rgba[0..4], [0; 4]);
        spread_colors(&mut [], 0, 3);
    }

    #[test]
    fn halves_do_not_darken_edges() {
        let pixels = [[200, 100, 0, 255], [0, 0, 0, 0], [200, 100, 0, 255], [0, 0, 0, 0]];
        assert_eq!(half(&pixels.concat(), 2, 2), (vec![200, 100, 0, 128], 1, 1));
        assert_eq!(half(&[1, 2, 3, 255], 1, 1).0, [1, 2, 3, 255]);
    }

    #[test]
    fn linear_light() {
        assert_eq!((to_linear(0.0), to_linear(1.0)), (0.0, 1.0));
        assert!((to_linear(0.5) - 0.214).abs() < 0.001);
    }
}
