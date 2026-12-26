// SPDX-License-Identifier: GPL-3.0-or-later

//! Pointers in files of their own (`.cur`), as Windows has them: a list of pictures, each with the
//! point that clicks. Pictures of 32 bits a pixel are read, that is what those with colours have.

use crate::exe::Cursor;

/// The largest pointer of the file.
pub fn read(data: &[u8]) -> Option<Cursor> {
    let r16 = |o: usize| Some(u16::from_le_bytes(data.get(o..o + 2)?.try_into().ok()?));
    let r32 = |o: usize| Some(u32::from_le_bytes(data.get(o..o + 4)?.try_into().ok()?) as usize);
    if (r16(0)?, r16(2)?) != (0, 2) {
        return None;
    }
    let one = |i: usize| {
        let e = 6 + i * 16;
        let hot = (r16(e + 4)?, r16(e + 6)?);
        let at = r32(e + 12)?;
        // (the height counts the mask below the picture, too)
        let (w, h, bits, packed) = (r32(at + 4)?, r32(at + 8)? / 2, r16(at + 14)?, r32(at + 16)?);
        if bits != 32 || packed != 0 || !(1..=256).contains(&w) || !(1..=256).contains(&h) || usize::from(hot.0) >= w || usize::from(hot.1) >= h {
            return None;
        }
        let pixels = data.get(at.checked_add(r32(at)?)?..)?.get(..w * h * 4)?;
        let rows = pixels.chunks_exact(w * 4).rev();
        let rgba = rows.flat_map(|row| row.chunks_exact(4)).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        Some(Cursor { width: w as u16, height: h as u16, hotspot: hot, rgba })
    };
    (0..r16(4)?.into()).filter_map(one).max_by_key(|c| c.width)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one pointer of 2 x 1 pixels: red, and half a blue.
    fn made_up() -> Vec<u8> {
        let mut f = vec![0, 0, 2, 0, 1, 0];
        f.extend([2, 1, 0, 0, 1, 0, 0, 0]);
        f.extend(48u32.to_le_bytes());
        f.extend(22u32.to_le_bytes());
        for v in [40u32, 2, 2] {
            f.extend(v.to_le_bytes());
        }
        f.extend([1, 0, 32, 0]);
        f.extend([0; 24]);
        f.extend([0, 0, 255, 255, 255, 0, 0, 128]);
        f
    }

    #[test]
    fn one_pointer() {
        let c = read(&made_up()).unwrap();
        assert_eq!((c.width, c.height, c.hotspot), (2, 1, (1, 0)));
        assert_eq!(c.rgba, [255, 0, 0, 255, 0, 0, 255, 128]);
    }

    /// Whatever is missing at its end, it is no pointer, and nothing breaks.
    #[test]
    fn cut_off() {
        let whole = made_up();
        for n in 0..whole.len() {
            assert!(read(&whole[..n]).is_none(), "{n}");
        }
        for (at, value) in [(2, 1), (10, 2), (12, 1), (36, 8), (26, 0)] {
            let mut other = whole.clone();
            other[at] = value;
            assert!(read(&other).is_none(), "{at}");
        }
    }
}
