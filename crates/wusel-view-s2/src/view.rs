// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Puts the picture together: which nodes are visible, what is drawn there and
//! in which order, where people are between two nodes, what the fog hides, and
//! what lies under the pointer.

use crate::ground::GroundRenderer;
use crate::look::*;
use crate::scene::*;
use crate::sprites::{Draw, Key, Ready, Sprites, ready};
use std::cell::Cell;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_drawings::wares::Ware;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::palette::shades_of;
use wusel_gpu::ahead::{Ahead, Patience, deadline};
use wusel_gpu::fine::Maker;
use wusel_gpu::{Camera, Gpu};

/// Pictures reach this far (land pixels) around their node.
const REACH_UP: i32 = 180;
const REACH_DOWN: i32 = 60;
const REACH_SIDE: i32 = 120;

/// A rectangle of nodes. It may lie beyond the edges of the map and may hold
/// the same node more than once: [`Land::wrap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub x: i32,
    pub y: i32,
    pub columns: u32,
    pub rows: u32,
}

impl Window {
    /// All places in the window where a node of the map is seen.
    fn copies(self, land: &Land, x: u16, y: u16) -> impl Iterator<Item = (i32, i32)> {
        let along = |at: i32, size: u16, first: i32, count: u32| {
            let size = size.max(1) as i32;
            let start = first + (at - first).rem_euclid(size);
            (start..first + count as i32).step_by(size as usize)
        };
        let (width, height, shift) = (land.width, land.height.max(1) as i32, land.shift as i32);
        along(y as i32, land.height, self.y, self.rows).flat_map(move |y| {
            let x = x as i32 - y.div_euclid(height) * shift;
            along(x, width, self.x, self.columns).map(move |x| (x, y))
        })
    }
}

/// From land pixels to pixels of the target. The camera is moved to whole
/// pixels, so that scrolling does not make the pictures flicker.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lens {
    /// The target's top left corner, in enlarged land pixels.
    origin: [f32; 2],
    zoom: f32,
    size: [f32; 2],
}

impl Lens {
    fn new(camera: &Camera, (w, h): (u32, u32)) -> Self {
        let zoom = camera.zoom.clamp(1.0 / 128.0, 16.0);
        let size = [w as f32, h as f32];
        let origin = |i: usize| (camera.center[i] * zoom - size[i] / 2.0).round();
        Self { origin: [origin(0), origin(1)], zoom, size }
    }

    fn center(&self) -> [f32; 2] {
        [0, 1].map(|i| (self.origin[i] + self.size[i] / 2.0) / self.zoom)
    }

    fn to_screen(self, p: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| p[i] * self.zoom - self.origin[i])
    }

    fn to_land(self, p: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| (p[i] + self.origin[i]) / self.zoom)
    }

    fn window(&self, land: &Land, margin: [i32; 3]) -> Window {
        let highest = land.highest().ceil() as i32;
        let [side, above, below] = margin;
        let grid = land.grid;
        let start = self.to_land([0.0; 2]).map(|v| v.floor() as i32);
        let end = self.to_land(self.size).map(|v| v.ceil() as i32);
        let x = (start[0] - side).div_euclid(grid.width) - 1;
        let y = (start[1] - above).div_euclid(grid.height) - 1;
        // Mountains move nodes from below into the picture.
        let last_x = (end[0] + side).div_euclid(grid.width) + 1;
        let last_y = (end[1] + below + highest).div_euclid(grid.height) + 1;
        Window { x, y, columns: (last_x - x + 1) as u32, rows: (last_y - y + 1) as u32 }
    }
}

/// The nodes whose things may be seen. Whoever fills [`Scene::things`] needs
/// no others.
pub fn window(land: &Land, camera: &Camera, size: (u32, u32)) -> Window {
    Lens::new(camera, size).window(land, [REACH_SIDE, REACH_DOWN, REACH_UP])
}

/// The node next to a pixel of the target.
pub fn pick_node(land: &Land, camera: &Camera, size: (u32, u32), at: [f32; 2]) -> (u16, u16) {
    let lens = Lens::new(camera, size);
    let p = lens.to_land(at);
    let point = Lens { origin: lens.to_screen([0.0; 2]).map(|v| -v), ..lens };
    let point = Lens { origin: [0, 1].map(|i| point.origin[i] + at[i]), size: [1.0; 2], ..lens };
    let near = point.window(land, [land.grid.width, land.grid.height, land.grid.height]);
    let mut best = (f32::MAX, (0, 0));
    for y in near.y..near.y + near.rows as i32 {
        for x in near.x..near.x + near.columns as i32 {
            let q = land.place(x, y);
            // (beyond the edges only if there is nothing else)
            let far = if land.holds(x, y) { 0.0 } else { 1e12 };
            let distance = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + far;
            if distance < best.0 {
                best = (distance, land.wrap(x, y));
            }
        }
    }
    best.1
}

/// Which things are at which node: lists by node in one list.
#[derive(Default)]
struct ByNode {
    /// Where the list of each node starts and ends.
    lists: Vec<[u32; 2]>,
    /// The nodes that have one: a large map is not looked through for every
    /// picture.
    used: Vec<usize>,
    things: Vec<u32>,
}

impl ByNode {
    fn fill(&mut self, scene: &Scene) {
        let land = &scene.land;
        let nodes = land.width as usize * land.height as usize;
        let node = |t: &Thing| {
            (t.x < land.width && t.y < land.height).then(|| land.index(t.x, t.y))
        };
        if self.lists.len() == nodes {
            self.used.iter().for_each(|&i| self.lists[i] = [0; 2]);
        } else {
            self.lists = vec![[0; 2]; nodes];
        }
        self.used.clear();
        for i in scene.things.iter().filter_map(node) {
            if self.lists[i][1] == 0 {
                self.used.push(i);
            }
            self.lists[i][1] += 1;
        }
        let mut sum = 0;
        for &i in &self.used {
            let count = self.lists[i][1];
            self.lists[i] = [sum; 2];
            sum += count;
        }
        self.things.clear();
        self.things.resize(sum as usize, 0);
        for (n, thing) in scene.things.iter().enumerate() {
            if let Some(i) = node(thing) {
                self.things[self.lists[i][1] as usize] = n as u32;
                self.lists[i][1] += 1;
            }
        }
    }

    fn at(&self, land: &Land, x: i32, y: i32) -> std::ops::Range<usize> {
        let (x, y) = land.wrap(x, y);
        let i = land.index(x, y);
        self.lists[i][0] as usize..self.lists[i][1] as usize
    }
}

/// Owner of pictures that cannot be clicked.
const NOBODY: u32 = u32::MAX;

/// How many grounds stay ready beside the one in use.
const KEPT_GROUNDS: usize = 2;

/// Looks that are to come, see [`View::rehearse`].
struct Rehearsal {
    looks: Looks,
    pictures: Ahead<Key, Option<Ready>>,
    ground: NextGround,
    patience: Patience,
}

enum NextGround {
    /// No other one is needed.
    Same,
    /// A thread makes it.
    Coming(Receiver<anyhow::Result<(usize, GroundRenderer)>>),
    There(usize, GroundRenderer),
}

/// The ground of the first look that has one.
fn first_ground(gpu: &Gpu, format: wgpu::TextureFormat, looks: &Looks) -> anyhow::Result<(usize, GroundRenderer)> {
    let ground = looks.grounds().find_map(|i| Some((i, looks.get(i).ground()?)));
    let (i, ground) = ground.ok_or_else(|| anyhow::anyhow!("no look has a ground"))?;
    Ok((i, GroundRenderer::new(&gpu.device, &gpu.queue, format, ground)?))
}

/// Draws scenes. Keeps pictures and the land on the graphics card.
pub struct View {
    looks: Looks,
    ground: GroundRenderer,
    /// Which look it is from.
    ground_of: usize,
    /// Those that were shown before, the last one first: people go round between three.
    grounds_before: Vec<(usize, GroundRenderer)>,
    rehearsal: Option<Rehearsal>,
    format: wgpu::TextureFormat,
    sprites: Sprites,
    /// Enlarged pictures: smooth, or with square pixels that are all as large as each other, which
    /// blend only where they meet within a pixel of the screen.
    pub smooth: bool,
    /// The land fades out where nobody has been. Otherwise it ends there with hard edges, as
    /// in the original game.
    pub soft_fog: bool,
    /// The rows of the land that can have changed since the last picture, for
    /// whoever knows them; `None`: any. Large maps are drawn faster with it.
    pub rows: Option<Vec<u16>>,
    parts: Parts,
    by_node: ByNode,
    window: Window,
    /// The visible rows, and how many pictures there are up to the end of each.
    row_ends: Vec<(i32, u32)>,
}

/// Rows are those of nodes.
pub use wusel_gpu::among::Other;

/// What most drawing functions need.
struct Canvas<'a> {
    gpu: &'a Gpu,
    scene: &'a Scene,
    lens: Lens,
}

/// Where and how the parts of a thing are drawn.
#[derive(Clone, Copy)]
struct Brush {
    /// The thing's point, land pixels.
    at: [f32; 2],
    color: [[u8; 3]; 4],
    /// Fog, 255 is clear.
    light: u8,
    /// Of shadows on water, see [`GroundTexture::shadow`](crate::look::GroundTexture).
    shadow: Option<[u8; 3]>,
    owner: u32,
    /// The people whose thing it is; it may have pictures of its own.
    folk: Option<Folk>,
}

/// Who has drawn something.
#[derive(Clone, Copy)]
struct Answer {
    who: usize,
    /// It looks as in the match's own game, which is not Settlers II.
    itself: bool,
}

/// Where the goods lie that tell a stand-in from the house it looks like, from its door: to the
/// right of it, the farthest first.
const HEAP: [[f32; 2]; 3] = [[16.0, -7.0], [22.0, -2.0], [12.0, -1.0]];

/// Where the sign of a soldier in armour is.
const OVER_HEAD: f32 = -22.0;

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn between(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Walking cycles on the way to a node that lies this much higher: people take
/// more time and more steps uphill.
fn cycles(up: i32) -> f32 {
    match up {
        1 => 3.0,
        2..=3 => 4.0,
        4..=5 => 6.0,
        _ => 2.0,
    }
}

impl View {
    /// `format` is that of the pictures it will draw on.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, looks: Looks) -> anyhow::Result<Self> {
        let (ground_of, ground) = first_ground(gpu, format, &looks)?;
        Ok(Self {
            ground,
            ground_of,
            grounds_before: Vec::new(),
            rehearsal: None,
            format,
            sprites: Sprites::new(&gpu.device, format),
            looks,
            smooth: false,
            soft_fog: false,
            rows: None,
            parts: Parts::default(),
            by_node: ByNode::default(),
            window: Window { x: 0, y: 0, columns: 0, rows: 0 },
            row_ends: Vec::new(),
        })
    }

    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    /// Other looks while the match goes on: those there were with the same numbers, and
    /// perhaps more. Pictures that are on the graphics card stay there. What was not made
    /// ready before ([`Self::rehearse`]) is made with the next picture, which takes a moment.
    pub fn change_looks(&mut self, gpu: &Gpu, looks: Looks) -> anyhow::Result<()> {
        self.looks = looks;
        let mut next = self.rehearsal.take().map(|r| r.ground);
        let order: Vec<usize> = self.looks.grounds().collect();
        for i in order {
            if i == self.ground_of {
                break;
            }
            let other = match next.take() {
                Some(NextGround::There(n, ground)) if n == i => ground,
                _ => match self.used_ground(i) {
                    Some(ground) => ground,
                    None => {
                        let Some(ground) = self.looks.get(i).ground() else { continue };
                        GroundRenderer::new(&gpu.device, &gpu.queue, self.format, ground)?
                    }
                },
            };
            let old = std::mem::replace(&mut self.ground, other);
            let of = std::mem::replace(&mut self.ground_of, i);
            self.keep_ground(of, old);
            break;
        }
        Ok(())
    }

    /// That of the look `i`, if it was shown before.
    fn used_ground(&mut self, i: usize) -> Option<GroundRenderer> {
        let at = self.grounds_before.iter().position(|b| b.0 == i)?;
        let (_, mut ground) = self.grounds_before.remove(at);
        // (it was not told what has changed since)
        ground.forget();
        Some(ground)
    }

    /// Perhaps it is wanted again.
    fn keep_ground(&mut self, i: usize, ground: GroundRenderer) {
        self.grounds_before.insert(0, (i, ground));
        self.grounds_before.truncate(KEPT_GROUNDS);
    }

    /// From now on there may be finer pictures than those of the looks ([`Look::in_files`]);
    /// `None`: no more.
    pub fn set_finer(&mut self, maker: Option<Maker>) {
        self.sprites.set_finer(maker);
    }

    /// Finer pictures of what was seen last are on their way.
    pub fn is_loading(&self) -> bool {
        self.sprites.is_loading()
    }

    /// Threads make ready what the next pictures would need with other looks, until
    /// [`Self::change_looks`]. Until then everything is shown as before.
    pub fn rehearse(&mut self, gpu: &Gpu, looks: Looks) {
        self.stop_rehearsal();
        let first = looks.grounds().next().filter(|&i| i != self.ground_of);
        let ground = match first.map(|i| (i, self.used_ground(i))) {
            None => NextGround::Same,
            Some((i, Some(ground))) => NextGround::There(i, ground),
            Some((_, None)) => {
                let (send, coming) = channel();
                let (gpu, format, looks) = (gpu.clone(), self.format, looks.clone());
                // (without the thread it is made when it is needed)
                _ = std::thread::Builder::new().name("ground".into()).spawn(move || send.send(first_ground(&gpu, format, &looks)));
                NextGround::Coming(coming)
            }
        };
        let (pictures, patience) = (Ahead::default(), Patience::default());
        self.rehearsal = Some(Rehearsal { looks, pictures, ground, patience });
    }

    /// It stays as it is.
    pub fn stop_rehearsal(&mut self) {
        if let Some(Rehearsal { ground: NextGround::There(i, ground), .. }) = self.rehearsal.take() {
            self.keep_ground(i, ground);
        }
    }

    /// Once after every picture: whether there is nothing left to make ready, or it takes too
    /// long.
    pub fn is_rehearsed(&mut self) -> bool {
        self.rehearsal.as_mut().is_none_or(|r| r.patience.is_over())
    }

    /// The ground in use, for [`crate::minimap`].
    pub fn ground(&self) -> &Ground {
        self.ground.ground()
    }

    /// The number of the look that the ground is from.
    pub fn ground_of(&self) -> usize {
        self.ground_of
    }

    /// Pictures in the last frame, and bytes for them on the graphics card.
    pub fn statistics(&self) -> (usize, u64) {
        (self.sprites.len(), self.sprites.memory())
    }

    /// Draws a scene on the whole target.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        size: (u32, u32),
        scene: &Scene,
        camera: &Camera,
    ) {
        self.prepare(gpu, size, scene, camera);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Settlers II"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.paint(&mut pass);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    /// The first half of [`Self::draw`]: decides what to draw and sends it to
    /// the graphics card.
    pub fn prepare(&mut self, gpu: &Gpu, size: (u32, u32), scene: &Scene, camera: &Camera) {
        let lens = Lens::new(camera, size);
        let land = &scene.land;
        self.window = lens.window(land, [0, 0, 0]);
        let place = (lens.center(), lens.zoom, size);
        let window = self.window;
        let (device, queue) = (&gpu.device, &gpu.queue);
        self.ground.update(device, queue, land, self.rows.as_deref());
        self.ground.prepare((device, queue), land, &window, place, (self.smooth, self.soft_fog), scene.time);

        self.sprites.clear();
        self.sprites.begin_finer(device, queue);
        self.by_node.fill(scene);
        let canvas = Canvas { gpu, scene, lens };
        self.everything(&canvas);
        self.sprites.prepare(device, queue, size, self.smooth);
        self.prepare_next(&canvas);
    }

    /// Instead of [`Self::prepare`] while another view shows this scene: only what
    /// [`Self::rehearse`] asks for is made ready.
    pub fn prepare_behind(&mut self, gpu: &Gpu, size: (u32, u32), scene: &Scene, camera: &Camera) {
        self.sprites.clear();
        self.by_node.fill(scene);
        self.prepare_next(&Canvas { gpu, scene, lens: Lens::new(camera, size) });
    }

    /// The same for the looks that are to come, as far as there is time.
    fn prepare_next(&mut self, canvas: &Canvas) {
        let Some(mut next) = self.rehearsal.take() else { return };
        let (device, queue) = (&canvas.gpu.device, &canvas.gpu.queue);
        for (key, ready) in next.pictures.made(deadline()) {
            self.sprites.put(device, queue, key, ready);
        }
        if let NextGround::Coming(coming) = &next.ground {
            match coming.try_recv() {
                Ok(Ok((i, made))) if i != self.ground_of => next.ground = NextGround::There(i, made),
                Err(TryRecvError::Empty) => next.patience.not_yet(),
                _ => next.ground = NextGround::Same,
            }
        }
        if let NextGround::There(_, ground) = &mut next.ground {
            ground.update(device, queue, &canvas.scene.land, self.rows.as_deref());
        }
        let ends = std::mem::take(&mut self.row_ends);
        std::mem::swap(&mut self.looks, &mut next.looks);
        self.sprites.only_note();
        self.everything(canvas);
        let missing = self.sprites.missing();
        std::mem::swap(&mut self.looks, &mut next.looks);
        self.row_ends = ends;
        next.patience.missing(missing.len());
        let all = next.looks.all().to_vec();
        next.pictures.ask(missing, move |(look, picture)| ready(&*all[look], picture));
        self.rehearsal = Some(next);
    }

    /// All things in their order.
    fn everything(&mut self, canvas: &Canvas) {
        let Canvas { scene, lens, .. } = *canvas;
        let land = &scene.land;
        let window = lens.window(land, [REACH_SIDE, REACH_DOWN, REACH_UP]);
        // Whoever is between two rows is drawn after the upper one.
        let mut later: Vec<(usize, [f32; 2])> = Vec::new();
        self.row_ends.clear();
        for y in window.y..window.y + window.rows as i32 {
            for x in window.x..window.x + window.columns as i32 {
                self.node(canvas, x, y, &mut later);
            }
            for (thing, place) in later.drain(..) {
                self.thing(canvas, thing, place);
            }
            self.row_ends.push((y, self.sprites.len() as u32));
        }
        for mark in &scene.marks {
            for (x, y) in window.copies(land, mark.x, mark.y).filter(|&(x, y)| land.holds(x, y)) {
                let mut at = land.place(x, y);
                if let Some(d) = mark.toward {
                    at = add(at, land.way(x, y, d).map(|v| (v / 2.0).trunc()));
                }
                let brush = Brush { at, color: shades_of([255; 3]), light: 255, shadow: None, owner: NOBODY, folk: None };
                let own = mark.other.as_slice();
                self.ask(canvas, Group::Marks, brush, own, |l, o| l.mark(mark.what, o));
            }
        }
        for shot in &scene.shots {
            self.shot(canvas, window, shot);
        }
    }

    /// The second half of [`Self::draw`]: draws into a pass of the size given
    /// to [`Self::prepare`].
    pub fn paint(&self, pass: &mut wgpu::RenderPass) {
        self.ground.draw(pass, &self.window, false);
        self.sprites.draw(pass, 0..self.sprites.len() as u32);
    }

    /// Like [`Self::paint`], on the land of another game and among its things. Of the own land
    /// only the roads are painted.
    pub fn paint_among(&self, pass: &mut wgpu::RenderPass, other: &dyn Other) {
        other.land(pass);
        self.paint_roads(pass);
        let mut last = None;
        // (rows without pictures of their own cost no switch)
        for (row, which) in self.rows() {
            other.things(pass, last, Some(row));
            self.paint_some(pass, which);
            last = Some(row);
        }
        other.things(pass, last, None);
        self.paint_top(pass);
    }

    /// Everything but the land: another view has painted that.
    pub fn paint_things(&self, pass: &mut wgpu::RenderPass) {
        self.sprites.draw(pass, 0..self.sprites.len() as u32);
    }

    // The same in parts, for a picture of more than two games.

    pub fn paint_roads(&self, pass: &mut wgpu::RenderPass) {
        self.ground.draw(pass, &self.window, true);
    }

    /// The rows in which something stands, from back to front, and which of the pictures that is.
    pub fn rows(&self) -> impl Iterator<Item = (i32, std::ops::Range<u32>)> + '_ {
        let mut done = 0;
        self.row_ends.iter().filter_map(move |&(row, end)| (end > done).then(|| (row, std::mem::replace(&mut done, end)..end)))
    }

    pub fn paint_some(&self, pass: &mut wgpu::RenderPass, which: std::ops::Range<u32>) {
        self.sprites.draw(pass, which);
    }

    /// Marks and thrown stones above everything.
    pub fn paint_top(&self, pass: &mut wgpu::RenderPass) {
        let standing = self.row_ends.last().map_or(0, |r| r.1);
        self.sprites.draw(pass, standing..self.sprites.len() as u32);
    }

    /// The uppermost thing at a pixel of the target, as its number in
    /// [`Scene::things`] when [`Self::prepare`] was last called. Shadows and
    /// transparent pixels do not count.
    pub fn pick(&self, at: [f32; 2]) -> Option<usize> {
        self.sprites.hit(at).filter(|&owner| owner != NOBODY).map(|owner| owner as usize)
    }

    /// Everything that belongs to a node; people between the rows go to
    /// `later`.
    fn node(&mut self, canvas: &Canvas, x: i32, y: i32, later: &mut Vec<(usize, [f32; 2])>) {
        let scene = canvas.scene;
        let land = &scene.land;
        let (nx, ny) = land.wrap(x, y);
        let node = land.index(nx, ny);
        if land.fog[node] == Fog::Unseen || !land.holds(x, y) {
            return;
        }
        let place = land.place(x, y);
        if land.stones[node] != [0; 4] {
            self.stones(canvas, x, y, place, land.stones[node], land.fog[node]);
        }
        let moving = |thing: usize| match scene.things[thing].what {
            What::Settler(SettlerInfo { direction, .. }, Some(Way::ToNext(_))) => Some(direction),
            What::Nature(NatureInfo::Animal { direction, .. }, Some(Way::ToNext(_))) => {
                Some(direction)
            }
            What::Ship(info, Some(Way::ToNext(_))) => Some(info.direction),
            // (who has not gone any part of it stands, and has his place among those at the node)
            What::Other { way: Some((direction, Way::ToNext(gone))), .. } if gone > 0.0 => Some(direction),
            _ => None,
        };
        // Things and figures in the caller's order, those from below between.
        let mut figures = Vec::new();
        for i in self.by_node.at(land, x, y) {
            let thing = self.by_node.things[i] as usize;
            match scene.things[thing].what {
                What::Settler(..)
                | What::Ship(..)
                | What::Nature(NatureInfo::Animal { .. }, _)
                | What::Other { way: Some(_), .. } => figures.push(thing),
                _ => self.thing(canvas, thing, place),
            }
        }
        let below = [
            (Direction::SouthWest, Direction::NorthEast),
            (Direction::SouthEast, Direction::NorthWest),
        ];
        for (from, to) in below {
            let (fx, fy) = neighbour(x, y, from);
            for i in self.by_node.at(land, fx, fy) {
                let thing = self.by_node.things[i] as usize;
                if moving(thing) == Some(to) {
                    later.push((thing, land.place(fx, fy)));
                }
            }
        }
        for thing in figures {
            match moving(thing) {
                Some(Direction::NorthEast | Direction::NorthWest) => {}
                Some(_) => later.push((thing, place)),
                None if matches!(scene.things[thing].what, What::Ship(..)) => {
                    later.push((thing, place))
                }
                None => self.thing(canvas, thing, place),
            }
        }
    }

    fn stones(
        &mut self,
        canvas: &Canvas,
        x: i32,
        y: i32,
        place: [f32; 2],
        stones: [u8; 4],
        fog: Fog,
    ) {
        const TO: [Option<Direction>; 4] = [
            None,
            Some(Direction::East),
            Some(Direction::SouthEast),
            Some(Direction::SouthWest),
        ];
        for (owner, to) in stones.into_iter().zip(TO) {
            let players = &canvas.scene.players;
            let Some(player) = (owner as usize).checked_sub(1).and_then(|p| players.get(p)) else {
                continue;
            };
            // (nothing halfway to land nobody has seen)
            let known = |d| {
                let (nx, ny) = neighbour(x, y, d);
                let (nx, ny) = canvas.scene.land.wrap(nx, ny);
                canvas.scene.land.fog[canvas.scene.land.index(nx, ny)] != Fog::Unseen
            };
            if !to.is_none_or(known) {
                continue;
            }
            let half = to.map_or([0.0; 2], |d| canvas.scene.land.way(x, y, d));
            let brush = Brush {
                at: add(place, half.map(|v| (v / 2.0).trunc())),
                color: player.shades,
                light: brightness(fog),
                shadow: None,
                owner: NOBODY,
                folk: Some(player.folk),
            };
            let land = &canvas.scene.land;
            let (nx, ny) = land.wrap(x, y);
            let ground = land.terrains[land.index(nx, ny)].into_iter().max().unwrap_or(0);
            let climb = to.map_or(0, |d| {
                let (nx, ny) = neighbour(x, y, d);
                land.height_at(nx, ny) - land.height_at(x, y)
            });
            self.ask(canvas, Group::Buildings, brush, player.stone.as_slice(), |l, o| {
                l.border_post(ground, climb, o) || l.border_stone(player.nation, o)
            });
        }
    }

    /// Asks the looks for something and draws it. `own`: how the match's own game shows it, for
    /// the look that knows that ([`Foreign::whole`]).
    fn ask(
        &mut self,
        canvas: &Canvas,
        group: Group,
        brush: Brush,
        own: &[Part],
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<Answer> {
        let itself = Cell::new(false);
        let who = self.looks.ask_for(brush.folk, group, &mut self.parts, |l, o| {
            itself.set(false);
            question(l, o) || {
                o.clear();
                itself.set(true);
                l.other(own, o)
            }
        })?;
        let (look, kin, zoom) = (self.looks.get(who), self.looks.kin(who), canvas.lens.zoom);
        // (a shadow of another colour belongs to the pictures of the look itself)
        let finer = self.sprites.has_finer() && brush.shadow.is_none();
        for part in &self.parts.list {
            let entry = self.sprites.entry(&canvas.gpu.device, &canvas.gpu.queue, (kin, part.picture), look);
            let Some(entry) = entry else { continue };
            let shades = |p: &Part| p.player_color.map_or(brush.color, shades_of);
            let which = if finer { look.in_files(part.picture) } else { None };
            // (a finer picture has its shadow with it)
            let casts = |p: &&Part| !p.shadow && look.in_files(p.picture) == which;
            let of = if part.shadow { self.parts.list.iter().find(casts) } else { Some(part) };
            let fine = which.zip(of).and_then(|(w, p)| self.sprites.finer(w, p.scale * zoom, shades(p)[0]));
            if part.shadow && fine.is_some() {
                continue;
            }
            let [r, g, b] =
                part.tint.map(|c| (c as u32 * brush.light as u32 / 255) as u8);
            self.sprites.push(entry, &Draw {
                at: canvas.lens.to_screen(add(brush.at, part.at)),
                scale: part.scale * zoom,
                shadow: part.shadow,
                shadow_color: brush.shadow,
                visible: part.visible,
                tint: [r, g, b, (part.alpha * 255.0) as u8],
                player: shades(part),
                owner: brush.owner,
            }, fine);
        }
        Some(Answer { who, itself: itself.get() })
    }

    /// Where a building's door is, from its node. `own`: see [`Foreign::whole`].
    fn door(&mut self, land: &Land, (x, y): (i32, i32), info: &BuildingInfo, own: &[Part]) -> [f32; 2] {
        let flag = land.way(x, y, Direction::SouthEast);
        let at = Moment::default();
        let who = self
            .looks
            .ask_for(Some(info.folk), Group::Buildings, &mut self.parts, |l, o| {
                l.building(info, at, o) || l.other(own, o)
            })
            .map(|who| self.looks.get(who).door_of(info));
        who.map_or([0.0; 2], |door| door.place(flag))
    }

    /// The door of the building at a node, if there is one.
    fn door_at(&mut self, scene: &Scene, (x, y): (i32, i32)) -> Option<[f32; 2]> {
        let (info, number) = self.by_node.at(&scene.land, x, y).find_map(|i| {
            let number = self.by_node.things[i] as usize;
            match scene.things[number].what {
                What::Building(info) => Some((info, number)),
                _ => None,
            }
        })?;
        let own = scene.others.get(number).map_or(&[][..], |o| &o.whole);
        Some(self.door(&scene.land, (x, y), &info, own))
    }

    /// Where somebody on the way is, and how many walking cycles he has done.
    fn on_way(
        &mut self,
        canvas: &Canvas,
        thing: &Thing,
        place: [f32; 2],
        direction: Direction,
        way: Way,
    ) -> ([f32; 2], f32) {
        let scene = canvas.scene;
        let (x, y) = (thing.x as i32, thing.y as i32);
        let (at, done) = match way {
            Way::FromDoor(offset) => {
                let door = self.door_at(scene, (x, y)).unwrap_or([0.0; 2]);
                // The builder walks 12 steps from one place to the next, on the ground of
                // Settlers II.
                let grid = scene.land.grid;
                let closer = grid.width as f32 / Grid::SECOND.width as f32;
                (add(door, offset.map(|v| v * closer)), 0.0)
            }
            Way::ToNext(t) => {
                let t = t.clamp(0.0, 1.0);
                let to = neighbour(x, y, direction);
                let mut start = [0.0; 2];
                let mut end = scene.land.way(x, y, direction);
                if direction == Direction::NorthWest {
                    if let Some(door) = self.door_at(scene, to) {
                        end = add(end, door);
                    }
                } else if direction == Direction::SouthEast {
                    if let Some(door) = self.door_at(scene, (x, y)) {
                        start = door;
                    }
                }
                let up = scene.land.height_at(to.0, to.1) - scene.land.height_at(x, y);
                (between(start, end, t), t * cycles(up))
            }
        };
        // To whole pixels of the target, else he would be blurred.
        let zoom = canvas.lens.zoom;
        (add(place, at).map(|v| (v * zoom).round() / zoom), done)
    }

    /// The colour of shadows at a node, if they do not just darken the ground there.
    fn shadow_on(&self, land: &Land, (x, y): (u16, u16)) -> Option<[u8; 3]> {
        let terrains = &self.ground.ground().terrains;
        let shadow = |t: u8| terrains.iter().find(|g| g.terrain == t)?.shadow;
        let here = land.terrains[land.index(x, y)];
        // On the shore of land shadows are those of the land.
        let even = here.iter().all(|&t| terrains.iter().any(|g| g.terrain == t && g.even_light));
        here.into_iter().find_map(shadow).filter(|_| even)
    }

    fn thing(&mut self, canvas: &Canvas, number: usize, place: [f32; 2]) {
        const NOTHING: &Foreign =
            &Foreign { whole: Vec::new(), goods: Vec::new(), wares: Vec::new(), beside: Vec::new(), over: Vec::new(), shift: [0.0; 2] };
        let other = canvas.scene.others.get(number).unwrap_or(NOTHING);
        let drawn = self.thing_itself(canvas, number, add(place, other.shift), other);
        let Some((brush, answer)) = drawn else { return };
        // (what somebody carries, unless he was drawn with it)
        let load = match canvas.scene.things[number].what {
            What::Settler(info, _) => info.load,
            _ => None,
        };
        let has_all = |a: Answer| a.itself || load.is_some_and(|w| self.looks.get(a.who).foreign_good(w, GoodPlace::Ground, &mut Parts::default()));
        let beside = if answer.is_some_and(|a| !has_all(a)) { &other.beside[..] } else { &[] };
        for more in [beside, &other.over] {
            if !more.is_empty() {
                self.ask(canvas, Group::Marks, brush, more, |_, _| false);
            }
        }
    }

    /// Returns where and how it was drawn; `None`: it is not to be seen.
    fn thing_itself(
        &mut self,
        canvas: &Canvas,
        number: usize,
        place: [f32; 2],
        other: &Foreign,
    ) -> Option<(Brush, Option<Answer>)> {
        let scene = canvas.scene;
        let thing = &scene.things[number];
        let own = &other.whole[..];
        let fog = scene.land.fog[scene.land.index(thing.x, thing.y)];
        let player = scene.players.get(thing.player as usize);
        let nation = player.map_or(Nation::Romans, |p| p.nation);
        let mut brush = Brush {
            at: place,
            color: player.map_or(shades_of([255; 3]), |p| p.shades),
            light: brightness(fog),
            shadow: self.shadow_on(&scene.land, (thing.x, thing.y)),
            owner: number as u32,
            folk: player.map(|p| p.folk),
        };
        let clear = fog == Fog::Visible;
        // Nothing moves in the fog.
        let time = if clear { scene.time } else { 0 };
        let at = Moment { time, x: thing.x, y: thing.y };
        let answer = match thing.what {
            What::Building(info) => {
                let mut info = if clear { info } else { remembered(&info) };
                info.flag = scene.land.way(thing.x as i32, thing.y as i32, Direction::SouthEast);
                // (whoever conquers a house has one in the manner of those who built it)
                brush.folk = Some(info.folk);
                let answer = self.ask(canvas, Group::Buildings, brush, own, |l, o| l.building(&info, at, o));
                if let (Stage::Finished, Some(Answer { who, itself: false })) = (info.stage, answer) {
                    self.heap(canvas, brush, &info, other, who);
                }
                answer
            }
            What::Fire(info) if clear => {
                // (nobody knows any more whose house it was)
                let brush = Brush { folk: None, ..brush };
                self.ask(canvas, Group::Buildings, brush, own, |l, o| l.fire(&info, at, o))
            }
            What::Flag { kind, goods } => {
                let answer = self.ask(canvas, Group::Buildings, brush, own, |l, o| l.flag(kind, nation, at, o));
                let who = answer.filter(|_| clear)?.who;
                let places = self.looks.get(who).goods_at_flag();
                for (i, (good, place)) in goods.into_iter().zip(places).enumerate().rev() {
                    let own = other.goods.get(i).map_or(&[][..], std::slice::from_ref);
                    if good.is_none() && own.is_empty() {
                        continue;
                    }
                    let brush = Brush { at: add(brush.at, place), ..brush };
                    let ware = other.wares.get(i).copied().flatten();
                    self.ask(canvas, Group::Goods, brush, own, |l, o| on_ground(l, good, ware, o));
                }
                answer
            }
            What::Nature(NatureInfo::Animal { species, direction, mut pose, fading }, way) => {
                if !clear {
                    return None;
                }
                if let Some(way) = way {
                    let (at, done) = self.on_way(canvas, thing, place, direction, way);
                    brush.at = at;
                    if let AnimalPose::Walk { cycle } = &mut pose {
                        *cycle = done;
                    }
                }
                let animal = NatureInfo::Animal { species, direction, pose, fading };
                self.ask(canvas, Group::Nature, brush, own, |l, o| l.nature(&animal, at, o))
            }
            What::Nature(info, _) => {
                self.ask(canvas, Group::Nature, brush, own, |l, o| l.nature(&info, at, o))
            }
            What::ShipSite(percent) => {
                self.ask(canvas, Group::Settlers, brush, own, |l, o| l.ship_site(percent, o))
            }
            What::Settler(mut info, way) if clear => {
                if let Some(way) = way {
                    let (at, done) = self.on_way(canvas, thing, place, info.direction, way);
                    brush.at = at;
                    if let (Pose::Walk { cycle }, Way::ToNext(_)) = (&mut info.pose, way) {
                        *cycle = done;
                    }
                }
                let answer = self.ask(canvas, Group::Settlers, brush, own, |l, o| l.settler(&info, at, o));
                if info.armored {
                    let aside = match info.pose {
                        Pose::Fight { left: true, .. } => -12.0,
                        Pose::Fight { .. } => 12.0,
                        _ => 0.0,
                    };
                    let brush = Brush { at: add(brush.at, [aside, OVER_HEAD]), color: shades_of([255; 3]), ..brush };
                    self.ask(canvas, Group::Marks, brush, &[], |l, o| l.mark(MarkInfo::Armor, o));
                }
                answer
            }
            What::Ship(info, way) if clear => {
                if let Some(way) = way {
                    brush.at = self.on_way(canvas, thing, place, info.direction, way).0;
                }
                self.ask(canvas, Group::Settlers, brush, own, |l, o| l.ship(&info, at, o))
            }
            What::Other { group, way } => {
                if let Some((direction, way)) = way {
                    if !clear {
                        return None;
                    }
                    brush.at = self.on_way(canvas, thing, place, direction, way).0;
                }
                self.ask(canvas, group, brush, own, |_, _| false)
            }
            What::Fire(_) | What::Settler(..) | What::Ship(..) => return None,
        };
        Some((brush, answer))
    }

    /// See [`BuildingInfo::heap`]; `other`: these goods in the game that is played.
    fn heap(&mut self, canvas: &Canvas, brush: Brush, info: &BuildingInfo, other: &Foreign, who: usize) {
        if info.heap == [None; 3] && other.goods.is_empty() {
            return;
        }
        let look = self.looks.get(who);
        if look.has_own(info) && !info.own.is_some_and(Own::is_of_many) {
            return;
        }
        let door = look.door_of(info).place(info.flag);
        let closer = canvas.scene.land.grid.width as f32 / Grid::SECOND.width as f32;
        for (n, place) in HEAP.into_iter().enumerate() {
            let (good, own) = (info.heap[n], other.goods.get(n..=n).unwrap_or_default());
            let ware = other.wares.get(n).copied().flatten();
            let brush = Brush { at: add(brush.at, add(door, place.map(|v| v * closer))), ..brush };
            self.ask(canvas, Group::Goods, brush, own, |l, o| on_ground(l, good, ware, o));
        }
    }

    fn shot(&mut self, canvas: &Canvas, window: Window, shot: &Shot) {
        let land = &canvas.scene.land;
        // The short way, perhaps over the edge of the map.
        let short = |from: u16, to: u16, size: u16| {
            let size = size.max(1) as i32;
            (to as i32 - from as i32 + size / 2).rem_euclid(size) - size / 2
        };
        let dx = short(shot.from.0, shot.to.0, land.width);
        let dy = short(shot.from.1, shot.to.1, land.height);
        for (x, y) in window.copies(land, shot.from.0, shot.from.1) {
            let (start, end) = (land.place(x, y), land.place(x + dx, y + dy));
            let mut brush = Brush { at: end, color: shades_of([255; 3]), light: 255, shadow: None, owner: NOBODY, folk: None };
            if let Some(p) = shot.bursting {
                self.ask(canvas, Group::Buildings, brush, &[], |l, o| l.shot(&ShotInfo::Bursting(p), o));
                continue;
            }
            let t = shot.flight.fraction();
            brush.at = between(start, end, t);
            let shadow = ShotInfo::Flying { shadow: true, flight: shot.flight };
            self.ask(canvas, Group::Buildings, brush, &[], |l, o| l.shot(&shadow, o));
            // A parabola, 50 pixels high.
            brush.at[1] += ((t - 0.5).powi(2) - 0.25) * 200.0;
            let stone = ShotInfo::Flying { shadow: false, flight: shot.flight };
            self.ask(canvas, Group::Buildings, brush, &[], |l, o| l.shot(&stone, o));
        }
    }
}

/// One of both, if any: a good, or a ware that The Settlers II does not know.
fn on_ground(look: &dyn Look, good: Option<Good>, ware: Option<Ware>, out: &mut Parts) -> bool {
    match (good, ware) {
        (Some(good), _) => look.good(good, GoodPlace::Ground, out),
        (None, Some(ware)) => look.foreign_good(ware, GoodPlace::Ground, out),
        (None, None) => false,
    }
}

fn brightness(fog: Fog) -> u8 {
    match fog {
        Fog::Unseen => 0,
        Fog::Seen => 128,
        Fog::Visible => 255,
    }
}

/// What is left of a building in the memory of the player.
fn remembered(info: &BuildingInfo) -> BuildingInfo {
    let stage = match info.stage {
        Stage::Construction { frame, walls, .. } => {
            Stage::Construction { boards: 0, stones: 0, frame, walls }
        }
        stage => stage,
    };
    let BuildingInfo { own, folk, heap, .. } = *info;
    BuildingInfo { own, folk, heap, stage, ..BuildingInfo::new(info.kind, info.nation) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats_s2::terrain::Landscape;

    fn camera(center: [f32; 2], zoom: f32) -> Camera {
        Camera { center, zoom }
    }

    #[test]
    fn window_holds_all_visible_nodes() {
        let mut land = Land::new(Landscape::Greenland, 32, 32, 8);
        land.heights[5 * 32 + 5] = 60;
        for zoom in [0.3, 1.0, 2.5] {
            let camera = camera([-300.0, 4000.0], zoom);
            let size = (800, 600);
            let lens = Lens::new(&camera, size);
            let window = lens.window(&land, [0; 3]);
            for y in 60..220 {
                for x in -80..80 {
                    let p = lens.to_screen(land.place(x, y));
                    let visible = p[0] >= 0.0 && p[1] >= 0.0 && p[0] < 800.0 && p[1] < 600.0;
                    let (dx, dy) = (x - window.x, y - window.y);
                    let inside = dx >= 0
                        && dy >= 0
                        && dx < window.columns as i32
                        && dy < window.rows as i32;
                    assert!(inside || !visible, "{x},{y} zoom {zoom}");
                    // Its triangles reach further.
                    let right = p[0] - 84.0 * zoom < 800.0;
                    assert!(!(visible || right && p[0] > 0.0) || dx < window.columns as i32 + 1);
                }
            }
        }
    }

    #[test]
    fn fog_keeps_what_house_it_is() {
        let mut house = BuildingInfo::new(wusel_formats_s2::content::Building::Woodcutter, Nation::Romans);
        house.own = Some(Own::Charburner);
        house.staffed = true;
        house.stage = Stage::Construction { boards: 2, stones: 1, frame: 100, walls: 40 };
        let old = remembered(&house);
        assert_eq!((old.kind, old.own, old.staffed), (house.kind, house.own, false));
        assert_eq!(old.stage, Stage::Construction { boards: 0, stones: 0, frame: 100, walls: 40 });
    }

    #[test]
    fn copies() {
        let land = Land::new(Landscape::Greenland, 10, 10, 8);
        let window = Window { x: -5, y: 3, columns: 20, rows: 4 };
        let found: Vec<_> = window.copies(&land, 7, 4).collect();
        assert_eq!(found, [(-3, 4), (7, 4)]);
        assert_eq!(window.copies(&land, 7, 9).count(), 0);
    }

    #[test]
    fn picks_the_nearest_node() {
        let mut land = Land::new(Landscape::Greenland, 16, 16, 8);
        land.heights[4 * 16 + 4] = 30;
        for (zoom, center) in [(1.0, [200.0, 100.0]), (2.0, [-500.0, 900.0]), (0.5, [0.0, 0.0])] {
            let camera = camera(center, zoom);
            let lens = Lens::new(&camera, (640, 480));
            for (x, y) in [(4, 4), (0, 0), (15, 15), (3, 9), (-1, -1), (20, 4)] {
                let p = lens.to_screen(land.place(x, y));
                let found = pick_node(&land, &camera, (640, 480), [p[0] + 1.0, p[1] - 2.0]);
                assert_eq!(found, land.wrap(x, y), "zoom {zoom}");
            }
        }
    }

    #[test]
    fn things_by_node() {
        let land = Land::new(Landscape::Greenland, 4, 4, 8);
        let thing = |x, y, n| Thing { x, y, player: 0, what: What::ShipSite(n) };
        let things = vec![thing(3, 3, 0), thing(1, 0, 1), thing(9, 0, 2), thing(3, 3, 3)];
        let scene = Scene { things, ..Scene::new(land, Vec::new()) };
        let mut by_node = ByNode::default();
        by_node.fill(&scene);
        let at = |x, y| by_node.things[by_node.at(&scene.land, x, y)].to_vec();
        assert_eq!(at(3, 3), [0, 3]);
        assert_eq!(at(-1, -1), [0, 3]);
        assert_eq!(at(1, 0), [1]);
        assert!(at(0, 0).is_empty());
    }
}
