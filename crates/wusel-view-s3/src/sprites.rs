// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures on the graphics card and the list of what is drawn in one frame.
//!
//! There is no depth buffer: everything is sorted from the back to the front
//! and drawn in that order, like the original did.

use crate::{
    look::{Lent, Look, Looks, Part, Parts, PictureId},
    pixels::{half, spread_colors, to_linear},
};
use std::collections::{HashMap, HashSet};
use wusel_gpu::fine::{Fine, FineStore, Finer, InFiles, Maker};
use wusel_gpu::sprite::{Atlas, Batch, SpriteRef};

/// Shadows are drawn as if they stood so many rows farther away: they darken
/// the ground and what is far behind, but not the neighbours.
const SHADOW_ROWS: f32 = 20.0;
/// Pictures may be halved this often for a view from far away.
const MAX_LEVEL: u8 = 3;
/// Pictures larger than this are not from a sensible look.
const MAX_SIDE: u32 = 4095;
/// The upper edge of growing walls has ten pointed teeth, this high; each is
/// made of four strips.
const TOOTH_HEIGHT: f32 = 0.1;
const TOOTH: [f32; 4] = [0.25, 0.75, 0.75, 0.25];
const STRIPS: usize = 10 * TOOTH.len();

/// Coarse drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// On the ground, below everything that stands.
    Flat,
    /// Sorted by rows.
    Standing,
    /// Marks above everything.
    Top,
}

/// Where and how the parts of a thing are drawn.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    /// The thing's point in land pixels.
    pub at: [f32; 2],
    /// Its row on the map; may lie between two.
    pub row: f32,
    pub layer: Layer,
    pub player: [u8; 3],
    /// Of the player it belongs to.
    pub looks: Lent,
    /// 0 to 1, from the fog.
    pub light: f32,
}

/// An uploaded picture.
struct Picture {
    sprite: SpriteRef,
    player: Option<SpriteRef>,
    /// Which pixels are opaque, for picking.
    mask: Mask,
}

#[derive(Debug, Clone, PartialEq)]
struct Mask {
    width: u32,
    bits: Vec<u64>,
}

impl Mask {
    fn new(width: u32, rgba: &[u8], player: Option<&[u8]>) -> Self {
        let mut bits = vec![0; (rgba.len() / 4).div_ceil(64)];
        for layer in [Some(rgba), player].into_iter().flatten() {
            for (i, p) in layer.chunks_exact(4).enumerate() {
                bits[i / 64] |= ((p[3] > 127) as u64) << (i % 64);
            }
        }
        Self { width, bits }
    }

    fn get(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 {
            return false;
        }
        let i = y as usize * self.width as usize + x as usize;
        self.bits.get(i / 64).is_some_and(|b| b >> (i % 64) & 1 == 1)
    }
}

/// The number of a look, one of its pictures, and how often it was halved.
type Key = (u8, PictureId, u8);

/// A picture that is missing, and whether it is a shadow.
pub type Wanted = (Key, bool);

/// A picture as the graphics card gets it.
pub struct Ready {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    player: Option<Vec<u8>>,
    offset: [f32; 2],
    mask: Mask,
}

struct Item {
    order: u64,
    sprite: SpriteRef,
    at: [f32; 2],
    scale: f32,
    tint: [u8; 4],
}

/// A picture that can be hit with the pointer.
struct Hit<T> {
    what: T,
    order: u64,
    picture: Key,
    at: [f32; 2],
    scale: f32,
}

/// All pictures seen so far and the sprites of the current frame. `T` tells
/// things apart for picking.
pub struct Sprites<T> {
    atlas: Atlas,
    /// Who can make [`Self::finest`], as soon as there is something to show it could be for.
    maker: Option<Maker>,
    wanted: bool,
    /// Finer pictures for some of a look's; their store is the atlas's.
    finest: Option<Box<dyn Finer>>,
    /// The largest one in the frame that is being put together: pixels of the target for one of
    /// the original's.
    finest_scale: f32,
    pictures: HashMap<Key, Option<Picture>>,
    items: Vec<Item>,
    hits: Vec<Hit<T>>,
    /// Left, top, right, bottom in land pixels.
    area: [f32; 4],
    zoom: f32,
    white: Option<SpriteRef>,
    /// After [`Self::finish`]: how many sprites there are up to the end of each
    /// row, for rows that have some; see [`Self::flat`].
    rows: Vec<(i32, usize)>,
    flat: usize,
    /// Nothing is drawn, only what is missing for it is written down.
    noted: Option<HashSet<Wanted>>,
}

impl<T: Copy> Sprites<T> {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            atlas: Atlas::new(device),
            maker: None,
            wanted: false,
            finest: None,
            finest_scale: 0.0,
            pictures: HashMap::new(),
            items: Vec::new(),
            hits: Vec::new(),
            area: [0.0; 4],
            zoom: 1.0,
            white: None,
            rows: Vec::new(),
            flat: 0,
            noted: None,
        }
    }

    /// From now on there may be finer pictures than those of the looks; `None`: no more.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        if maker.is_none() {
            (self.wanted, self.finest) = (false, None);
        }
        self.maker = maker;
    }

    /// Before the first picture of a frame. True: the atlas needs a new pipeline.
    pub fn begin_finer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let had = self.atlas.fine().is_some();
        if self.finest.is_none() {
            let made = std::mem::take(&mut self.wanted).then(|| self.maker.as_ref()?(device));
            if let Some(None) = made {
                self.maker = None;
            }
            let (from, store) = made.flatten().map(|(from, budget)| (from, FineStore::new(device, budget))).unzip();
            self.finest = from;
            if had || store.is_some() {
                self.atlas.set_fine(store);
            }
        }
        if let (Some(f), Some(store)) = (&mut self.finest, self.atlas.fine()) {
            f.update(store, device, queue, std::mem::take(&mut self.finest_scale));
        }
        had != self.atlas.fine().is_some()
    }

    /// Finer pictures are on their way.
    pub fn is_loading(&self) -> bool {
        self.finest.as_ref().map_or(self.wanted && self.maker.is_some(), |f| f.is_busy())
    }

    /// The finer one of a picture, if it is there. `scale`: land pixels for one of the original's.
    fn finer(&mut self, which: InFiles, scale: f32, color: [u8; 3]) -> Option<Fine> {
        self.wanted = true;
        let (Some(f), Some(store)) = (&mut self.finest, self.atlas.fine()) else { return None };
        self.finest_scale = self.finest_scale.max(scale * self.zoom);
        f.get(store, which, color)
    }

    /// What is added from now on is not drawn, until [`Self::missing`].
    pub fn only_note(&mut self) {
        self.noted = Some(HashSet::new());
    }

    /// The pictures of it that are not there yet.
    pub fn missing(&mut self) -> HashSet<Wanted> {
        self.noted.take().unwrap_or_default()
    }

    /// One of them; `None`: there is no such picture.
    pub fn put(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, (key, _): Wanted, ready: Option<Ready>) {
        if !self.pictures.contains_key(&key) {
            let picture = ready.map(|r| self.upload(device, queue, r));
            self.pictures.insert(key, picture);
        }
    }

    pub fn atlas(&self) -> &Atlas {
        &self.atlas
    }

    /// Starts a frame.
    pub fn begin(&mut self, area: [f32; 4], zoom: f32) {
        self.items.clear();
        self.hits.clear();
        self.area = area;
        self.zoom = zoom;
    }

    /// Sprites in this frame and pictures on the graphics card.
    pub fn count(&self) -> (usize, usize) {
        (self.items.len(), self.pictures.values().flatten().count())
    }

    /// Adds the parts of a thing. `hit`: what picking gives back for it.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        looks: &Looks,
        look: usize,
        parts: &Parts,
        spot: &Spot,
        hit: Option<T>,
    ) {
        for part in &parts.list {
            if part.visible <= 0.0 || part.alpha <= 0.0 || part.scale <= 0.0 {
                continue;
            }
            // a picture drawn much smaller than it is: take a smaller version
            let level = (-(self.zoom * part.scale).log2()).floor().clamp(0.0, MAX_LEVEL as f32);
            let key = (look as u8, part.picture, level as u8);
            if let Some(noted) = &mut self.noted {
                if !self.pictures.contains_key(&key) {
                    noted.insert((key, part.shadow));
                }
                continue;
            }
            if !self.pictures.contains_key(&key) {
                let wanted = (key, part.shadow);
                self.put(device, queue, wanted, ready(looks.get(look), wanted));
            }
            let fine = match self.maker.is_some().then(|| looks.get(look).in_files(part.picture)).flatten() {
                None => None,
                Some(which) => {
                    let casts = |p: &&Part| !p.shadow && looks.get(look).in_files(p.picture) == Some(which);
                    let of = if part.shadow { parts.list.iter().find(casts) } else { Some(part) };
                    of.and_then(|p| self.finer(which, p.scale, p.player_color.unwrap_or(spot.player)))
                }
            };
            // (a finer picture has its shadow with it)
            if part.shadow && fine.is_some() {
                continue;
            }
            let Some(Some(picture)) = self.pictures.get(&key) else { continue };
            let scale = part.scale * (1 << key.2) as f32;
            let at = self.on_pixel([spot.at[0] + part.at[0], spot.at[1] + part.at[1]]);
            if !self.shows(&picture.sprite, at, scale) {
                continue;
            }
            let order = order(part, spot, self.items.len());
            let light = |c: u8, player: u8| {
                let k = to_linear(spot.light.clamp(0.0, 1.0));
                let c = to_linear(c as f32 / 255.0) * to_linear(player as f32 / 255.0);
                (c * k * 255.0).round() as u8
            };
            let alpha = (part.alpha * 255.0).round() as u8;
            let [r, g, b] = part.tint.map(|c| light(c, 255));
            let fine = fine.map(|f| halved(f, key.2));
            let own = (SpriteRef { fine, ..picture.sprite }, [r, g, b, alpha]);
            // (and the player's colour)
            let player = picture.player.filter(|_| !part.shadow && fine.is_none()).map(|sprite| {
                let color = part.player_color.unwrap_or(spot.player);
                let [r, g, b] = [0, 1, 2].map(|i| light(part.tint[i], color[i]));
                (sprite, [r, g, b, alpha])
            });
            for (sprite, tint) in [Some(own), player].into_iter().flatten() {
                if part.visible >= 1.0 {
                    self.items.push(Item { order, sprite, at, scale, tint });
                } else {
                    for sprite in growing(&sprite, part.visible).into_iter().flatten() {
                        self.items.push(Item { order, sprite, at, scale, tint });
                    }
                }
            }
            if let Some(what) = hit.filter(|_| !part.shadow) {
                self.hits.push(Hit { what, order, picture: key, at, scale });
            }
        }
    }

    /// Whole pixels of the screen: smooth movement, but no blurred or doubled
    /// lines.
    fn on_pixel(&self, at: [f32; 2]) -> [f32; 2] {
        at.map(|v| (v * self.zoom).round() / self.zoom)
    }

    fn shows(&self, sprite: &SpriteRef, at: [f32; 2], scale: f32) -> bool {
        let start = [0, 1].map(|i| at[i] + sprite.offset[i] * scale);
        let end = [0, 1].map(|i| start[i] + sprite.size[i] * scale);
        start[0] < self.area[2]
            && end[0] > self.area[0]
            && start[1] < self.area[3]
            && end[1] > self.area[1]
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ready: Ready) -> Picture {
        let Ready { width, height, rgba, player, offset, mask } = ready;
        let mut add = |rgba: &[u8]| self.atlas.add(device, queue, width, height, rgba, offset);
        Picture { sprite: add(&rgba), player: player.map(|p| add(&p)), mask }
    }

    /// A rectangle in one colour, given as left, top, width, height.
    pub fn rectangle(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [x, y, w, h]: [f32; 4],
        color: [u8; 4],
    ) {
        let white = *self.white.get_or_insert_with(|| {
            let mut sprite = self.atlas.add(device, queue, 4, 4, &[255; 64], [0.0; 2]);
            // only the middle, so that no neighbour shines in
            let step = (sprite.uv[2] - sprite.uv[0]) / 4.0;
            let [u, v, ..] = sprite.uv;
            sprite.uv = [u + step, v + step, u + step * 3.0, v + step * 3.0];
            sprite
        });
        let sprite = SpriteRef { size: [w, h], ..white };
        let light = |c: u8| (to_linear(c as f32 / 255.0) * 255.0).round() as u8;
        let tint = [light(color[0]), light(color[1]), light(color[2]), color[3]];
        self.items.push(Item { order: u64::MAX, sprite, at: [x, y], scale: 1.0, tint });
    }

    /// Sorts everything and fills the batch.
    pub fn finish(&mut self, batch: &mut Batch) {
        batch.clear();
        self.items.sort_by_key(|item| item.order);
        self.rows.clear();
        self.flat = 0;
        for (i, item) in self.items.iter().enumerate() {
            batch.push_scaled(&item.sprite, item.at, item.scale, item.tint);
            match row_of(item.order) {
                Some(row) => match self.rows.last_mut().filter(|r| r.0 == row) {
                    Some(last) => last.1 = i + 1,
                    None => self.rows.push((row, i + 1)),
                },
                None if self.rows.is_empty() && item.order >> 60 == Layer::Flat as u64 => self.flat = i + 1,
                None => {}
            }
        }
    }

    /// The number of sprites that lie on the ground: they are the first.
    pub fn flat(&self) -> usize {
        self.flat
    }

    /// The rows in which something stands, from back to front, and how many
    /// sprites there are up to the end of each. What comes after the last one
    /// is drawn above everything.
    pub fn rows(&self) -> &[(i32, usize)] {
        &self.rows
    }

    /// The frontmost thing with an opaque pixel at a place, among those that
    /// `wanted` accepts. `near`: also accept a miss by this many land pixels.
    pub fn hit(&self, at: [f32; 2], near: f32, wanted: impl Fn(&T) -> bool) -> Option<T> {
        let mut best: Option<(u64, T)> = None;
        for hit in self.hits.iter().filter(|h| wanted(&h.what)) {
            if best.as_ref().is_some_and(|b| b.0 > hit.order) {
                continue;
            }
            let Some(Some(picture)) = self.pictures.get(&hit.picture) else { continue };
            let opaque = |dx: f32, dy: f32| {
                let x = (at[0] + dx - hit.at[0]) / hit.scale - picture.sprite.offset[0];
                let y = (at[1] + dy - hit.at[1]) / hit.scale - picture.sprite.offset[1];
                picture.mask.get(x.floor() as i32, y.floor() as i32)
            };
            let around = [(0.0, 0.0), (near, 0.0), (-near, 0.0), (0.0, near), (0.0, -near)];
            if around.into_iter().any(|(dx, dy)| opaque(dx, dy)) {
                best = Some((hit.order, hit.what));
            }
        }
        best.map(|b| b.1)
    }
}

/// Everything about a picture that needs no graphics card.
pub fn ready(look: &dyn Look, ((_, picture, level), shadow): Wanted) -> Option<Ready> {
    let mut image = look.image(picture)?;
    let (mut w, mut h) = (image.width, image.height);
    let bytes = w as usize * h as usize * 4;
    let fits = |rgba: &Vec<u8>| rgba.len() == bytes;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || !fits(&image.rgba) {
        return None;
    }
    image.player = image.player.filter(fits);
    if shadow {
        // the original mixes colours as they are on the screen, the
        // graphics card mixes light
        for pixel in image.rgba.chunks_exact_mut(4) {
            let rest = to_linear(1.0 - pixel[3] as f32 / 255.0);
            pixel.copy_from_slice(&[0, 0, 0, ((1.0 - rest) * 255.0).round() as u8]);
        }
    }
    let size = (1u32 << level) as f32;
    for _ in 0..level {
        let (before, player) = ((w, h), image.player.take());
        (image.rgba, w, h) = half(&image.rgba, before.0, before.1);
        image.player = player.map(|p| half(&p, before.0, before.1).0);
    }
    let offset = image.origin.map(|o| -o as f32 / size);
    let mask = Mask::new(w, &image.rgba, image.player.as_deref());
    spread_colors(&mut image.rgba, w as usize, 2);
    let player = image.player.filter(|p| p.chunks_exact(4).any(|p| p[3] > 0)).map(|mut p| {
        spread_colors(&mut p, w as usize, 2);
        p
    });
    Some(Ready { width: w, height: h, rgba: image.rgba, player, offset, mask })
}

/// Rows count from here in the sort key, so that none is below 0.
const FIRST_ROW: i32 = 1024;

/// Sort key: layer, row, order of submission.
fn order(part: &Part, spot: &Spot, number: usize) -> u64 {
    let layer = if part.flat { Layer::Flat } else { spot.layer };
    let shadow = if part.shadow && layer == Layer::Standing { SHADOW_ROWS } else { 0.0 };
    // sixteenths of rows; the map has far fewer than 65536 rows
    let row = ((spot.row + part.row - shadow + FIRST_ROW as f32) * 16.0).clamp(0.0, 0xff_ffff as f32);
    (layer as u64) << 60 | (row as u64) << 32 | number as u64
}

/// The row of something that stands: whoever is on the way to the next one
/// belongs to that.
fn row_of(order: u64) -> Option<i32> {
    let sixteenths = (order >> 32) as i32 & 0xff_ffff;
    (order >> 60 == Layer::Standing as u64).then(|| (sixteenths + 15) / 16 - FIRST_ROW)
}

/// A finer picture beside an original that was halved so often.
fn halved(f: Fine, times: u8) -> Fine {
    let k = 1.0 / f32::from(1u8 << times);
    Fine { size: f.size.map(|v| v * k), offset: f.offset.map(|v| v * k), ..f }
}

/// What of a finer picture lies between left, top, right and bottom, in pixels from its anchor.
fn part_of(f: &Fine, [x0, y0, x1, y1]: [f32; 4]) -> Option<Fine> {
    let (x0, y0) = (x0.max(f.offset[0]), y0.max(f.offset[1]));
    let (x1, y1) = (x1.min(f.offset[0] + f.size[0]), y1.min(f.offset[1] + f.size[1]));
    let u = |x: f32| f.uv[0] + (f.uv[2] - f.uv[0]) * (x - f.offset[0]) / f.size[0];
    let v = |y: f32| f.uv[1] + (f.uv[3] - f.uv[1]) * (y - f.offset[1]) / f.size[1];
    (x1 > x0 && y1 > y0).then(|| Fine { uv: [u(x0), v(y0), u(x1), v(y1)], size: [x1 - x0, y1 - y0], offset: [x0, y0], ..*f })
}

/// Cuts a growing picture: whole up to a line, then teeth.
fn growing(sprite: &SpriteRef, visible: f32) -> [Option<SpriteRef>; STRIPS + 1] {
    let line = 1.0 - visible.clamp(0.0, 1.0);
    let top = (line - TOOTH_HEIGHT).max(0.0);
    let cut = |x0: f32, y0: f32, x1: f32, y1: f32| {
        // whole pixels: the walls must not swim while they grow
        let px = |v: f32, i: usize| (v * sprite.size[i]).round();
        let (x0, x1, y0, y1) = (px(x0, 0), px(x1, 0), px(y0, 1), px(y1, 1));
        let u = |x: f32| sprite.uv[0] + (sprite.uv[2] - sprite.uv[0]) * x / sprite.size[0];
        let v = |y: f32| sprite.uv[1] + (sprite.uv[3] - sprite.uv[1]) * y / sprite.size[1];
        let part = || {
            // (a finer picture has its shadow with it, which may reach farther)
            let edge = |v: f32, i: usize, out: f32| if v == 0.0 || v == sprite.size[i] { out } else { sprite.offset[i] + v };
            let (left, right) = (edge(x0, 0, f32::MIN), edge(x1, 0, f32::MAX));
            let (top, bottom) = (edge(y0, 1, f32::MIN), edge(y1, 1, f32::MAX));
            let fine = sprite.fine.map(|f| part_of(&f, [left, top, right, bottom]));
            (fine != Some(None)).then(|| SpriteRef {
                page: sprite.page,
                uv: [u(x0), v(y0), u(x1), v(y1)],
                size: [x1 - x0, y1 - y0],
                offset: [sprite.offset[0] + x0, sprite.offset[1] + y0],
                fine: fine.flatten(),
            })
        };
        (x1 > x0 && y1 > y0).then(part).flatten()
    };
    std::array::from_fn(|i| {
        if i == STRIPS {
            return cut(0.0, line, 1.0, 1.0);
        }
        let n = STRIPS as f32;
        let top = line - (line - top) * TOOTH[i % TOOTH.len()];
        cut(i as f32 / n, top, (i + 1) as f32 / n, line)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite() -> SpriteRef {
        SpriteRef { page: 0, uv: [0.0, 0.0, 0.5, 1.0], size: [100.0, 50.0], offset: [-50.0, -40.0], fine: None }
    }

    #[test]
    fn walls_grow_from_below() {
        let area = |s: &SpriteRef| s.size[0] * s.size[1];
        let total = |visible| growing(&sprite(), visible).iter().flatten().map(area).sum::<f32>();
        assert!(total(0.2) < total(0.5) && total(0.5) < total(0.9));
        assert_eq!(total(1.0), 5000.0);
        let whole = growing(&sprite(), 0.5)[STRIPS].unwrap();
        assert_eq!((whole.size, whole.offset), ([100.0, 25.0], [-50.0, -15.0]));
        assert_eq!(whole.uv, [0.0, 0.5, 0.5, 1.0]);
    }

    /// The finer one is smaller here, but reaches farther to the right with its shadow.
    #[test]
    fn finer_walls_grow_as_well() {
        let f = Fine { layer: 2, uv: [0.0, 0.0, 1.0, 1.0], size: [100.0, 40.0], offset: [-40.0, -30.0], team: [0; 4] };
        let s = SpriteRef { fine: Some(f), ..sprite() };
        let below = growing(&s, 0.5)[STRIPS].unwrap().fine.unwrap();
        assert_eq!((below.offset, below.size, below.uv), ([-40.0, -15.0], [100.0, 25.0], [0.0, 0.375, 1.0, 1.0]));
        assert!(growing(&s, 1.0).iter().flatten().all(|s| s.fine.is_some()));
        // left of what there is of it
        let left = growing(&s, 0.9)[0];
        assert!(left.is_none_or(|s| s.fine.is_some()));
        assert_eq!((halved(f, 2).size, halved(f, 2).offset, halved(f, 2).uv), ([25.0, 10.0], [-10.0, -7.5], f.uv));
    }

    #[test]
    fn drawing_order() {
        let mut parts = Parts::default();
        parts.shadow(PictureId(1));
        parts.push(PictureId(2));
        parts.push(PictureId(3)).row(0.5);
        parts.push(PictureId(4)).flat();
        let spot = |row, layer| {
            Spot { at: [0.0; 2], row, layer, player: [0; 3], looks: Lent::default(), light: 1.0 }
        };
        let key = |part: usize, row| order(&parts.list[part], &spot(row, Layer::Standing), part);
        assert!(key(0, 30.0) < key(1, 30.0));
        assert!(key(0, 30.0) < key(1, 11.0), "a shadow does not darken the neighbours");
        assert!(key(0, 30.0) > key(1, 9.0), "but what stands far behind");
        assert!(key(1, 31.0) > key(2, 30.0));
        assert!(key(3, 400.0) < key(0, 0.0), "flat things lie below all shadows");
        let mark = order(&parts.list[1], &spot(0.0, Layer::Top), 0);
        assert!(mark > key(2, 700.0));
        assert_eq!([key(1, 30.0), key(2, 30.0), key(0, 5.0), key(3, 30.0), mark].map(row_of), [
            Some(30), Some(31), Some(-15), None, None
        ]);
    }

    #[test]
    fn masks() {
        let rgba = [[0, 0, 0, 255], [0; 4], [0; 4], [0; 4]].concat();
        let player = [[0; 4], [0; 4], [0; 4], [1, 1, 1, 255]].concat();
        let mask = Mask::new(2, &rgba, Some(&player));
        let hits = [(0, 0), (1, 0), (0, 1), (1, 1), (2, 0), (-1, 0), (0, 9)];
        assert_eq!(hits.map(|(x, y)| mask.get(x, y)), [
            true, false, false, true, false, false, false
        ]);
    }
}
