//! Text rendering with an Arial-metric TrueType font (Liberation Sans, OFL)
//! in the original's 19 font templates, and one of our own.

use crate::sprite::{Atlas, Batch, SpriteRef, linear};
use std::collections::HashMap;

/// (height px, bold, colour, shadow)
const TEMPLATES: [(f32, bool, [u8; 3], bool); 21] = [
    (23.0, true, [117, 193, 219], true),
    (20.0, true, [254, 254, 254], true),
    (20.0, true, [254, 0, 0], true),
    (18.0, true, [254, 254, 254], true),
    (18.0, false, [254, 254, 254], true),
    (16.0, false, [0, 254, 254], true),
    (15.0, true, [254, 254, 254], false),
    (15.0, true, [254, 254, 254], true),
    (15.0, false, [0, 0, 0], false),
    (15.0, false, [254, 254, 254], true),
    (15.0, false, [254, 0, 0], true),
    (14.0, true, [254, 254, 254], true),
    (12.0, true, [254, 254, 0], true),
    (14.0, true, [254, 0, 0], true),
    (14.0, true, [117, 193, 219], true),
    (25.0, true, [128, 64, 64], false),
    (20.0, true, [128, 64, 64], false),
    (29.0, true, [117, 193, 219], true),
    (18.0, true, [254, 0, 0], true),
    (15.0, true, [254, 254, 0], true),
    (15.0, true, [0, 0, 0], false),
];

/// The template of the rows of a list.
pub const ROW: u8 = 7;

/// The chosen one of them: ours, the original has no yellow letters as large as theirs.
pub const CHOSEN: u8 = 19;

/// What is around letters of [`ROW`] that stand on the land itself: ours, too.
pub const AROUND: u8 = 20;

/// The em size of a font of cell height `px`, as Windows picks it: whole
/// pixels, by Arial's (and Liberation Sans') ascent + descent of 2288 units in
/// an em of 2048.
fn em(px: f32) -> f32 {
    (px * 2048.0 / 2288.0).round()
}

struct Glyph {
    sprite: Option<SpriteRef>,
}

pub struct TextRenderer {
    regular: fontdue::Font,
    bold: fontdue::Font,
    /// Chinese (and anything else Liberation Sans lacks): a subset of Noto
    /// Sans SC (OFL, assets/fonts/NotoSansSC-OFL.txt), loaded on first use.
    cjk: Option<fontdue::Font>,
    glyphs: HashMap<(char, u32, bool, u32), Glyph>,
    /// Letter widths by (letter, cell height, bold), whole pixels as Windows
    /// sets them: they decide where a line breaks.
    widths: HashMap<(char, u32, bool), f32>,
    /// Pixels of the screen for one here: the letters of an enlarged interface are made as large
    /// as they are seen, on the same places.
    pub dense: f32,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl TextRenderer {
    pub fn new() -> anyhow::Result<Self> {
        let load = |b: &[u8]| {
            fontdue::Font::from_bytes(b, fontdue::FontSettings::default())
                .map_err(|e| anyhow::anyhow!(e))
        };
        Ok(Self {
            regular: load(include_bytes!(
                "../../../assets/fonts/LiberationSans-Regular.ttf"
            ))?,
            bold: load(include_bytes!(
                "../../../assets/fonts/LiberationSans-Bold.ttf"
            ))?,
            cjk: None,
            glyphs: HashMap::new(),
            widths: HashMap::new(),
            dense: 1.0,
        })
    }

    /// The font that has the letter.
    fn font(&mut self, c: char, bold: bool) -> &fontdue::Font {
        let lacks = |f: &fontdue::Font| !c.is_ascii() && f.lookup_glyph_index(c) == 0;
        let missing = lacks(if bold { &self.bold } else { &self.regular });
        if missing && self.cjk.is_none() {
            self.cjk = fontdue::Font::from_bytes(
                include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf") as &[u8],
                fontdue::FontSettings::default(),
            )
            .ok();
        }
        match &self.cjk {
            Some(f) if missing && !lacks(f) => f,
            _ if bold => &self.bold,
            _ => &self.regular,
        }
    }

    /// How far the pen moves on after a letter at cell height `px`.
    fn advance(&mut self, c: char, px: f32, bold: bool) -> f32 {
        let key = (c, px as u32, bold);
        if let Some(w) = self.widths.get(&key) {
            return *w;
        }
        let w = self.font(c, bold).metrics(c, em(px)).advance_width.round();
        self.widths.insert(key, w);
        w
    }

    /// Width of a line at a template's own size.
    pub fn line_width(&mut self, s: &str, template: u8) -> f32 {
        let (px, bold, _, _) = TEMPLATES[template as usize % TEMPLATES.len()];
        s.chars().map(|c| self.advance(c, px, bold)).sum()
    }

    fn glyph(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        c: char,
        px: f32,
        bold: bool,
    ) -> &Glyph {
        let dense = self.dense;
        let key = (c, px as u32, bold, dense.to_bits());
        if !self.glyphs.contains_key(&key) {
            let font = self.font(c, bold);
            // Win32 font "height" is the cell height; fontdue's px is the em size
            let em = em(px) * dense;
            let (m, cov) = font.rasterize(c, em);
            let sprite = (m.width > 0 && m.height > 0).then(|| {
                let rgba: Vec<u8> = cov.iter().flat_map(|&a| [255, 255, 255, a]).collect();
                let ascent = (em * 0.905).round();
                let offset = [m.xmin as f32, ascent - m.height as f32 - m.ymin as f32];
                let mut sprite = atlas.add(device, queue, m.width as u32, m.height as u32, &rgba, offset.map(|v| v / dense));
                sprite.size = sprite.size.map(|v| v / dense);
                sprite
            });
            self.glyphs.insert(key, Glyph { sprite });
        }
        &self.glyphs[&key]
    }

    pub fn width(
        &mut self,
        _: &wgpu::Device,
        _: &wgpu::Queue,
        _: &mut Atlas,
        s: &str,
        template: u8,
    ) -> f32 {
        self.line_width(s, template)
    }

    /// Like `draw`, with the template's size multiplied by `k` (scaled menus).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_scaled(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        s: &str,
        template: u8,
        rect: [f32; 4],
        align: Align,
        vcenter: bool,
        k: f32,
    ) {
        self.draw_styled(device, queue, atlas, batch, s, template, rect, align, vcenter, k, false, false);
    }

    /// `draw_scaled` with the original's text-control options: `clip` cuts
    /// the line at the rectangle's sides, `dim` draws the colour × 0.6
    /// (disabled controls).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_styled(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        s: &str,
        template: u8,
        rect: [f32; 4],
        align: Align,
        vcenter: bool,
        k: f32,
        clip: bool,
        dim: bool,
    ) {
        let (px0, bold, mut color, shadow) = TEMPLATES[template as usize % TEMPLATES.len()];
        if dim {
            color = color.map(|c| (c as f32 * 0.6) as u8);
        }
        let px = (px0 * k).round().max(6.0);
        // letters stand as at the template's own size, so that a line is as
        // long as it was measured
        let w = self.line_width(s, template) * k;
        let x0 = match align {
            Align::Left => rect[0],
            Align::Center => rect[0] + (rect[2] - w) / 2.0,
            Align::Right => rect[0] + rect[2] - w,
        };
        let y0 = if vcenter {
            rect[1] + (rect[3] - px) / 2.0
        } else {
            rect[1]
        };
        let tint = linear([color[0], color[1], color[2], 255]);
        let off = (2.0 * k).round();
        let passes: &[(f32, [u8; 4])] = if shadow {
            &[(off, [0, 0, 0, 255]), (0.0, tint)]
        } else {
            &[(0.0, tint)]
        };
        // (all letters of a line begin on the same pixel of the screen)
        let dense = self.dense;
        let dot = |v: f32| (v * dense).round() / dense;
        for &(o, col) in passes {
            let mut x = x0;
            for c in s.chars() {
                let g = self.glyph(device, queue, atlas, c, px, bold);
                if let Some(sp) = g.sprite {
                    let at = [dot(x) + o, dot(y0) + o];
                    if clip {
                        batch.push_clipped(&sp, at, col, rect[0], rect[0] + rect[2]);
                    } else {
                        batch.push(&sp, at, col);
                    }
                }
                x += self.advance(c, px0, bold) * k;
            }
        }
    }

    pub fn line_height(template: u8) -> f32 {
        TEMPLATES[template as usize % TEMPLATES.len()].0
    }

    /// Draw `s` in a rectangle with the template's colour (and shadow).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        batch: &mut Batch,
        s: &str,
        template: u8,
        rect: [f32; 4],
        align: Align,
        vcenter: bool,
        disabled: bool,
    ) {
        let (px, bold, color, shadow) = TEMPLATES[template as usize % TEMPLATES.len()];
        let w = self.width(device, queue, atlas, s, template);
        let x0 = match align {
            Align::Left => rect[0],
            Align::Center => rect[0] + (rect[2] - w) / 2.0,
            Align::Right => rect[0] + rect[2] - w,
        };
        let y0 = if vcenter {
            rect[1] + (rect[3] - px) / 2.0
        } else {
            rect[1]
        };
        let k = if disabled { 0.6 } else { 1.0 };
        let [r, g, b] = color.map(|c| (c as f32 * k) as u8);
        let tint = linear([r, g, b, 255]);
        let passes: &[(f32, [u8; 4])] = if shadow {
            &[(2.0, [0, 0, 0, 255]), (0.0, tint)]
        } else {
            &[(0.0, tint)]
        };
        for &(off, col) in passes {
            let mut x = x0;
            for c in s.chars() {
                let g = self.glyph(device, queue, atlas, c, px, bold);
                if let Some(sp) = g.sprite {
                    batch.push(&sp, [x.round() + off, y0.round() + off], col);
                }
                x += self.advance(c, px, bold);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_row_keeps_its_letters() {
        let [row, chosen] = [ROW, CHOSEN].map(|t| TEMPLATES[t as usize]);
        assert_eq!((row.0, row.1, row.3), (chosen.0, chosen.1, chosen.3));
        assert_ne!(row.2, chosen.2);
    }
}
