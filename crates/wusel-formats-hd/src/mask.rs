//! Player colours.
//!
//! The HD figures are painted in white (the eighth player's colour); a mask of
//! the same picture says how much of each pixel belongs to the player. Two
//! things were measured against the original pictures of all eight players:
//!
//! - **Colour.** The original darkens a player's colour in equal steps: every
//!   channel loses the same amount. So a pixel that is `d` below full white
//!   becomes the player's colour minus `d` ([`shade`]). Mean difference to the
//!   original 5 to 9 of 255, as much as in the parts without player colour;
//!   multiplying the colours, the usual way, gives 15 to 19.
//! - **Strength.** The masks are magenta on black. In the full-size sheets
//!   their alpha is useless (0 in many pictures) and the red channel is darker
//!   than the coverage at soft edges: its square root fits best. In the small
//!   sheets and the single PNG masks alpha is the coverage.
//!
//! In a shader, with colours as shown on the screen (not linear light):
//!
//! ```wgsl
//! let player = max(team.rgb - (1.0 - base.g), vec3(0.0));
//! let rgb = mix(base.rgb, player, strength);
//! ```

use crate::{
    dds::{Dds, Format, compress_channel, each_block},
    folder::Size,
    picture::Picture,
};

/// Where a mask keeps its strength.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// Square root of the red channel (sheets at full size).
    Red,
    /// Alpha channel (small sheets, PNG masks in `.pak` files).
    Alpha,
}

impl Strength {
    /// How the mask *sheets* of a size work.
    pub fn of_sheets(size: Size) -> Self {
        match size {
            Size::Full => Self::Red,
            Size::Lite => Self::Alpha,
        }
    }

    /// 0 = keep the picture, 255 = all player colour.
    pub fn of(self, mask: [u8; 4]) -> u8 {
        match self {
            Self::Red => root(mask[0]),
            Self::Alpha => mask[3],
        }
    }
}

fn root(v: u8) -> u8 {
    (v as f32 * 255.0).sqrt().round() as u8
}

/// The player's version of a pixel that is fully covered by the mask.
pub fn shade(base: [u8; 4], team: [u8; 3]) -> [u8; 3] {
    team.map(|t| t.saturating_sub(255 - base[1]))
}

/// Colour one pixel; its alpha stays.
pub fn colour(base: [u8; 4], strength: u8, team: [u8; 3]) -> [u8; 4] {
    let (player, s) = (shade(base, team), strength as u32);
    let mix = |c: usize| ((base[c] as u32 * (255 - s) + player[c] as u32 * s + 127) / 255) as u8;
    [mix(0), mix(1), mix(2), base[3]]
}

/// Colour a cut picture. `trim` and `mask_trim` are the positions of picture
/// and mask on their common canvas ([`crate::sheet::Frame::trim`]).
pub fn colour_picture(
    p: &mut Picture,
    trim: (u32, u32),
    mask: &Picture,
    mask_trim: (u32, u32),
    strength: Strength,
    team: [u8; 3],
) {
    for y in 0..mask.height {
        for x in 0..mask.width {
            let at = |v: u32, m: u32, t: u32| (v + m).checked_sub(t);
            let (Some(px), Some(py)) = (at(x, mask_trim.0, trim.0), at(y, mask_trim.1, trim.1)) else {
                continue;
            };
            if px < p.width && py < p.height {
                let s = strength.of(mask.pixel(x, y));
                p.set_pixel(px, py, colour(p.pixel(px, py), s, team));
            }
        }
    }
}

/// A mask page as BC4: one channel, 8 bytes a block, half the memory of the
/// file. Works on the blocks directly, so it takes only a few milliseconds.
/// `None` unless the page is BC3 like all mask sheets.
pub fn to_bc4(page: &Dds, strength: Strength) -> Option<Vec<u8>> {
    if page.format != Format::Bc3 {
        return None;
    }
    let mut out = Vec::with_capacity(page.blocks().len() / 2);
    for block in page.blocks().chunks_exact(16) {
        match strength {
            // the alpha half of a BC3 block is a BC4 block
            Strength::Alpha => out.extend_from_slice(&block[..8]),
            Strength::Red => out.extend_from_slice(&red_block(block)),
        }
    }
    Some(out)
}

/// The strength of a mask as a grey picture of another size: `canvas` pixels
/// large, with the mask's corner at `at`; what lies outside is lost.
pub fn grey(mask: &Picture, strength: Strength, canvas: (u32, u32), at: (i32, i32)) -> Picture {
    let mut out = Picture::new(canvas.0, canvas.1);
    out.rgba.chunks_exact_mut(4).for_each(|c| c[3] = 255);
    for y in 0..mask.height {
        for x in 0..mask.width {
            let (px, py) = (x as i32 + at.0, y as i32 + at.1);
            if px >= 0 && py >= 0 && (px as u32) < canvas.0 && (py as u32) < canvas.1 {
                let s = strength.of(mask.pixel(x, y));
                out.set_pixel(px as u32, py as u32, [s, s, s, 255]);
            }
        }
    }
    out
}

/// The red channel of a picture as BC4 blocks, row by row.
pub fn compress_grey(p: &Picture) -> Vec<u8> {
    let mut out = Vec::with_capacity(p.width.div_ceil(4) as usize * p.height.div_ceil(4) as usize * 8);
    each_block(p, |px| out.extend_from_slice(&compress_channel(px.map(|c| c[0]))));
    out
}

/// The red channel of a BC3 block, roots taken, as a BC4 block.
fn red_block(block: &[u8]) -> [u8; 8] {
    let red = |lo: usize| {
        let v = block[lo + 1] >> 3;
        ((v << 3) | (v >> 2)) as u32
    };
    let (a, b) = (red(8), red(10));
    let four = [a, b, (2 * a + b) / 3, (a + 2 * b) / 3].map(|v| root(v as u8));
    let (high, low) = (a.max(b), a.min(b));
    let (high, low) = (root(high as u8), root(low as u8));
    let mut out = [high, low, 0, 0, 0, 0, 0, 0];
    if high > low {
        // steps from high (0) to low (7); codes: high, low, then downwards
        let range = (high - low) as u32;
        let code = four.map(|v| match ((high - v) as u32 * 14 + range) / (2 * range) {
            0 => 0,
            7 => 1,
            s => s as u64 + 1,
        });
        let picks = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
        let mut bits = 0u64;
        for i in 0..16 {
            bits |= code[(picks >> (2 * i)) as usize & 3] << (3 * i);
        }
        out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dds::{compress, file};

    #[test]
    fn colours_go_down_in_equal_steps() {
        let team = [69, 62, 210];
        // full white gives the player's colour, 55 below it 55 less
        assert_eq!(colour([230, 255, 255, 9], 255, team), [69, 62, 210, 9]);
        assert_eq!(colour([175, 200, 200, 255], 255, team), [14, 7, 155, 255]);
        assert_eq!(colour([0, 0, 0, 255], 255, team), [0, 0, 0, 255]);
        // outside the mask nothing changes, half way is the mean
        assert_eq!(colour([90, 80, 70, 255], 0, team), [90, 80, 70, 255]);
        assert_eq!(colour([231, 255, 255, 255], 128, [31, 55, 55]), [131, 155, 155, 255]);
    }

    #[test]
    fn mask_and_picture_may_be_cut_differently() {
        let mut p = Picture::new(4, 4);
        p.rgba.fill(255);
        let mut mask = Picture::new(3, 2);
        mask.rgba.fill(255);
        // the mask starts one pixel left of and two below the picture's corner
        colour_picture(&mut p, (5, 5), &mask, (4, 7), Strength::Alpha, [1, 2, 3]);
        let coloured: Vec<_> = (0..16).filter(|i| p.pixel(i % 4, i / 4) == [1, 2, 3, 255]).collect();
        assert_eq!(coloured, [8, 9, 12, 13]);
    }

    /// Reads a BC4 block by giving it to the BC3 decoder as its alpha half.
    fn read_bc4(block: &[u8]) -> Vec<u8> {
        let mut bc3 = block.to_vec();
        bc3.extend([0; 8]);
        let p = Dds::parse(file(b"DXT5", 4, 4, &bc3)).unwrap().decode();
        (0..16).map(|i| p.pixel(i % 4, i / 4)[3]).collect()
    }

    #[test]
    fn grey_masks_are_moved_and_compressed() {
        let mut mask = Picture::new(3, 3);
        mask.rgba.fill(255);
        let p = grey(&mask, Strength::Alpha, (8, 4), (6, -1));
        let white: Vec<_> = (0..32).filter(|i| p.pixel(i % 8, i / 8)[0] == 255).collect();
        assert_eq!(white, [6, 7, 14, 15]);
        let bc4 = compress_grey(&p);
        assert_eq!(read_bc4(&bc4[..8]), [0; 16]);
        assert_eq!(read_bc4(&bc4[8..]), [0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn bc4_holds_the_strength() {
        let mut p = Picture::new(4, 4);
        for i in 0..16 {
            let v = [0, 255, 85, 170][i as usize % 4];
            p.set_pixel(i % 4, i / 4, [v, 0, v, 255 - v]);
        }
        let page = compress(&p);
        let decoded = page.decode();
        for strength in [Strength::Red, Strength::Alpha] {
            let bc4 = to_bc4(&page, strength).unwrap();
            assert_eq!(bc4.len(), 8);
            for (i, v) in read_bc4(&bc4).into_iter().enumerate() {
                let want = strength.of(decoded.pixel(i as u32 % 4, i as u32 / 4));
                assert!(v.abs_diff(want) <= 20, "{strength:?} {i}: {v} for {want}");
            }
        }
        // one colour only
        let flat = Dds::parse(file(b"DXT5", 4, 4, &[0xFF; 16])).unwrap();
        assert_eq!(read_bc4(&to_bc4(&flat, Strength::Red).unwrap()), [255; 16]);
        assert!(to_bc4(&Dds::parse(file(b"DXT1", 4, 4, &[0; 8])).unwrap(), Strength::Red).is_none());
    }
}
