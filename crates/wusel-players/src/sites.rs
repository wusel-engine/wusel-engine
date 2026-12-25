// SPDX-License-Identifier: GPL-3.0-or-later

//! Dots where a building can stand, for people who cannot tell the ones of the games apart: four
//! steps from hardly any digging to very much, in colours that are far from each other.

/// So many steps there are.
pub const STEPS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    /// Green, yellow, orange, red.
    Clear,
    /// From light blue to dark red, and a hole in the dot that grows: to be told apart without
    /// any colour, too.
    Blind,
}

/// The step for a place. `digging`: 0 nothing, 1 very much.
pub fn step(digging: f32) -> usize {
    [0.1, 0.3, 0.6].iter().filter(|limit| digging >= **limit).count()
}

/// Width of a dot, for a land that is drawn in its size.
pub const SIDE: f32 = 11.0;

impl Palette {
    fn color(self, step: usize) -> [u8; 3] {
        let all = match self {
            Self::Clear => [[64, 214, 72], [250, 230, 62], [250, 142, 36], [214, 40, 36]],
            Self::Blind => [[122, 208, 255], [250, 236, 110], [232, 140, 20], [150, 30, 20]],
        };
        all[step.min(STEPS - 1)]
    }

    /// `side` x `side` pixels, RGBA.
    pub fn picture(self, step: usize, side: u32) -> Vec<u8> {
        let soft = 2.0 / side.max(1) as f32;
        let part = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
        let color = self.color(step);
        let hole = if self == Self::Blind { [0.0, 0.3, 0.5, 0.64][step.min(STEPS - 1)] } else { 0.0 };
        let mut out = Vec::with_capacity((side * side * 4) as usize);
        for i in 0..side * side {
            let at = |p: u32| (p as f32 + 0.5) * soft - 1.0;
            let far = at(i % side).hypot(at(i / side));
            // a dark edge, so that it is seen on every ground
            let light = part(far - 0.8) * if hole > 0.0 { part(hole - far) } else { 1.0 };
            out.extend(color.map(|c| (f32::from(c) * light).round() as u8));
            out.push((255.0 * part(far - 1.0 + soft)).round() as u8);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps() {
        assert_eq!([0.0, 0.09, 0.1, 0.29, 0.3, 0.59, 0.6, 1.0].map(step), [0, 0, 1, 1, 2, 2, 3, 3]);
        // the eight of Settlers IV
        let levels = std::array::from_fn::<_, 8, _>(|level| step(level as f32 / 7.0));
        assert_eq!(levels, [0, 1, 1, 2, 2, 3, 3, 3]);
    }

    /// The colours for everybody are different in brightness, and so are the pictures.
    #[test]
    fn told_apart_without_colours() {
        let gray = |p: Vec<u8>| p.chunks(4).map(|c| (3 * u32::from(c[0]) + 6 * u32::from(c[1]) + u32::from(c[2])) / 10).collect::<Vec<_>>();
        let all = [0, 1, 2, 3].map(|s| gray(Palette::Blind.picture(s, 22)));
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 40).count() > 25);
            }
        }
        for palette in [Palette::Clear, Palette::Blind] {
            let picture = palette.picture(0, 11);
            assert_eq!((picture[3], picture[(5 * 11 + 5) * 4 + 3]), (0, 255));
        }
    }
}
