// SPDX-License-Identifier: GPL-3.0-or-later

//! A colour for every number: first the ones people know, then as many more as somebody asks
//! for, each as far away from all before it (and from land, water and stone) as the eye allows.

use std::sync::OnceLock;

/// The first eight are those of Settlers IV, twelve more are the engine's own. Never change
/// the order: matches and presets hold the number.
pub const FIRST: [[u8; 3]; 20] = [
    [240, 21, 21],
    [69, 62, 210],
    [0, 200, 54],
    [250, 238, 0],
    [190, 75, 255],
    [253, 160, 36],
    [33, 197, 181],
    [230, 255, 255],
    [255, 128, 190],
    [146, 84, 40],
    [160, 222, 96],
    [112, 128, 144],
    [150, 200, 255],
    [128, 0, 48],
    [24, 96, 48],
    [24, 32, 112],
    [216, 188, 140],
    [128, 128, 24],
    [96, 32, 120],
    [48, 44, 48],
];

/// What the land looks like from above: meadow, forest, desert, water, mountain.
const LAND: [[u8; 3]; 5] = [[84, 112, 40], [44, 72, 28], [196, 168, 104], [32, 72, 128], [120, 112, 104]];

/// Colour number `n` (from 0). There is one for every player number; after that they repeat.
pub fn color(n: usize) -> [u8; 3] {
    static MORE: OnceLock<Vec<[u8; 3]>> = OnceLock::new();
    let n = n % crate::MOST;
    FIRST.get(n).copied().unwrap_or_else(|| MORE.get_or_init(more)[n - FIRST.len()])
}

/// How a colour looks, in thousandths: light and dark, green to red, blue to yellow. (Oklab, by
/// Björn Ottosson.) Rounded, so that every machine finds the same colours.
fn seen(color: [u8; 3]) -> [i32; 3] {
    seen_by(color, None)
}

/// Eyes that lack one kind of cone (for red, green or blue): what they make of red, green and
/// blue light. (G. Machado, M. Oliveira, L. Fernandes, 2009.)
const EYES: [[[f64; 3]; 3]; 3] = [
    [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
    [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
    [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
];

fn seen_by(color: [u8; 3], eyes: Option<[[f64; 3]; 3]>) -> [i32; 3] {
    let mut light = color.map(|c| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    if let Some(eyes) = eyes {
        light = eyes.map(|row| row.iter().zip(light).map(|(a, b)| a * b).sum::<f64>().clamp(0.0, 1.0));
    }
    let [r, g, b] = light;
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_994_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
    .map(|v| (v * 1000.0).round() as i32)
}

/// How different two colours look, in thousandths of the way from black to white.
fn apart(a: [i32; 3], b: [i32; 3]) -> u32 {
    let d = |i: usize| (a[i] - b[i]).pow(2) as u32;
    // (a difference of light alone is lost where the picture has shades of its own)
    (d(0) * 2 / 3 + d(1) + d(2)).isqrt()
}

fn more() -> Vec<[u8; 3]> {
    let steps = || (0..18u32).map(|i| (i * 15) as u8);
    let mut all: Vec<([u8; 3], [i32; 3], u32)> = steps()
        .flat_map(|r| steps().flat_map(move |g| steps().map(move |b| [r, g, b])))
        .map(|c| (c, seen(c)))
        // so dark that every shadow swallows them, or as white as snow
        .filter(|(_, s)| (280..=950).contains(&s[0]))
        .map(|(c, s)| (c, s, u32::MAX))
        .collect();
    let mut take = |taken: [i32; 3], weight: u32| {
        for (_, s, far) in &mut all {
            *far = (*far).min(apart(*s, taken) * weight);
        }
        all.iter().max_by_key(|(c, _, far)| (*far, std::cmp::Reverse(*c))).map(|a| (a.0, a.1))
    };
    let known = LAND.iter().map(|c| (seen(*c), 3)).chain(FIRST.iter().map(|c| (seen(*c), 2)));
    let mut next = known.fold(None, |_, (s, weight)| take(s, weight));
    let mut out = Vec::new();
    while out.len() < crate::MOST - FIRST.len()
        && let Some((color, s)) = next
    {
        out.push(color);
        next = take(s, 2);
    }
    out
}

/// Are there two among them that somebody would mix up on a small map? Then the colour alone
/// does not say whose something is. Counts people as well who see less red, green or blue, but
/// only what they really cannot tell apart: with the usual colours it begins at nine players.
pub fn too_similar(colors: &[[u8; 3]]) -> bool {
    let eyes = std::iter::once((None, 110)).chain(EYES.into_iter().map(|e| (Some(e), 25)));
    eyes.into_iter().any(|(eyes, least)| {
        let all: Vec<_> = colors.iter().map(|c| seen_by(*c, eyes)).collect();
        all.iter().enumerate().any(|(i, a)| all[..i].iter().any(|b| apart(*a, *b) < least))
    })
}

/// Black or white, whatever is easier to read on this colour.
pub fn ink(color: [u8; 3]) -> [u8; 3] {
    if seen(color)[0] > 640 { [0; 3] } else { [255; 3] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_colour_for_everybody() {
        let all: Vec<_> = (0..crate::MOST).map(color).collect();
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), crate::MOST, "every one only once");
        assert_eq!(all[..20], FIRST);
        // (they are part of what people know a player by: "the olive one" must not change)
        assert_eq!(all[20..24], [[195, 0, 135], [0, 150, 255], [30, 255, 255], [165, 135, 225]]);
        let closest = |n: usize| {
            let s: Vec<_> = all[..n].iter().map(|c| seen(*c)).collect();
            (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| (apart(s[i], s[j]), i, j)).min().unwrap()
        };
        assert!((2..=8).all(|n| !too_similar(&all[..n])) && (9..=250).all(|n| too_similar(&all[..n])));
        assert!(closest(64).0 >= 50, "{:?}", closest(64));
        assert!(closest(250).0 >= 25, "{:?}", closest(250));
    }

    #[test]
    fn a_readable_number() {
        assert_eq!(ink([250, 238, 0]), [0; 3]);
        assert_eq!(ink([69, 62, 210]), [255; 3]);
    }
}
