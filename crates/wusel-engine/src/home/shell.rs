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
use crate::table::{Land, open_land};
use crate::{landscape, options, paths};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use wgpu::{TextureFormat, TextureView};
use wusel_catalog::{MapEntry, What};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_match::ai::{self, Computer, Crew};
use wusel_match::live::Live;
use wusel_match::{GameId, Match};

/// Game minutes the thread plays, so that there is something to see.
fn before(game: GameId) -> u32 {
    match game {
        // their settlers take their time
        GameId::S1 | GameId::S2 => 25,
        _ => 14,
    }
}

/// Seconds at one place and to fade out or in, and places of one map.
const PLACE: f64 = 24.0;
const FADE: f64 = 1.2;
const PLACES: usize = 5;
/// The next match is prepared while so many places of this one are left: two at once need
/// twice the memory. (A phone has none to spare.)
const AHEAD: usize = if cfg!(target_os = "android") { 0 } else { 1 };
/// Of a game's maps only the smallest part, one of so many, but at least a few are shown: only
/// some houses are ever seen, while all of the land and everybody's pictures are in memory.
const SMALLEST: usize = 4;
const AT_LEAST: usize = 6;
/// How fast the view glides, in points of the land's picture per second, and in a frame, where
/// there is less to be seen.
const GLIDE: f32 = 14.0;
const GLIDE_FRAMED: f32 = 8.0;
/// A building is so much higher than its place, about, in the same points.
const ABOVE: f32 = 36.0;
/// So many seconds after somebody has gone to where it is not to be seen it is
/// given up: a match and the pictures of its game are two or three hundred MB.
const REST: f32 = 30.0;
/// Matches kept on the disk, and how many maps are tried before giving up.
const KEPT: usize = 9;
const TRIES: u32 = 3;
/// Whose tribe the scene is made for.
const PLAYER: u8 = 1;

/// Where the match is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    pub size: (u32, u32),
    /// In a frame on the page, not behind all of it.
    pub framed: bool,
}

impl View {
    /// How large the picture is that is drawn of this game, and its zoom. The older games' pictures
    /// are smaller.
    fn drawn(self, game: GameId) -> ((u32, u32), f32) {
        let (wide, high) = (self.size.0.max(1) as f32, self.size.1.max(1) as f32);
        let four = game == GameId::S4;
        if !self.framed {
            // as much of the land on every screen
            return (self.size, (high / if four { 900.0 } else { 700.0 }).clamp(0.75, 3.0));
        }
        // some houses, always as whole pixels of the game: the page makes the picture smaller, and
        // more smoothly than the game's own pictures can be made so small. Never below its half.
        let points = if four { 270.0 } else { 215.0_f32 }.min(2.0 * high);
        let zoom = (high / points).ceil().max(1.0);
        let part = points * zoom / high;
        (((wide * part).round() as u32, (high * part).round() as u32), zoom)
    }

    /// Where on the screen it is seen best, if the look has said so. In a frame all of it is seen.
    fn window(self, window: Option<(f32, f32)>) -> Option<(f32, f32)> {
        window.filter(|_| !self.framed)
    }
}

struct Ready {
    what: Made,
    places: Vec<Place>,
}

/// What the thread has made of a match.
enum Made {
    Four(Box<(Match, Parts)>),
    Other(Box<Other>),
}

/// A match on the screen: Settlers IV has its own scene.
enum Stage {
    Four(Box<Scene>),
    Other(Box<Other>),
}

struct Other {
    game: Live,
    land: Box<dyn Land>,
    /// Milliseconds since the last tick, and seconds since the last picture.
    acc: f32,
    dt: f32,
}

impl Stage {
    /// The game whose pictures are seen.
    fn shown(&self) -> GameId {
        match self {
            Self::Four(_) => GameId::S4,
            Self::Other(o) => o.shown(),
        }
    }
}

impl Other {
    fn go_on(&mut self, dt: f32) {
        options::use_cores();
        let tick = self.game.tick_ms() as f32;
        self.dt += dt;
        // after a pause of the machine it does not have to catch up
        self.acc = (self.acc + dt * 1000.0).min(4.0 * tick);
        while self.acc >= tick {
            self.acc -= tick;
            let orders = self.game.orders();
            self.game.step(&orders);
            self.game.think();
        }
    }

    fn render(&mut self, gpu: &Gpu, target: &TextureView, view: View, center: [f32; 2]) {
        let part = self.acc / self.game.tick_ms() as f32;
        let (size, zoom) = view.drawn(self.shown());
        self.land.look(&self.game, &[(center, zoom)], std::mem::take(&mut self.dt), part, size);
        self.land.render(gpu, target, size, &self.game);
    }

    fn shown(&self) -> GameId {
        self.game.games().first().copied().unwrap_or_default()
    }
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
    /// The next one, while the last places of this one are to be seen.
    next: Option<Ready>,
    /// The game of the match that was prepared last.
    last: Option<GameId>,
    /// Only this game, for pictures and tests.
    only: Option<GameId>,
    /// The pages are the menu of this game, without anything of the others: so is what is behind them.
    own: Option<GameId>,
    failed: u32,
    dice: Dice,
    /// Where on the screen it is seen best ([`Skin::window`](wusel_ui::skin::Skin::window)).
    pub window: Option<(f32, f32)>,
    /// Seconds since nobody has seen it.
    unseen: f32,
}

struct Show {
    stage: Stage,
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
        Self { gpu, format, coming: None, stop: Default::default(), show: None, next: None, last: None, only: None, own: None, failed: 0, unseen: 0.0, window: None, dice: Dice(online::seed() | 1) }
    }

    /// Time goes on. `maps`: what can be shown, once it is known (`done`). `own`: only this game, and
    /// nobody of another one in it.
    pub fn go_on(&mut self, dt: f32, maps: &[MapEntry], done: bool, view: View, own: Option<GameId>) {
        self.unseen = 0.0;
        if self.own != own {
            // (a match of any game suits the menu of all of them)
            if own.is_some() {
                self.empty();
            }
            (self.own, self.failed) = (own, 0);
        }
        if let Some(r) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) {
            self.coming = None;
            match r {
                Ok(r) => {
                    (self.next, self.failed) = (Some(r), 0);
                    crate::memory::give_back();
                }
                Err(e) => {
                    log::info!("no match behind the pages: {e:#}");
                    self.failed += 1;
                }
            }
        }
        if let Some(s) = &mut self.show {
            match &mut s.stage {
                Stage::Four(scene) => scene.go_on_alone(dt * 1000.0),
                Stage::Other(other) => other.go_on(dt),
            }
            s.seconds += f64::from(dt);
            if s.seconds > PLACE {
                s.seconds = 0.0;
                s.places.pop();
            }
            if s.places.is_empty() {
                self.show = None;
            }
        }
        if self.show.is_none() {
            self.show = self.next.take().map(Show::of);
        }
        let left = self.show.as_ref().map_or(0, |s| s.places.len());
        if left <= AHEAD && self.next.is_none() && self.coming.is_none() && done && self.failed < TRIES {
            self.prepare(maps, view);
        }
    }

    /// The pages show something else. `now`: all memory is needed.
    pub fn rest(&mut self, dt: f32, now: bool) {
        self.unseen += dt;
        let some = self.show.is_some() || self.next.is_some() || self.coming.is_some();
        if some && (now || self.unseen > REST) {
            self.empty();
        }
    }

    fn empty(&mut self) {
        // (the old one tells its thread to end)
        let mut empty = Self::new(self.gpu.clone(), self.format);
        (empty.last, empty.only, empty.own, empty.window) = (self.last, self.only, self.own, self.window);
        *self = empty;
        crate::memory::give_back();
    }

    /// Another map, in the background.
    fn prepare(&mut self, maps: &[MapEntry], view: View) {
        // every game in turn, as far as there is somebody who can play it
        let played: Vec<GameId> = ai::all().iter().flat_map(|a| a.about().tribes.iter().map(|t| t.game).collect::<Vec<_>>()).collect();
        let good = |m: &&MapEntry| {
            let one = (2..=8).contains(&m.players) && !m.single_player && !m.coop && !m.own && m.width <= 640;
            one && played.contains(&m.game) && path(m).is_some()
        };
        let good: Vec<&MapEntry> = maps.iter().filter(good).filter(|m| self.only.or(self.own).is_none_or(|g| g == m.game)).collect();
        let mut games: Vec<GameId> = good.iter().map(|m| m.game).collect();
        games.sort();
        games.dedup();
        if games.len() > 1 {
            games.retain(|&g| Some(g) != self.last);
        }
        if games.is_empty() {
            self.failed = TRIES;
            return;
        }
        let game = games[self.dice.roll(games.len())];
        self.last = Some(game);
        let mut all: Vec<&MapEntry> = good.into_iter().filter(|m| m.game == game).collect();
        all.sort_by_key(|m| (m.width * m.height, m.players));
        all.truncate((all.len() / SMALLEST).max(AT_LEAST));
        let all: Vec<&Path> = all.into_iter().filter_map(path).collect();
        let path = all[self.dice.roll(all.len())].to_path_buf();
        let (send, coming) = channel();
        let (stop, gpu, format, window) = (self.stop.clone(), self.gpu.clone(), self.format, view.window(self.window));
        let (mut dice, alone) = (Dice(online::seed() | 1), self.own.is_some());
        let work = move || {
            let begun = Instant::now();
            let ready = begin(&path, alone, &mut dice, &stop).and_then(|(game, ground)| {
                log::info!("behind the pages: {} after {:.1} s", path.display(), begun.elapsed().as_secs_f32());
                load(&gpu, format, (view, window), game, ground, &mut dice, &stop)
            });
            log::info!("ready after {:.1} s", begun.elapsed().as_secs_f32());
            _ = send.send(ready.with_context(|| path.display().to_string()));
        };
        match std::thread::Builder::new().name("match behind".into()).spawn(work) {
            Ok(_) => self.coming = Some(coming),
            Err(_) => self.failed = TRIES,
        }
    }

    /// How large the picture has to be that [`Self::render`] draws on. `None`: there is no match yet.
    pub fn size(&self, view: View) -> Option<(u32, u32)> {
        Some(view.drawn(self.show.as_ref()?.stage.shown()).0)
    }

    /// Draw it. False: there is nothing yet.
    pub fn render(&mut self, target: &TextureView, view: View) -> bool {
        let Some(s) = &mut self.show else { return false };
        let (size, zoom) = view.drawn(s.stage.shown());
        let window = view.window(self.window);
        let Some(center) = s.places.last().map(|p| p.seen(s.seconds, window, size, zoom)) else { return false };
        match &mut s.stage {
            Stage::Four(scene) => {
                (scene.camera.center, scene.camera.zoom) = (center, zoom);
                scene.render(&self.gpu, target, size.0, size.1);
            }
            Stage::Other(other) => other.render(&self.gpu, target, view, center),
        }
        true
    }

    /// For pictures and tests: nothing but this game from now on.
    pub fn only(&mut self, game: GameId) {
        // (the old one tells its thread to end)
        *self = Self::new(self.gpu.clone(), self.format);
        self.only = Some(game);
    }

    /// There is a match to be drawn.
    pub fn is_there(&self) -> bool {
        self.show.is_some()
    }

    /// Something is to be seen, neither fading in nor out.
    pub fn is_seen(&self) -> bool {
        self.light() >= 1.0
    }

    /// How much of the match is to be seen, 0 to 1.
    pub fn light(&self) -> f32 {
        let Some(s) = &self.show else { return 0.0 };
        (s.seconds.min(PLACE - s.seconds) / FADE).clamp(0.0, 1.0) as f32
    }
}

impl Show {
    fn of(r: Ready) -> Self {
        let stage = match r.what {
            Made::Four(made) => {
                let (game, parts) = *made;
                let mut scene = Scene::of_parts(parts, Session::local(game, PLAYER), None, 1.0);
                scene.watch_only();
                Stage::Four(Box::new(scene))
            }
            Made::Other(other) => Stage::Other(other),
        };
        Self { stage, places: r.places, seconds: 0.0 }
    }
}

impl Place {
    /// Over some building.
    fn of(homes: &[[f32; 2]], glide: f32, dice: &mut Dice) -> Option<Self> {
        let &at = homes.get(dice.roll(homes.len()))?;
        let turn = dice.roll(6) as f32 * std::f32::consts::TAU / 6.0 + 0.4;
        let way = [turn.cos() * glide, turn.sin() * glide * 0.6];
        // the building is in the middle halfway
        let half = PLACE as f32 / 2.0;
        Some(Self { at: [at[0] - way[0] * half, at[1] - way[1] * half], way })
    }

    /// What is in the middle of the screen when the building is to be seen in this window.
    /// There it stays longer, for it is smaller than the screen.
    fn seen(&self, seconds: f64, window: Option<(f32, f32)>, size: (u32, u32), zoom: f32) -> [f32; 2] {
        let Some((x, y)) = window else { return self.after(seconds) };
        let half = PLACE / 2.0;
        let at = self.after(half + (seconds - half) * 0.4);
        // (a building stands above its place)
        [at[0] - (x - 0.5) * size.0 as f32 / zoom, at[1] - (y - 0.5) * size.1 as f32 / zoom - ABOVE]
    }

    fn after(&self, seconds: f64) -> [f32; 2] {
        [0, 1].map(|i| self.at[i] + self.way[i] * seconds as f32)
    }
}

/// The buildings of a match of Settlers IV, in pixels of the land.
fn homes(game: &Game) -> Vec<[f32; 2]> {
    let all = game.entities.iter().filter(|e| e.alive && e.owner > 0 && matches!(e.kind, Kind::Building(_)));
    all.map(|e| landscape::point_pos(e.pos.x as u32, e.pos.y as u32, game.world.height[game.world.idx(e.pos)])).collect()
}

/// Everything that takes time: the ground, the interface, and the pictures of
/// all that is to be seen at the places the view will go to.
fn load(gpu: &Gpu, format: TextureFormat, (on, window): (View, Option<(f32, f32)>), game: Match, ground: u32, dice: &mut Dice, stop: &AtomicBool) -> Result<Ready> {
    let (size, zoom) = on.drawn(game.games().first().copied().unwrap_or_default());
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
    let glide = if on.framed { GLIDE_FRAMED } else { GLIDE };
    let mut choose = |homes: Vec<[f32; 2]>| -> Result<Vec<Place>> {
        let places: Vec<Place> = (0..PLACES).filter_map(|_| Place::of(&homes, glide, dice)).collect();
        anyhow::ensure!(!places.is_empty(), "nothing to be seen");
        Ok(places)
    };
    let tour = |places: &[Place], draw: &mut dyn FnMut([f32; 2])| -> Result<()> {
        for p in places {
            for part in [0.0, 0.5, 1.0] {
                anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
                draw(p.seen(PLACE * part, window, size, zoom));
            }
        }
        Ok(())
    };
    let Some(s4) = game.s4() else {
        let land = open_land(gpu, format, &game, 1)?;
        let places = choose(land.sights(&game))?;
        let mut other = Other { game: game.into(), land, acc: 0.0, dt: 0.0 };
        tour(&places, &mut |center| {
            other.render(gpu, &view, on, center);
            other.go_on(0.4);
        })?;
        return Ok(Ready { what: Made::Other(Box::new(other)), places });
    };
    let places = choose(homes(s4))?;
    let mut parts = Parts::of_match(gpu, format, &game, PLAYER, ground, None, None)?;
    parts.seen_at(zoom);
    let mut scene = Scene::of_parts(parts, Session::local(game, PLAYER), None, zoom);
    scene.watch_only();
    tour(&places, &mut |center| {
        scene.camera.center = center;
        scene.render(gpu, &view, size.0, size.1);
        scene.go_on_alone(400.0);
    })?;
    let (session, parts) = scene.into_parts()?;
    let Session::Local { game, .. } = session else { anyhow::bail!("not a local match") };
    Ok(Ready { what: Made::Four(Box::new((game.into_match(), parts))), places })
}

fn path(m: &MapEntry) -> Option<&Path> {
    match &m.what {
        What::File(p) => Some(p),
        _ => None,
    }
}

/// The match of a map, some minutes old, and the map's ground. `alone`: with nobody of another game.
fn begin(path: &Path, alone: bool, dice: &mut Dice, stop: &AtomicBool) -> Result<(Match, u32)> {
    let map = HostMap::open(path)?;
    let texture_set = map.texture_set().into();
    let kept = kept_file(path, map.game(), alone);
    if let Some(game) = std::fs::read(&kept).ok().and_then(|b| read(&b)) {
        return Ok((game, texture_set));
    }
    let mut setup = map.setup("")?;
    setup.people.clear();
    // now and then tribes of two games on one map
    let mut guests: Vec<GameId> = map.game().guests().iter().copied().filter(|g| *g != map.game() && setup.common_games().contains(g)).collect();
    let mixed = !alone && !guests.is_empty() && dice.roll(3) == 0;
    let guest = mixed.then(|| guests.swap_remove(dice.roll(guests.len())));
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
        let mut tribes = setup.all_tribes(p);
        // (behind a game's own menu live its own peoples, also when others may be chosen)
        tribes.retain(|t| (t.game == map.game() && !(alone && t.is_adopted())) || Some(t.game) == guest);
        if !tribes.is_empty() {
            setup.give_tribe(p, Some(tribes.swap_remove(dice.roll(tribes.len()))));
        }
    }
    let mut game = map.begin(&setup)?;
    let mut crew = Crew::default();
    for _ in 0..before(map.game()) * 60_000 / game.tick_ms().max(1) {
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
fn kept_file(path: &Path, game: GameId, alone: bool) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    path.hash(&mut h);
    std::fs::metadata(path).map(|m| m.len()).unwrap_or_default().hash(&mut h);
    options::rules(&[game]).hash(&mut h);
    alone.hash(&mut h);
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
        wusel_files::replace(file, &z.finish()?)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_in_a_frame_is_drawn_in_whole_pixels() {
        for size in [(338, 201), (449, 267), (676, 402), (225, 134), (90, 60), (1, 1), (0, 0)] {
            for game in [GameId::S2, GameId::S3, GameId::S4] {
                let ((w, h), zoom) = View { size, framed: true }.drawn(game);
                let part = h as f32 / size.1.max(1) as f32;
                assert_eq!(zoom.fract(), 0.0, "{size:?}");
                assert!((0.99..2.01).contains(&part), "{size:?}: drawn {w}x{h}");
                assert!((w as f32 / part - size.0.max(1) as f32).abs() <= 1.0, "{size:?}: drawn {w}x{h}");
            }
        }
        // behind the pages it is as large as the window
        assert_eq!(View { size: (1920, 1080), framed: false }.drawn(GameId::S4), ((1920, 1080), 1.2));
    }
}
