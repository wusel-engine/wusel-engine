// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers IV under the map editor, drawn as in a match.

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::landscape::{HEIGHT_PX, LandscapeMesh, LandscapePipeline, TILE_H, TILE_W, point_pos};
use crate::objects::{self, OBJECTS_SET, Sets, SpriteCache};
use crate::scene;
use crate::sprite::{Batch, SpritePipeline};
use anyhow::Result;
use std::ops::RangeInclusive;
use std::path::Path;
use wusel_formats::gfx::GfxFile;
use wusel_formats::landtex::{FIRST_SET, LandTextures, NEW_WORLD};
use wusel_formats::map::{Landscape, Tile};
use wusel_input::draw::Image;
use wusel_map::doc::{Document, Game, Layer, ThingKind};
use wusel_map::edit::Changed;
use wusel_map::names;
use wusel_map_ui::eye::Measure;
use wusel_map_ui::{Canvas, Moment};

/// Sets of pictures: goods, and the first of the tribes' buildings and settlers.
const GOODS: u32 = 3;
const BUILDINGS: u32 = 10;
const SETTLERS: u32 = 20;
const TRIBES: u8 = 5;
/// Everybody looks at whoever makes the map.
const TOWARDS_US: usize = 2;
/// Milliseconds of a picture of trees and waves.
const PACE: f64 = 71.0;
/// Farther away the waves are only noise.
const WAVES_FROM: f32 = 0.5;

/// Something that stands on the map, ready to be drawn.
struct Placed {
    /// Row, then column.
    order: (u32, u32),
    set: u32,
    image: usize,
    /// From 0, for the colour.
    player: u8,
}

pub struct S4 {
    pipe: LandscapePipeline,
    /// The land stays that of the originals, whatever the player has chosen.
    plain: bool,
    mesh: Option<LandscapeMesh>,
    sprites: SpriteCache,
    sprite_pipe: SpritePipeline,
    sets: Sets,
    batch: Batch,
    device: wgpu::Device,
    /// By number of a name: the animation of the object.
    jobs: Vec<Option<usize>>,
    placed: Vec<Placed>,
    /// The greatest height so far.
    highest: u8,
}

fn tile(doc: &Document, i: usize) -> Tile {
    let byte = |l| doc.get(l, i).min(255) as u8;
    Tile {
        height: byte(Layer::Height),
        terrain: byte(Layer::Ground),
        sub: byte(Layer::Light) & 15 | byte(Layer::Dark) << 6 | doc.get(Layer::Marks, i) as u8 & 0xB0,
        // (nothing lies in the fog)
        flags: 0x40,
    }
}

/// The number of a thing in the files of this game.
fn number(kind: ThingKind, name: &str) -> Option<usize> {
    names::thing_number(Game::S4, kind, name).map(Into::into)
}

/// Where the picture of a thing is: set and image.
fn picture_of(sets: &mut Sets, kind: ThingKind, number: usize, tribe: u8, amount: u8) -> Option<(u32, usize)> {
    let mut found = |set: u32, f: &dyn Fn(&GfxFile) -> Option<usize>| Some((set, f(sets.get(set)?)?));
    match kind {
        ThingKind::Building => {
            let image = |g: &GfxFile| Some(g.layer_frames(g.building_layers(number)?.start + 1)?.0);
            // not every tribe has every building
            std::iter::once(tribe).chain(0..TRIBES).find_map(|t| found(BUILDINGS + u32::from(t), &image))
        }
        ThingKind::Settler => {
            let image = |g: &GfxFile| g.frame(objects::group_job(g, number, TOWARDS_US)?, TOWARDS_US, 0);
            std::iter::once(tribe).chain(0..TRIBES).find_map(|t| found(SETTLERS + u32::from(t), &image))
        }
        ThingKind::Vehicle => {
            let image = |g: &GfxFile| g.frame(scene::vehicle_job(number as u8), TOWARDS_US, 0);
            found(scene::vehicle_set(tribe), &image)
        }
        ThingKind::Goods => found(GOODS, &|g| g.frame(number, usize::from(amount.clamp(1, 8)) - 1, 0)),
        ThingKind::Animal => None,
    }
}

impl S4 {
    /// `root`: the folder of the game.
    pub fn open(gpu: &Gpu, format: wgpu::TextureFormat, root: &Path, doc: &Document) -> Result<S4> {
        let set = if doc.landscape() == 0 { FIRST_SET } else { NEW_WORLD };
        let textures = LandTextures::open(&root.join("Gfx"), set, true)?;
        let sprites = SpriteCache::with_hd(gpu, &root.join("Gfx"));
        Ok(S4 { plain: false, ..Self::with(gpu, format, root, (&textures, set), sprites) })
    }

    /// The land with this ground, and what stands on it as the originals drew it.
    pub fn plain(gpu: &Gpu, format: wgpu::TextureFormat, root: &Path, ground: &LandTextures) -> S4 {
        Self::with(gpu, format, root, (ground, FIRST_SET), SpriteCache::new(&gpu.device))
    }

    /// Another ground below the same things.
    pub fn lay(&mut self, gpu: &Gpu, ground: &LandTextures) {
        self.pipe.lay(&gpu.device, &gpu.queue, ground);
    }

    fn with(gpu: &Gpu, format: wgpu::TextureFormat, root: &Path, (textures, set): (&LandTextures, u32), sprites: SpriteCache) -> S4 {
        let gfx = root.join("Gfx");
        S4 {
            pipe: LandscapePipeline::new(&gpu.device, &gpu.queue, format, textures, set),
            plain: true,
            mesh: None,
            sprite_pipe: SpritePipeline::with(&gpu.device, format, &sprites.atlas, crate::options::pixels()),
            sprites,
            sets: Sets::new(&gfx),
            batch: Batch::default(),
            device: gpu.device.clone(),
            jobs: Vec::new(),
            placed: Vec::new(),
            highest: 0,
        }
    }

    fn place(&mut self, doc: &Document) {
        self.placed.clear();
        let tribes: Vec<u8> = doc.info().players.iter().map(|p| names::tribe_number(Game::S4, &p.tribe).unwrap_or(0) as u8).collect();
        for t in doc.things() {
            let tribe = t.owner.checked_sub(1).and_then(|o| tribes.get(usize::from(o))).copied().unwrap_or(0);
            let Some(n) = number(t.kind, doc.names().get(t.name)) else { continue };
            let Some((set, image)) = picture_of(&mut self.sets, t.kind, n, tribe, t.amount) else { continue };
            self.placed.push(Placed { order: (t.y.into(), t.x.into()), set, image, player: t.owner.saturating_sub(1) });
        }
        self.placed.sort_by_key(|p| p.order);
    }

    /// Everything on the land that can be seen, from the back to the front.
    fn fill(&mut self, gpu: &Gpu, now: &Moment, camera: &Camera) {
        let doc = now.doc;
        let (w, h) = doc.size();
        let (w, h) = (i32::from(w), i32::from(h));
        let tick = (now.time * 1000.0 / PACE) as usize;
        let waves = now.eye.zoom >= WAVES_FROM && (self.plain || !self.pipe.waves());
        let (heights, objects, grounds) = (doc.layer(Layer::Height), doc.layer(Layer::Object), doc.layer(Layer::Ground));
        let S4 { sprites, sets, batch, jobs, placed, highest, .. } = self;
        let mut put = |gfx: &GfxFile, image: usize, player: u8, at: [f32; 2]| {
            if let Some(s) = sprites.get(&gpu.device, &gpu.queue, gfx, image, player) {
                batch.push(&s, scene::snap_to_pixels(camera, at, s.offset), [255; 4]);
            }
        };
        // what stands farther down can reach into the picture
        let rows = now.eye.rows(&MEASURE, u16::from(*highest));
        let (top, end) = ((*rows.start()).max(0), (rows.end() + 22).min(h - 1));
        let mut next = placed.partition_point(|p| (p.order.0 as i32) < top);
        for y in top..=end {
            let columns = now.eye.columns(&MEASURE, y);
            let (left, right) = ((columns.start() - 8).max(0), (columns.end() + 8).min(w - 1));
            let row = (y * w) as usize;
            let high = |x: i32| heights.get(row + x as usize).map_or(0, |h| (*h).min(255) as u8);
            if let Some(gfx) = sets.get(OBJECTS_SET) {
                for x in left..=right {
                    let i = row + x as usize;
                    if waves
                        && let Some((job, shift)) = grounds.get(i).and_then(|g| objects::wave_job(x, y, [w, h], (*g).min(255) as u8))
                        && let Some(image) = gfx.frame(job, 0, (tick + y as usize) % gfx.frame_count(job, 0).max(1))
                    {
                        let p = point_pos(x as u32, y as u32, 0);
                        put(gfx, image, 0, [p[0] + shift[0], p[1] + shift[1]]);
                    }
                    let Some(&obj) = objects.get(i).filter(|o| **o != 0) else { continue };
                    let Some(job) = jobs.get(usize::from(obj)).copied().flatten() else { continue };
                    let frame = objects::moves(obj, x, y).picture(tick as u32, tick as u32, gfx.frame_count(job, 0), 0);
                    if let Some(image) = gfx.frame(job, 0, frame) {
                        put(gfx, image, 0, point_pos(x as u32, y as u32, high(x)));
                    }
                }
            }
            while let Some(p) = placed.get(next).filter(|p| p.order.0 as i32 <= y) {
                next += 1;
                let x = p.order.1 as i32;
                if (left..=right).contains(&x)
                    && let Some(gfx) = sets.get(p.set)
                {
                    put(gfx, p.image, p.player, point_pos(x as u32, y as u32, high(x)));
                }
            }
        }
    }
}

const MEASURE: Measure = Measure { across: TILE_W, down: TILE_H, lift: HEIGHT_PX };

/// Without the shadow and the empty rim.
fn cut(image: &wusel_formats::gfx::Image) -> Option<Image> {
    let seen = |i: usize| image.rgba.get(i * 4 + 3) == Some(&255);
    let (w, mut area) = (image.width, [u32::MAX, u32::MAX, 0, 0]);
    for i in (0..(w * image.height) as usize).filter(|i| seen(*i)) {
        let (x, y) = (i as u32 % w, i as u32 / w);
        area = [area[0].min(x), area[1].min(y), area[2].max(x + 1), area[3].max(y + 1)];
    }
    let [left, top, right, bottom] = area;
    if left >= right {
        return None;
    }
    let mut rgba = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
    for y in top..bottom {
        for i in (y * w + left) as usize..(y * w + right) as usize {
            rgba.extend_from_slice(if seen(i) { &image.rgba[i * 4..i * 4 + 4] } else { &[0; 4] });
        }
    }
    Some(Image { w: right - left, h: bottom - top, rgba })
}

impl Canvas for S4 {
    fn measure(&self) -> Measure {
        MEASURE
    }

    fn zoom(&self) -> RangeInclusive<f32> {
        0.0625..=4.0
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        let (w, h) = doc.size();
        let height = |i: usize| doc.get(Layer::Height, i).min(255) as u8;
        match &mut self.mesh {
            Some(mesh) if !changed.whole => {
                let cells = || changed.cells.iter().map(|i| *i as usize);
                mesh.change(cells(), |i| tile(doc, i));
                self.highest = cells().map(height).fold(self.highest, u8::max);
            }
            mesh => {
                let tiles = (0..doc.cells()).map(|i| tile(doc, i)).collect();
                *mesh = Some(LandscapeMesh::new(&self.device, Landscape { w: w.into(), h: h.into(), tiles }, self.pipe.soft()));
                self.highest = (0..doc.cells()).map(height).max().unwrap_or(0);
                self.jobs.clear();
            }
        }
        if let Some(gfx) = self.sets.get(OBJECTS_SET) {
            for n in self.jobs.len()..doc.names().len() {
                let object = names::object_number(Game::S4, doc.names().get(n as u16));
                self.jobs.push(object.and_then(|o| objects::object_job(gfx, o.into())));
            }
        }
        if changed.whole || changed.things || changed.info {
            self.place(doc);
        }
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment) {
        let (w, h) = now.eye.size;
        let camera = Camera { center: [now.eye.middle.0, now.eye.middle.1], zoom: now.eye.zoom }.on_pixels((w, h));
        let half = [w as f32 / 2.0 / camera.zoom, h as f32 / 2.0 / camera.zoom];
        let [x, y] = camera.center;
        let seen = [x - half[0], y - half[1], x + half[0], y + half[1]];
        if !self.plain {
            self.pipe.update(&gpu.device, &gpu.queue);
        }
        if let Some(mesh) = &mut self.mesh {
            mesh.soften(self.pipe.soft());
            mesh.rebuild(gpu, seen);
        }
        self.sprites.begin_frame(&gpu.device, &gpu.queue, camera.zoom);
        self.batch.clear();
        self.sprites.finer = true;
        self.fill(gpu, now, &camera);
        self.sprites.finer = false;
        let matrix = camera.matrix(w, h);
        self.sprite_pipe.seen_at(camera.zoom);
        self.sprite_pipe.prepare(&gpu.device, &gpu.queue, &self.batch, matrix);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("land of the map editor"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some(mesh) = &self.mesh {
            let clock = (!self.plain).then_some(now.time * 1000.0);
            self.pipe.draw(&gpu.queue, &mut pass, mesh, matrix, seen, camera.zoom, clock);
        }
        self.sprite_pipe.draw(&mut pass, &self.sprites.atlas, &self.batch);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn has_pictures(&self) -> bool {
        true
    }

    fn picture(&mut self, name: &str) -> Option<Image> {
        let object = names::object_number(Game::S4, name).and_then(|o| {
            let gfx = self.sets.get(OBJECTS_SET)?;
            Some((OBJECTS_SET, gfx.frame(objects::object_job(gfx, o.into())?, 0, 0)?))
        });
        let kinds = [ThingKind::Building, ThingKind::Settler, ThingKind::Vehicle, ThingKind::Goods];
        let (set, image) = object.or_else(|| kinds.into_iter().find_map(|k| picture_of(&mut self.sets, k, number(k, name)?, 0, 8)))?;
        cut(&self.sets.get(set)?.image_for(image, 0).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map_ui::eye::Eye;
    use wusel_map_ui::look;
    use wusel_match::{GameId, files};

    /// The land is there, and after a change it looks as if it had always
    /// been so.
    #[test]
    fn draws_what_was_changed() {
        let Some(root) = files::folder(GameId::S4) else { return eprintln!("no Settlers IV, not tested") };
        const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
        let gpu = Gpu::new(None, Gpu::instance(None)).unwrap();
        let maps = [root.join("Map/Singleplayer/Aeneas.map"), root.join("Map/User/Aeneas.map")];
        let shipped = || walk(&root.join("Map")).into_iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")));
        let path = maps.into_iter().find(|p| p.exists()).or_else(shipped).expect("a map");
        let doc = wusel_map::formats::open(&path).unwrap();
        let whole = Changed { whole: true, ..Changed::default() };
        let mut canvas = S4::open(&gpu, FORMAT, &root, &doc).unwrap();
        canvas.show(&doc, &whole);

        let (w, h) = doc.size();
        let grid = doc.grid();
        let at = doc.info().players.iter().find_map(|p| p.start).unwrap_or((w / 2, h / 2));
        let start = grid.index(at.0, at.1).unwrap();
        let (x, y) = MEASURE.flat(grid.hex(start));
        let lift = f32::from(doc.get(Layer::Height, start)) * MEASURE.lift;
        let eye = Eye { middle: (x, y - lift), zoom: 1.0, size: (320, 240) };
        let picture = |canvas: &mut S4, doc: &Document| {
            let now = Moment { doc, eye, time: 1.0 };
            let draw = |canvas: &mut S4| crate::shot::pixels(&gpu, FORMAT, eye.size, |view, _, _| canvas.draw(&gpu, view, &now)).unwrap();
            // (HD graphics come when they are read)
            loop {
                draw(canvas);
                if !canvas.sprites.loading() && !canvas.pipe.loading() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            draw(canvas)
        };
        // points of the picture that are plainly not the same (no two of a computer without a graphics card
        // are the same to the last bit)
        let differ = |a: &[u8], b: &[u8]| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 6)).count();
        let before = picture(&mut canvas, &doc);
        let mut e = wusel_map::edit::Editor::new(doc);
        e.take_changes();
        e.begin("test");
        let tree = e.name("s4:tree01a").unwrap();
        for y in at.1.saturating_sub(4)..(at.1 + 4).min(h) {
            for x in at.0.saturating_sub(4)..(at.0 + 4).min(w) {
                let i = e.grid().index(x, y).unwrap();
                let higher = e.doc().get(Layer::Height, i) + x % 3;
                e.set(Layer::Height, i, higher);
                e.set(Layer::Object, i, if (x + y) % 5 == 0 { tree } else { 0 });
            }
        }
        e.commit();
        let changed = e.take_changes();
        assert!(!changed.whole);
        canvas.show(e.doc(), &changed);
        let after = picture(&mut canvas, e.doc());
        let changed = differ(&before, &after);
        assert!(changed > 2000, "the change is not to be seen: {changed}");
        let mut other = S4::open(&gpu, FORMAT, &root, e.doc()).unwrap();
        other.show(e.doc(), &whole);
        let another = differ(&after, &picture(&mut other, e.doc()));
        assert!(another < 80, "another picture after opening again: {another} points");

        // everything the lists offer has a picture (what turns to the water: the first of its kind)
        let offered = look::stocks(Game::S4, 0).into_iter().flat_map(|s| s.mix.into_iter().map(|m| m.0));
        let things = look::KINDS.iter().flat_map(|k| look::things(Game::S4, k.0));
        let without: Vec<String> = offered.chain(things).filter(|n| canvas.picture(&wusel_map::houses::turned(n)[0]).is_none()).collect();
        assert!(without.is_empty(), "{without:?}");
    }

    fn walk(folder: &Path) -> Vec<std::path::PathBuf> {
        let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
        let mut all: Vec<_> = all.flat_map(|p| if p.is_dir() { walk(&p) } else { vec![p] }).collect();
        all.sort();
        all
    }
}
