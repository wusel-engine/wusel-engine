//! Text rendering with an Arial-metric TrueType font (Liberation Sans, OFL)
//! in the original's 19 font templates, and one of our own.

use crate::quick::Quickly;
use crate::sprite::{Atlas, Batch, SpriteRef, linear};
use std::collections::HashMap;

/// (height px, bold, colour, shadow)
const TEMPLATES: [(f32, bool, [u8; 3], bool); 32] = [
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
    (14.0, true, [150, 232, 110], true),
    (14.0, true, [250, 164, 84], true),
    (14.0, true, [255, 176, 46], true),
    (14.0, true, [207, 211, 214], true),
    (13.0, true, [254, 254, 254], true),
    (13.0, true, [185, 179, 164], true),
    (12.0, true, [143, 227, 107], true),
    (12.0, true, [255, 138, 74], true),
    (12.0, true, [185, 179, 164], true),
    (15.0, true, [255, 216, 107], true),
    (17.0, true, [254, 254, 254], true),
];

/// The template of the rows of a list.
pub const ROW: u8 = 7;

/// The chosen one of them: ours, the original has no yellow letters as large as theirs.
pub const CHOSEN: u8 = 19;

/// What is around letters of [`ROW`] that stand on the land itself: ours, too.
pub const AROUND: u8 = 20;

/// Of goods on their way: those that come, and those that are fetched. Ours, too.
pub const COMES: u8 = 21;
pub const GOES: u8 = 22;

/// What everybody waits for, and what is only told: ours, too.
pub const SLOWS: u8 = 23;
pub const CALM: u8 = 24;

/// The overview of Settlers IV: a number, and one that is nothing. Below them, a little smaller: what
/// is more or free, what is less or missing, and nothing of that. Ours, too.
pub const COUNT: u8 = 25;
pub const NOTHING: u8 = 26;
pub const MORE: u8 = 27;
pub const LESS: u8 = 28;
pub const LESS_NOTHING: u8 = 29;
/// The name of a box there, in the gold of its frame.
pub const TITLE: u8 = 30;

/// A number in the bar over the land.
pub const IN_BAR: u8 = 31;

/// The em size of a font of cell height `px`, as Windows picks it: whole
/// pixels, by Arial's (and Liberation Sans') ascent + descent of 2288 units in
/// an em of 2048.
fn em(px: f32) -> f32 {
    (px * 2048.0 / 2288.0).round()
}

/// How often letters are drawn: their shadow, a dark edge all around if they are to have one, and
/// they themselves. `k`: how large they are.
fn passes(shadow: bool, edge: bool, k: f32, tint: [u8; 4]) -> Vec<([f32; 2], [u8; 4])> {
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    let (far, near) = ((2.0 * k).round(), k.round().max(1.0));
    let around = [[-near, -near], [near, -near], [-near, near], [near, near], [0.0, -near], [-near, 0.0]];
    let edges = around.into_iter().filter(|_| shadow && edge).map(|at| (at, BLACK));
    let shade = shadow.then_some(([far; 2], BLACK));
    shade.into_iter().chain(edges).chain([([0.0; 2], tint)]).collect()
}

struct Glyph {
    sprite: Option<SpriteRef>,
}

pub struct TextRenderer {
    /// Letters with a shadow have a dark edge, too: they can be read on any ground.
    pub edge: bool,
    regular: fontdue::Font,
    bold: fontdue::Font,
    /// Chinese (and anything else Liberation Sans lacks): a subset of Noto
    /// Sans SC (OFL, assets/fonts/NotoSansSC-OFL.txt), loaded on first use.
    cjk: Option<fontdue::Font>,
    glyphs: HashMap<(char, u32, bool, u32), Glyph, Quickly>,
    /// Letter widths by (letter, cell height, bold), whole pixels as Windows
    /// sets them: they decide where a line breaks.
    widths: HashMap<(char, u32, bool), f32, Quickly>,
    /// Pixels of the screen for one here: the letters of an enlarged interface are made as large
    /// as they are seen, on the same places.
    pub dense: f32,
    /// Instead of the colour of a template, until it is taken back.
    pub instead: Option<[u8; 3]>,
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
            glyphs: HashMap::default(),
            widths: HashMap::default(),
            edge: false,
            dense: 1.0,
            instead: None,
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
        color = self.instead.unwrap_or(color);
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
        let passes = passes(shadow, self.edge, k, tint);
        // (all letters of a line begin on the same pixel of the screen)
        let dense = self.dense;
        let dot = |v: f32| (v * dense).round() / dense;
        for &([right, down], col) in &passes {
            let mut x = x0;
            for c in s.chars() {
                let g = self.glyph(device, queue, atlas, c, px, bold);
                if let Some(sp) = g.sprite {
                    let at = [dot(x) + right, dot(y0) + down];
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

    /// How wide a line is in letters of any size.
    pub fn wide(&mut self, s: &str, px: f32, bold: bool) -> f32 {
        s.chars().map(|c| self.advance(c, px, bold)).sum()
    }

    /// Letters of any size and colour, with a soft shadow; `at`: the upper left corner of the line.
    #[allow(clippy::too_many_arguments)]
    pub fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: &mut Atlas, batch: &mut Batch, s: &str, px: f32, bold: bool, [r, g, b]: [u8; 3], at: [f32; 2]) {
        const SHADE: [u8; 4] = [0, 0, 0, 160];
        for (off, tint) in [(1.0, SHADE), (0.0, linear([r, g, b, 255]))] {
            let mut x = at[0].round();
            for c in s.chars() {
                if let Some(sp) = self.glyph(device, queue, atlas, c, px, bold).sprite {
                    batch.push(&sp, [x + off, at[1].round() + off], tint);
                }
                x += self.advance(c, px, bold);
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
        let passes = passes(shadow, self.edge, 1.0, tint);
        for &([right, down], col) in &passes {
            let mut x = x0;
            for c in s.chars() {
                let g = self.glyph(device, queue, atlas, c, px, bold);
                if let Some(sp) = g.sprite {
                    batch.push(&sp, [x.round() + right, y0.round() + down], col);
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

    #[test]
    fn letters_are_drawn_over_what_is_behind_them() {
        let drawn = |shadow, edge| passes(shadow, edge, 1.0, [9; 4]);
        assert_eq!(drawn(true, false), [([2.0; 2], [0, 0, 0, 255]), ([0.0; 2], [9; 4])]);
        assert_eq!((drawn(false, true).len(), drawn(true, true).len()), (1, 8));
        assert_eq!(drawn(true, true).last(), Some(&([0.0; 2], [9; 4])));
    }
}
