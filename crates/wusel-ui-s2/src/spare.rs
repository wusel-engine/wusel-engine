//! Letters that the game's fonts lack, drawn from the engine's fonts in the
//! same size and with the same dark outline.

use crate::look::{Font, PicSize};
use wusel_formats_s2::Image;
use wusel_gpu::letters::font_with;

/// Something the game's fonts have that says the same.
pub fn plain(c: char) -> Option<char> {
    Some(match c {
        '—' | '–' | '−' | '‐' | '‑' => '-',
        '·' | '•' | '∙' => '-',
        '’' | '‘' | '‚' | '´' => '\'',
        '“' | '”' | '„' => '"',
        '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
        '×' => 'x',
        _ => return None,
    })
}

/// Height of the letters. Chinese ones cannot be read when they are as small
/// as the game's smallest.
fn em(font: Font, c: char) -> f32 {
    let em = [9.0f32, 11.0, 13.0][font as usize];
    if c >= '\u{2e80}' { em.max(12.0) } else { em }
}

/// How far to the next letter, with the outline.
pub fn width(font: Font, c: char) -> Option<i32> {
    let m = font_with(c)?.metrics(c, em(font, c));
    Some(m.advance_width.round() as i32 + 1)
}

/// `line`: height of the game's own letters. `oy`: how far the picture
/// stands out above the line.
pub fn size(font: Font, c: char, line: i32) -> PicSize {
    let h = line.max(em(font, c) as i32 + 2);
    PicSize { w: width(font, c).unwrap_or(0), h, ox: 0, oy: (h - line) / 2 }
}

/// The letter in white, or the black outline around it.
pub fn image(font: Font, c: char, line: i32, face: bool) -> Option<Image> {
    let PicSize { w, h, .. } = size(font, c, line);
    let em = em(font, c);
    let (m, grey) = font_with(c)?.rasterize(c, em);
    // where the letters stand: small ones like the game's, others in the middle
    let base = if c >= '\u{2e80}' { (h as f32 + em * 0.76) / 2.0 - 1.0 } else { h as f32 - 1.0 - em * 0.2 };
    let (left, top) = (m.xmin.max(0) + 1, base.round() as i32 - m.ymin - m.height as i32);
    let shade = |x: i32, y: i32| {
        let (x, y) = (x - left, y - top);
        let inside = (0..m.width as i32).contains(&x) && (0..m.height as i32).contains(&y);
        if inside { grey[y as usize * m.width + x as usize] } else { 0 }
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let around = || (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
            match face {
                // as bright as the game's own letters: less in the lower half
                true => {
                    let bright = match (y * 100) / h {
                        ..40 => 255,
                        40..60 => 232,
                        _ => 184,
                    };
                    rgba.extend([bright, bright, bright, shade(x, y)])
                }
                false => rgba.extend([0, 0, 0, around().map(|(dx, dy)| shade(x + dx, y + dy)).max().unwrap_or(0)]),
            }
        }
    }
    Some(Image { width: w as u32, height: h as u32, origin_x: 0, origin_y: 0, rgba })
}
