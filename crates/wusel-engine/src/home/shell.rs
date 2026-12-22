// SPDX-License-Identifier: GPL-3.0-or-later

//! The match behind the pages: computer players at work on one of the
//! installed maps, seen from above, now here and now there. It has nothing to
//! do with the player: no sound, no replay, no savegame, no achievement.
//!
//! The first time a map is shown, a thread plays its first minutes and keeps
//! the result; after that it is there at once.

use crate::gpu::Gpu;
use crate::online::{self, HostMap};
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::{landscape, options, paths};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use wgpu::{TextureFormat, TextureView};
use wusel_catalog::{MapEntry, What};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_match::ai::{Computer, Crew};
use wusel_match::{GameId, Match};

/// Game minutes the thread plays, so that there is something to see.
const BEFORE: u32 = 14;
/// Seconds at one place and to fade out or in, and places of one map.
const PLACE: f64 = 24.0;
const FADE: f64 = 1.2;
const PLACES: usize = 8;
/// How fast the view glides, in points of the land's picture per second.
const GLIDE: f32 = 14.0;
/// Matches kept on the disk, and how many maps are tried before giving up.
const KEPT: usize = 6;
const TRIES: u32 = 3;
/// Whose tribe the scene is made for.
const PLAYER: u8 = 1;

struct Ready {
    game: Match,
    parts: Parts,
    places: Vec<Place>,
}

/// Where the view begins, and how it glides.
struct Place {
    at: [f32; 2],
    way: [f32; 2],
}

/// For maps and places; not the match's chance.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }
}

pub(super) struct Shell {
    gpu: Gpu,
    format: TextureFormat,
    coming: Option<Receiver<Result<Ready>>>,
    /// The thread shall end.
    stop: Arc<AtomicBool>,
    show: Option<Show>,
    failed: u32,
    dice: Dice,
}

struct Show {
    scene: Box<Scene>,
    /// This one and those to come.
    places: Vec<Place>,
    /// Seconds since this one came into view.
    seconds: f64,
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Shell {
    pub fn new(gpu: Gpu, format: TextureFormat) -> Self {
        Self { gpu, format, coming: None, stop: Default::default(), show: None, failed: 0, dice: Dice(online::seed() | 1) }
    }

    /// Time goes on. `maps`: what can be shown on a screen of `size`, once it
    /// is known.
    pub fn go_on(&mut self, dt: f32, maps: &[MapEntry], done: bool, size: (u32, u32)) {
        if let Some(s) = &mut self.show {
            s.scene.go_on_alone(dt * 1000.0);
            s.seconds += f64::from(dt);
            if s.seconds > PLACE {
                s.seconds = 0.0;
                s.places.pop();
            }
            match s.places.last() {
                Some(p) => s.scene.camera.center = p.after(s.seconds),
                None => self.show = None,
            }
        }
        if self.show.is_none() && self.coming.is_none() && done && self.failed < TRIES {
            self.prepare(maps, size);
        }
    }

    /// Another map, in the background.
    fn prepare(&mut self, maps: &[MapEntry], size: (u32, u32)) {
        let good = |m: &&MapEntry| {
            m.game == GameId::S4 && (2..=8).contains(&m.players) && !m.single_player && !m.coop && !m.own && m.width <= 640
        };
        let all: Vec<&Path> = maps.iter().filter(good).filter_map(path).collect();
        if all.is_empty() {
            self.failed = TRIES;
            return;
        }
        let path = all[self.dice.roll(all.len())].to_path_buf();
        let (send, coming) = channel();
        let (stop, gpu, format) = (self.stop.clone(), self.gpu.clone(), self.format);
        let mut dice = Dice(online::seed() | 1);
        let work = move || {
            let ready = begin(&path, &mut dice, &stop).and_then(|(game, ground)| load(&gpu, format, size, game, ground, &mut dice, &stop));
            _ = send.send(ready.with_context(|| path.display().to_string()));
        };
        match std::thread::Builder::new().name("match behind".into()).spawn(work) {
            Ok(_) => self.coming = Some(coming),
            Err(_) => self.failed = TRIES,
        }
    }

    /// Draw it. False: there is nothing yet.
    pub fn render(&mut self, target: &TextureView, size: (u32, u32)) -> bool {
        if let Some(r) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) {
            self.coming = None;
            match r {
                Ok(r) => {
                    let mut scene = Scene::of_parts(r.parts, Session::local(r.game, PLAYER), None, 1.0);
                    scene.watch_only();
                    self.show = Some(Show { scene: Box::new(scene), places: r.places, seconds: 0.0 });
                    self.failed = 0;
                }
                Err(e) => {
                    log::info!("no match behind the pages: {e:#}");
                    self.failed += 1;
                }
            }
        }
        let Some(s) = &mut self.show else { return false };
        s.scene.camera.zoom = zoom(size);
        s.scene.render(&self.gpu, target, size.0, size.1);
        true
    }

    /// How much of the match is to be seen, 0 to 1.
    pub fn light(&self) -> f32 {
        let Some(s) = &self.show else { return 0.0 };
        (s.seconds.min(PLACE - s.seconds) / FADE).clamp(0.0, 1.0) as f32
    }
}

/// As much of the land on every screen.
fn zoom(size: (u32, u32)) -> f32 {
    (size.1 as f32 / 900.0).clamp(0.75, 3.0)
}

impl Place {
    /// Over some building.
    fn of(game: &Game, dice: &mut Dice) -> Option<Self> {
        let homes: Vec<_> = game.entities.iter().filter(|e| e.alive && e.owner > 0 && matches!(e.kind, Kind::Building(_))).map(|e| e.pos).collect();
        let &p = homes.get(dice.roll(homes.len()))?;
        let at = landscape::point_pos(p.x as u32, p.y as u32, game.world.height[game.world.idx(p)]);
        let turn = dice.roll(6) as f32 * std::f32::consts::TAU / 6.0 + 0.4;
        let way = [turn.cos() * GLIDE, turn.sin() * GLIDE * 0.6];
        // the building is in the middle halfway
        let half = PLACE as f32 / 2.0;
        Some(Self { at: [at[0] - way[0] * half, at[1] - way[1] * half], way })
    }

    fn after(&self, seconds: f64) -> [f32; 2] {
        [0, 1].map(|i| self.at[i] + self.way[i] * seconds as f32)
    }
}

/// Everything that takes time: the ground, the interface, and the pictures of
/// all that is to be seen at the places the view will go to.
fn load(gpu: &Gpu, format: TextureFormat, size: (u32, u32), game: Match, ground: u32, dice: &mut Dice, stop: &AtomicBool) -> Result<Ready> {
    let s4 = game.s4().context("not a match of Settlers IV")?;
    let places: Vec<Place> = (0..PLACES).filter_map(|_| Place::of(s4, dice)).collect();
    anyhow::ensure!(!places.is_empty(), "nothing to be seen");
    let parts = Parts::load(gpu, format, s4, PLAYER, ground, None)?;
    let mut scene = Scene::of_parts(parts, Session::local(game, PLAYER), None, zoom(size));
    scene.watch_only();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("match behind"),
        size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    for p in &places {
        for part in [0.0, 0.5, 1.0] {
            anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
            scene.camera.center = p.after(PLACE * part);
            scene.render(gpu, &view, size.0, size.1);
            scene.go_on_alone(400.0);
        }
    }
    let (session, parts) = scene.into_parts()?;
    let Session::Local { game, .. } = session else { anyhow::bail!("not a local match") };
    Ok(Ready { game: *game, parts, places })
}

fn path(m: &MapEntry) -> Option<&Path> {
    match &m.what {
        What::File(p) => Some(p),
        _ => None,
    }
}

/// The match of a map, some minutes old, and the map's ground.
fn begin(path: &Path, dice: &mut Dice, stop: &AtomicBool) -> Result<(Match, u32)> {
    let map = HostMap::open(path)?;
    let texture_set = map.texture_set().into();
    let kept = kept_file(path);
    if let Some(game) = std::fs::read(&kept).ok().and_then(|b| read(&b)) {
        return Ok((game, texture_set));
    }
    let mut setup = map.setup("")?;
    setup.people.clear();
    for p in 1..=setup.places.len() as u8 {
        // any of them, as good as it can
        let mut all: Vec<Computer> = Vec::new();
        for c in setup.computers(p) {
            match all.last_mut() {
                Some(l) if l.ai == c.ai => *l = c,
                _ => all.push(c),
            }
        }
        let one = (!all.is_empty()).then(|| all.swap_remove(dice.roll(all.len())));
        setup.set_computer(p, one);
    }
    let mut game = map.begin(&setup)?;
    let mut crew = Crew::default();
    for _ in 0..BEFORE * 60_000 / game.tick_ms().max(1) {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
        let orders = crew.think(&game);
        game.step(&orders);
    }
    keep(&kept, &game);
    Ok((game, texture_set))
}

fn folder() -> PathBuf {
    paths::user_dir().join("cache").join("behind")
}

/// Where the match of this map is kept: of this version, with these rules.
fn kept_file(path: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    path.hash(&mut h);
    std::fs::metadata(path).map(|m| m.len()).unwrap_or_default().hash(&mut h);
    options::rules(&[GameId::S4]).hash(&mut h);
    online::VERSION.hash(&mut h);
    folder().join(format!("{:016x}.match", h.finish()))
}

fn read(bytes: &[u8]) -> Option<Match> {
    let mut all = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(bytes), &mut all).ok()?;
    Match::from_bytes(&all, &online::rulebook(true).ok()?).ok()
}

fn keep(file: &Path, m: &Match) {
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder())?;
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut z, &m.to_bytes())?;
        let new = file.with_extension("new");
        std::fs::write(&new, z.finish()?)?;
        std::fs::rename(&new, file)?;
        // the oldest ones go
        let mut all: Vec<_> = std::fs::read_dir(folder())?.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        all.sort();
        for (_, old) in all.iter().rev().skip(KEPT) {
            std::fs::remove_file(old)?;
        }
        Ok(())
    };
    if let Err(e) = write() {
        log::info!("{}: {e}", file.display());
    }
}
