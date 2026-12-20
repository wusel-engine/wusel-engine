//! Text rendering with an Arial-metric TrueType font (Liberation Sans, OFL)
//! in the original's 19 font templates.

use crate::sprite::{Atlas, Batch, SpriteRef};
use std::collections::HashMap;

/// (height px, bold, colour, shadow)
const TEMPLATES: [(f32, bool, [u8; 3], bool); 19] = [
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
];

struct Glyph {
    sprite: Option<SpriteRef>,
    advance: f32,
}

pub struct TextRenderer {
    regular: fontdue::Font,
    bold: fontdue::Font,
    /// Chinese (and anything else Liberation Sans lacks): a subset of Noto
    /// Sans SC (OFL, assets/fonts/NotoSansSC-OFL.txt), loaded on first use.
    cjk: Option<fontdue::Font>,
    glyphs: HashMap<(char, u32, bool), Glyph>,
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
        })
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
        let key = (c, px as u32, bold);
        if !self.glyphs.contains_key(&key) {
            let base = if bold { &self.bold } else { &self.regular };
            if !c.is_ascii() && base.lookup_glyph_index(c) == 0 && self.cjk.is_none() {
                self.cjk = fontdue::Font::from_bytes(
                    include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf") as &[u8],
                    fontdue::FontSettings::default(),
                )
                .ok();
            }
            let base = if bold { &self.bold } else { &self.regular };
            let font = match &self.cjk {
                Some(f) if !c.is_ascii() && base.lookup_glyph_index(c) == 0 && f.lookup_glyph_index(c) != 0 => f,
                _ => base,
            };
            // Win32 font "height" is the cell height; fontdue's px is the em size
            let em = px * 0.87;
            let (m, cov) = font.rasterize(c, em);
            let sprite = (m.width > 0 && m.height > 0).then(|| {
                let rgba: Vec<u8> = cov.iter().flat_map(|&a| [255, 255, 255, a]).collect();
                let ascent = em * 0.905;
                atlas.add(
                    device,
                    queue,
                    m.width as u32,
                    m.height as u32,
                    &rgba,
                    [m.xmin as f32, ascent - m.height as f32 - m.ymin as f32],
                )
            });
            self.glyphs.insert(
                key,
                Glyph {
                    sprite,
                    advance: m.advance_width,
                },
            );
        }
        &self.glyphs[&key]
    }

    pub fn width(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        s: &str,
        template: u8,
    ) -> f32 {
        let (px, bold, _, _) = TEMPLATES[template as usize % 19];
        s.chars()
            .map(|c| self.glyph(device, queue, atlas, c, px, bold).advance)
            .sum()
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
        let (px0, bold, mut color, shadow) = TEMPLATES[template as usize % 19];
        if dim {
            color = color.map(|c| (c as f32 * 0.6) as u8);
        }
        let px = (px0 * k).round().max(6.0);
        let w: f32 = s
            .chars()
            .map(|c| self.glyph(device, queue, atlas, c, px, bold).advance)
            .sum();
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
        let tint = [color[0], color[1], color[2], 255];
        let off = (2.0 * k).round();
        let passes: &[(f32, [u8; 4])] = if shadow {
            &[(off, [0, 0, 0, 255]), (0.0, tint)]
        } else {
            &[(0.0, tint)]
        };
        for &(o, col) in passes {
            let mut x = x0;
            for c in s.chars() {
                let g = self.glyph(device, queue, atlas, c, px, bold);
                if let Some(sp) = g.sprite {
                    let at = [x.round() + o, y0.round() + o];
                    if clip {
                        batch.push_clipped(&sp, at, col, rect[0], rect[0] + rect[2]);
                    } else {
                        batch.push(&sp, at, col);
                    }
                }
                x += g.advance;
            }
        }
    }

    pub fn line_height(template: u8) -> f32 {
        TEMPLATES[template as usize % 19].0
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
        let (px, bold, color, shadow) = TEMPLATES[template as usize % 19];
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
        let tint = [
            (color[0] as f32 * k) as u8,
            (color[1] as f32 * k) as u8,
            (color[2] as f32 * k) as u8,
            255,
        ];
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
                x += g.advance;
            }
        }
    }
}
