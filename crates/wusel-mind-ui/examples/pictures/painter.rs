// SPDX-License-Identifier: GPL-3.0-or-later

//! Paints a page with the processor: slow and simple, but it needs no graphics card.

use std::collections::HashMap;
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{Cmd, Color, Flat, List, Pic, faded, mixed},
    geom::Rect,
    text::Fonts,
};

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

impl Canvas {
    pub fn new(w: usize, h: usize, c: [u8; 3]) -> Canvas {
        Canvas { w, h, rgb: c.repeat(w * h) }
    }

    fn dot(&mut self, x: i32, y: i32, c: Color, part: f32, f: &Flat) {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let inside = px >= f.clip.x && py >= f.clip.y && px < f.clip.x + f.clip.w && py < f.clip.y + f.clip.h;
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || !inside {
            return;
        }
        let a = f32::from(c[3]) / 255.0 * part.clamp(0.0, 1.0) * f.alpha;
        let p = &mut self.rgb[(y as usize * self.w + x as usize) * 3..][..3];
        for k in 0..3 {
            p[k] = (f32::from(c[k]) * a + f32::from(p[k]) * (1.0 - a)).round() as u8;
        }
    }

    pub fn paint(&mut self, list: &List, fonts: &Fonts, pictures: &HashMap<Pic, Image>) {
        list.each(|cmd, f| match cmd {
            Cmd::Shape(s) => {
                let (r, radius, line, soft) = (f.rect(s.at), s.radius * f.scale, s.line * f.scale, (s.soft * f.scale).max(0.5));
                each_pixel(r, soft, self.w, self.h, |x, y| {
                    let away = outside(r, radius, x, y);
                    let t = ((y as f32 - r.y) / r.h.max(1.0)).clamp(0.0, 1.0);
                    let body = ((soft - away) / (2.0 * soft)).clamp(0.0, 1.0);
                    self.dot(x, y, mixed(s.fill, s.fill2, t), body, f);
                    if line > 0.0 {
                        let rim = (body).min((away + line + 0.5).clamp(0.0, 1.0));
                        self.dot(x, y, s.line_color, rim, f);
                    }
                });
            }
            Cmd::Text { glyphs, color, .. } => {
                for g in &list.glyphs[glyphs.start as usize..glyphs.end as usize] {
                    let Some(font) = fonts.font(g.face) else { continue };
                    let (m, bits) = font.rasterize_indexed(g.index, f32::from(g.size) * f.scale);
                    let at = f.rect(Rect::new(g.x, g.y, 0.0, 0.0));
                    let (x, y) = (at.x.round() as i32 + m.xmin, at.y.round() as i32 - m.ymin - m.height as i32);
                    for (i, b) in bits.iter().enumerate() {
                        let (gx, gy) = ((i % m.width) as i32, (i / m.width) as i32);
                        self.dot(x + gx, y + gy, *color, f32::from(*b) / 255.0, f);
                    }
                }
            }
            Cmd::Picture { pic, at, part, radius, tint } => {
                let r = f.rect(*at);
                let image = pictures.get(pic);
                each_pixel(r, 0.0, self.w, self.h, |x, y| {
                    let away = 0.5 - outside(r, radius * f.scale, x, y);
                    let c = match image {
                        // a place kept for something that is missing
                        None => faded([200, 60, 200, 255], 0.3),
                        Some(m) => {
                            let u = part.x + (x as f32 + 0.5 - r.x) / r.w * part.w;
                            let v = part.y + (y as f32 + 0.5 - r.y) / r.h * part.h;
                            let (mx, my) = ((u * m.w as f32) as usize, (v * m.h as f32) as usize);
                            let i = (my.min(m.h as usize - 1) * m.w as usize + mx.min(m.w as usize - 1)) * 4;
                            std::array::from_fn(|k| (u16::from(m.rgba[i + k]) * u16::from(tint[k]) / 255) as u8)
                        }
                    };
                    self.dot(x, y, c, away, f);
                });
            }
            _ => {}
        });
    }

    pub fn save(&self, path: &std::path::Path) {
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&self.rgb).unwrap();
    }
}

fn each_pixel(r: Rect, more: f32, w: usize, h: usize, mut f: impl FnMut(i32, i32)) {
    let (x0, y0) = ((r.x - more).floor().max(0.0) as i32, (r.y - more).floor().max(0.0) as i32);
    let (x1, y1) = ((r.x + r.w + more).ceil().min(w as f32) as i32, (r.y + r.h + more).ceil().min(h as f32) as i32);
    for y in y0..y1 {
        for x in x0..x1 {
            f(x, y);
        }
    }
}

/// How far a pixel is outside a rectangle with round corners; negative inside.
fn outside(r: Rect, radius: f32, x: i32, y: i32) -> f32 {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
    let dx = (x as f32 + 0.5 - r.x - r.w / 2.0).abs() - r.w / 2.0 + radius;
    let dy = (y as f32 + 0.5 - r.y - r.h / 2.0).abs() - r.h / 2.0 + radius;
    dx.max(dy).min(0.0) + (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - radius
}
