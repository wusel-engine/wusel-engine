//! Puts the interface's [`Draw`] commands on the screen with `wusel-gpu`.
//!
//! Every frame: [`Renderer::begin`], [`Renderer::add`] for each player's
//! interface, [`Renderer::prepare`], then in the render pass, after the world,
//! [`Renderer::draw`].

use crate::{
    art::{Art, Lender},
    geom::Rect,
    look::{Font, Fonts, Pic, Size},
    paint::Draw,
};
use std::{collections::HashMap, sync::Arc};
use wusel_formats_s3::picture::Picture;
use wusel_gpu::{
    Camera,
    ahead::{Ahead, deadline},
    sprite::{Atlas, Batch, SpritePipeline, SpriteRef},
};

/// Room in the atlas for pictures that change.
struct Slot {
    image: Arc<Picture>,
    sprite: SpriteRef,
    used: bool,
}

type LetterKey = (Font, Size, u32, char);

/// A letter in the atlas, with its place from where it stands.
type Glyph = (SpriteRef, i32, i32);

pub struct Renderer {
    art: Art,
    fonts: Arc<Fonts>,
    atlas: Atlas,
    pipeline: SpritePipeline,
    batch: Batch,
    sprites: HashMap<Pic, Option<SpriteRef>>,
    letters: HashMap<LetterKey, Option<Glyph>>,
    slots: Vec<Slot>,
    /// Pictures of other looks that will be needed soon.
    ahead: Ahead<Pic, Option<Picture>>,
}

impl Renderer {
    /// `fonts`: the same as in the players' [`crate::look::Look`]s.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, art: Art, fonts: Arc<Fonts>) -> Self {
        let atlas = Atlas::new(device);
        Self {
            art,
            fonts,
            pipeline: SpritePipeline::new(device, format, &atlas),
            atlas,
            batch: Batch::default(),
            sprites: HashMap::new(),
            letters: HashMap::new(),
            slots: Vec::new(),
            ahead: Ahead::default(),
        }
    }

    /// Who draws pictures of other looks from now on. Those that were there keep their numbers.
    pub fn lend(&mut self, lender: Lender) {
        self.art.lender = Some(lender);
    }

    /// Threads make ready the pictures of other looks that these will need. True: they are there.
    pub fn look_ahead(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw]) -> bool {
        for (pic, image) in self.ahead.made(deadline()) {
            let image = image.filter(|i| !i.is_empty());
            let atlas = &mut self.atlas;
            let place = || image.map(|i| atlas.add(device, queue, i.width, i.height, &i.rgba, [0.0; 2]));
            self.sprites.entry(pic).or_insert_with(place);
        }
        let missing = draws.iter().filter_map(|d| match d {
            Draw::Quad { pic: pic @ Pic::Lent { .. }, .. } if !self.sprites.contains_key(pic) => Some(*pic),
            _ => None,
        });
        let missing: Vec<Pic> = missing.collect();
        let Some(lender) = self.art.lender.clone().filter(|_| !missing.is_empty()) else { return true };
        self.ahead.ask(missing, move |pic| match pic {
            Pic::Lent { look, thing, w, h } => lender(look, thing, w as u32, h as u32),
            _ => None,
        });
        false
    }

    /// Begins a new frame.
    pub fn begin(&mut self) {
        self.batch.clear();
        self.slots.iter_mut().for_each(|s| s.used = false);
    }

    /// Adds one player's interface, whose view begins at `origin` on the
    /// screen.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], origin: (u32, u32), scale: u32) {
        let (ox, oy, k) = (origin.0 as f32, origin.1 as f32, scale as f32);
        let place = |r: &Rect| [ox + r.x as f32 * k, oy + r.y as f32 * k, r.w as f32 * k, r.h as f32 * k];
        for d in draws {
            match d {
                Draw::Quad { pic, part, to, tint } => {
                    let Some(mut s) = self.sprite(device, queue, *pic) else { continue };
                    // A part of the picture: the same part of its place in
                    // the atlas.
                    let (w, h) = (s.size[0].max(1.0), s.size[1].max(1.0));
                    let (du, dv) = ((s.uv[2] - s.uv[0]) / w, (s.uv[3] - s.uv[1]) / h);
                    if *pic != Pic::White {
                        let (u, v) = (s.uv[0], s.uv[1]);
                        s.uv = [
                            u + part.x as f32 * du,
                            v + part.y as f32 * dv,
                            u + (part.x + part.w) as f32 * du,
                            v + (part.y + part.h) as f32 * dv,
                        ];
                    }
                    let mut tint = *tint;
                    if tint[..3] == [0, 0, 0] {
                        tint[3] = linear_shade(tint[3]);
                    }
                    self.batch.push_rect(&s, place(to), tint);
                }
                Draw::Letter { font, size, letter, x, base, color } => {
                    let key = (*font, *size, scale, *letter);
                    let Some((s, left, top)) = self.letter(device, queue, key) else { continue };
                    let at = [ox + *x as f32 * k + left as f32, oy + *base as f32 * k + top as f32];
                    let [r, g, b] = *color;
                    self.batch.push_rect(&s, [at[0], at[1], s.size[0], s.size[1]], [r, g, b, 255]);
                }
                Draw::Picture { image, to } => {
                    if image.rgba.len() != image.width as usize * image.height as usize * 4 || image.is_empty() {
                        continue;
                    }
                    let s = self.picture(device, queue, image);
                    self.batch.push_rect(&s, place(to), [255; 4]);
                }
            }
        }
    }

    fn sprite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic) -> Option<SpriteRef> {
        if let Some(s) = self.sprites.get(&pic) {
            return *s;
        }
        let image = self.art.image(pic).filter(|i| !i.is_empty());
        let s = image.map(|i| self.atlas.add(device, queue, i.width, i.height, &i.rgba, [0.0; 2]));
        self.sprites.insert(pic, s);
        s
    }

    fn letter(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: LetterKey) -> Option<Glyph> {
        if let Some(g) = self.letters.get(&key) {
            return *g;
        }
        let (font, size, scale, letter) = key;
        let (left, top, w, h, grey) = self.fonts.draw(font, size, scale, letter);
        let glyph = (w > 0 && h > 0).then(|| {
            let rgba: Vec<u8> = grey.iter().flat_map(|a| [255, 255, 255, *a]).collect();
            (self.atlas.add(device, queue, w, h, &rgba, [0.0; 2]), left, top)
        });
        self.letters.insert(key, glyph);
        glyph
    }

    fn picture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, image: &Arc<Picture>) -> SpriteRef {
        if let Some(s) = self.slots.iter_mut().find(|s| Arc::ptr_eq(&s.image, image)) {
            s.used = true;
            return s.sprite;
        }
        let same = |s: &&mut Slot| !s.used && (s.image.width, s.image.height) == (image.width, image.height);
        if let Some(s) = self.slots.iter_mut().find(same) {
            self.atlas.update(queue, &s.sprite, &image.rgba);
            (s.image, s.used) = (image.clone(), true);
            return s.sprite;
        }
        let sprite = self.atlas.add(device, queue, image.width, image.height, &image.rgba, [0.0; 2]);
        self.slots.push(Slot { image: image.clone(), sprite, used: true });
        sprite
    }

    /// `width` and `height`: size of the whole screen.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32) {
        let camera = Camera { center: [width as f32 / 2.0, height as f32 / 2.0], zoom: 1.0 };
        self.pipeline.prepare(device, queue, &self.batch, camera.matrix(width, height));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.pipeline.draw(pass, &self.atlas, &self.batch);
    }
}

/// Transparency is mixed in linear light. This makes black darken as much as
/// on the original's screen.
fn linear_shade(alpha: u8) -> u8 {
    let rest = 1.0 - alpha as f32 / 255.0;
    ((1.0 - rest.powf(2.2)) * 255.0).round() as u8
}
