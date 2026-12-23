// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures and letters for the windows. Everything is made in the size in
//! which it is shown and then drawn pixel by pixel, so it is sharp at every
//! scale and textures have no seams.

use std::collections::HashMap;
use std::sync::Arc;
use wusel_formats_wl::model::{BuildingId, Data};
use wusel_formats_wl::sheet::{self, Picture, Scale};
use wusel_formats_wl::{Files, model};
use wusel_gpu::Gpu;
use wusel_gpu::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};

pub type Rgb = [u8; 3];
/// Left, top, width and height.
pub type Rect = [f32; 4];

/// What a picture shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Image {
    File(String),
    /// Without its colours: a button that does nothing now.
    Grey(String),
    /// A texture with a colour added.
    Tinted(&'static str, Rgb),
    /// A building as it stands on the land, in a player's colour.
    House(BuildingId, Rgb),
    /// A tree, a rock and the like, by its number.
    Thing(u32),
    /// Made by us; its number, with a version that says when it changed.
    Own(u32, u32),
}

impl Image {
    pub fn file(path: impl Into<String>) -> Image {
        Image::File(path.into())
    }
}

struct Shown {
    sprite: SpriteRef,
    /// Of the original, in pixels.
    size: [f32; 2],
}

struct Glyph {
    sprite: Option<SpriteRef>,
    left: f32,
    /// From the base line up.
    bottom: f32,
}

const FONTS: [&str; 2] = ["i18n/fonts/DejaVu/DejaVuSans.ttf", "i18n/fonts/DejaVu/DejaVuSans-Bold.ttf"];
/// For letters those do not have.
const OTHERS: &str = "i18n/fonts/MicroHei/wqy-microhei.ttc";
/// Pages of the atlas after which it is made anew.
const MOST: u64 = 48 << 20;

pub struct Art {
    files: Arc<Files>,
    data: Arc<Data>,
    atlas: Atlas,
    pipeline: SpritePipeline,
    white: SpriteRef,
    used: u64,
    pictures: HashMap<(Image, u32, u32), Option<Shown>>,
    /// Sizes of pictures by path.
    sizes: HashMap<Image, Option<[f32; 2]>>,
    own: HashMap<u32, (u32, Picture)>,
    fonts: [Option<fontdue::Font>; 2],
    other: Option<Option<fontdue::Font>>,
    glyphs: HashMap<(char, u32, bool), Glyph>,
    widths: HashMap<(char, bool), f32>,
}

fn font(files: &Files, path: &str) -> Option<fontdue::Font> {
    let bytes = files.read(path).map_err(|e| log::warn!("no font: {e}")).ok()?;
    let made = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default());
    made.map_err(|e| log::warn!("{path}: {e}")).ok()
}

/// The size in which widths are measured; others are parts of it, so that a
/// window has the same shape at every scale.
const MEASURED: f32 = 64.0;

impl Art {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, files: Arc<Files>, data: Arc<Data>) -> Art {
        let mut atlas = Atlas::new(&gpu.device);
        let white = atlas.add(&gpu.device, &gpu.queue, 2, 2, &[255; 16], [0.0; 2]);
        let pipeline = SpritePipeline::new(&gpu.device, format, &atlas);
        let fonts = FONTS.map(|path| font(&files, path));
        Art {
            files,
            data,
            atlas,
            pipeline,
            white,
            used: 0,
            pictures: HashMap::new(),
            sizes: HashMap::new(),
            own: HashMap::new(),
            fonts,
            other: None,
            glyphs: HashMap::new(),
            widths: HashMap::new(),
        }
    }

    /// A picture of our own under a number; `version` changes with it.
    pub fn put(&mut self, number: u32, version: u32, picture: Picture) {
        self.pictures.retain(|k, _| !matches!(k.0, Image::Own(n, _) if n == number));
        self.sizes.retain(|k, _| !matches!(k, Image::Own(n, _) if *n == number));
        self.own.insert(number, (version, picture));
    }

    /// Before a picture is put together: throws everything away when it has
    /// become too much.
    pub fn begin(&mut self, gpu: &Gpu) {
        if self.used < MOST {
            return;
        }
        self.atlas = Atlas::new(&gpu.device);
        self.white = self.atlas.add(&gpu.device, &gpu.queue, 2, 2, &[255; 16], [0.0; 2]);
        self.used = 0;
        self.pictures.clear();
        self.glyphs.clear();
    }

    fn read(&self, image: &Image) -> Option<Picture> {
        let file = |path: &str| Picture::read(&self.files, path).map_err(|e| log::warn!("{e}")).ok();
        match image {
            Image::File(path) => file(path),
            Image::Grey(path) => {
                let mut p = file(path)?;
                for c in p.rgba.chunks_exact_mut(4) {
                    let grey = (u32::from(c[0]) * 77 + u32::from(c[1]) * 151 + u32::from(c[2]) * 28) >> 8;
                    c[..3].fill(grey as u8);
                    c[3] /= 2;
                }
                Some(p)
            }
            Image::Tinted(path, color) => {
                let mut p = file(path)?;
                for c in p.rgba.chunks_exact_mut(4) {
                    (0..3).for_each(|i| c[i] = c[i].saturating_add(color[i]));
                }
                Some(p)
            }
            Image::House(b, color) => house(&self.files, &self.data.buildings.get(b.index())?.object, *color),
            Image::Thing(n) => house(&self.files, &self.data.immovables.get(*n as usize)?.object, [255; 3]),
            Image::Own(n, version) => self.own.get(n).filter(|o| o.0 == *version).map(|o| o.1.clone()),
        }
    }

    /// Width and height in the interface's own pixels.
    pub fn size(&mut self, image: &Image) -> [f32; 2] {
        if !self.sizes.contains_key(image) {
            let size = self.read(image).map(|p| [p.width as f32, p.height as f32]);
            self.sizes.insert(image.clone(), size);
        }
        self.sizes[image].unwrap_or([0.0; 2])
    }

    /// The font that has a letter: 0 or 1, or 2 for the other one.
    fn font_of(&mut self, c: char, bold: bool) -> Option<&fontdue::Font> {
        let has = |f: &Option<fontdue::Font>| f.as_ref().is_some_and(|f| f.has_glyph(c));
        let own = usize::from(bold);
        if !c.is_control() && !has(&self.fonts[own]) {
            let files = &self.files;
            let other = self.other.get_or_insert_with(|| font(files, OTHERS));
            if has(other) {
                return self.other.as_ref()?.as_ref();
            }
        }
        self.fonts[own].as_ref().or(self.fonts[0].as_ref())
    }

    fn letter(&mut self, c: char, bold: bool) -> f32 {
        if let Some(w) = self.widths.get(&(c, bold)) {
            return *w;
        }
        let width = self.font_of(c, bold).map_or(0.6, |f| f.metrics(c, MEASURED).advance_width / MEASURED);
        self.widths.insert((c, bold), width);
        width
    }

    /// How wide a line is.
    pub fn width(&mut self, text: &str, px: f32, bold: bool) -> f32 {
        text.chars().map(|c| self.letter(c, bold)).sum::<f32>() * px
    }

    /// Breaks a text into lines. Paragraphs end with `\n`.
    pub fn lines(&mut self, text: &str, px: f32, bold: bool, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let (mut line, mut used) = (String::new(), 0.0);
            for word in words(paragraph) {
                let long = self.width(word.trim_end(), px, bold);
                if used + long > width && !line.is_empty() {
                    lines.push(line.trim_end().to_owned());
                    (line, used) = (String::new(), 0.0);
                }
                line.push_str(word);
                used += self.width(word, px, bold);
            }
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// The end of a text that is too long for its place.
    pub fn cut(&mut self, text: &str, px: f32, bold: bool, width: f32) -> String {
        if self.width(text, px, bold) <= width {
            return text.to_owned();
        }
        let mut left = width - self.letter('…', bold) * px;
        let mut out = String::new();
        for c in text.chars() {
            left -= self.letter(c, bold) * px;
            if left < 0.0 {
                break;
            }
            out.push(c);
        }
        out.trim_end().to_owned() + "…"
    }

    /// Of a line of this size.
    pub fn line_height(px: f32) -> f32 {
        (px * 1.25).round()
    }

    fn picture(&mut self, gpu: &Gpu, image: &Image, w: u32, h: u32) -> Option<&SpriteRef> {
        let key = (image.clone(), w, h);
        if !self.pictures.contains_key(&key) {
            let made = self.read(image).filter(|p| p.width > 0 && w > 0 && h > 0 && w <= 2000 && h <= 2000).map(|p| {
                let size = [p.width as f32, p.height as f32];
                let p = if (p.width, p.height) == (w, h) { p } else { resize(&p, w, h) };
                self.used += u64::from(w * h) * 4;
                Shown { sprite: self.atlas.add(&gpu.device, &gpu.queue, w, h, &p.rgba, [0.0; 2]), size }
            });
            self.pictures.insert(key.clone(), made);
        }
        self.pictures[&key].as_ref().map(|s| {
            debug_assert!(s.size[0] > 0.0);
            &s.sprite
        })
    }

    fn glyph(&mut self, gpu: &Gpu, c: char, px: u32, bold: bool) -> &Glyph {
        let key = (c, px, bold);
        if !self.glyphs.contains_key(&key) {
            let made = self.font_of(c, bold).map(|f| f.rasterize(c, px as f32));
            let glyph = match made {
                Some((m, cover)) if m.width > 0 && m.height > 0 => {
                    let rgba: Vec<u8> = cover.iter().flat_map(|a| [255, 255, 255, *a]).collect();
                    let (w, h) = (m.width as u32, m.height as u32);
                    self.used += u64::from(w * h) * 4;
                    let sprite = self.atlas.add(&gpu.device, &gpu.queue, w, h, &rgba, [0.0; 2]);
                    Glyph { sprite: Some(sprite), left: m.xmin as f32, bottom: m.ymin as f32 }
                }
                _ => Glyph { sprite: None, left: 0.0, bottom: 0.0 },
            };
            self.glyphs.insert(key, glyph);
        }
        &self.glyphs[&key]
    }

    pub fn prepare(&mut self, gpu: &Gpu, batch: &Batch, size: (u32, u32)) {
        let camera = wusel_gpu::Camera { center: [size.0 as f32 / 2.0, size.1 as f32 / 2.0], zoom: 1.0 };
        self.pipeline.prepare(&gpu.device, &gpu.queue, batch, camera.matrix(size.0, size.1));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, batch: &Batch, which: std::ops::Range<usize>) {
        self.pipeline.draw_some(pass, &self.atlas, batch, which);
    }
}

/// With the space behind them. Chinese may break after every letter.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let wide = |c: char| ('\u{2e80}'..='\u{9fff}').contains(&c) || ('\u{ac00}'..='\u{d7a3}').contains(&c) || ('\u{ff00}'..='\u{ffef}').contains(&c);
    let mut letters = text.char_indices().peekable();
    while let Some((at, c)) = letters.next() {
        let end = at + c.len_utf8();
        let next = letters.peek().map(|n| n.1);
        if (c == ' ' && next != Some(' ')) || wide(c) || next.is_some_and(|n| wide(n) && c != ' ' && !"（《“".contains(c)) {
            out.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// The first picture of a building that stands there.
fn house(files: &Files, object: &model::Object, color: Rgb) -> Option<Picture> {
    let animation = object.animation("idle").or(object.animations.first())?;
    let sprites = sheet::sprites(files, animation, Scale::One).map_err(|e| log::warn!("{e}")).ok()?;
    let frame = (animation.representative_frame as usize).min(sprites.frames.len().checked_sub(1)?);
    sprites.colored(frame, color)
}

/// Another size, by the share that each old pixel has in a new one.
fn resize(p: &Picture, w: u32, h: u32) -> Picture {
    let shares = |old: u32, new: u32| -> Vec<Vec<(usize, f32)>> {
        let k = old as f32 / new as f32;
        let one = |n: u32| {
            if k >= 1.0 {
                let (from, to) = (n as f32 * k, (n + 1) as f32 * k);
                let part = |i: u32| ((i + 1) as f32).min(to) - (i as f32).max(from);
                return (from as u32..(to.ceil() as u32).min(old)).map(|i| (i as usize, part(i) / k)).filter(|s| s.1 > 0.0).collect();
            }
            let at = ((n as f32 + 0.5) * k - 0.5).clamp(0.0, (old - 1) as f32);
            let i = at as u32;
            vec![(i as usize, 1.0 - at.fract()), ((i + 1).min(old - 1) as usize, at.fract())]
        };
        (0..new).map(one).collect()
    };
    let (columns, rows) = (shares(p.width, w), shares(p.height, h));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in &rows {
        for column in &columns {
            let mut sum = [0.0f32; 4];
            for (y, a) in row {
                for (x, b) in column {
                    let at = (y * p.width as usize + x) * 4;
                    let alpha = f32::from(p.rgba[at + 3]) * a * b;
                    (0..3).for_each(|i| sum[i] += f32::from(p.rgba[at + i]) * alpha);
                    sum[3] += alpha;
                }
            }
            let color = |v: f32| if sum[3] > 0.0 { (v / sum[3]).round() as u8 } else { 0 };
            rgba.extend([color(sum[0]), color(sum[1]), color(sum[2]), sum[3].round().min(255.0) as u8]);
        }
    }
    Picture { width: w, height: h, rgba }
}

/// Paints into a batch, in pixels of the window.
pub struct Pen<'a> {
    pub art: &'a mut Art,
    pub gpu: &'a Gpu,
    pub batch: &'a mut Batch,
    /// Nothing is painted beyond.
    pub clip: Rect,
}

fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let (r, u) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    [x, y, (r - x).max(0.0), (u - y).max(0.0)]
}

impl Pen<'_> {
    /// Paints with less room for a while: give the old one back afterwards.
    pub fn within(&mut self, rect: Rect) -> Rect {
        let clip = meet(self.clip, rect);
        std::mem::replace(&mut self.clip, clip)
    }

    fn put(batch: &mut Batch, clip: Rect, s: &SpriteRef, at: Rect, tint: [u8; 4]) {
        let seen = meet(clip, at);
        if seen[2] <= 0.0 || seen[3] <= 0.0 {
            return;
        }
        if seen == at {
            return batch.push_rect(s, at, tint);
        }
        let k = [(s.uv[2] - s.uv[0]) / at[2], (s.uv[3] - s.uv[1]) / at[3]];
        let (u, v) = (s.uv[0] + (seen[0] - at[0]) * k[0], s.uv[1] + (seen[1] - at[1]) * k[1]);
        let part = SpriteRef { uv: [u, v, u + seen[2] * k[0], v + seen[3] * k[1]], ..*s };
        batch.push_rect(&part, seen, tint);
    }

    pub fn fill(&mut self, rect: Rect, color: [u8; 4]) {
        let white = self.art.white;
        // (only its middle, there is nothing beside it)
        let c = [(white.uv[0] + white.uv[2]) / 2.0, (white.uv[1] + white.uv[3]) / 2.0];
        let white = SpriteRef { uv: [c[0], c[1], c[0], c[1]], ..white };
        Self::put(self.batch, self.clip, &white, rect, color);
    }

    /// Stretched over a rectangle.
    pub fn image(&mut self, image: &Image, rect: Rect, alpha: u8) {
        let rect = rect.map(f32::round);
        if let Some(s) = self.art.picture(self.gpu, image, rect[2] as u32, rect[3] as u32) {
            Self::put(self.batch, self.clip, s, rect, [255, 255, 255, alpha]);
        }
    }

    /// Over and over again; `k`: its scale.
    pub fn tiles(&mut self, image: &Image, rect: Rect, k: f32) {
        let size = self.art.size(image).map(|v| (v * k).round().max(1.0));
        if let Some(s) = self.art.picture(self.gpu, image, size[0] as u32, size[1] as u32) {
            let clip = meet(self.clip, rect);
            let mut y = rect[1];
            while y < rect[1] + rect[3] {
                let mut x = rect[0];
                while x < rect[0] + rect[2] {
                    Self::put(self.batch, clip, s, [x, y, size[0], size[1]], [255; 4]);
                    x += size[0];
                }
                y += size[1];
            }
        }
    }

    /// One line. `at`: its left end and its top. Returns where it ends.
    pub fn text(&mut self, text: &str, at: [f32; 2], px: f32, bold: bool, color: Rgb, shadow: bool) -> f32 {
        let size = px.round().max(6.0) as u32;
        let base = at[1] + (px * 0.97).round();
        let mut end = at[0];
        let drop = (px / 14.0).round().max(1.0);
        for dark in [true, false] {
            if dark && !shadow {
                continue;
            }
            let mut x = at[0];
            for c in text.chars() {
                let g = self.art.glyph(self.gpu, c, size, bold);
                let (left, bottom, sprite) = (g.left, g.bottom, g.sprite);
                if let Some(s) = sprite {
                    let d = if dark { drop } else { 0.0 };
                    let place = [(x + left).round() + d, (base - bottom - s.size[1]).round() + d, s.size[0], s.size[1]];
                    let color = if dark { [0, 0, 0, 255] } else { [color[0], color[1], color[2], 255] };
                    Self::put(self.batch, self.clip, &s, place, color);
                }
                // (as wide as measured, whatever the size of the picture)
                x += self.art.letter(c, bold) * px;
            }
            end = x;
        }
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_their_spaces() {
        assert_eq!(words("a  few words"), ["a  ", "few ", "words"]);
        assert_eq!(words("修路 now"), ["修", "路", " ", "now"]);
        assert_eq!(words(""), [""; 0]);
    }

    #[test]
    fn sizes_keep_the_average() {
        let p = Picture { width: 2, height: 2, rgba: [[0, 0, 0, 255], [200, 200, 200, 255], [200, 200, 200, 255], [0, 0, 0, 255]].concat() };
        assert_eq!(resize(&p, 1, 1).rgba, [100, 100, 100, 255]);
        let large = resize(&p, 4, 4);
        assert_eq!(large.rgba[..4], [0, 0, 0, 255]);
        assert_eq!(large.rgba.len(), 64);
        // What cannot be seen has no part in the colour.
        let p = Picture { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 255, 0, 0] };
        assert_eq!(resize(&p, 1, 1).rgba, [255, 0, 0, 128]);
    }

    #[test]
    fn clips() {
        assert_eq!(meet([0.0, 0.0, 10.0, 10.0], [5.0, 8.0, 10.0, 10.0]), [5.0, 8.0, 5.0, 2.0]);
        assert_eq!(meet([0.0, 0.0, 4.0, 4.0], [5.0, 8.0, 10.0, 10.0])[2..], [0.0, 0.0]);
    }
}
