// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the parts a view draws for a thing together into one small picture for the lists.

use wusel_input::draw::Image;

pub(super) struct Piece {
    pub size: (u32, u32),
    /// Where its upper left corner lies, from the point of the thing.
    pub at: (f32, f32),
    pub rgba: Vec<u8>,
    /// Drawn over it in the colour of the player.
    pub player: Option<Vec<u8>>,
    pub color: [u8; 3],
    pub shadow: bool,
}

/// Larger pictures are of no use in a list and may be a mistake in a file.
const LARGEST: f32 = 1024.0;

fn over(out: &mut [u8], [r, g, b]: [u8; 3], alpha: u8) {
    let (new, old) = (alpha as f32 / 255.0, out[3] as f32 / 255.0);
    let all = new + old * (1.0 - new);
    if all <= 0.0 {
        return;
    }
    for (o, c) in out.iter_mut().zip([r, g, b]) {
        *o = ((c as f32 * new + *o as f32 * old * (1.0 - new)) / all).round() as u8;
    }
    out[3] = (all * 255.0).round() as u8;
}

pub(super) fn together(pieces: &[Piece]) -> Option<Image> {
    let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    // a long shadow would only make the thing itself smaller
    for p in pieces.iter().filter(|p| !p.shadow) {
        let (w, h) = p.size;
        for (i, px) in p.rgba.chunks_exact(4).enumerate().filter(|(_, px)| px[3] > 0) {
            let (x, y) = ((i as u32 % w.max(1)) as f32 + p.at.0, (i as u32 / w.max(1)) as f32 + p.at.1);
            debug_assert!(px.len() == 4 && h > 0);
            area = [area[0].min(x), area[1].min(y), area[2].max(x + 1.0), area[3].max(y + 1.0)];
        }
    }
    let [left, top, right, bottom] = area;
    if !(1.0..=LARGEST).contains(&(right - left)) || !(1.0..=LARGEST).contains(&(bottom - top)) {
        return None;
    }
    let (w, h) = ((right - left).ceil() as i32, (bottom - top).ceil() as i32);
    let mut rgba = vec![0; (w * h * 4) as usize];
    for p in pieces {
        let from = ((p.at.0 - left).round() as i32, (p.at.1 - top).round() as i32);
        for i in 0..(p.size.0 * p.size.1) as usize {
            let (x, y) = (from.0 + i as i32 % p.size.0 as i32, from.1 + i as i32 / p.size.0 as i32);
            let Some(px) = p.rgba.get(i * 4..i * 4 + 4) else { break };
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let out = &mut rgba[((y * w + x) * 4) as usize..][..4];
            let color = if p.shadow { [0; 3] } else { [px[0], px[1], px[2]] };
            over(out, color, px[3]);
            if let Some(px) = p.player.as_ref().and_then(|d| d.get(i * 4..i * 4 + 4)) {
                over(out, std::array::from_fn(|c| (px[c] as u16 * p.color[c] as u16 / 255) as u8), px[3]);
            }
        }
    }
    Some(Image { w: w as u32, h: h as u32, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(size: (u32, u32), at: (f32, f32), px: [u8; 4], shadow: bool) -> Piece {
        let rgba = px.repeat((size.0 * size.1) as usize);
        Piece { size, at, rgba, player: None, color: [255; 3], shadow }
    }

    #[test]
    fn parts_become_one_picture() {
        let shadow = piece((9, 3), (-1.0, 0.0), [0, 0, 0, 64], true);
        let tree = piece((2, 4), (0.0, -3.0), [10, 200, 30, 255], false);
        let mut coat = piece((2, 1), (3.0, 0.0), [0; 4], false);
        coat.rgba[3] = 255;
        coat.player = Some([255, 255, 255, 255, 0, 0, 0, 0].to_vec());
        coat.color = [200, 0, 0];
        let all = together(&[shadow, tree, coat]).unwrap();
        assert_eq!((all.w, all.h), (4, 4));
        assert_eq!(all.rgba[..4], [10, 200, 30, 255]);
        assert_eq!(all.rgba[all.rgba.len() - 4..], [200, 0, 0, 255]);
        // between the two only the shadow is seen
        assert_eq!(all.rgba[(3 * 4 + 2) * 4..][..4], [0, 0, 0, 64]);
        assert_eq!(together(&[]), None);
    }
}
