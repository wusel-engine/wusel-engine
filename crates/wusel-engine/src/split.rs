//! Local split screen (couch mode): 2–4 players on one machine, each with
//! their own view, cursor and selection, either on their own tribes or on
//! one tribe together (archon). The first view is the window's scene
//! (`Running::scene`, which owns the session); the others are scenes of
//! their own that borrow the session while they are drawn or handle input
//! (`with_session`). Controllers go to the views in the order they are
//! first used; keyboard and mouse drive the view under the mouse.
//!
//! In a match of Settlers IV with another game, people at the same machine may
//! play that one: they have its table in a part of the window ([`Beside`]).
//! The scene runs the match, and the table borrows it like the views do.

use crate::home::playback::Playback;
use crate::savegame::Desk;
use crate::scene::Scene;
use crate::session::Session;
use crate::table::{Lead, Out, Play, Seat};
use anyhow::{Context, Result};
use wusel_match::GameId;
use winit::event::{ElementState, WindowEvent};

/// Pointer state of a view (main.rs keeps the active view's in `Running`).
#[derive(Default)]
pub struct Input {
    pub drag: Option<(f64, f64)>,
    pub cursor: (f64, f64),
    pub press: Option<(f64, f64)>,
    pub right: Option<(f64, f64)>,
    pub building: Option<usize>,
    pub(crate) begun: Vec<crate::hands::Begun>,
}

/// A further player's view.
pub struct View {
    pub scene: Scene,
    pub input: Input,
    /// The scene of the game this view belongs to (`Scene::uid`).
    pub primary: u64,
}

/// The views' rectangles (x, y, w, h) in a `w`×`h` window: two side by
/// side, three or four in a 2×2 grid.
pub fn rects(n: usize, w: u32, h: u32) -> Vec<[u32; 4]> {
    let (hw, hh) = (w / 2, h / 2);
    match n {
        0 | 1 => vec![[0, 0, w, h]],
        2 => vec![[0, 0, hw, h], [hw, 0, w - hw, h]],
        _ => [[0, 0, hw, hh], [hw, 0, w - hw, hh], [0, hh, hw, h - hh], [hw, hh, w - hw, h - hh]]
            .into_iter()
            .take(n.min(4))
            .collect(),
    }
}

fn contains(r: &[u32; 4], x: f64, y: f64) -> bool {
    x >= r[0] as f64 && y >= r[1] as f64 && x < (r[0] + r[2]) as f64 && y < (r[1] + r[3]) as f64
}

/// The view under a window point.
pub fn view_at(rects: &[[u32; 4]], x: f64, y: f64) -> usize {
    rects.iter().position(|r| contains(r, x, y)).unwrap_or(0)
}

/// How a window is shared: the views of Settlers IV, and the part of the table
/// beside them.
pub struct Layout {
    pub views: Vec<[u32; 4]>,
    pub table: Option<[u32; 4]>,
}

/// `n` views of Settlers IV and what is beside them in a `w`×`h` window.
pub fn layout(n: usize, beside: Option<&Beside>, w: u32, h: u32) -> Layout {
    let Some(b) = beside else { return Layout { views: rects(n, w, h), table: None } };
    let (mine, table) = share(n, b.play.seats.len(), b.first, w, h);
    let views = rects(n, mine[2], mine[3]).into_iter().map(|[x, y, w, h]| [x + mine[0], y + mine[1], w, h]).collect();
    Layout { views, table: Some(table) }
}

/// Between the two games, in pixels.
const GAP: u32 = 2;

/// The window's parts for `n` people of Settlers IV and `others` of another
/// game (who are `first`: left or above), side by side in a wide window.
fn share(n: usize, others: usize, first: bool, w: u32, h: u32) -> ([u32; 4], [u32; 4]) {
    let wide = w >= h;
    let long = if wide { w } else { h };
    // everybody as much as the others, but no interface squeezed
    let part = (others as f32 / (n + others).max(1) as f32).clamp(0.34, 0.66);
    let theirs = (((long - GAP.min(long)) as f32 * part).round() as u32).max(1);
    let mine = long.saturating_sub(theirs + GAP).max(1);
    let strip = |from: u32, size: u32| if wide { [from, 0, size, h] } else { [0, from, w, size] };
    match first {
        true => (strip(theirs + GAP, mine), strip(0, theirs)),
        false => (strip(0, mine), strip(mine + GAP, theirs)),
    }
}

/// A stand-in session for a view that does not hold the game right now.
fn stand_in(game: &wusel_game::game::Game, me: u8) -> Session {
    Session::local(game.clone().into(), me)
}

/// Views for the players `players` (the second view on) of the game in
/// `primary`.
pub fn make_views(
    gpu: &crate::gpu::Gpu,
    format: wgpu::TextureFormat,
    primary: &Scene,
    players: &[u8],
    zoom: f32,
) -> Vec<View> {
    let mut out = Vec::new();
    for &p in players.iter().take(3) {
        let session = stand_in(primary.game(), p);
        match Scene::with_sprites(gpu, format, session, primary.texture_set, None, zoom, Some(primary)) {
            Ok(mut scene) => {
                scene.player = p;
                scene.ui.share_history(&primary.ui);
                scene.known_talk(primary.net.before);
                // one sound for the whole screen: the first view's
                scene.audio.mute(true);
                if let Some(start) = primary.game().players.get(p as usize - 1).map(|pl| pl.start) {
                    scene.center_on(start);
                }
                out.push(View {
                    scene,
                    input: Input::default(),
                    primary: primary.uid,
                });
            }
            Err(e) => log::warn!("split screen view for player {p}: {e:#}"),
        }
    }
    if !out.is_empty() {
        log::info!("split screen: {} views", out.len() + 1);
    }
    out
}

/// Run `f` on view `v` with the game's session lent to it.
pub fn with_session<R>(primary: &mut Scene, v: &mut Scene, f: impl FnOnce(&mut Scene) -> R) -> R {
    std::mem::swap(&mut primary.session, &mut v.session);
    let r = f(v);
    std::mem::swap(&mut primary.session, &mut v.session);
    r
}

/// People who play another game of the match, with their table.
pub struct Beside {
    pub play: Play,
    /// The first person at this screen is one of them: their part comes first,
    /// and the music is theirs.
    pub first: bool,
    /// See [`View::primary`].
    pub primary: u64,
    /// Whose keyboard and mouse it is: theirs, or that of the people of
    /// Settlers IV. `None`: they serve the part that the pointer is in.
    owned: Option<bool>,
    /// The pointer is with the table.
    pub pointed: bool,
    /// Mouse buttons held: the pointer stays where it is.
    held: u32,
}

impl Beside {
    /// The people `seats` beside those of `scene`, who play with `devices`.
    fn of(gpu: &crate::gpu::Gpu, format: wgpu::TextureFormat, scene: &mut Scene, seats: Vec<Seat>, first: bool, owned: Option<bool>) -> Result<Self> {
        let memory = scene.session.take_desk().memory;
        let play = Play::beside(gpu, format, &scene.session, scene.texture_set, &scene.flow.info.title, seats)?;
        let mut beside = Self { play, first, primary: scene.uid, owned, pointed: owned == Some(true), held: 0 };
        beside.with(scene, |play, _| play.recall(&memory));
        Ok(beside)
    }

    /// Sound and controllers.
    pub fn attach(&mut self, scene: &mut Scene) {
        self.play.attach_beside(self.first);
        scene.audio.no_music = self.first;
    }

    /// Run `f` with the match's session lent to the table.
    pub(crate) fn with<R>(&mut self, scene: &mut Scene, f: impl FnOnce(&mut Play, &mut Scene) -> R) -> R {
        std::mem::swap(&mut scene.session, &mut self.play.session);
        let r = f(&mut self.play, scene);
        std::mem::swap(&mut scene.session, &mut self.play.session);
        r
    }

    /// One frame, after the match has moved on. What comes back is for the client.
    pub fn frame(&mut self, scene: &mut Scene, dt: f32, size: (u32, u32), area: [u32; 4]) -> Vec<Out> {
        let lead = Lead { paused: scene.paused(), speed: scene.game_speed(), pace: scene.pace, acc: scene.acc_ms(), area };
        self.with(scene, |play, _| play.frame_beside(dt, size, lead))
    }

    /// An event of the window. True: it was for the table alone.
    pub fn event(&mut self, event: &WindowEvent, area: [u32; 4], mouse: (f64, f64)) -> bool {
        let within = |x: f64, y: f64| {
            let edge = |at: f64, from: u32, size: u32| at.clamp(from.into(), f64::from(from + size.max(1)) - 1.0);
            winit::dpi::PhysicalPosition::new(edge(x, area[0], area[2]), edge(y, area[1], area[3]))
        };
        match event {
            WindowEvent::CursorMoved { device_id, position } => {
                let was = self.pointed;
                self.pointed = match self.owned {
                    Some(theirs) => theirs,
                    None if self.held > 0 => was,
                    None => contains(&area, position.x, position.y),
                };
                if self.pointed {
                    // (a hand that drags the map may go on and on)
                    let free = self.play.holds_pointer().is_some();
                    let position = if free { *position } else { within(position.x, position.y) };
                    self.play.window_event(&WindowEvent::CursorMoved { device_id: *device_id, position });
                } else if was {
                    self.play.window_event(&WindowEvent::CursorLeft { device_id: *device_id });
                }
                self.pointed
            }
            WindowEvent::MouseInput { state, .. } => {
                self.held = match state {
                    ElementState::Pressed => self.held + 1,
                    ElementState::Released => self.held.saturating_sub(1),
                };
                if self.pointed {
                    self.play.window_event(event);
                }
                self.pointed
            }
            WindowEvent::MouseWheel { .. } | WindowEvent::Ime(_) => {
                if self.pointed {
                    self.play.window_event(event);
                }
                self.pointed
            }
            WindowEvent::KeyboardInput { event: key, .. } => {
                // (what was pressed here ends here)
                if self.pointed || key.state == ElementState::Released {
                    self.play.window_event(event);
                }
                self.pointed
            }
            WindowEvent::Touch(t) => {
                let here = contains(&area, t.location.x, t.location.y);
                if here {
                    self.play.window_event(event);
                }
                here
            }
            WindowEvent::RedrawRequested | WindowEvent::Resized(_) | WindowEvent::CloseRequested => false,
            WindowEvent::Focused(on) => {
                self.held = 0;
                self.play.window_event(event);
                if *on && self.pointed {
                    let at = within(mouse.0, mouse.1);
                    self.play.window_event(&WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position: at });
                }
                false
            }
            _ => {
                self.play.window_event(event);
                false
            }
        }
    }
}

/// A match that somebody at this screen plays with Settlers IV.
pub struct Screen {
    pub scene: Scene,
    pub views: Vec<View>,
    pub beside: Option<Beside>,
    /// Of somebody who watches a replay, or who goes back in the match.
    pub bar: Option<Playback>,
}

impl Screen {
    /// The name of the match where neither a map nor a savegame says it: what guests get, and
    /// maps that are repeated.
    pub fn named(mut self, title: &str) -> Screen {
        for scene in self.views.iter_mut().map(|v| &mut v.scene).chain([&mut self.scene]) {
            if scene.flow.info.title.is_empty() {
                scene.flow.info.title = title.to_owned();
            }
        }
        self
    }

    /// `seats`: the people here; none: as the session says. `alone`: the window
    /// has room for one view only.
    pub fn open(
        gpu: &crate::gpu::Gpu,
        format: wgpu::TextureFormat,
        mut session: Session,
        texture_set: u32,
        map: Option<&std::path::Path>,
        zoom: f32,
        seats: &[Seat],
        alone: bool,
    ) -> Result<Screen> {
        let m = session.running();
        let plays_s4 = |s: &&Seat| s.player.is_none_or(|p| m.game_of(p) == GameId::S4);
        // (who watches does it with the first of Settlers IV)
        let players: Vec<u8> = seats.iter().filter(plays_s4).filter_map(|s| s.player).collect();
        let mut others: Vec<Seat> = seats.iter().filter(|s| !plays_s4(s)).cloned().collect();
        if alone && seats.len() > 1 {
            log::warn!("this screen has room for one player only");
            others.clear();
        }
        let first = players.first().copied().unwrap_or_else(|| session.player_of_s4());
        if let (Session::Local { me, .. }, false) = (&mut session, others.is_empty()) {
            *me = first;
        }
        let network = session.is_multiplayer();
        let mut scene = Scene::of_player(gpu, format, session, first, texture_set, None, zoom, None)?;
        scene.init_flow(map.filter(|_| !network));
        // (those who watch a replay have no player: each begins with the whole map)
        let watchers = if scene.session.is_replay() { vec![first; seats.len().saturating_sub(1)] } else { Vec::new() };
        let more = if alone { &[] } else { players.get(1..).unwrap_or(&watchers) };
        let mut views = make_views(gpu, format, &scene, more, zoom);
        if scene.session.is_replay() {
            views.iter_mut().for_each(|v| v.scene.set_view(0));
        }
        for s in std::iter::once(&mut scene).chain(views.iter_mut().map(|v| &mut v.scene)) {
            s.name = seats.iter().find(|p| p.player == Some(s.player)).map(|p| p.name.clone());
        }
        let beside = match others.is_empty() {
            true => None,
            false => {
                let theirs = |s: &Seat| others.iter().any(|o| o.player == s.player);
                let owned = seats.iter().find(|s| s.device == "keyboard").map(theirs);
                let left = seats.first().is_some_and(theirs);
                Some(Beside::of(gpu, format, &mut scene, others, left, owned).context("the other game's part of the screen")?)
            }
        };
        let company = seats.iter().filter(|s| s.player.is_some_and(|p| p != scene.player)).filter_map(|s| Some((s.player?, s.name.clone())));
        scene.company = if alone { Vec::new() } else { company.collect() };
        let here: Vec<u8> = seats.iter().filter_map(|s| s.player).chain(scene.session.local_players()).collect();
        for s in std::iter::once(&mut scene).chain(views.iter_mut().map(|v| &mut v.scene)) {
            s.ui.at_screen.clone_from(&here);
        }
        scene.session.keep_past();
        let bar = scene.session.timeline(&mut scene.net.local_paused).is_some().then(|| Playback::new(gpu, format));
        if let Session::Replay(v) = &mut scene.session {
            v.sit(seats.iter().take(views.len() + 1).map(|s| s.name.clone()).collect());
        }
        Ok(Screen { scene, views, beside, bar })
    }

    pub fn advance(&mut self, ms: f32) {
        pass(&mut self.scene, &mut self.views, self.beside.as_mut(), ms);
    }

    /// The table's part of a frame, see [`Beside::frame`], and the bar's.
    pub fn frame(&mut self, dt: f32, size: (u32, u32)) -> Vec<Out> {
        let Layout { views, table: area } = layout(self.views.len() + 1, self.beside.as_ref(), size.0, size.1);
        self.scene.session.keep_past();
        let may = self.scene.may_look() && self.views.is_empty();
        self.scene.session.tell_looks(may, self.scene.looks_at());
        let above = self.scene.ui.peace_reaches() * self.scene.enlarged;
        let land = self.scene.ui.beside_map().map(|v| v * self.scene.enlarged);
        let reach = self.bar.as_mut().and_then(|bar| {
            (bar.above, bar.land) = (above, land);
            let mut time = self.scene.session.timeline(&mut self.scene.net.local_paused)?;
            bar.frame(&mut *time, dt, size);
            drop(time);
            self.scene.ui.bar_tells_time = bar.tells_time();
            Some((bar.reach(), bar.lower()))
        });
        if let Some((reach, low)) = reach {
            look_along(&mut self.scene, &mut self.views, &views, reach, low, dt);
        }
        match (&mut self.beside, area) {
            (Some(b), Some(area)) => b.frame(&mut self.scene, dt, size, area),
            _ => Vec::new(),
        }
    }

    /// Write a savegame of a match that is played at this machine alone.
    pub fn save(&mut self, path: &std::path::Path) -> Result<()> {
        let desk = desk(&self.scene, &self.views, self.beside.as_mut());
        let session = &self.scene.session;
        crate::savegame::save_with(path, &session.to_save(), &session.crew_memory(), self.scene.texture_set, &desk)
    }

    pub fn render(&mut self, gpu: &crate::gpu::Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        let rects = layout(self.views.len() + 1, self.beside.as_ref(), w, h).views;
        stretch(std::iter::once(&mut self.scene).chain(self.views.iter_mut().map(|v| &mut v.scene)), &rects);
        render(gpu, target, w, h, &mut self.scene, &mut self.views, self.beside.as_mut());
        if let Some(bar) = &mut self.bar {
            bar.render(gpu, target, (w, h));
        }
    }
}

/// What a savegame remembers of the people at this screen.
pub fn desk(scene: &Scene, views: &[View], beside: Option<&mut Beside>) -> Desk {
    let mut desk = scene.desk();
    desk.people.extend(views.iter().map(|v| (v.scene.player, v.scene.name.clone().unwrap_or_default())));
    if let Some(b) = beside {
        let theirs: Vec<_> = b.play.seats.iter().filter_map(|s| Some((s.player?, s.name.clone()))).collect();
        // (whoever is first stays it)
        let at = if b.first { 0 } else { desk.people.len() };
        desk.people.splice(at..at, theirs);
        desk.memory = b.play.memory();
    }
    desk
}

/// The time of a frame passes, or, where somebody goes ahead (alone) or plays faster than a frame
/// has room for, as much of that as the window can wait for.
pub fn pass(primary: &mut Scene, views: &mut [View], mut beside: Option<&mut Beside>, ms: f32) {
    if primary.ahead.is_none() {
        primary.advance_frame(ms, &mut followers(views, beside.as_deref_mut()));
        primary.own_mil().share_effects(&mut followers(views, beside.as_deref_mut()));
        return follow_jump(primary, views, beside);
    }
    let until = std::time::Instant::now() + crate::ahead::SLICE;
    let mut mils = followers(views, beside.as_deref_mut());
    while primary.step_ahead(&mut mils) && std::time::Instant::now() < until {}
    primary.own_mil().share_effects(&mut mils);
    if primary.ahead.is_none() {
        // (nobody wants to hear a whole minute at once)
        primary.mil.sounds.clear();
        for (_, mil) in mils {
            mil.sounds.clear();
        }
    }
    follow_jump(primary, views, beside);
}

/// Tells the views how large their pixels are in the window; `rects`: where they are there.
pub fn stretch<'a>(scenes: impl Iterator<Item = &'a mut Scene>, rects: &[[u32; 4]]) {
    for (sc, rect) in scenes.zip(rects) {
        let f = crate::upscale::factor(rect[3]);
        sc.enlarge(crate::panel_size::times(crate::upscale::game_size((rect[2], rect[3]), f)));
        sc.stretched = f * sc.enlarged;
    }
}

/// Everybody who shares the window looks at each tick.
fn followers<'a>(views: &'a mut [View], beside: Option<&'a mut Beside>) -> Vec<(u8, &'a mut crate::mil_view::MilView)> {
    let mut mils: Vec<_> = views.iter_mut().map(|v| (v.scene.player, &mut v.scene.mil)).collect();
    if let Some(b) = beside {
        mils.extend(b.play.followers());
    }
    mils
}

/// Advance the game, following it tick by tick in every view.
pub fn advance(primary: &mut Scene, views: &mut [View], mut beside: Option<&mut Beside>, ms: f32) {
    primary.advance_views(ms, &mut followers(views, beside.as_deref_mut()));
    primary.own_mil().share_effects(&mut followers(views, beside.as_deref_mut()));
    follow_jump(primary, views, beside);
}

/// The match is at another time now: for the other views as well.
fn follow_jump(primary: &mut Scene, views: &mut [View], beside: Option<&mut Beside>) {
    if !std::mem::take(&mut primary.jumped) {
        return;
    }
    for v in views {
        with_session(primary, &mut v.scene, Scene::jump);
    }
    if let Some(b) = beside {
        b.with(primary, |play, _| play.jump());
    }
}

/// Somebody watches a replay: every view shows what they or those want whom they look along with.
/// `reach`: so far to the right and down the window the bar reaches.
pub fn look_along(primary: &mut Scene, views: &mut [View], rects: &[[u32; 4]], reach: [f32; 2], low: f32, dt: f32) {
    let into = |r: &[u32; 4]| [0, 1].map(|n| (reach[n] - r[n] as f32).max(0.0));
    for (i, rect) in rects.iter().enumerate() {
        match i.checked_sub(1) {
            None => primary.look_along(i, into(rect), (low - rect[1] as f32).max(0.0), dt),
            Some(n) => {
                if let Some(v) = views.get_mut(n) {
                    with_session(primary, &mut v.scene, |s| s.look_along(i, into(rect), (low - rect[1] as f32).max(0.0), dt));
                }
            }
        }
    }
}

/// Before the first picture of a match in a window of this size: everything for it is to be there.
pub fn ready(gpu: &crate::gpu::Gpu, (w, h): (u32, u32), primary: &mut Scene, views: &mut [View], beside: Option<&Beside>) {
    let rects = layout(views.len() + 1, beside, w, h).views;
    let begun = std::time::Instant::now();
    primary.make_ready(gpu, (rects[0][2], rects[0][3]), true);
    for (v, r) in views.iter_mut().zip(&rects[1..]) {
        primary.lend_sprites(&mut v.scene);
        with_session(primary, &mut v.scene, |s| s.make_ready(gpu, (r[2], r[3]), false));
        primary.lend_sprites(&mut v.scene);
    }
    log::info!("everything for the first picture was there after {:?}", begun.elapsed());
}

/// Draw every view into its part of the target.
pub fn render(
    gpu: &crate::gpu::Gpu,
    target: &wgpu::TextureView,
    w: u32,
    h: u32,
    primary: &mut Scene,
    views: &mut [View],
    beside: Option<&mut Beside>,
) {
    let Layout { views: rects, table } = layout(views.len() + 1, beside.as_deref(), w, h);
    let zoom = views.iter().fold(primary.zoom(), |z, v| z.max(v.scene.zoom()));
    primary.begin_frame(gpu, beside.as_ref().map_or(zoom, |b| zoom.max(b.play.nearest())));
    primary.shares(rects.len());
    primary.render_in(gpu, target, rects[0], true);
    for (v, r) in views.iter_mut().zip(&rects[1..]) {
        let (hints, water) = (primary.hints, primary.water);
        v.scene.land_pipe.follow(&gpu.device, &primary.land_pipe);
        primary.lend_sprites(&mut v.scene);
        with_session(primary, &mut v.scene, |s| {
            (s.hints, s.water) = (hints, water);
            s.shares(rects.len());
            s.render_in(gpu, target, *r, false)
        });
        primary.lend_sprites(&mut v.scene);
    }
    if let (Some(b), Some(_)) = (beside, table) {
        b.with(primary, |play, scene| play.render_with(gpu, target, (w, h), Some(scene)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_cover_the_window() {
        for n in 1..=4 {
            let r = rects(n, 1281, 721);
            assert_eq!(r.len(), n);
            let area: u32 = r.iter().map(|r| r[2] * r[3]).sum();
            if n != 3 {
                assert_eq!(area, 1281 * 721, "{n} views");
            }
            for (i, q) in r.iter().enumerate() {
                assert_eq!(view_at(&r, q[0] as f64 + 1.0, q[1] as f64 + 1.0), i);
            }
        }
    }

    /// Both games' parts fill the window and do not overlap.
    #[test]
    fn two_games_share_the_window() {
        for (w, h) in [(1920, 1080), (1281, 721), (800, 1280)] {
            for (n, others) in [(1, 1), (1, 3), (4, 1), (2, 8)] {
                for first in [false, true] {
                    let (mine, theirs) = share(n, others, first, w, h);
                    let area = |r: [u32; 4]| r[2] * r[3];
                    assert_eq!(area(mine) + area(theirs) + GAP * w.min(h), w * h);
                    let (left, right) = if first { (theirs, mine) } else { (mine, theirs) };
                    let end = if w >= h { left[0] + left[2] + GAP == right[0] } else { left[1] + left[3] + GAP == right[1] };
                    assert!(end && !contains(&mine, theirs[0].into(), theirs[1].into()));
                    assert!(area(mine).min(area(theirs)) * 100 >= w * h * 33);
                }
            }
        }
    }
}
