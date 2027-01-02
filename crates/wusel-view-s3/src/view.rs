// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a [`SceneData`] and finds things under the pointer.

use crate::{
    grid::{Rows, Visible},
    ground::GroundRenderer,
    land::{Changes, Tracker},
    look::{Lent, Looks, Parts},
    scene::SceneData,
    sprites::{Ready, Sprites, Wanted, ready},
    things::{Collector, Pin, Thing},
};
use anyhow::{Context, Result};
use std::ops::Range;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_gpu::{
    Camera, Other,
    ahead::{Ahead, Patience, deadline},
    fine::Maker,
    sprite::{Batch, Pixels, SpritePipeline},
    stays::Stays,
};

/// Things are drawn up to so many land pixels outside their point: left and
/// right, above it (tall ones stand below the lower edge), below it.
const MARGIN: [f32; 3] = [220.0, 320.0, 140.0];

/// The smallest and largest useful zoom.
pub const ZOOM: std::ops::RangeInclusive<f32> = 0.125..=8.0;
/// For a picture of a whole map, which nobody plays in.
const LEAST: f32 = 1.0 / 128.0;

/// What was drawn in the last frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Statistics {
    pub sprites: usize,
    /// Pictures on the graphics card.
    pub pictures: usize,
    pub chunks: usize,
    /// Ground chunks on the graphics card.
    pub all_chunks: usize,
}

/// Looks that are to come, see [`View::rehearse`].
struct Rehearsal {
    looks: Looks,
    players: Vec<Lent>,
    pictures: Ahead<Wanted, Option<Ready>>,
    ground: NextGround,
    patience: Patience,
}

enum NextGround {
    /// No other one is needed.
    Same,
    /// A thread makes it.
    Coming(Receiver<Result<(usize, GroundRenderer)>>),
    There(usize, GroundRenderer),
}

/// The four sides of the rectangle between two corners.
fn outline(a: [f32; 2], b: [f32; 2], line: f32) -> [[f32; 4]; 4] {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    let (w, h) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
    [[x, y, w + line, line], [x, y + h, w + line, line], [x, y, line, h], [x + w, y, line, h]]
}

/// Draws a match. Every frame: [`View::prepare`], then [`View::draw`] in a
/// render pass that was cleared to black.
pub struct View {
    looks: Looks,
    format: wgpu::TextureFormat,
    /// With the number of the look it is from.
    ground: (usize, GroundRenderer),
    /// The one that was shown before: people go to and fro between two.
    ground_before: Option<(usize, GroundRenderer)>,
    land: Tracker,
    sprites: Sprites<Thing>,
    batch: Batch,
    pipeline: SpritePipeline,
    camera: Camera,
    size: (u32, u32),
    rehearsal: Option<Rehearsal>,
    /// Another game draws the land, see [`Self::draw_among`]. To be set before
    /// the first picture.
    pub among: bool,
    /// Enlarged pictures and an enlarged ground show no pixels. (The original's do.)
    pub soft: bool,
    /// For machines that draw without a card: the ground stays from one picture to the next.
    pub still: bool,
    stays: Option<Stays>,
    /// How often all of the ground has become another one.
    grounds: u64,
}

impl View {
    /// `format` is the format of the target and should be an sRGB one.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        looks: Looks,
    ) -> Result<Self> {
        let sprites = Sprites::new(device);
        Ok(Self {
            ground: ground(device, queue, format, &looks)?,
            ground_before: None,
            pipeline: SpritePipeline::new(device, format, sprites.atlas()),
            looks,
            format,
            land: Tracker::default(),
            sprites,
            batch: Batch::default(),
            camera: Camera { center: [0.0; 2], zoom: 1.0 },
            size: (1, 1),
            rehearsal: None,
            among: false,
            soft: false,
            still: false,
            stays: None,
            grounds: 0,
        })
    }

    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    /// Other looks while the match goes on: those there were with the same numbers, and
    /// perhaps more. Pictures that are on the graphics card stay there. What was not made
    /// ready before ([`Self::rehearse`]) is made with the next picture, which takes a moment.
    pub fn change_looks(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, looks: Looks) -> Result<()> {
        self.looks = looks;
        let mut next = self.rehearsal.take().map(|r| r.ground);
        if self.among {
            return Ok(());
        }
        let order: Vec<usize> = self.looks.grounds().collect();
        for i in order {
            if i == self.ground.0 {
                break;
            }
            let other = match next.take() {
                Some(NextGround::There(n, ground)) if n == i => ground,
                _ => match self.used_ground(i) {
                    Some(ground) => ground,
                    None => {
                        let Some(ground) = self.looks.get(i).ground() else { continue };
                        GroundRenderer::new(device, queue, self.format, &ground)?
                    }
                },
            };
            self.ground_before = Some(std::mem::replace(&mut self.ground, (i, other)));
            self.grounds += 1;
            break;
        }
        Ok(())
    }

    /// That of the look `i`, if it was shown before.
    fn used_ground(&mut self, i: usize) -> Option<GroundRenderer> {
        let (_, mut ground) = self.ground_before.take_if(|b| b.0 == i)?;
        // (it was not told what has changed since)
        ground.forget();
        Some(ground)
    }

    /// From now on there may be finer pictures than those of the looks
    /// ([`crate::look::Look::in_files`]); `None`: no more.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        self.sprites.set_finer(maker);
    }

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        self.sprites.is_loading()
    }

    /// Threads make ready what the next pictures would need with other looks ([`Lent`] of all
    /// `players`), until [`Self::change_looks`]. Until then everything is shown as before.
    pub fn rehearse(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, looks: Looks, players: Vec<Lent>) {
        self.stop_rehearsal();
        let first = looks.grounds().next().filter(|&i| !self.among && i != self.ground.0);
        let ground = match first.map(|i| (i, self.used_ground(i))) {
            None => NextGround::Same,
            Some((i, Some(ground))) => NextGround::There(i, ground),
            Some((_, None)) => {
                let (send, coming) = channel();
                let (device, queue, format, looks) = (device.clone(), queue.clone(), self.format, looks.clone());
                // (without the thread it is made when it is needed)
                _ = std::thread::Builder::new().name("ground".into()).spawn(move || send.send(ground(&device, &queue, format, &looks)));
                NextGround::Coming(coming)
            }
        };
        let (pictures, patience) = (Ahead::default(), Patience::default());
        self.rehearsal = Some(Rehearsal { looks, players, pictures, ground, patience });
    }

    /// It stays as it is.
    pub fn stop_rehearsal(&mut self) {
        if let Some(Rehearsal { ground: NextGround::There(i, ground), .. }) = self.rehearsal.take() {
            self.ground_before = Some((i, ground));
        }
    }

    /// Once after every picture: whether there is nothing left to make ready, or it takes too
    /// long.
    pub fn is_rehearsed(&mut self) -> bool {
        self.rehearsal.as_mut().is_none_or(|r| r.patience.is_over())
    }

    /// Uploads what the frame needs. The camera's centre is in land pixels
    /// ([`crate::grid::to_land`]), its zoom in screen pixels per land pixel; `size` is
    /// the size of the target.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &SceneData,
        camera: Camera,
        size: (u32, u32),
    ) {
        self.camera = on_pixel(camera, size);
        self.size = size;
        let changes = self.land.update(&scene.land);
        let area = area(&self.camera, size);
        let matrix = self.camera.matrix(size.0, size.1);
        let zoom = self.camera.zoom;
        if !self.among {
            let (look, ground) = &mut self.ground;
            let look = self.looks.get(*look);
            self.grounds += u64::from(ground.soft != self.soft);
            ground.soft = self.soft;
            ground.prepare(device, queue, look, &self.land, &changes, area, matrix, zoom, None);
        }
        self.keep_ground(device, queue, &changes);
        self.sprites.begin(area, zoom);
        let pixels = if self.soft { Pixels::Soft } else { Pixels::Hard };
        if self.sprites.begin_finer(device, queue) || self.pipeline.pixels() != pixels {
            self.pipeline = SpritePipeline::with(device, self.format, self.sprites.atlas(), pixels);
        }
        if self.land.size().0 > 0 {
            Collector {
                device,
                queue,
                looks: &self.looks,
                scene,
                land: &self.land,
                sprites: &mut self.sprites,
                among: self.among,
                visible: around(area, self.land.highest(), scene.land.rows),
                parts: Parts::default(),
                lent: None,
            }
            .collect();
        }
        if let Some([a, b]) = scene.marks.selection {
            let [a, b] = [self.to_land(a), self.to_land(b)];
            for rectangle in outline(a, b, 1.0 / zoom) {
                self.sprites.rectangle(device, queue, rectangle, [255; 4]);
            }
        }
        self.sprites.finish(&mut self.batch);
        self.pipeline.seen_at(zoom);
        self.pipeline.prepare(device, queue, &self.batch, matrix);
        self.prepare_next(device, queue, scene, &changes, area);
    }

    /// Instead of [`Self::prepare`] where the land is shown in 3D: only marks, for [`Self::draw_top`]. What
    /// the camera of the flat picture sees is made ready for other looks. `frame`: a rectangle
    /// drawn with the pointer, two corners in pixels of the picture.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_marks(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &SceneData,
        camera: Camera,
        size: (u32, u32),
        pins: impl IntoIterator<Item = Pin>,
        frame: Option<[[f32; 2]; 2]>,
    ) {
        self.camera = on_pixel(camera, size);
        self.size = size;
        let (w, h) = (size.0 as f32, size.1 as f32);
        self.sprites.begin([0.0, 0.0, w, h], 1.0);
        let pixels = if self.soft { Pixels::Soft } else { Pixels::Hard };
        if self.sprites.begin_finer(device, queue) || self.pipeline.pixels() != pixels {
            self.pipeline = SpritePipeline::with(device, self.format, self.sprites.atlas(), pixels);
        }
        Collector {
            device,
            queue,
            looks: &self.looks,
            scene,
            land: &self.land,
            sprites: &mut self.sprites,
            among: self.among,
            visible: around([0.0; 4], 0.0, scene.land.rows),
            parts: Parts::default(),
            lent: None,
        }
        .pins(pins);
        for rectangle in frame.iter().flat_map(|&[a, b]| outline(a, b, 1.0)) {
            self.sprites.rectangle(device, queue, rectangle, [255; 4]);
        }
        self.sprites.finish(&mut self.batch);
        self.pipeline.seen_at(1.0);
        let whole = Camera { center: [w / 2.0, h / 2.0], zoom: 1.0 };
        self.pipeline.prepare(device, queue, &self.batch, whole.matrix(size.0, size.1));
        if self.rehearsal.is_none() {
            // (the next flat picture finds out what has changed)
            return;
        }
        let changes = self.land.update(&scene.land);
        if changes != Changes::default() {
            self.ground.1.forget();
            self.stays = None;
        }
        let area = area(&self.camera, size);
        self.sprites.begin(area, self.camera.zoom);
        self.prepare_next(device, queue, scene, &changes, area);
    }

    /// Draws of the ground what is not there yet from the last picture.
    fn keep_ground(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, changes: &Changes) {
        if !self.still || self.among {
            self.stays = None;
            return;
        }
        self.grounds += u64::from(changes.all);
        let stays = self.stays.get_or_insert_with(|| Stays::new(device, self.format));
        let mut parts = stays.go((device, queue), self.size, &self.camera, self.camera.zoom, self.grounds);
        parts.extend(changes.areas(&self.land).filter_map(|a| stays.part_of(a)));
        if !parts.is_empty() {
            let mut enc = device.create_command_encoder(&Default::default());
            stays.draw(&mut enc, &parts, |pass| self.ground.1.draw(pass));
            queue.submit([enc.finish()]);
        }
    }

    /// The same for the looks that are to come, as far as there is time.
    fn prepare_next(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &SceneData, changes: &Changes, area: [f32; 4]) {
        let Some(Rehearsal { looks, players, pictures, ground, patience }) = &mut self.rehearsal else { return };
        let until = deadline();
        for (wanted, ready) in pictures.made(until) {
            self.sprites.put(device, queue, wanted, ready);
        }
        if let NextGround::Coming(coming) = ground {
            match coming.try_recv() {
                Ok(Ok((i, made))) if i != self.ground.0 => *ground = NextGround::There(i, made),
                Err(TryRecvError::Empty) => patience.not_yet(),
                _ => *ground = NextGround::Same,
            }
        }
        let zoom = self.camera.zoom;
        if let NextGround::There(i, ground) = ground {
            let matrix = self.camera.matrix(self.size.0, self.size.1);
            if !ground.prepare(device, queue, looks.get(*i), &self.land, changes, area, matrix, zoom, Some(until)) {
                patience.not_yet();
            }
        }
        if self.land.size().0 == 0 {
            return;
        }
        self.sprites.only_note();
        Collector {
            device,
            queue,
            looks,
            scene,
            land: &self.land,
            sprites: &mut self.sprites,
            among: self.among,
            visible: around(area, self.land.highest(), scene.land.rows),
            parts: Parts::default(),
            lent: Some(players),
        }
        .collect();
        let missing = self.sprites.missing();
        patience.missing(missing.len());
        let all = looks.all().to_vec();
        pictures.ask(missing, move |wanted| ready(&*all[usize::from(wanted.0.0)], wanted));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        match &self.stays {
            Some(ground) => ground.put(pass),
            None => self.ground.1.draw(pass),
        }
        self.pipeline.draw(pass, self.sprites.atlas(), &self.batch);
    }

    /// Like [`Self::draw`], on the land of another game and among its things.
    pub fn draw_among(&self, pass: &mut wgpu::RenderPass<'_>, other: &dyn Other) {
        other.land(pass);
        self.draw_flat(pass);
        let mut last = None;
        for (row, which) in self.rows() {
            other.things(pass, last, Some(row));
            self.draw_some(pass, which);
            last = Some(row);
        }
        other.things(pass, last, None);
        self.draw_top(pass);
    }

    // The same in parts, for a picture of more than two games.

    /// What lies on the ground.
    pub fn draw_flat(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_some(pass, 0..self.sprites.flat());
    }

    /// The rows in which something stands, from back to front, and which of the
    /// sprites that is.
    pub fn rows(&self) -> impl Iterator<Item = (i32, Range<usize>)> + '_ {
        let mut done = self.sprites.flat();
        self.sprites.rows().iter().map(move |&(row, end)| (row, std::mem::replace(&mut done, end)..end))
    }

    pub fn draw_some(&self, pass: &mut wgpu::RenderPass<'_>, which: Range<usize>) {
        self.pipeline.draw_some(pass, self.sprites.atlas(), &self.batch, which);
    }

    /// Marks above everything.
    pub fn draw_top(&self, pass: &mut wgpu::RenderPass<'_>) {
        let standing = self.sprites.rows().last().map_or(self.sprites.flat(), |r| r.1);
        self.draw_some(pass, standing..self.batch.len());
    }

    pub fn statistics(&self) -> Statistics {
        let (sprites, pictures) = self.sprites.count();
        let (chunks, all_chunks) = self.ground.1.chunk_count();
        Statistics { sprites, pictures, chunks, all_chunks }
    }

    /// The points whose things a frame with this camera can show, for filling
    /// [`SceneData`] only with those. `highest`: land pixels by which the highest
    /// point is lifted.
    pub fn visible(camera: &Camera, size: (u32, u32), highest: f32, rows: Rows) -> Visible {
        around(area(camera, size), highest, rows)
    }

    // Finding things works on the last frame; positions are pixels of the
    // target from its upper left corner.

    /// Land pixels under a place on the screen.
    pub fn to_land(&self, screen: [f32; 2]) -> [f32; 2] {
        let Camera { center, zoom } = self.camera;
        [
            center[0] + (screen[0] - self.size.0 as f32 / 2.0) / zoom,
            center[1] + (screen[1] - self.size.1 as f32 / 2.0) / zoom,
        ]
    }

    /// The opposite of [`Self::to_land`].
    pub fn to_screen(&self, land: [f32; 2]) -> [f32; 2] {
        let Camera { center, zoom } = self.camera;
        [
            (land[0] - center[0]) * zoom + self.size.0 as f32 / 2.0,
            (land[1] - center[1]) * zoom + self.size.1 as f32 / 2.0,
        ]
    }

    /// The point of the map under the pointer.
    pub fn point_at(&self, scene: &SceneData, screen: [f32; 2]) -> Option<(u16, u16)> {
        scene.land.heights().pick(self.to_land(screen))
    }

    /// The frontmost thing whose picture is under the pointer.
    pub fn thing_at(&self, screen: [f32; 2], wanted: impl Fn(&Thing) -> bool) -> Option<Thing> {
        self.sprites.hit(self.to_land(screen), 0.0, wanted)
    }

    /// The building under the pointer, also if somebody stands before it.
    pub fn building_at(&self, screen: [f32; 2]) -> Option<u32> {
        let found = self.thing_at(screen, |t| matches!(t, Thing::Building(_)));
        found.and_then(|t| if let Thing::Building(id) = t { Some(id) } else { None })
    }

    /// The settler or ship under the pointer; near misses count, settlers are
    /// thin.
    pub fn settler_at(&self, screen: [f32; 2]) -> Option<u32> {
        let settler = |t: &Thing| matches!(t, Thing::Settler(_) | Thing::Ship(_));
        let at = self.to_land(screen);
        let found = self.sprites.hit(at, 0.0, settler).or_else(|| self.sprites.hit(at, 4.0, settler));
        found.and_then(|t| match t {
            Thing::Settler(id) | Thing::Ship(id) => Some(id),
            _ => None,
        })
    }

    /// Settlers and ships that stand in a rectangle, given by two corners.
    /// What the fog hides is not found.
    pub fn settlers_in(&self, scene: &SceneData, a: [f32; 2], b: [f32; 2]) -> Vec<u32> {
        let heights = scene.land.heights();
        let within = |x: u16, y: u16| {
            // a little above the feet: where one expects the settler
            let at = heights.place(x as i32, y as i32);
            let [sx, sy] = self.to_screen([at[0], at[1] - 8.0]);
            scene.land.fog(x as i32, y as i32) > crate::scene::EXPLORED
                && (a[0].min(b[0])..=a[0].max(b[0])).contains(&sx)
                && (a[1].min(b[1])..=a[1].max(b[1])).contains(&sy)
        };
        let settlers = scene.settlers.iter().filter(|s| within(s.x, s.y)).map(|s| s.id);
        settlers.chain(scene.ships.iter().filter(|s| within(s.x, s.y)).map(|s| s.id)).collect()
    }
}

fn ground(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    looks: &Looks,
) -> Result<(usize, GroundRenderer)> {
    let (look, ground) = looks.ground().context("no look has pictures of the ground")?;
    Ok((look, GroundRenderer::new(device, queue, format, &ground)?))
}

/// Moves the camera to where land pixels meet screen pixels, so that nothing
/// flickers while scrolling.
fn on_pixel(camera: Camera, size: (u32, u32)) -> Camera {
    let ok = camera.zoom.is_finite() && camera.center.iter().all(|c| c.is_finite());
    let Camera { center, zoom } = if ok { camera } else { Camera { center: [0.0; 2], zoom: 1.0 } };
    let zoom = zoom.clamp(LEAST, *ZOOM.end());
    let snap = |c: f32, size: u32| {
        let half = size as f32 / 2.0;
        ((c * zoom - half).round() + half) / zoom
    };
    Camera { center: [snap(center[0], size.0), snap(center[1], size.1)], zoom }
}

fn area(camera: &Camera, size: (u32, u32)) -> [f32; 4] {
    let half = [size.0, size.1].map(|s| s as f32 / 2.0 / camera.zoom);
    let [x, y] = camera.center;
    [x - half[0], y - half[1], x + half[0], y + half[1]]
}

fn around(area: [f32; 4], highest: f32, rows: Rows) -> Visible {
    let [side, below, above] = MARGIN;
    Visible::with_rows([area[0] - side, area[1] - above, area[2] + side, area[3] + below], highest, rows)
}

/// The camera that shows a point of the map in the middle.
pub fn look_at(scene: &SceneData, x: i32, y: i32, zoom: f32) -> Camera {
    let height = scene.land.heights().lift(x, y);
    Camera { center: scene.land.rows.to_land(x as f32, y as f32, height), zoom }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_meets_pixels() {
        let camera = on_pixel(Camera { center: [10.3, 7.7], zoom: 2.0 }, (801, 600));
        let left = camera.center[0] * 2.0 - 400.5;
        assert!((left - left.round()).abs() < 1e-3);
        let odd = on_pixel(Camera { center: [f32::NAN, 0.0], zoom: 0.0 }, (10, 10));
        assert!(odd.zoom > 0.0 && odd.center[0] == 0.0);
        assert_eq!(on_pixel(Camera { center: [0.0; 2], zoom: 1000.0 }, (10, 10)).zoom, 8.0);
    }

    #[test]
    fn visible_points_include_tall_things() {
        let camera = Camera { center: crate::grid::to_land(50.0, 50.0, 0.0), zoom: 1.0 };
        let visible = View::visible(&camera, (320, 180), 0.0, Rows::default());
        assert!(visible.contains(50, 50));
        assert!(visible.contains(70, 90), "a tower below the edge reaches into the picture");
        assert!(!visible.contains(50, 0));
    }
}
