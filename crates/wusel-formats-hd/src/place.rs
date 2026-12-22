//! Where an HD picture goes on the screen.
//!
//! An HD picture is the original on a canvas 1, 2 or 4 times as large (one
//! case: half as large), so the original's anchor times that factor is the HD
//! picture's anchor. Two pairs of sets hold the same animations twice, once
//! cut out ([6, 37]) and once on black ([4, 36]), with different borders. The
//! HD pictures of both were made from one of the two, so where a canvas does
//! not fit its own original it fits the partner's picture of the same
//! animation.

use crate::sheet::{Frame, Sheets};
use wusel_formats::{gfx::GfxFile, reader::Reader};

/// Size and anchor of an original picture (its header, without the pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Original {
    pub width: u32,
    pub height: u32,
    /// From the top-left corner to the anchor, in stored pixels.
    pub left: i32,
    pub top: i32,
    /// Stored at twice the size it is drawn with.
    pub half: bool,
}

impl Original {
    pub fn read(gfx: &GfxFile, image: usize) -> Option<Self> {
        let at = *gfx.gil.offsets.get(image)? as usize;
        let mut r = Reader::at(&gfx.data, at);
        // the settler sets have a short header, as in `GfxFile::decode`
        if (20..=25).contains(&gfx.number) {
            let mut byte = || r.u8().ok();
            let (width, height) = (byte()? as u32, byte()? as u32);
            return Some(Self { width, height, left: byte()? as i32, top: byte()? as i32, half: false });
        }
        let mut word = || r.u16().ok();
        let (width, height) = (word()? as u32, word()? as u32);
        let (left, top) = (word()? as i16 as i32, word()? as i16 as i32);
        Some(Self { width, height, left, top, half: r.u8().ok()? & 0x10 != 0 })
    }
}

/// Place of the cut HD picture in game pixels, relative to the map point (or
/// GUI position) the original is drawn at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub offset: [f32; 2],
    pub size: [f32; 2],
    /// HD pixels per game pixel.
    pub detail: f32,
}

/// The factor between an original and an HD canvas, if there is one.
pub fn factor(original: &Original, canvas: (u32, u32)) -> Option<f32> {
    [2.0, 1.0, 4.0, 0.5].into_iter().find(|k| {
        let fits = |a: u32, b: u32| (a as f32 * k - b as f32).abs() < 1.0;
        fits(original.width, canvas.0) && fits(original.height, canvas.1)
    })
}

/// Place a picture whose canvas belongs to `original`.
pub fn place(frame: &Frame, original: &Original) -> Option<Placement> {
    let k = factor(original, frame.canvas)?;
    let drawn = if original.half { 0.5 } else { 1.0 };
    let (w, h) = frame.size();
    Some(Placement {
        offset: [
            (frame.trim.0 as f32 / k - original.left as f32) * drawn,
            (frame.trim.1 as f32 / k - original.top as f32) * drawn,
        ],
        size: [w as f32 / k * drawn, h as f32 / k * drawn],
        detail: k / drawn,
    })
}

/// The set with the same animations, if any.
pub fn partner(set: u32) -> Option<u32> {
    match set {
        4 => Some(6),
        6 => Some(4),
        36 => Some(37),
        37 => Some(36),
        _ => None,
    }
}

/// For every picture the one at the same place (animation, direction, frame)
/// in the partner set. Animations can be a few frames longer in one of them:
/// the last frame repeats.
fn partner_pictures(own: &GfxFile, other: &GfxFile) -> Vec<Option<usize>> {
    let mut out = vec![None; own.len()];
    for job in 0..own.job_count() {
        for dir in 0..own.directions() {
            let (Some(a), Some(b)) = (own.first_frame(job, dir), other.first_frame(job, dir)) else {
                continue;
            };
            let (count, last) = (own.frame_count(job, dir), other.frame_count(job, dir) - 1);
            for k in 0..count {
                if let Some(slot) = out.get_mut(a + k) {
                    slot.get_or_insert(b + k.min(last));
                }
            }
        }
    }
    out
}

/// What to draw instead of an original picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Picture number in the HD sheets: the same as the original's, except
    /// for some effects of set 6.
    pub picture: usize,
    pub place: Placement,
}

/// The HD pictures of set 6 were numbered from set 4. Set 6 has a few more
/// frames in between, and from the first of these on (picture 1757 of set 4)
/// all are counted 3 up, where set 6 itself is 4 or 5 up from picture 1822 to
/// 1967. Without this correction those animations run one or two frames late
/// and end with a picture of the next one.
fn renumbered(in_set_4: usize) -> Option<usize> {
    (1757..1963).contains(&in_set_4).then_some(in_set_4 + 3)
}

/// Places of all pictures of a set, by original picture number. `None`: there
/// is no usable HD picture, draw the original. `other` is the [`partner`]
/// set, where there is one.
pub fn place_all(sheets: &Sheets, own: &GfxFile, other: Option<&GfxFile>) -> Vec<Option<Placed>> {
    let partners = other.map(|o| (o, partner_pictures(own, o)));
    let fit = |image: usize, picture: usize| -> Option<Placed> {
        let frame = sheets.frame(picture)?;
        let place = Original::read(own, image).and_then(|o| place(frame, &o)).or_else(|| {
            let (other, pictures) = partners.as_ref()?;
            place(frame, &Original::read(other, pictures[image]?)?)
        })?;
        Some(Placed { picture, place })
    };
    // correct the numbers only while they are wrong: picture 1851, the last
    // of a small effect, then has the canvas of a large one
    let correct = own.number == 6 && partners.is_some() && fit(1851, 1851).is_none();
    (0..own.len())
        .map(|i| {
            let partner = partners.as_ref().and_then(|(_, p)| p[i]);
            let picture = partner.filter(|_| correct).and_then(renumbered).unwrap_or(i);
            fit(i, picture)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::Rect;

    fn frame(canvas: (u32, u32), trim: (u32, u32), w: u32, h: u32) -> Frame {
        Frame { page: 0, rect: Rect { x: 0, y: 0, w, h }, turned: false, canvas, trim }
    }

    #[test]
    fn twice_the_size_keeps_the_place() {
        let o = Original { width: 69, height: 69, left: 28, top: 49, half: false };
        let p = place(&frame((138, 138), (30, 6), 74, 114), &o).unwrap();
        assert_eq!(p, Placement { offset: [-13.0, -46.0], size: [37.0, 57.0], detail: 2.0 });
        // the original is stored large: half of everything
        let p = place(&frame((138, 138), (30, 6), 74, 114), &Original { half: true, ..o }).unwrap();
        assert_eq!(p, Placement { offset: [-6.5, -23.0], size: [18.5, 28.5], detail: 4.0 });
    }

    #[test]
    fn other_canvases_have_no_place() {
        let o = Original { width: 128, height: 128, left: 64, top: 79, half: false };
        assert_eq!(factor(&o, (48, 44)), None);
        assert_eq!(factor(&o, (256, 128)), None);
        assert_eq!(factor(&o, (64, 64)), Some(0.5));
        assert_eq!(factor(&o, (512, 512)), Some(4.0));
    }
}
