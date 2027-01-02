// SPDX-License-Identifier: GPL-3.0-or-later

//! The match behind the pages: computer players at work on one of the
//! installed maps, seen from above. The view stands still at one good place, and goes
//! to another one after a long time, by fading; or, if the player wants that, it glides
//! over the land, now here and now there. It has nothing to do with the player: no sound,
//! no replay, no savegame, no achievement.
//!
//! The first time a map is shown, a thread plays its first minutes and keeps
//! the result; after that it is there at once.
//!
//! The menu of one game has only a match of that game, as the game comes: its own peoples, pictures
//! and ground, whatever the player has chosen for matches ([`options::as_it_comes`]).
//!
//! Whoever comes back from a match of their own finds what was there before they went: its last
//! picture from the first moment on, and then that very match, which goes on ([`Last`]).

use crate::gpu::Gpu;
use crate::online::{self, HostMap};
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::shot::Sheet;
use crate::table::{Land, open_land};
use crate::upscale::Upscale;
use crate::{landscape, options};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use wgpu::{TextureFormat, TextureView};
use wusel_catalog::{MapEntry, What};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::world::flag;
use wusel_match::ai::{self, Computer, Crew};
use wusel_match::live::Live;
use wusel_match::setup::{DARK_TRIBE, Setup};
use wusel_match::{GameId, Match};
use wusel_ui::geom::Rect;

/// Game minutes the thread plays, so that there is something to see.
fn before(game: GameId) -> u32 {
    match game {
        // their settlers take their time
        GameId::S1 | GameId::S2 => 25,
        _ => 14,
    }
}

/// Seconds at one place where the view glides, and to fade out or in, and places of one map.
const PLACE: f64 = 24.0;
const FADE: f64 = 1.2;
const PLACES: usize = 5;
/// The same where it stands still: nobody shall wait for the next place, or see it come often.
const STAY: f64 = 900.0;
const SOFT: f64 = 3.0;
const STAYS: usize = 3;
/// Seconds between two looks whether anything is still there, and before the end of the last place
/// that the next match is prepared.
const LOOK: f64 = 10.0;
const SOON: f64 = 60.0;
/// So many places are looked at to find the best ones.
const TRIED: usize = 9;
/// This part of the picture's width and height around a building is its neighbourhood.
const NEAR: (f32, f32) = (0.3, 0.38);
/// So many maps are opened before one is found that suits.
const MAPS: usize = 8;
/// So much of the best place has to be green, else (lava, only snow or rock) another map is tried, so many times.
const GREEN: f32 = 0.12;
const BARE: usize = 2;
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

/// The view glides over the land, as the player wants it.
fn glides() -> bool {
    options::value("menu_match") == 2
}

/// The middle of the largest free part of a page with these buttons, in parts of its size.
pub(super) fn roomiest(taken: impl Iterator<Item = Rect>, (w, h): (f32, f32)) -> Option<(f32, f32)> {
    const STEPS: (u32, u32) = (32, 18);
    // (what fills the page is no button)
    let taken: Vec<Rect> = taken.filter(|r| r.area() < w * h * 0.4).collect();
    if taken.is_empty() || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let free = |x: f32, y: f32| {
        let to = |r: &Rect| (r.x - x).max(x - r.right()).max(0.0).hypot((r.y - y).max(y - r.bottom()).max(0.0));
        taken.iter().map(to).fold(x.min(w - x).min(y).min(h - y), f32::min)
    };
    let all = (1..STEPS.0).flat_map(|x| (1..STEPS.1).map(move |y| (x as f32 / STEPS.0 as f32, y as f32 / STEPS.1 as f32)));
    let all: Vec<(f32, (f32, f32))> = all.map(|p| (free(p.0 * w, p.1 * h), p)).collect();
    // (on a wide screen many are as good: the one in the middle of them)
    let most = all.iter().fold(0.0, |m, p| p.0.max(m));
    let best: Vec<(f32, f32)> = all.iter().filter(|p| p.0 >= most * 0.97).map(|p| p.1).collect();
    let (x, y) = best.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / best.len() as f32, s.1 + p.1 / best.len() as f32));
    let far = |p: &(f32, f32)| ((p.0 - x) * w).hypot((p.1 - y) * h);
    best.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied()
}

struct Ready {
    what: Made,
    places: Vec<Place>,
    /// Of the map, for the pictures of the land.
    ground: u32,
    /// The match is the one that was there before: so long this place has been seen already.
    seconds: f64,
    /// How much of the best place is green.
    green: f32,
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

    /// Where buildings stand now.
    fn sights(&self) -> Vec<[f32; 2]> {
        match self {
            Self::Four(scene) => scene.session.running().s4().map(homes).unwrap_or_default(),
            Self::Other(o) => o.land.sights(&o.game),
        }
    }

    /// The match as it is now.
    fn now(&self) -> Arc<Match> {
        match self {
            Self::Four(scene) => scene.session.kept().game,
            Self::Other(o) => o.game.shared(),
        }
    }
}

impl Other {
    fn go_on(&mut self, dt: f32) {
        options::use_cores();
        let tick = self.game.beat().length();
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
        let part = self.acc / self.game.beat().length();
        let (size, zoom) = view.drawn(self.shown());
        self.land.look(&self.game, &[(center, zoom)], std::mem::take(&mut self.dt), part, size);
        self.land.render(gpu, target, size, &self.game);
    }

    fn shown(&self) -> GameId {
        self.game.games().first().copied().unwrap_or_default()
    }
}

/// The building it is about, and how the view glides there.
#[derive(Clone)]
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

/// What was behind the pages when a match of the player's began: the next pages begin with it.
struct Last {
    /// In the menu of this game alone.
    own: Option<GameId>,
    game: GameId,
    picture: Arc<Upscale>,
    /// The match of that moment, packed, as soon as a thread has written it down (`None`: it could
    /// not). As it is it would need much more memory, beside the match of the player.
    bytes: Arc<OnceLock<Option<Vec<u8>>>>,
    ground: u32,
    places: Vec<Place>,
    seconds: f64,
    window: Option<(f32, f32)>,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

fn last() -> std::sync::MutexGuard<'static, Option<Last>> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether what the menu of `was` had behind it is right for that of `now` (`None`: one of all games).
fn suits(was: Option<GameId>, now: Option<GameId>) -> bool {
    was == now
}

/// What was behind the pages when they closed, and where on the screen the best place of it was:
/// for the first moment of the next ones.
pub(super) fn last_picture(own: Option<GameId>) -> Option<(Arc<Upscale>, Option<(f32, f32)>)> {
    last().as_ref().filter(|l| suits(l.own, own)).map(|l| (l.picture.clone(), l.window))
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
    /// How it was asked for last.
    view: Option<View>,
}

struct Show {
    stage: Stage,
    ground: u32,
    /// The game as it comes, for its own menu.
    own: bool,
    /// Seconds since this match came into view.
    here: f64,
    /// This one and those to come.
    places: Vec<Place>,
    /// Seconds since this one came into view.
    seconds: f64,
    /// When somebody looked last whether there is anything left.
    looked: f64,
    /// Where on the screen the building is seen, for a window of this size: whatever happens on the
    /// pages, that stays. Since then, in seconds.
    held: Option<(Option<(f32, f32)>, (u32, u32), f64)>,
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Shell {
    pub fn new(gpu: Gpu, format: TextureFormat) -> Self {
        Self { gpu, format, coming: None, stop: Default::default(), show: None, next: None, last: None, only: None, own: None, failed: 0, unseen: 0.0, window: None, view: None, dice: Dice(online::seed() | 1) }
    }

    /// Time goes on. `maps`: what can be shown, once it is known (`done`). `own`: only this game, and
    /// nobody of another one in it.
    pub fn go_on(&mut self, dt: f32, maps: &[MapEntry], done: bool, view: View, own: Option<GameId>) {
        (self.unseen, self.view) = (0.0, Some(view));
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
                    // (its picture stays until there is another one)
                    *last() = None;
                    self.failed += 1;
                }
            }
        }
        if let Some(s) = &mut self.show {
            options::as_it_comes(s.own, || match &mut s.stage {
                Stage::Four(scene) => scene.go_on_alone(dt * 1000.0),
                Stage::Other(other) => other.go_on(dt),
            });
            s.seconds += f64::from(dt);
            s.here += f64::from(dt);
            s.look();
            if s.seconds > s.lasts() {
                (s.seconds, s.looked, s.held) = (0.0, 0.0, None);
                s.places.pop();
            }
            if s.places.is_empty() {
                self.show = None;
            }
        }
        if self.show.is_none() {
            let own = self.own.is_some();
            self.show = self.next.take().map(|r| Show::of(r, own));
        }
        if self.is_seen() {
            // (it is there again, and what comes after it is another one)
            *last() = None;
        } else if self.show.is_none() && self.next.is_none() && self.coming.is_none() && !view.framed && self.only.is_none() && self.go_back(view) {
            return;
        }
        // (two at once need twice the memory: not for a quarter of an hour)
        let ends = self.show.as_ref().is_none_or(|s| s.places.len() <= AHEAD && s.lasts() - s.seconds < SOON);
        if ends && self.next.is_none() && self.coming.is_none() && done && self.failed < TRIES {
            self.prepare(maps, view);
        }
    }

    /// The pages show something else. `now`: a match of the player's begins, and all memory is needed.
    pub fn rest(&mut self, dt: f32, now: bool) {
        self.unseen += dt;
        let some = self.show.is_some() || self.next.is_some() || self.coming.is_some();
        if some && (now || self.unseen > REST) {
            self.remember();
            self.empty();
        }
    }

    /// Whoever comes back finds it as it is now.
    fn remember(&mut self) {
        let Some(view) = self.view.filter(|v| !v.framed && self.only.is_none()) else { return };
        let mut picture = Upscale::new(&self.gpu, self.format);
        let target = picture.target(&self.gpu, (view.size.0.max(1), view.size.1.max(1)));
        // (what has not come yet leaves what was there before)
        if !self.render(&target, view) {
            return;
        }
        let Some(s) = &self.show else { return };
        let bytes = Arc::new(OnceLock::new());
        let (game, written) = (s.stage.now(), bytes.clone());
        let write = move || _ = written.set(pack(&game).inspect_err(|e| log::info!("the match behind: {e}")).ok());
        if std::thread::Builder::new().name("match behind".into()).spawn(write).is_err() {
            return;
        }
        let window = s.held.and_then(|h| h.0);
        *last() = Some(Last { own: self.own, game: s.stage.shown(), picture: Arc::new(picture), bytes, ground: s.ground, places: s.places.clone(), seconds: s.seconds, window });
    }

    /// The match that was there before the player's own comes again, in the background. False: there
    /// was none.
    fn go_back(&mut self, view: View) -> bool {
        let kept = last();
        let Some(l) = kept.as_ref().filter(|l| suits(l.own, self.own)) else { return false };
        let bytes = match l.bytes.get() {
            // (it is still being written)
            None => return true,
            Some(None) => return false,
            Some(Some(bytes)) => bytes.clone(),
        };
        let (ground, places, seconds, window, game) = (l.ground, l.places.clone(), l.seconds, l.window, l.game);
        drop(kept);
        self.last = Some(game);
        self.work(view, window, move |on, _, _| {
            let game = read(&bytes).context("the match cannot be read any more")?;
            load(on, game, ground, Choice::Same(places, seconds))
        })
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
        let Some((game, paths)) = pick(maps, self.only.or(self.own), self.last, &mut self.dice) else {
            self.failed = TRIES;
            return;
        };
        self.last = Some(game);
        let window = view.window(self.window);
        self.work(view, window, move |on, dice, begun| {
            let mut ready = Err(anyhow::anyhow!("no map"));
            let mut bare = 0;
            for path in &paths {
                ready = match begin(path, dice, on.stop) {
                    Ok(None) => continue,
                    Ok(Some((game, ground))) => {
                        log::info!("behind the pages: {} after {:.1} s", path.display(), begun.elapsed().as_secs_f32());
                        load(on, game, ground, Choice::Best(&mut *dice))
                    }
                    Err(e) => Err(e),
                }
                .with_context(|| path.display().to_string());
                if bare == BARE || !ready.as_ref().is_ok_and(|r: &Ready| r.green < GREEN) {
                    break;
                }
                // (it goes before the next one comes, for its memory; the last map is better than none)
                bare += 1;
                if path != &paths[paths.len() - 1] {
                    ready = Err(anyhow::anyhow!("no green map"));
                }
            }
            ready
        });
    }

    /// A match comes, from a thread. False: there is none.
    fn work(&mut self, view: View, window: Option<(f32, f32)>, make: impl FnOnce(&On, &mut Dice, Instant) -> Result<Ready> + Send + 'static) -> bool {
        let (send, coming) = channel();
        let (stop, gpu, format, own) = (self.stop.clone(), self.gpu.clone(), self.format, self.own.is_some());
        let work = move || {
            let begun = Instant::now();
            let on = On { gpu: &gpu, format, view, window, stop: &stop };
            let ready = options::as_it_comes(own, || make(&on, &mut Dice(online::seed() | 1), begun));
            log::info!("ready after {:.1} s", begun.elapsed().as_secs_f32());
            _ = send.send(ready);
        };
        match std::thread::Builder::new().name("match behind".into()).spawn(work) {
            Ok(_) => self.coming = Some(coming),
            Err(_) => self.failed = TRIES,
        }
        self.coming.is_some()
    }

    /// How large the picture has to be that [`Self::render`] draws on. `None`: there is no match yet.
    pub fn size(&self, view: View) -> Option<(u32, u32)> {
        Some(view.drawn(self.show.as_ref()?.stage.shown()).0)
    }

    /// Draw it. False: there is nothing yet.
    pub fn render(&mut self, target: &TextureView, view: View) -> bool {
        let Some(s) = &mut self.show else { return false };
        let (size, zoom) = view.drawn(s.stage.shown());
        let window = s.hold(view.window(self.window), view.size);
        let Some(center) = s.places.last().map(|p| p.seen(s.way(), window, size, zoom)) else { return false };
        options::as_it_comes(s.own, || match &mut s.stage {
            Stage::Four(scene) => {
                let land = scene.session.running().s4().map(|g| (g.world.w, g.world.h));
                (scene.camera.center, scene.camera.zoom) = (land.map_or(center, |l| inside(center, size, zoom, l)), zoom);
                scene.render(&self.gpu, target, size.0, size.1);
            }
            Stage::Other(other) => other.render(&self.gpu, target, view, center),
        });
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
        let since = s.here.min(s.seconds).min(s.lasts() - s.seconds);
        (since / if glides() { FADE } else { SOFT }).clamp(0.0, 1.0) as f32
    }
}

impl Show {
    fn of(r: Ready, own: bool) -> Self {
        let stage = match r.what {
            Made::Four(made) => {
                let (game, parts) = *made;
                let mut scene = Scene::of_parts(parts, Session::local(game, PLAYER), None, 1.0);
                scene.watch_only();
                Stage::Four(Box::new(scene))
            }
            Made::Other(other) => Stage::Other(other),
        };
        Self { stage, ground: r.ground, own, here: 0.0, places: r.places, seconds: r.seconds, looked: r.seconds, held: None }
    }

    /// Seconds at one place.
    fn lasts(&self) -> f64 {
        if glides() { PLACE } else { STAY }
    }

    /// How far the view has come on its way: where it stands still, it is halfway.
    fn way(&self) -> f64 {
        if glides() { self.seconds } else { PLACE / 2.0 }
    }

    /// Now and then: where nothing is left to be seen it is time for the next place.
    fn look(&mut self) {
        let end = self.lasts() - SOFT;
        if glides() || self.seconds < self.looked + LOOK || self.seconds > end {
            return;
        }
        self.looked = self.seconds;
        let near = |p: &Place| {
            let at = p.after(PLACE / 2.0);
            self.stage.sights().iter().any(|h| (h[0] - at[0]).abs() < 4.0 * ABOVE && (h[1] - at[1]).abs() < 4.0 * ABOVE)
        };
        if !self.places.last().is_some_and(near) {
            self.seconds = end;
        }
    }

    /// Where the building is seen from now on: nothing that happens on the pages moves the land, only
    /// another size of the window or another look does.
    fn hold(&mut self, window: Option<(f32, f32)>, size: (u32, u32)) -> Option<(f32, f32)> {
        let far = |a: Option<(f32, f32)>, b: Option<(f32, f32)>| match (a, b) {
            (Some(a), Some(b)) => (a.0 - b.0).abs().max((a.1 - b.1).abs()) > 0.2,
            _ => a.is_some() != b.is_some(),
        };
        match self.held {
            // (a page needs a moment for its new size)
            Some((held, of, since)) if of == size && self.seconds - since > 1.0 && !far(held, window) => held,
            Some((_, of, since)) if of == size && self.seconds - since <= 1.0 => {
                self.held = Some((window, size, since));
                window
            }
            _ => {
                self.held = Some((window, size, self.seconds));
                window
            }
        }
    }
}

/// The buildings with the most others around them, no two in one neighbourhood; `reach`: how large that is,
/// in points of the land.
fn busiest(homes: &[[f32; 2]], reach: (f32, f32), dice: &mut Dice) -> Vec<[f32; 2]> {
    let near = |a: &[f32; 2], b: &[f32; 2], part: f32| (a[0] - b[0]).abs() < reach.0 * part && (a[1] - b[1]).abs() < reach.1 * part;
    // (more than some of them are no better, then chance decides)
    let count = |a: &[f32; 2]| homes.iter().filter(|b| near(a, b, 1.0)).count().min(8);
    let mut all: Vec<(usize, usize, [f32; 2])> = homes.iter().map(|a| (count(a), dice.roll(1 << 16), *a)).collect();
    all.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
    let mut out: Vec<[f32; 2]> = Vec::new();
    for (_, _, a) in all {
        if out.len() < TRIED && !out.iter().any(|b| near(&a, b, 0.8)) {
            out.push(a);
        }
    }
    out
}

fn is_green([red, green, blue]: [i32; 3]) -> bool {
    green > red + 10 && green > blue + 10
}

/// The part of a picture that is green.
fn greenness(picture: &[u8]) -> f32 {
    let points = picture.chunks_exact(4).step_by(23);
    let all = points.len().max(1) as f32;
    points.filter(|p| is_green([p[0], p[1], p[2]].map(i32::from))).count() as f32 / all
}

/// How good a place looks, from two pictures of it with some seconds between them: a river or a shore on
/// one side is good, only water is not, nor what is black; green is better than bare ground, and somebody has
/// to be at work there.
fn beauty(a: &[u8], b: &[u8], width: u32) -> f32 {
    let (mut all, mut black, mut water, mut moved) = (0, 0, 0, 0);
    // (one point of so many is enough)
    let line = width.max(1) as usize * 4;
    for (a, b) in a.chunks_exact(line).zip(b.chunks_exact(line)).step_by(5) {
        for (a, b) in a.chunks_exact(4).zip(b.chunks_exact(4)).step_by(5) {
            let [red, green, blue] = [a[0], a[1], a[2]].map(i32::from);
            let is_water = blue > red + 24 && blue + 24 > green;
            all += 1;
            black += u32::from(red + green + blue < 20);
            water += u32::from(is_water);
            moved += u32::from(!is_water && (0..3).any(|n| a[n].abs_diff(b[n]) > 40));
        }
    }
    let part = |n: u32| n as f32 / all.max(1) as f32;
    let shore = match part(water) {
        w if w < 0.02 => 0.0,
        w if w < 0.35 => 2.0,
        w => 2.0 - (w - 0.35) * 12.0,
    };
    shore + (part(moved) * 100.0).min(2.0) + (greenness(a) * 4.0).min(1.5) - part(black) * 20.0
}

impl Place {
    /// Over this building.
    fn of(at: [f32; 2], glide: f32, dice: &mut Dice) -> Self {
        let turn = dice.roll(6) as f32 * std::f32::consts::TAU / 6.0 + 0.4;
        let way = [turn.cos() * glide, turn.sin() * glide * 0.6];
        // the building is in the middle halfway
        let half = PLACE as f32 / 2.0;
        Self { at: [at[0] - way[0] * half, at[1] - way[1] * half], way }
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

/// The buildings of a match of Settlers IV that are finished, in pixels of the land.
fn homes(game: &Game) -> Vec<[f32; 2]> {
    let all = game.entities.iter().filter(|e| e.alive && e.owner > 0 && matches!(&e.kind, Kind::Building(b) if b.site.is_none()));
    all.map(|e| landscape::point_pos(e.pos.x as u32, e.pos.y as u32, game.world.height[game.world.idx(e.pos)])).collect()
}

/// The middle of the picture, moved as far as needed for nothing to be seen but land: a map of Settlers IV (so many points wide and
/// high) ends at its edge, and black is behind it. Every line of it begins half a point further left than the one above.
fn inside(center: [f32; 2], size: (u32, u32), zoom: f32, (w, h): (i32, i32)) -> [f32; 2] {
    // (the edge itself is not even)
    const EDGE: f32 = 3.0 * landscape::TILE_W;
    let (half_w, half_h) = (size.0 as f32 / zoom / 2.0, size.1 as f32 / zoom / 2.0);
    // (a map that is too small is seen from its middle)
    let between = |v: f32, least: f32, most: f32| if least > most { (least + most) / 2.0 } else { v.clamp(least, most) };
    let begins = |y: f32| -y / landscape::TILE_H * 0.5 * landscape::TILE_W;
    let (wide, high) = ((w - 1) as f32 * landscape::TILE_W, (h - 1) as f32 * landscape::TILE_H);
    let y = between(center[1], half_h + EDGE, high - half_h - EDGE);
    [between(center[0], begins(y - half_h) + half_w + EDGE, begins(y + half_h) + wide - half_w - EDGE), y]
}

/// Where a match will be seen, for the thread that makes it.
struct On<'a> {
    gpu: &'a Gpu,
    format: TextureFormat,
    view: View,
    window: Option<(f32, f32)>,
    stop: &'a AtomicBool,
}

/// Which places of a match are shown.
enum Choice<'a> {
    Best(&'a mut Dice),
    /// Those from before, the first one for so many seconds already.
    Same(Vec<Place>, f64),
}

/// Everything that takes time: the ground, the interface, and the pictures of
/// all that is to be seen at the places the view will go to.
fn load(&On { gpu, format, view: on, window, stop }: &On, game: Match, ground: u32, choice: Choice) -> Result<Ready> {
    anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
    let (size, zoom) = on.drawn(game.games().first().copied().unwrap_or_default());
    let size = (size.0.max(1), size.1.max(1));
    let sheet = Sheet::new(gpu, format, size);
    let target = sheet.view();
    let glide = if on.framed { GLIDE_FRAMED } else { GLIDE };
    let reach = (NEAR.0 * size.0 as f32 / zoom, NEAR.1 * size.1 as f32 / zoom);
    let seconds = if let Choice::Same(_, seconds) = choice { seconds } else { 0.0 };
    // `draw`: with this in the middle, then some time (seconds) passes
    let choose = |homes: Vec<[f32; 2]>, draw: &mut dyn FnMut([f32; 2], f32)| -> Result<(Vec<Place>, f32)> {
        let dice = match choice {
            Choice::Best(dice) => dice,
            Choice::Same(places, seconds) => {
                // (it goes on where it was: only what is read for its picture is needed)
                let way = if glides() { seconds } else { PLACE / 2.0 };
                for _ in 0..2 {
                    places.last().into_iter().for_each(|p| draw(p.seen(way, window, size, zoom), 0.0));
                    sheet.read(gpu)?;
                }
                return Ok((places, 1.0));
            }
        };
        let mut all: Vec<(f32, Place, f32)> = Vec::new();
        for at in busiest(&homes, reach, dice) {
            let near = homes.iter().filter(|h| (h[0] - at[0]).abs() < reach.0 && (h[1] - at[1]).abs() < reach.1).count();
            let place = Place::of(at, glide, dice);
            let mut look = |part: f64| {
                draw(place.seen(PLACE * part, window, size, zoom), 0.4);
                sheet.read(gpu)
            };
            // (the first picture may still wait for what is read)
            look(0.5)?;
            let (a, b) = (look(0.5)?, look(0.5)?);
            anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
            all.push((beauty(&a, &b, size.0) + near.min(8) as f32 * 0.5, place, greenness(&a)));
        }
        // the best one is the last: it is shown first
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let green = all.last().map_or(0.0, |p| p.2);
        let many = if glides() { PLACES } else { STAYS };
        let places: Vec<Place> = all.split_off(all.len().saturating_sub(many)).into_iter().map(|p| p.1).collect();
        anyhow::ensure!(!places.is_empty(), "nothing to be seen");
        if glides() {
            for p in &places {
                for part in [0.0, 1.0] {
                    draw(p.seen(PLACE * part, window, size, zoom), 0.4);
                }
            }
        }
        Ok((places, green))
    };
    let Some(s4) = game.s4() else {
        let land = open_land(gpu, format, &game, 1)?;
        let homes = land.sights(&game);
        let mut other = Other { game: game.into(), land, acc: 0.0, dt: 0.0 };
        let (places, green) = choose(homes, &mut |center, seconds| {
            other.go_on(seconds);
            other.render(gpu, &target, on, center);
        })?;
        return Ok(Ready { what: Made::Other(Box::new(other)), places, ground, seconds, green });
    };
    let (homes, land) = (homes(s4), (s4.world.w, s4.world.h));
    let mut parts = Parts::of_match(gpu, format, &game, PLAYER, ground, None, None)?;
    parts.seen_at(zoom);
    let mut scene = Scene::of_parts(parts, Session::local(game, PLAYER), None, zoom);
    scene.watch_only();
    let (places, green) = choose(homes, &mut |center, seconds| {
        scene.camera.center = inside(center, size, zoom, land);
        scene.go_on_alone(seconds * 1000.0);
        scene.render(gpu, &target, size.0, size.1);
    })?;
    let (session, parts) = scene.into_parts()?;
    let Session::Local { game, .. } = session else { anyhow::bail!("not a local match") };
    Ok(Ready { what: Made::Four(Box::new((game.into_match(), parts))), places, ground, seconds, green })
}

/// Maps to show next: of `only`, else of every game in turn, as far as there is somebody who can
/// play it. `last`: the game before.
fn pick(maps: &[MapEntry], only: Option<GameId>, last: Option<GameId>, dice: &mut Dice) -> Option<(GameId, Vec<PathBuf>)> {
    let played: Vec<GameId> = ai::all().iter().flat_map(|a| a.about().tribes.iter().map(|t| t.game).collect::<Vec<_>>()).collect();
    let good = |m: &&MapEntry| {
        let one = (2..=8).contains(&m.players) && !m.single_player && !m.coop && !m.own && m.width <= 640;
        one && played.contains(&m.game) && path(m).is_some() && only.is_none_or(|g| g == m.game)
    };
    let good: Vec<&MapEntry> = maps.iter().filter(good).collect();
    let mut games: Vec<GameId> = good.iter().map(|m| m.game).collect();
    games.sort();
    games.dedup();
    if games.len() > 1 {
        games.retain(|&g| Some(g) != last);
    }
    if games.is_empty() {
        return None;
    }
    let game = games[dice.roll(games.len())];
    let mut all: Vec<&MapEntry> = good.into_iter().filter(|m| m.game == game).collect();
    all.sort_by_key(|m| (m.width * m.height, m.players));
    all.truncate((all.len() / SMALLEST).max(AT_LEAST));
    let all: Vec<&Path> = all.into_iter().filter_map(path).collect();
    let mut all: Vec<PathBuf> = all.into_iter().map(Path::to_path_buf).collect();
    Some((game, (0..MAPS.min(all.len())).map(|_| all.swap_remove(dice.roll(all.len()))).collect()))
}

fn path(m: &MapEntry) -> Option<&Path> {
    match &m.what {
        What::File(p) => Some(p),
        _ => None,
    }
}

/// The Dark Tribe of Settlers IV is in it, or its ground.
fn is_dark(m: &Match) -> bool {
    let ground = |g: &Game| g.world.flags.iter().any(|f| f & flag::DARK != 0);
    (1..=m.players()).any(|p| m.tribe(p) == DARK_TRIBE) || m.s4().is_some_and(ground)
}

/// Only this game's own peoples are in it, by its own rules.
fn is_own(m: &Match, game: GameId) -> bool {
    let own = |p: u8| m.tribe(p).game == game && !m.tribe(p).is_adopted() && m.guise(p).is_none_or(|t| t.game == game);
    m.games() == [game] && (1..=m.players()).filter(|p| m.plays(*p)).all(own)
}

/// The match of a map, some minutes old, and the map's ground. Only the game's own peoples live there,
/// and not the Dark Tribe. `None`: that map does not suit.
fn begin(path: &Path, dice: &mut Dice, stop: &AtomicBool) -> Result<Option<(Match, u32)>> {
    let map = HostMap::open(path)?;
    let texture_set = map.texture_set().into();
    let kept = kept_file(path, map.game());
    if let Some(game) = std::fs::read(&kept).ok().and_then(|b| read(&b)).filter(|m| is_own(m, map.game())) {
        return Ok(Some((game, texture_set)));
    }
    let Some(mut game) = arrange(&map, map.setup("")?, dice)? else { return Ok(None) };
    let mut crew = Crew::default();
    for _ in 0..game.beat().minutes(before(map.game())) {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "the pages are gone");
        let orders = crew.think(&game);
        game.step(&orders);
    }
    keep(&kept, &game);
    Ok(Some((game, texture_set)))
}

/// The same at its beginning.
fn arrange(map: &HostMap, mut setup: Setup, dice: &mut Dice) -> Result<Option<Match>> {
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
        let mut tribes = setup.all_tribes(p);
        // (also when others may be chosen)
        tribes.retain(|t| t.game == map.game() && !t.is_adopted() && *t != DARK_TRIBE);
        if !tribes.is_empty() {
            setup.give_tribe(p, Some(tribes.swap_remove(dice.roll(tribes.len()))));
        }
    }
    Ok(Some(map.begin(&setup)?).filter(|m| !is_dark(m) && is_own(m, map.game())))
}

fn folder() -> PathBuf {
    wusel_formats::home::cache().join("behind")
}

/// Where the match of this map is kept: of this version, with these rules.
fn kept_file(path: &Path, game: GameId) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    path.hash(&mut h);
    std::fs::metadata(path).map(|m| m.len()).unwrap_or_default().hash(&mut h);
    options::rules(&[game]).hash(&mut h);
    // (those before had other peoples in them)
    "own peoples".hash(&mut h);
    online::VERSION.hash(&mut h);
    folder().join(format!("{:016x}.match", h.finish()))
}

fn read(bytes: &[u8]) -> Option<Match> {
    let mut all = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(bytes), &mut all).ok()?;
    Match::from_bytes(&all, &online::rulebook(true).ok()?).ok()
}

/// What [`read`] reads.
fn pack(m: &Match) -> std::io::Result<Vec<u8>> {
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut z, &m.to_bytes())?;
    z.finish()
}

fn keep(file: &Path, m: &Match) {
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder())?;
        wusel_files::replace(file, &pack(m)?)?;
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

    /// Maps of every game that fit, and some that do not.
    fn made_up_maps() -> Vec<MapEntry> {
        let one = |game: GameId, i: u32| MapEntry {
            what: What::File(PathBuf::from(format!("{game:?}-{i}"))),
            name: wusel_catalog::Text::Game(format!("{game:?} {i}")),
            titles: Vec::new(),
            width: 128 + 16 * i,
            height: 128,
            players: if i == 0 { 1 } else { 4 },
            own: i == 1,
            ..wusel_catalog::random_maps(game)
        };
        GameId::ALL.into_iter().flat_map(|g| (0..30).map(move |i| one(g, i))).collect()
    }

    /// The computer players of all games, as they are there when the program has started.
    fn know_the_computer_players() {
        wusel_mind::play::install();
        wusel_ai_s3::register();
        wusel_ai_wl::register();
    }

    #[test]
    fn the_menu_of_one_game_takes_only_maps_of_that_game() {
        use wusel_menu::world::{Opt, OptKind, World};
        know_the_computer_players();
        let maps = made_up_maps();
        let mut dice = Dice(7);
        let guests = Opt {
            key: "guests".into(),
            category: String::new(),
            games: Vec::new(),
            kind: OptKind::Switch,
            presets: None,
            value: 1,
            rule: false,
            lobby: false,
            restart: false,
            off: None,
            lacks: None,
            peoples: Vec::new(),
            row: Vec::new(),
        };
        let mut world = World { options: vec![guests], ..World::default() };
        let mut shown = 0;
        for game in GameId::ALL {
            world.only = Some(game);
            assert!(world.has_guests() && world.alone().is_none(), "that is what the lists of maps ask");
            let mut last = None;
            for _ in 0..500 {
                let Some((of, paths)) = pick(&maps, world.only, last, &mut dice) else { break };
                assert_eq!(of, game);
                assert!(!paths.is_empty() && paths.iter().all(|p| p.to_string_lossy().starts_with(&format!("{game:?}-"))), "{paths:?}");
                assert!(!paths.contains(&PathBuf::from(format!("{game:?}-0"))) && !paths.contains(&PathBuf::from(format!("{game:?}-1"))), "too small, or the player's own");
                (last, shown) = (Some(of), shown + 1);
            }
        }
        assert!(shown >= 4 * 500, "computer players play most games");
        // the menu of all games shows them in turn, never one twice
        let mut last = None;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..500 {
            let (of, _) = pick(&maps, None, last, &mut dice).unwrap();
            assert_ne!(Some(of), last);
            seen.insert(of);
            last = Some(of);
        }
        assert_eq!(seen.len() * 500, shown);
        assert!(pick(&[], Some(GameId::S4), None, &mut dice).is_none());
    }

    #[test]
    fn a_picture_from_before_belongs_to_the_same_menu() {
        for was in GameId::ALL.map(Some).into_iter().chain([None]) {
            for now in GameId::ALL.map(Some).into_iter().chain([None]) {
                assert_eq!(suits(was, now), was == now);
            }
        }
    }

    /// With the games that are here: everything is switched on that mixes them, and matches are
    /// arranged on maps the menu would take.
    #[test]
    fn whoever_plays_behind_a_menu_of_one_game_is_of_that_game() {
        know_the_computer_players();
        options::EVERY.set(Some(1));
        let mut dice = Dice(11);
        for game in GameId::ALL {
            let Some(folder) = wusel_match::files::folder(game) else { continue };
            let request = wusel_catalog::Request::new(wusel_catalog::Language::English);
            let mut list = wusel_catalog::MapList::start(wusel_catalog::Request { games: Some(vec![(game, folder)]), ..request });
            list.wait();
            let (mut picked, mut arranged, mut mixed) = (0, 0, 0);
            for _ in 0..4 {
                let Some((_, paths)) = pick(&list.maps, Some(game), None, &mut dice) else { break };
                picked += 1;
                for path in paths.iter().take(2) {
                    let map = HostMap::open(path).unwrap();
                    let mut setup = map.setup("").unwrap();
                    let mut rules = setup.options.clone();
                    rules.iter_mut().filter(|r| ["more_tribes", "same_tribes"].contains(&r.0.as_str())).for_each(|r| r.1 = 1);
                    rules.iter_mut().filter(|r| r.0 == wusel_options::tribes::KEY).for_each(|r| r.1 = wusel_options::tribes::ALL);
                    setup.set_options(rules);
                    mixed += usize::from(setup.offered().iter().any(|t| t.game != game || t.is_adopted()));
                    let Some(m) = options::as_it_comes(true, || arrange(&map, setup, &mut dice)).unwrap() else { continue };
                    arranged += 1;
                    assert_eq!(m.games(), [game], "{}", path.display());
                    for p in (1..=m.players()).filter(|p| m.plays(*p)) {
                        assert_eq!((m.tribe(p).game, m.looks_like(p).game), (game, game), "{} player {p}", path.display());
                        assert!(!m.tribe(p).is_adopted() && m.tribe(p) != DARK_TRIBE, "{} player {p}", path.display());
                    }
                    // whoever comes back finds the same one
                    let again = read(&pack(&m).unwrap()).unwrap();
                    assert_eq!(again.state_hash(), m.state_hash(), "{}", path.display());
                }
            }
            println!("{game:?}: {arranged} matches, on {mixed} maps others could have been chosen");
            // (the maps of the first game are not files of their own: there is some land behind its menu)
            assert!(picked > 0 || game == GameId::S1, "{game:?}: no maps");
            assert!(arranged > 0 || picked == 0, "{game:?}: no map suits");
            assert!(mixed > 0 || picked == 0 || game.guests().len() == 1, "{game:?}: nobody else to choose from");
        }
        options::EVERY.set(None);
    }

    #[test]
    fn where_a_page_leaves_room() {
        // buttons on the left, one in the right upper corner
        let buttons = [Rect::new(30.0, 200.0, 400.0, 360.0), Rect::new(960.0, 18.0, 290.0, 36.0)];
        let (x, y) = roomiest(buttons.into_iter(), (1280.0, 720.0)).unwrap();
        assert!((0.6..0.75).contains(&x) && (0.4..0.65).contains(&y), "{x} {y}");
        // a wide one: in the middle of what is free, not at its end
        let (x, y) = roomiest([Rect::new(30.0, 130.0, 270.0, 290.0)].into_iter(), (1100.0, 508.0)).unwrap();
        assert!((0.58..0.7).contains(&x) && (0.45..0.55).contains(&y), "{x} {y}");
        // a small screen that is nearly full
        let full = [(30.0, 145.0), (440.0, 145.0), (30.0, 340.0), (440.0, 340.0)].map(|(x, y)| Rect::new(x, y, 410.0, 195.0));
        let (x, _) = roomiest(full.into_iter(), (1100.0, 540.0)).unwrap();
        assert!((0.8..0.95).contains(&x), "{x}");
        // nothing on it, or only what fills it
        assert_eq!(roomiest([].into_iter(), (100.0, 100.0)), None);
        assert_eq!(roomiest([Rect::new(0.0, 0.0, 100.0, 100.0)].into_iter(), (100.0, 100.0)), None);
    }

    /// Nobody sees beyond the edge of the land, wherever a town lies; elsewhere the view stays where it is.
    #[test]
    fn the_view_stays_on_the_land() {
        let (size, zoom, land) = ((1920, 1080), 1.2, (256, 256));
        let (half_w, half_h) = (800.0, 450.0);
        let of = |x: i32, y: i32| landscape::point_pos(x as u32, y as u32, 0);
        assert_eq!(inside(of(128, 128), size, zoom, land), of(128, 128));
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255), (2, 128), (253, 128), (128, 1), (128, 254)] {
            let c = inside(of(x, y), size, zoom, land);
            for (dx, dy) in [(-half_w, -half_h), (half_w, -half_h), (-half_w, half_h), (half_w, half_h)] {
                // which point of the map is in this corner
                let line = (c[1] + dy) / landscape::TILE_H;
                let point = (c[0] + dx) / landscape::TILE_W + line * 0.5;
                assert!((1.0..254.0).contains(&line) && (1.0..254.0).contains(&point), "{x}, {y}: {point}, {line}");
            }
        }
        let small = inside(of(5, 5), size, zoom, (32, 32));
        assert!(small.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_busiest_places_and_no_two_of_one_town() {
        let town = |x: f32, n: usize| (0..n).map(move |i| [x + 20.0 * i as f32, 0.0]);
        let homes: Vec<[f32; 2]> = town(0.0, 5).chain(town(1000.0, 2)).chain(town(2000.0, 1)).collect();
        let all = busiest(&homes, (200.0, 200.0), &mut Dice(7));
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[0][0] < 100.0 && all[2][0] == 2000.0, "{all:?}");
    }

    #[test]
    fn a_shore_where_somebody_works_is_better_than_the_sea_or_nothing() {
        let (w, h) = (100, 100);
        let picture = |of: &dyn Fn(usize) -> [u8; 3]| (0..w * h).flat_map(|i| { let [r, g, b] = of(i % w); [r, g, b, 255] }).collect::<Vec<u8>>();
        let (grass, sea, black) = ([90, 140, 40], [40, 90, 150], [0, 0, 0]);
        let shore = picture(&|x| if x < 20 { sea } else { grass });
        let busy = picture(&|x| if x < 20 { sea } else if x < 25 { [200, 60, 60] } else { grass });
        let good = |a: &[u8], b: &[u8]| beauty(a, b, w as u32);
        let (land, water, dark) = (picture(&|_| grass), picture(&|_| sea), picture(&|_| black));
        assert!(good(&shore, &busy) > good(&shore, &shore) && good(&shore, &shore) > good(&land, &land));
        let lava = picture(&|_| [220, 120, 20]);
        assert!(good(&land, &land) > good(&lava, &lava) && greenness(&land) == 1.0 && greenness(&lava) == 0.0);
        assert!(good(&land, &land) > good(&water, &water) && good(&land, &land) > good(&dark, &dark));
    }
}
