//! Drawing of the front-end screens: `GUISet*Startscreens.DAT` containers
//! in the 800×600 design space, pillar-boxed and scaled to the window,
//! plus text with the original's formats.

use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_formats::guidat::{Container, Control};
use std::collections::HashMap;

/// Runtime state of a front-end control (what the screen logic sets).
#[derive(Clone, Default)]
pub struct MCtl {
    pub text: Option<String>,
    pub hidden: bool,
    pub disabled: bool,
    pub pressed: bool,
    /// Replacement image (normal, pressed) and font template.
    pub image: Option<(u16, u16)>,
    pub font: Option<u8>,
    /// Logo mode: show player logo n of gfx set 1.
    pub logo: Option<u16>,
}

/// Borrowed drawing context for one frame.
pub struct Painter<'a> {
    pub dev: &'a wgpu::Device,
    pub q: &'a wgpu::Queue,
    pub sets: &'a mut Sets,
    pub sprites: &'a mut SpriteCache,
    pub batch: &'a mut Batch,
    pub text: &'a mut TextRenderer,
    /// 1×1 white texel sprite (panels, rectangles).
    pub white: SpriteRef,
    /// Design → window: scale and horizontal offset.
    pub k: f32,
    pub ox: f32,
    /// Hovered control (design coordinates of the pointer → id).
    pub hover: Option<u16>,
}

/// Window rectangle → design rectangle helper for hit tests.
pub fn inside(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

/// Control types that react to the mouse.
pub fn clickable(kind: u8) -> bool {
    matches!(kind, 0..=3 | 5 | 13 | 17 | 18 | 19 | 20)
}

/// A control that the game's files do not have: a text (4) or a button (17: goes on while it is
/// held), with the pictures of its two states.
pub fn own_control(id: u16, [x, y, width, height]: [u16; 4], kind: u8, (image, pressed_image): (u16, u16)) -> Control {
    Control {
        x,
        y,
        width,
        height,
        image,
        id,
        edit_max: 0,
        edit_flags: 0,
        pressed_image,
        tooltip: 0xFFFF,
        tooltip_extra: 0xFFFF,
        kind,
        font: 7,
        state: 0,
        group: 0,
        param2: 0,
        text_format: if kind == 4 { 4 } else { 0 },
    }
}

/// Topmost visible clickable control of a container at a design point.
pub fn hit(c: &Container, st: &HashMap<u16, MCtl>, x: f32, y: f32) -> Option<u16> {
    let (cx, cy) = (c.x as f32, c.y as f32);
    c.controls
        .iter()
        .rev()
        .filter(|k| clickable(k.kind) && k.state & 0x08 == 0)
        .filter(|k| st.get(&k.id).is_none_or(|s| !s.hidden && !s.disabled))
        .find(|k| {
            inside(
                [
                    cx + k.x as f32,
                    cy + k.y as f32,
                    k.width as f32,
                    k.height as f32,
                ],
                x,
                y,
            )
        })
        .map(|k| k.id)
}

/// Break `s` into lines no wider than `w`, as `width` measures them: at spaces,
/// and between the characters of Chinese and Japanese, which have none.
pub fn wrap(s: &str, w: f32, mut width: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.replace("\r\n", "\n").split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            for (i, piece) in pieces(word).into_iter().enumerate() {
                let space = if i == 0 && !cur.is_empty() { " " } else { "" };
                let cand = format!("{cur}{space}{piece}");
                if !cur.is_empty() && width(&cand) > w {
                    lines.push(std::mem::replace(&mut cur, piece.to_string()));
                } else {
                    cur = cand;
                }
            }
        }
        lines.push(cur);
    }
    lines
}

/// Where a line may end inside a word. (Not before a closing mark, nor after an
/// opening one.)
fn pieces(word: &str) -> Vec<&str> {
    let wide = |c: char| matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}');
    let mut cuts = vec![0];
    let mut before = None;
    for (i, c) in word.char_indices() {
        let may_end = |b: char| (wide(b) || wide(c)) && !"（《“「『".contains(b) && !"。，、：；！？）》”」』".contains(c);
        if before.is_some_and(may_end) {
            cuts.push(i);
        }
        before = Some(c);
    }
    cuts.push(word.len());
    cuts.windows(2).map(|c| &word[c[0]..c[1]]).collect()
}

impl Painter<'_> {
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.ox + x * self.k, y * self.k]
    }

    /// GUI image `img` of gfx set `set` with its top-left at design (x, y).
    pub fn image(&mut self, set: u32, img: u16, x: f32, y: f32, tint: [u8; 4]) -> bool {
        let Some(gfx) = self.sets.get(set) else {
            return false;
        };
        let Some(s) = self.sprites.get(self.dev, self.q, gfx, img as usize, 0) else {
            return false;
        };
        let p = self.at(x, y);
        self.batch.push_scaled(&s, p, self.k, tint);
        true
    }

    /// A GUI image under the pointer (`lit`) or of a disabled control (grey).
    pub fn image_shaded(&mut self, set: u32, img: u16, x: f32, y: f32, lit: bool) -> bool {
        let Some(gfx) = self.sets.get(set) else {
            return false;
        };
        let Some(s) = self.sprites.get_shaded(self.dev, self.q, gfx, img as usize, lit) else {
            return false;
        };
        let p = self.at(x, y);
        self.batch.push_scaled(&s, p, self.k, [255; 4]);
        true
    }

    /// A map preview (square image of the tile grid) drawn sheared like the
    /// landscape into a w×h area: a parallelogram of width h whose top row
    /// is shifted right by w − h (the preview frames of the menus).
    pub fn preview(&mut self, s: &SpriteRef, r: [f32; 4]) {
        let side = r[3].min(r[2]);
        let shear = (r[2] - side).max(0.0);
        let rows = (side * self.k).round().max(1.0) as usize;
        let (v0, v1) = (s.uv[1], s.uv[3]);
        for i in 0..rows {
            let f0 = i as f32 / rows as f32;
            let f1 = (i + 1) as f32 / rows as f32;
            let mut slice = *s;
            slice.uv = [s.uv[0], v0 + (v1 - v0) * f0, s.uv[2], v0 + (v1 - v0) * f1];
            let x = r[0] + shear * (1.0 - (f0 + f1) / 2.0);
            let y = r[1] + side * f0;
            let p = self.at(x, y);
            self.batch.push_rect(
                &slice,
                [
                    p[0],
                    p[1],
                    side * self.k,
                    (side / rows as f32) * self.k + 0.5,
                ],
                [255; 4],
            );
        }
    }

    pub fn rect(&mut self, r: [f32; 4], c: [u8; 4]) {
        let p = self.at(r[0], r[1]);
        let w = self.white;
        self.batch
            .push_rect(&w, [p[0], p[1], r[2] * self.k, r[3] * self.k], c);
    }

    /// The label with a button's name below the pointer (design pixels).
    pub fn label(&mut self, name: &str, (x, y): (f32, f32)) {
        let [x, y] = self.at(x, y);
        let (white, right) = (self.white, self.at(800.0, 0.0)[0]);
        crate::label::draw(self.dev, self.q, &mut self.sprites.atlas, self.text, self.batch, &white, name, (x, y), right, self.k);
    }

    /// Width of `s` in design pixels.
    pub fn width(&mut self, s: &str, font: u8) -> f32 {
        self.text
            .width(self.dev, self.q, &mut self.sprites.atlas, s, font)
    }

    /// Break `s` into lines no wider than `w` design pixels.
    pub fn wrap(&mut self, s: &str, font: u8, w: f32) -> Vec<String> {
        wrap(s, w, |line| self.width(line, font))
    }

    /// One line of text in a design rectangle.
    pub fn line(&mut self, s: &str, font: u8, r: [f32; 4], align: Align, vcenter: bool) {
        let p = self.at(r[0], r[1]);
        self.text.draw_scaled(
            self.dev,
            self.q,
            &mut self.sprites.atlas,
            self.batch,
            s,
            font,
            [p[0], p[1], r[2] * self.k, r[3] * self.k],
            align,
            vcenter,
            self.k,
        );
    }

    /// Text with a `textFormat`: 3..5 single line vertically centred, the
    /// others wrapped from the top. `skip` lines are scrolled away;
    /// returns the total number of lines.
    pub fn text_fmt(&mut self, s: &str, font: u8, r: [f32; 4], fmt: u8, skip: usize) -> usize {
        self.text_fmt_dim(s, font, r, fmt, skip, false)
    }

    /// `text_fmt`; `dim`: a disabled control's text (colour × 0.6).
    pub fn text_fmt_dim(&mut self, s: &str, font: u8, r: [f32; 4], fmt: u8, skip: usize, dim: bool) -> usize {
        let align = match fmt {
            1 | 4 | 7 => Align::Center,
            2 | 5 => Align::Right,
            _ => Align::Left,
        };
        if matches!(fmt, 3..=5) {
            // single lines keep their font and are cut at the control's
            // sides when they do not fit
            let p = self.at(r[0], r[1]);
            self.text.draw_styled(
                self.dev,
                self.q,
                &mut self.sprites.atlas,
                self.batch,
                s,
                font,
                [p[0], p[1], r[2] * self.k, r[3] * self.k],
                align,
                true,
                self.k,
                true,
                dim,
            );
            return 1;
        }
        let lines = self.wrap(s, font, r[2]);
        let lh = TextRenderer::line_height(font);
        let rows = ((r[3] / lh).floor() as usize).max(1);
        for (i, l) in lines.iter().skip(skip).take(rows).enumerate() {
            self.line(
                l,
                font,
                [r[0], r[1] + i as f32 * lh, r[2], lh],
                align,
                false,
            );
        }
        lines.len()
    }

    /// Lines that fit into a rectangle of height `h` with `font`.
    pub fn rows(font: u8, h: f32) -> usize {
        ((h / TextRenderer::line_height(font)).floor() as usize).max(1)
    }

    /// Draw a container: background, image controls (pressed/disabled
    /// variants), then the texts of `st` with each control's font and format.
    pub fn container(&mut self, set: u32, c: &Container, st: &HashMap<u16, MCtl>) {
        let (cx, cy) = (c.x as f32, c.y as f32);
        if c.background > 0 {
            self.image(set, c.background, cx, cy, [255; 4]);
        }
        let mut texts: Vec<(Control, String, bool)> = Vec::new();
        for k in &c.controls {
            let s = st.get(&k.id).cloned().unwrap_or_default();
            if s.hidden || k.state & 0x08 != 0 {
                continue;
            }
            let (x, y) = (cx + k.x as f32, cy + k.y as f32);
            // images: buttons, radios, toggles, static images, tracks
            if let Some(n) = s.logo {
                // player logo, placed at the control's corner
                if let Some(gfx) = self.sets.get(1) {
                    if let Some(sp) = self.sprites.get(self.dev, self.q, gfx, 2 * n as usize, 0) {
                        let p = self.at(x, y);
                        self.batch.push_rect(&sp, [p[0], p[1], sp.size[0] * self.k, sp.size[1] * self.k], [255; 4]);
                    }
                }
            } else if matches!(k.kind, 0..=3 | 6 | 13 | 16 | 17 | 18) {
                let (normal, pressed) = s.image.unwrap_or((k.image, k.pressed_image));
                let img = if s.pressed && pressed > 0 { pressed } else { normal };
                // 0 is no picture in the files, but the first one if asked for
                if img > 0 || s.image.is_some() {
                    let lit = self.hover == Some(k.id) && k.kind != 6;
                    if s.disabled || lit {
                        self.image_shaded(set, img, x, y, !s.disabled);
                    } else {
                        self.image(set, img, x, y, [255; 4]);
                    }
                }
            } else if (self.hover == Some(k.id) || s.pressed) && matches!(k.kind, 19 | 20) {
                self.rect(
                    [x, y, k.width as f32, k.height as f32],
                    [255, 240, 200, if s.pressed { 55 } else { 30 }],
                );
            }
            if let Some(t) = s.text.filter(|t| !t.is_empty()) {
                texts.push((k.clone(), t, s.disabled || s.pressed));
            }
        }
        for (k, t, _) in texts {
            let p = if st.get(&k.id).is_some_and(|s| s.pressed) {
                1.0
            } else {
                0.0
            };
            let r = [
                cx + k.x as f32 + 2.0 + p,
                cy + k.y as f32 + k.param2.min(0) as f32 + p,
                k.width as f32 - 4.0,
                k.height as f32,
            ];
            // text buttons are single lines, vertically centred
            let fmt = if matches!(k.kind, 13 | 19) && k.text_format < 3 {
                k.text_format + 3
            } else {
                k.text_format
            };
            let font = st.get(&k.id).and_then(|s| s.font).unwrap_or(k.font);
            // disabled controls keep their font, in colour × 0.6
            let dim = st.get(&k.id).is_some_and(|s| s.disabled);
            self.text_fmt_dim(&t, font, r, fmt, 0, dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_where_they_may() {
        let of = |s: &str, w: usize| wrap(s, w as f32, |l| l.chars().count() as f32);
        assert_eq!(of("one two  three\nfour", 7), ["one two", "three", "four"]);
        assert_eq!(of("unbreakable x", 4), ["unbreakable", "x"]);
        assert_eq!(of("在原版中，水井会“枯竭”。", 4), ["在原版", "中，水井", "会“枯", "竭”。"]);
        assert_eq!(of("按 Shift 连续", 7), ["按 Shift", "连续"]);
        assert_eq!(of("", 5), [""]);
    }
}
