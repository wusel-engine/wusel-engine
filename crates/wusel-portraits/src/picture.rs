// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the parts of a thing together and brings the whole to a size.

/// A picture as large as what can be seen on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue, alpha per pixel (sRGB, alpha not premultiplied).
    pub rgba: Vec<u8>,
}

/// One of the pictures a thing consists of.
pub(crate) struct Layer {
    /// Of the upper left corner.
    pub at: [i32; 2],
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// `over` on `under`, neither multiplied with its alpha.
fn blend(under: &mut [u8], over: &[u8]) {
    let (a, b) = (u32::from(over[3]), u32::from(under[3]));
    if a == 255 || b == 0 {
        return under.copy_from_slice(over);
    }
    let rest = b * (255 - a) / 255;
    let sum = a + rest;
    if sum == 0 {
        return;
    }
    for i in 0..3 {
        under[i] = ((u32::from(over[i]) * a + u32::from(under[i]) * rest + sum / 2) / sum) as u8;
    }
    under[3] = sum as u8;
}

impl Layer {
    /// `player`: a second picture, multiplied with the player's colour and drawn over the first.
    pub fn dye(mut self, player: Option<&[u8]>, color: [u8; 3]) -> Self {
        for (p, own) in self.rgba.chunks_exact_mut(4).zip(player.unwrap_or_default().chunks_exact(4)) {
            let part = |i: usize| (u32::from(own[i]) * u32::from(color[i]) / 255) as u8;
            if own[3] > 0 {
                blend(p, &[part(0), part(1), part(2), own[3]]);
            }
        }
        self
    }

    pub fn tint(mut self, tint: [u8; 3], alpha: f32) -> Self {
        if tint != [255; 3] || alpha < 1.0 {
            for p in self.rgba.chunks_exact_mut(4) {
                (0..3).for_each(|i| p[i] = (u32::from(p[i]) * u32::from(tint[i]) / 255) as u8);
                p[3] = (f32::from(p[3]) * alpha).round() as u8;
            }
        }
        self
    }
}

impl Portrait {
    /// The first layer lies below all others. `None`: there is nothing to see.
    pub(crate) fn of(layers: &[Layer]) -> Option<Self> {
        let left = layers.iter().map(|l| l.at[0]).min()?;
        let top = layers.iter().map(|l| l.at[1]).min()?;
        let right = layers.iter().map(|l| l.at[0] + l.width as i32).max()?;
        let bottom = layers.iter().map(|l| l.at[1] + l.height as i32).max()?;
        let (width, height) = ((right - left) as u32, (bottom - top) as u32);
        let mut all = Self { width, height, rgba: vec![0; (width * height * 4) as usize] };
        for l in layers {
            let line = l.width as usize * 4;
            for (y, row) in l.rgba.chunks_exact(line.max(4)).enumerate() {
                let y = (l.at[1] - top) as usize + y;
                let start = (y * width as usize + (l.at[0] - left) as usize) * 4;
                let below = &mut all.rgba[start..start + line];
                below.chunks_exact_mut(4).zip(row.chunks_exact(4)).for_each(|(under, over)| blend(under, over));
            }
        }
        all.cropped()
    }

    /// Without its empty border.
    fn cropped(&self) -> Option<Self> {
        let (w, h) = (self.width as usize, self.height as usize);
        let seen = |x: usize, y: usize| self.rgba[(y * w + x) * 4 + 3] > 0;
        let top = (0..h).find(|&y| (0..w).any(|x| seen(x, y)))?;
        let bottom = (0..h).rfind(|&y| (0..w).any(|x| seen(x, y)))? + 1;
        let left = (0..w).find(|&x| (top..bottom).any(|y| seen(x, y)))?;
        let right = (0..w).rfind(|&x| (top..bottom).any(|y| seen(x, y)))? + 1;
        let rgba = (top..bottom).flat_map(|y| self.rgba[(y * w + left) * 4..(y * w + right) * 4].iter().copied()).collect();
        Some(Self { width: (right - left) as u32, height: (bottom - top) as u32, rgba })
    }

    /// In the middle of an empty picture of exactly this size, with a little air around it.
    /// Large things become smaller. Small ones grow to about half of the height, by a whole
    /// factor, so that all pixels of an old picture stay the same size, and by one of a few, so
    /// that people who are not equally tall do not grow differently. Wide ones leave room at the
    /// sides, so that nothing is lost where only the middle is shown.
    pub fn framed(&self, width: u32, height: u32) -> Self {
        let most = self.most(width, height);
        let grown = [8.0, 6.0, 4.0, 3.0].into_iter().find(|s| *s <= most * 0.66).unwrap_or(2.0);
        self.amid(width, height, most.min(grown))
    }

    /// The same for something that is shown very small, a good for example: small ones grow as far
    /// as whole pixels allow.
    pub fn framed_large(&self, width: u32, height: u32) -> Self {
        let most = self.most(width, height);
        // (those of the oldest game are eight pixels high)
        self.amid(width, height, if most < 2.0 { most } else { most.floor().min(14.0) })
    }

    /// How much it can grow in a picture of this size.
    fn most(&self, width: u32, height: u32) -> f32 {
        let room = [(width as f32 * 0.94).min(height as f32 * 1.12), height as f32 * 0.94];
        (room[0] / self.width as f32).min(room[1] / self.height as f32)
    }

    fn amid(&self, width: u32, height: u32, scale: f32) -> Self {
        let of = |v: u32| ((v as f32 * scale).round() as u32).max(1);
        let small = self.resized(of(self.width).min(width), of(self.height).min(height));
        let mut out = Self { width, height, rgba: vec![0; (width * height * 4) as usize] };
        let (left, top) = ((width - small.width) / 2, (height - small.height) / 2);
        let line = small.width as usize * 4;
        for (y, row) in small.rgba.chunks_exact(line).enumerate() {
            let start = ((top as usize + y) * width as usize + left as usize) * 4;
            out.rgba[start..start + line].copy_from_slice(row);
        }
        out
    }

    /// Each new pixel is the mean of what it covers.
    pub fn resized(&self, width: u32, height: u32) -> Self {
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        // for every new pixel the old ones with their shares
        let shares = |old: u32, new: u32| -> Vec<Vec<(usize, f32)>> {
            let k = old as f32 / new as f32;
            let part = |n: u32| {
                let (from, to) = (n as f32 * k, ((n + 1) as f32 * k).min(old as f32));
                let share = |i: u32| ((i + 1) as f32).min(to) - (i as f32).max(from);
                (from as u32..(to.ceil() as u32).min(old)).map(|i| (i as usize, share(i) / k)).filter(|s| s.1 > 0.0).collect()
            };
            (0..new).map(part).collect()
        };
        let (columns, rows) = (shares(self.width, width), shares(self.height, height));
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in &rows {
            for column in &columns {
                let mut sum = [0.0f32; 4];
                for (y, a) in row {
                    for (x, b) in column {
                        let p = &self.rgba[(y * self.width as usize + x) * 4..][..4];
                        let alpha = f32::from(p[3]) * a * b;
                        (0..3).for_each(|i| sum[i] += f32::from(p[i]) * alpha);
                        sum[3] += alpha;
                    }
                }
                let color = |v: f32| if sum[3] > 0.0 { (v / sum[3]).round() as u8 } else { 0 };
                rgba.extend([color(sum[0]), color(sum[1]), color(sum[2]), sum[3].round().min(255.0) as u8]);
            }
        }
        Self { width, height, rgba }
    }

    /// How much of it is opaque, in percent.
    pub fn filled(&self) -> u32 {
        let seen = self.rgba.chunks_exact(4).filter(|p| p[3] > 127).count();
        (seen * 100 / (self.rgba.len() / 4).max(1)) as u32
    }
}

/// The layers of what a look has put together, without shadows. The looks of the games have
/// types of their own for the same.
macro_rules! layers {
    ($look:expr, $parts:expr, $color:expr) => {{
        let mut out = Vec::new();
        for p in $parts.list.iter().filter(|p| !p.shadow) {
            let Some(i) = $look.image(p.picture) else { continue };
            let at = |n: usize| (p.at[n] / p.scale).round() as i32 - i.origin[n];
            let layer = $crate::picture::Layer { at: [at(0), at(1)], width: i.width, height: i.height, rgba: i.rgba };
            out.push(layer.dye(i.player.as_deref(), p.player_color.unwrap_or($color)).tint(p.tint, p.alpha));
        }
        out
    }};
}
pub(crate) use layers;

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(at: [i32; 2], width: u32, height: u32, pixel: [u8; 4]) -> Layer {
        Layer { at, width, height, rgba: pixel.repeat((width * height) as usize) }
    }

    #[test]
    fn layers_lie_on_each_other() {
        let all = [plain([-1, -1], 2, 2, [10, 20, 30, 255]), plain([0, 0], 2, 1, [200, 0, 0, 255])];
        let p = Portrait::of(&all).unwrap();
        assert_eq!((p.width, p.height), (3, 2));
        assert_eq!(p.rgba[..4], [10, 20, 30, 255]);
        assert_eq!(p.rgba[16..20], [200, 0, 0, 255]);
        assert_eq!(p.rgba[8..12], [0; 4]);
    }

    #[test]
    fn nothing_to_see_is_no_picture() {
        assert_eq!(Portrait::of(&[]), None);
        assert_eq!(Portrait::of(&[plain([0, 0], 4, 4, [9, 9, 9, 0])]), None);
    }

    #[test]
    fn borders_are_cut_off() {
        let p = Portrait::of(&[plain([0, 0], 9, 9, [0; 4]), plain([3, 2], 1, 4, [1, 2, 3, 255])]).unwrap();
        assert_eq!((p.width, p.height), (1, 4));
    }

    #[test]
    fn players_have_their_colour() {
        let l = plain([0, 0], 2, 1, [50, 50, 50, 255]).dye(Some(&[255, 255, 255, 255, 0, 0, 0, 0]), [200, 100, 0]);
        assert_eq!(l.rgba, [200, 100, 0, 255, 50, 50, 50, 255]);
    }

    #[test]
    fn frames_hold_everything() {
        for (w, h) in [(300, 200), (40, 60), (1000, 30), (1, 1), (17, 900)] {
            let p = Portrait::of(&[plain([0, 0], w, h, [80, 90, 100, 255])]).unwrap();
            let f = p.framed(240, 160);
            assert_eq!((f.width, f.height, f.rgba.len()), (240, 160, 240 * 160 * 4));
            assert!(f.rgba.chunks_exact(4).all(|p| p[3] == 0 || p[..3] == [80, 90, 100]), "{w}x{h}");
            let seen = f.cropped().unwrap();
            assert!(seen.width.max(seen.height) >= 8, "{w}x{h}");
        }
    }
}
