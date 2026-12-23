//! Puts the interface's [`Draw`] commands on the screen with `wusel-gpu`.
//!
//! Every frame: [`Renderer::begin`], [`Renderer::add`] for each player's
//! interface, [`Renderer::prepare`], then in the render pass for every layer
//! `n` below [`Renderer::layers`]: [`Renderer::draw`], and if
//! [`Renderer::world`] gives a place, the engine's own drawing of the world
//! there (the observation windows).

use crate::{
    geom::Rect,
    look::Pic,
    paint::Draw,
};
use std::{collections::HashMap, sync::Arc};
use wusel_formats_s2::Image;
use wusel_gpu::{
    Camera,
    sprite::{Atlas, Batch, SpritePipeline, SpriteRef},
};

/// Part of the screen in which the engine shows the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldView {
    /// Which call of [`Renderer::add`] it came from, and the number of the
    /// observation window.
    pub player: usize,
    pub window: u32,
    /// x, y, width, height in pixels of the screen.
    pub area: [u32; 4],
}

/// Where the pictures come from: [`crate::art::Art`] or [`crate::first::art::FirstArt`].
pub trait Pictures: Send {
    /// The pixels of a picture. `bright`: twice as bright, for chosen buttons.
    fn image(&self, pic: Pic, bright: bool) -> Option<Image>;
}

struct Layer {
    batch: Batch,
    world: Option<WorldView>,
}

/// Room in the atlas for pictures that change.
struct Slot {
    image: Arc<Image>,
    sprite: SpriteRef,
    used: bool,
}

pub struct Renderer {
    art: Box<dyn Pictures>,
    atlas: Atlas,
    format: wgpu::TextureFormat,
    pipelines: Vec<SpritePipeline>,
    sprites: HashMap<(Pic, bool), Option<SpriteRef>>,
    slots: Vec<Slot>,
    layers: Vec<Layer>,
    players: usize,
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, art: Box<dyn Pictures>) -> Self {
        Self {
            art,
            atlas: Atlas::new(device),
            format,
            pipelines: Vec::new(),
            sprites: HashMap::new(),
            slots: Vec::new(),
            layers: Vec::new(),
            players: 0,
        }
    }

    /// Begins a new frame.
    pub fn begin(&mut self) {
        self.layers.clear();
        self.players = 0;
        self.slots.iter_mut().for_each(|s| s.used = false);
    }

    /// Adds one player's interface, whose view begins at `origin` on the
    /// screen.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], origin: (u32, u32), scale: u32) {
        let player = self.players;
        self.players += 1;
        if self.layers.is_empty() {
            self.layers.push(Layer { batch: Batch::default(), world: None });
        }
        let (ox, oy, k) = (origin.0 as f32, origin.1 as f32, scale as f32);
        let place = |r: &Rect| [ox + r.x as f32 * k, oy + r.y as f32 * k, r.w as f32 * k, r.h as f32 * k];
        for d in draws {
            match d {
                Draw::Quad { pic, bright, part, to, tint } => {
                    let Some(s) = self.sprite(device, queue, *pic, *bright) else { continue };
                    let mut s = s;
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
                    if let Some(l) = self.layers.last_mut() {
                        l.batch.push_rect(&s, place(to), tint);
                    }
                }
                Draw::Picture { image, to } => {
                    let s = self.picture(device, queue, image);
                    if let Some(l) = self.layers.last_mut() {
                        l.batch.push_rect(&s, place(to), [255; 4]);
                    }
                }
                Draw::World { window, to } => {
                    let area = place(to).map(|v| v.max(0.0) as u32);
                    if let Some(l) = self.layers.last_mut() {
                        l.world = Some(WorldView { player, window: *window, area });
                    }
                    self.layers.push(Layer { batch: Batch::default(), world: None });
                }
            }
        }
    }

    fn sprite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pic: Pic, bright: bool) -> Option<SpriteRef> {
        if let Some(s) = self.sprites.get(&(pic, bright)) {
            return *s;
        }
        let image = self.art.image(pic, bright);
        let s = image.map(|i| self.atlas.add(device, queue, i.width, i.height, &i.rgba, [0.0; 2]));
        self.sprites.insert((pic, bright), s);
        s
    }

    fn picture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, image: &Arc<Image>) -> SpriteRef {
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
        while self.pipelines.len() < self.layers.len() {
            self.pipelines.push(SpritePipeline::new(device, self.format, &self.atlas));
        }
        let camera = Camera { center: [width as f32 / 2.0, height as f32 / 2.0], zoom: 1.0 };
        for (l, p) in self.layers.iter().zip(&mut self.pipelines) {
            p.prepare(device, queue, &l.batch, camera.matrix(width, height));
        }
    }

    pub fn layers(&self) -> usize {
        self.layers.len()
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: usize) {
        if let (Some(l), Some(p)) = (self.layers.get(layer), self.pipelines.get(layer)) {
            p.draw(pass, &self.atlas, &l.batch);
        }
    }

    /// Where the engine shows the world after layer `layer`.
    pub fn world(&self, layer: usize) -> Option<WorldView> {
        self.layers.get(layer)?.world
    }
}

/// Transparency is mixed in linear light. This makes black darken as much as
/// on the original's screen.
fn linear_shade(alpha: u8) -> u8 {
    let rest = 1.0 - alpha as f32 / 255.0;
    ((1.0 - rest.powf(2.2)) * 255.0).round() as u8
}
