// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of all animations. They are read from their files when they
//! are needed for the first time, by threads of their own: until then a
//! coarser or finer one is drawn, or none.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use wusel_formats_wl::model::{Animation, BuildingId, CritterId, Data, Frames, ImmovableId, Object, ShipId, Tribe, WareId, WorkerId};
use wusel_formats_wl::program::AnimationId;
use wusel_formats_wl::sheet::{Scale, Sprites, pictures, scales, sprites};
use wusel_formats_wl::Files;
use wusel_gpu::Gpu;
use wusel_gpu::sprite::{Atlas, SpriteRef};
use wusel_wl::immovable::NO_ANIMATION;

/// No picture.
pub const NONE: u32 = u32::MAX;

/// Signs on the land that belong to no object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Flag,
    Small,
    Medium,
    Big,
    Mine,
    Port,
    /// The area where a building works.
    Area,
    Special,
    /// This tree shall go.
    Target,
    /// Where a road can go on: how steep it would be.
    Even,
    Up,
    SteepUp,
    Down,
    SteepDown,
    /// The same for a waterway.
    WaterEven,
    WaterUp,
    WaterSteepUp,
    WaterDown,
    WaterSteepDown,
}

const SIGNS: [(Sign, &str); 19] = [
    (Sign::Flag, "set_flag"),
    (Sign::Small, "small"),
    (Sign::Medium, "medium"),
    (Sign::Big, "big"),
    (Sign::Mine, "mine"),
    (Sign::Port, "port"),
    (Sign::Area, "grid_marker"),
    (Sign::Special, "special"),
    (Sign::Target, "targeted"),
    (Sign::Even, "road_building_green"),
    (Sign::Up, "road_building_yellow"),
    (Sign::SteepUp, "road_building_red"),
    (Sign::Down, "road_building_yellowdown"),
    (Sign::SteepDown, "road_building_reddown"),
    (Sign::WaterEven, "waterway_building_even"),
    (Sign::WaterUp, "waterway_building_up"),
    (Sign::WaterSteepUp, "waterway_building_steepup"),
    (Sign::WaterDown, "waterway_building_down"),
    (Sign::WaterSteepDown, "waterway_building_steepdown"),
];

/// Every animation of the data has a number.
pub struct Index {
    pub animations: Vec<Animation>,
    /// How many frames each has.
    pub frames: Vec<u32>,
    wares: Vec<u32>,
    workers: Vec<u32>,
    buildings: Vec<u32>,
    immovables: Vec<u32>,
    ships: Vec<u32>,
    critters: Vec<u32>,
    tribes: Vec<HashMap<String, u32>>,
    /// Badges of soldiers, for each tribe: health, attack, defence, evading.
    levels: Vec<[Vec<u32>; 4]>,
    signs: u32,
    /// Of the players, the first one being number 1.
    colors: Vec<[u8; 3]>,
}

impl Index {
    /// `colors`: of the players from number 1 on; who has none there has the original's.
    pub fn new(data: &Data, files: &Files, colors: &[[u8; 3]]) -> Index {
        let mut animations = Vec::new();
        let mut add = |list: &[Animation]| {
            let first = animations.len() as u32;
            animations.extend_from_slice(list);
            first
        };
        fn of<'a, T: 'a>(list: &'a [T], object: fn(&T) -> &Object, add: &mut impl FnMut(&[Animation]) -> u32) -> Vec<u32> {
            list.iter().map(|x| add(&object(x).animations)).collect()
        }
        let wares = of(&data.wares, |x| &x.object, &mut add);
        let workers = of(&data.workers, |x| &x.object, &mut add);
        let buildings = of(&data.buildings, |x| &x.object, &mut add);
        let immovables = of(&data.immovables, |x| &x.object, &mut add);
        let ships = of(&data.ships, |x| &x.object, &mut add);
        let critters = of(&data.critters, |x| &x.object, &mut add);
        let tribes = data
            .tribes
            .iter()
            .map(|t| {
                let first = add(&t.animations);
                t.animations.iter().zip(first..).map(|(a, n)| (a.name.clone(), n)).collect()
            })
            .collect();
        let single = |name: &str, file: String| Animation {
            name: name.into(),
            file,
            hotspot: (0, 0),
            frame_time: 1000,
            frames: Frames::Files,
            representative_frame: 0,
            play_once: false,
            sound: None,
        };
        let soldier = |t: &Tribe| data.workers[t.soldier.index()].soldier.as_ref();
        let levels = data
            .tribes
            .iter()
            .map(|t| {
                soldier(t).map_or_else(Default::default, |s| {
                    [&s.health, &s.attack, &s.defense, &s.evade].map(|l| {
                        l.pictures.iter().map(|p| add(&[single("level", p.trim_end_matches(".png").into())])).collect()
                    })
                })
            })
            .collect();
        let signs = add(&SIGNS.map(|(_, name)| single(name, format!("images/wui/overlays/{name}"))));
        let count = |a: &Animation| match a.frames {
            Frames::Sheet { frames, .. } => frames,
            Frames::Files => pictures(files, a, Scale::One).len() as u32,
        };
        let frames = animations.iter().map(|a| count(a).max(1)).collect();
        Index { animations, frames, wares, workers, buildings, immovables, ships, critters, tribes, levels, signs, colors: colors.to_vec() }
    }

    /// Of a player's things. (Nobody's are never coloured.)
    pub fn color(&self, player: u8) -> [u8; 3] {
        let n = usize::from(player.max(1) - 1);
        self.colors.get(n).copied().unwrap_or_else(|| crate::scene::color(n))
    }

    pub fn ware(&self, w: WareId, a: AnimationId) -> u32 {
        number(&self.wares, w.index(), a)
    }

    pub fn worker(&self, w: WorkerId, a: AnimationId) -> u32 {
        number(&self.workers, w.index(), a)
    }

    pub fn building(&self, b: BuildingId, a: AnimationId) -> u32 {
        number(&self.buildings, b.index(), a)
    }

    pub fn immovable(&self, i: ImmovableId, a: AnimationId) -> u32 {
        number(&self.immovables, i.index(), a)
    }

    pub fn ship(&self, s: ShipId, a: AnimationId) -> u32 {
        number(&self.ships, s.index(), a)
    }

    pub fn critter(&self, c: CritterId, a: AnimationId) -> u32 {
        number(&self.critters, c.index(), a)
    }

    /// `flag`, `frontier` …
    pub fn tribe(&self, tribe: usize, name: &str) -> u32 {
        self.tribes.get(tribe).and_then(|t| t.get(name)).copied().unwrap_or(NONE)
    }

    /// The badge for a level of health, attack, defence or evading.
    pub fn level(&self, tribe: usize, skill: usize, level: u8) -> u32 {
        self.levels.get(tribe).and_then(|t| t[skill].get(usize::from(level))).copied().unwrap_or(NONE)
    }

    pub fn sign(&self, sign: Sign) -> u32 {
        self.signs + SIGNS.iter().position(|s| s.0 == sign).unwrap_or(0) as u32
    }

    fn sign_of(&self, animation: u32) -> Option<Sign> {
        SIGNS.get(animation.checked_sub(self.signs)? as usize).map(|s| s.0)
    }
}

fn number(starts: &[u32], object: usize, animation: AnimationId) -> u32 {
    if animation == NO_ANIMATION { NONE } else { starts[object] + u32::from(animation) }
}

/// A frame ready to be drawn.
#[derive(Clone, Copy)]
pub struct Picture {
    pub sprite: SpriteRef,
    /// Land pixels for each of its own.
    pub size: f32,
    /// Height of the whole frame, before empty borders were cut off, and where
    /// it begins above the point on the ground. In its own pixels.
    pub height: f32,
    pub top: f32,
}

/// Cut to what is visible.
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub offset: [f32; 2],
    pub rgba: Vec<u8>,
    pub mask: Vec<u8>,
}

struct Loaded {
    scale: Scale,
    height: f32,
    top: f32,
    frames: Vec<Frame>,
    /// When it was last needed.
    used: u64,
    bytes: usize,
}

enum Slot {
    Asked,
    Here(Loaded),
    /// Can be asked for again.
    Dropped { frames: usize },
    Missing,
}

type Job = (u32, Scale);
type Done = (u32, Scale, Option<Loaded>);

/// So much of the decoded pictures is kept for further colours.
const KEPT: usize = 96 << 20;

pub struct Pictures {
    pub index: Arc<Index>,
    slots: HashMap<Job, Slot>,
    ready: HashMap<(u32, Scale, u32, u8), Picture>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    asked: usize,
    round: u64,
    kept: usize,
}

impl Pictures {
    pub fn new(files: Arc<Files>, index: Arc<Index>) -> Pictures {
        let (jobs, work) = channel::<Job>();
        let (result, done) = channel::<Done>();
        let work = Arc::new(Mutex::new(work));
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        for _ in 0..threads {
            let (files, index, work, result) = (files.clone(), index.clone(), work.clone(), result.clone());
            std::thread::spawn(move || {
                loop {
                    let job = work.lock().map(|w| w.recv());
                    let Ok(Ok((animation, wanted))) = job else { break };
                    let loaded = read(&files, &index, animation, wanted);
                    if result.send((animation, wanted, loaded)).is_err() {
                        break;
                    }
                }
            });
        }
        Pictures { index, slots: HashMap::new(), ready: HashMap::new(), jobs, done, asked: 0, round: 0, kept: 0 }
    }

    /// Once for each picture of the match, before the first [`Self::get`].
    /// `wait`: until everything asked for so far is there.
    pub fn take(&mut self, wait: bool) {
        self.round += 1;
        while self.asked > 0 {
            let done = if wait { self.done.recv().ok() } else { self.done.try_recv().ok() };
            let Some((animation, wanted, loaded)) = done else { break };
            self.asked -= 1;
            let slot = match loaded {
                Some(mut l) => {
                    l.used = self.round;
                    self.kept += l.bytes;
                    Slot::Here(l)
                }
                None => Slot::Missing,
            };
            self.slots.insert((animation, wanted), slot);
        }
        if self.kept > KEPT {
            self.forget();
        }
    }

    fn forget(&mut self) {
        let round = self.round;
        let mut old: Vec<(u64, Job)> = self.slots.iter().filter_map(|(j, s)| if let Slot::Here(l) = s { Some((l.used, *j)) } else { None }).filter(|o| o.0 + 100 < round).collect();
        old.sort_by_key(|o| (o.0, o.1.0));
        for (_, job) in old {
            if self.kept <= KEPT / 2 {
                break;
            }
            if let Some(slot) = self.slots.get_mut(&job)
                && let Slot::Here(l) = slot
            {
                self.kept -= l.bytes;
                *slot = Slot::Dropped { frames: l.frames.len() };
            }
        }
    }

    pub fn waiting(&self) -> bool {
        self.asked > 0
    }

    fn ask(&mut self, job: Job) {
        if self.jobs.send(job).is_ok() {
            self.asked += 1;
            self.slots.insert(job, Slot::Asked);
        }
    }

    /// `zoom`: pixels of the screen for one of the land.
    pub fn get(&mut self, gpu: &Gpu, atlas: &mut Atlas, animation: u32, time: u32, player: u8, zoom: f32) -> Option<Picture> {
        let wanted = Scale::best(&Scale::ALL, zoom)?;
        if !self.slots.contains_key(&(animation, wanted)) {
            self.ask((animation, wanted));
        }
        if let Some(p) = self.of(gpu, atlas, (animation, wanted), time, player) {
            return Some(p);
        }
        Scale::ALL.into_iter().filter(|s| *s != wanted).find_map(|s| self.of(gpu, atlas, (animation, s), time, player))
    }

    fn of(&mut self, gpu: &Gpu, atlas: &mut Atlas, job: Job, time: u32, player: u8) -> Option<Picture> {
        let a = self.index.animations.get(job.0 as usize)?;
        let frames = match self.slots.get(&job)? {
            Slot::Here(l) => l.frames.len(),
            Slot::Dropped { frames } => *frames,
            _ => return None,
        } as u32;
        let n = time / a.frame_time.max(1);
        let n = if a.play_once { n.min(frames - 1) } else { n % frames.max(1) };
        if let Some(p) = self.ready.get(&(job.0, job.1, n, player)).or_else(|| self.ready.get(&(job.0, job.1, n, 0)).filter(|_| player == 0)) {
            return Some(*p);
        }
        let round = self.round;
        let Some(Slot::Here(l)) = self.slots.get_mut(&job) else {
            self.ask(job);
            return None;
        };
        l.used = round;
        let f = l.frames.get(n as usize)?;
        let colored;
        let rgba = if player > 0 && !f.mask.is_empty() {
            colored = color(&f.rgba, &f.mask, self.index.color(player));
            &colored
        } else {
            &f.rgba
        };
        let sprite = atlas.add(&gpu.device, &gpu.queue, f.width, f.height, rgba, f.offset);
        let p = Picture { sprite, size: 1.0 / l.scale.factor(), height: l.height, top: l.top };
        self.ready.insert((job.0, job.1, n, player), p);
        Some(p)
    }
}

/// A coloured pixel keeps its brightness.
fn color(rgba: &[u8], mask: &[u8], color: [u8; 3]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for (p, m) in out.chunks_exact_mut(4).zip(mask) {
        if *m == 0 {
            continue;
        }
        let bright = 299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2]);
        let m = u32::from(*m);
        for (v, c) in p.iter_mut().zip(color) {
            let full = u32::from(c) * bright / 255_000;
            *v = ((u32::from(*v) * (255 - m) + full * m + 127) / 255) as u8;
        }
    }
    out
}

/// The first frame of an animation, for lists.
pub struct Still {
    pub width: u32,
    pub height: u32,
    /// Where its upper left corner lies, from the point on the ground.
    pub offset: [f32; 2],
    pub rgba: Vec<u8>,
}

/// Read at once. `player` as in [`Pictures::get`].
pub fn still(files: &Files, index: &Index, animation: u32, player: u8) -> Option<Still> {
    index.animations.get(animation as usize)?;
    let f = read(files, index, animation, Scale::One)?.frames.into_iter().next()?;
    let rgba = if player > 0 && !f.mask.is_empty() { color(&f.rgba, &f.mask, index.color(player)) } else { f.rgba };
    Some(Still { width: f.width, height: f.height, offset: f.offset, rgba })
}

fn read(files: &Files, index: &Index, animation: u32, wanted: Scale) -> Option<Loaded> {
    let scale = Scale::best(&scales(files, &index.animations[animation as usize]), wanted.factor())?;
    let s = sheet(files, index, animation, scale)?;
    let frames: Vec<Frame> = (0..s.frames.len()).map(|n| cut(&s, n)).collect();
    let bytes = frames.iter().map(|f| f.rgba.len() + f.mask.len()).sum();
    Some(Loaded { scale, height: s.height as f32, top: -s.hotspot.1, frames, used: 0, bytes })
}

/// All frames of an animation in a scale that it has.
pub(crate) fn sheet(files: &Files, index: &Index, animation: u32, scale: Scale) -> Option<Sprites> {
    let mut s = match sprites(files, &index.animations[animation as usize], scale) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("picture: {e}");
            return None;
        }
    };
    if let Some(sign) = index.sign_of(animation) {
        let (w, h) = (s.width as f32, s.height as f32);
        s.hotspot = match sign {
            Sign::Flag => (w / 2.0, h - 1.0),
            Sign::Target => (w / 2.0, h),
            _ => (w / 2.0, h / 2.0),
        };
    }
    Some(s)
}

pub(crate) fn cut(s: &Sprites, n: usize) -> Frame {
    let p = &s.frames[n];
    let (w, h) = (p.width as usize, p.height as usize);
    let seen = |x: usize, y: usize| p.rgba[(y * w + x) * 4 + 3] > 0;
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for y in 0..h {
        for x in 0..w {
            if seen(x, y) {
                (x0, x1) = (x0.min(x), x1.max(x + 1));
                (y0, y1) = (y0.min(y), y1.max(y + 1));
            }
        }
    }
    if x0 >= x1 {
        return Frame { width: 1, height: 1, offset: [0.0; 2], rgba: vec![0; 4], mask: Vec::new() };
    }
    let mut rgba = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    let mut mask = Vec::new();
    for y in y0..y1 {
        rgba.extend_from_slice(&p.rgba[(y * w + x0) * 4..(y * w + x1) * 4]);
        if let Some(m) = s.masks.get(n) {
            mask.extend_from_slice(&m[y * w + x0..y * w + x1]);
        }
    }
    let (width, height) = (x1 - x0, y1 - y0);
    bleed(&mut rgba, width, height);
    if mask.iter().all(|m| *m == 0) {
        mask.clear();
    }
    let offset = [x0 as f32 - s.hotspot.0, y0 as f32 - s.hotspot.1];
    Frame { width: width as u32, height: height as u32, offset, rgba, mask }
}

/// Invisible pixels next to visible ones get their colour, so that a smaller
/// picture has no dark edges.
fn bleed(rgba: &mut [u8], w: usize, h: usize) {
    let before = rgba.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if before[i + 3] > 0 {
                continue;
            }
            let near = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
            let from = near.into_iter().filter(|(x, y)| *x < w && *y < h).map(|(x, y)| (y * w + x) * 4).find(|j| before[j + 3] > 0);
            if let Some(j) = from {
                rgba[i..i + 3].copy_from_slice(&before[j..j + 3]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_keep_the_light() {
        let out = color(&[100, 100, 100, 255, 10, 20, 30, 255], &[255, 0], [255, 0, 0]);
        assert_eq!(out, [100, 0, 0, 255, 10, 20, 30, 255]);
    }

    #[test]
    fn empty_borders_go() {
        let mut rgba = vec![0; 4 * 4 * 4];
        rgba[(4 + 2) * 4..(4 + 2) * 4 + 4].copy_from_slice(&[9, 8, 7, 255]);
        let picture = wusel_formats_wl::sheet::Picture { width: 4, height: 4, rgba };
        let s = Sprites { scale: Scale::One, width: 4, height: 4, hotspot: (2.0, 4.0), frames: vec![picture], masks: vec![vec![0; 16]] };
        let f = cut(&s, 0);
        assert_eq!((f.width, f.height, f.offset), (1, 1, [0.0, -3.0]));
        assert!(f.mask.is_empty());
    }
}
