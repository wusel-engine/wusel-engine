// SPDX-License-Identifier: GPL-3.0-or-later

//! One picture of several games: a match of tribes of Settlers II, III and IV on a map of
//! Settlers IV. Its land and all that grows there is drawn by Settlers IV, and each game draws
//! its own buildings and people, row by row from back to front.
//!
//! Everybody has the screen of the game that he plays, and the others are guests in its picture:
//! [`Guests`] are Settlers II and III in a [`Scene`] of Settlers IV, [`Backdrop`] is such a scene
//! behind the table of a player of one of these two. ([`Fit`] says how their pictures lie on the
//! land.)

use crate::camera::Camera;
use crate::disguise;
use crate::gpu::Gpu;
use crate::landscape;
use crate::mil_view::MilView;
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::table::{Seat, finer, s2 as own2, s3 as own3};
use anyhow::Result;
use std::collections::BTreeMap;
use std::ops::Range;
use wusel_game::fog::Fog;
use wusel_game::grid::Pos;
use wusel_gpu::{Other, WorldView};
use wusel_match::{GameId, Match, files};
use wusel_match::mixed::{CELLS, Mixed, Somebody, What};
use wusel_play_s2::eyes::Among as Among2;
use wusel_play_s2::table::Table as Table2;
use wusel_play_s3::{Among as Among3, Stranger};
use wusel_s2::State;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::settings::{Exploration, PlayerSetup};
use wusel_s2::visibility::Fog as Knows;
use wusel_s3::fog::View as Sees;
use wusel_sound::{self as sounds, speaker::{Settings as Levels, Speaker}};
use wusel_view_s3::grid::Rows;
use wusel_view_s3::scene::{EXPLORED, UNEXPLORED, VISIBLE};

/// How the picture of another game lies on the land of Settlers IV.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    /// Pixels of Settlers IV for one of that game.
    pixel: f32,
    /// Where its first node or point lies in pixels of Settlers IV.
    first: f32,
}

/// A node of Settlers II lies on several cells, see [`wusel_match::mixed::Grid`].
const SECOND: Fit = Fit { pixel: 9.0 / 7.0, first: 12.0 };
/// A point of Settlers III is a cell, which is 24 pixels wide and not 16.
const THIRD: Fit = Fit { pixel: landscape::TILE_W / wusel_view_s3::grid::POINT_WIDTH, first: 0.0 };

impl Fit {
    fn of(game: GameId) -> Self {
        if game == GameId::S3 { THIRD } else { SECOND }
    }

    /// With the first one on a whole pixel of the screen: both games round the view to them, and
    /// the one's have to be those of the other. `zoom` is that of Settlers IV.
    fn on_pixels(self, zoom: f32) -> Self {
        Self { first: (self.first * zoom).round() / zoom, ..self }
    }

    /// The camera of Settlers IV in the other game, and back.
    fn there(self, c: &Camera) -> Camera {
        let this = self.on_pixels(c.zoom);
        Camera { center: c.center.map(|v| (v - this.first) / self.pixel), zoom: c.zoom * self.pixel }
    }

    fn back(self, c: &Camera) -> Camera {
        let zoom = c.zoom / self.pixel;
        let this = self.on_pixels(zoom);
        Camera { center: c.center.map(|v| v * self.pixel + this.first), zoom }
    }
}

/// The row of cells on which a row of the other game lies.
pub fn row_of_cells(game: GameId, row: i32) -> i32 {
    if game == GameId::S2 { CELLS * row + 1 } else { row }
}

/// By how many pixels of Settlers II the land lifts each node.
pub fn lift(mixed: &Mixed) -> Vec<f32> {
    let (grid, world) = (mixed.grid(), &mixed.s4.world);
    let lift = |p: Pt| {
        let c = grid.cell(p);
        let c = Pos::new(c.x.clamp(0, world.w - 1), c.y.clamp(0, world.h - 1));
        (f32::from(world.height[world.idx(c)]) * landscape::HEIGHT_PX).floor() / SECOND.pixel
    };
    grid.size().points().map(lift).collect()
}

/// The land of Settlers IV for Settlers III. `fog`: that of who looks, if it is a player of
/// Settlers IV.
pub fn land_for_s3(mixed: &Mixed, fog: Option<&Fog>) -> Among3 {
    Among3 {
        heights: mixed.s4.world.height.to_vec(),
        step: landscape::HEIGHT_PX / THIRD.pixel,
        rows: Rows(landscape::TILE_H / THIRD.pixel),
        seen: fog.map(seen_by_s3),
    }
}

/// What can be seen of each point of Settlers III.
pub fn seen_by_s3(fog: &Fog) -> Vec<u8> {
    let sees = |value: &u8| match value {
        0..=2 => VISIBLE,
        3..=6 => EXPLORED,
        _ => UNEXPLORED,
    };
    fog.shown.iter().map(sees).collect()
}

/// Which nodes of Settlers II can be seen.
pub fn seen_by_s2(mixed: &Mixed, fog: &Fog) -> Vec<bool> {
    let grid = mixed.grid();
    grid.size().points().map(|p| fog.visible(grid.cell(p))).collect()
}

/// The fog of a player (counted from 1) whatever he plays: on this land everybody sees by the rules
/// of Settlers IV. What he has explored before, his own game knows. `None`: he sees everything.
pub fn fog_of(mixed: &Mixed, player: u8) -> Option<Fog> {
    if sees_everything(mixed, player) {
        return None;
    }
    let mut fog = Fog::new(&mixed.s4, player);
    let own = player - 1;
    if let Some(state) = mixed.s3().filter(|_| mixed.plays_s3(player)) {
        let reader = state.read()?;
        let (w, h) = state.size();
        let all = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        let known = all.filter(|&(x, y)| reader.view(own, wusel_s3::geo::Pos::new(x, y)) != Sees::Unknown);
        fog.know(known.map(|(x, y)| Pos::new(x, y)));
    } else if let Some(state) = mixed.s2().filter(|_| mixed.plays_s2(player)) {
        let grid = mixed.grid();
        let known = grid.size().points().filter(|&p| *state.fog_with_allies(p, own) != Knows::Unseen);
        const AROUND: i32 = CELLS / 2;
        fog.know(known.flat_map(|p| {
            let middle = grid.cell(p);
            (-AROUND..=AROUND).flat_map(move |dy| (-AROUND..=AROUND).map(move |dx| middle.offset(dx, dy)))
        }));
    }
    Some(fog)
}

/// The match has no fog for this player (counted from 1), or no longer.
fn sees_everything(mixed: &Mixed, player: u8) -> bool {
    let own = player - 1;
    let third = |s: &wusel_s3::state::State| !s.options.fog || s.players.get(usize::from(own)).is_some_and(|p| p.sees_all);
    mixed.s3().filter(|_| mixed.plays_s3(player)).is_some_and(third)
        || mixed.s2().filter(|_| mixed.plays_s2(player)).is_some_and(|s| s.settings.exploration == Exploration::Disabled)
}

/// Who there is of the other games on the small map of Settlers III. `viewer`: whose it is;
/// `None`: the whole map is shown, to nobody who plays.
pub fn strangers_for_s3(mixed: &Mixed, viewer: Option<u8>) -> Vec<Stranger> {
    let one = |s: Somebody| Stranger {
        x: s.at.x as u16,
        y: s.at.y as u16,
        player: s.player - 1,
        building: s.what == What::Building,
        soldier: s.what == What::Soldier && !disguise::hides_at(&mixed.s4, s.at, viewer),
    };
    mixed.people(GameId::S3).into_iter().map(one).collect()
}

/// The other games in a picture of Settlers IV. Its player sees what the fog there lets him.
pub struct Guests {
    s2: Option<Table2>,
    s3: Option<wusel_play_s3::Table>,
    /// What stands in each row of cells, from back to front.
    rows: Vec<(i32, Row)>,
    /// Versions of the land and the fog when they were looked at last.
    known: Option<(u64, u64)>,
    /// Milliseconds of the match at the last picture.
    clock: f64,
    /// For what is heard of them.
    speaker: Option<Speaker>,
    /// The options the tables know, see [`crate::options::version`].
    options: u32,
}

/// Some pictures of one game.
#[derive(Clone)]
enum Row {
    S2(Range<u32>),
    S3(Range<usize>),
}

impl Guests {
    /// Nothing if no other game has a part in the match. `but`: is not a guest, but has a table
    /// of its own.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat, m: &Match, but: Option<GameId>) -> Result<Option<Self>> {
        let Some(mixed) = m.mixed() else { return Ok(None) };
        let nobody = [Seat::default()];
        let options = crate::options::version();
        let s2 = (mixed.s2().is_some() && but != Some(GameId::S2)).then(|| own2::open(gpu, format, m, &nobody, &BTreeMap::new()));
        let s3 = (mixed.s3().is_some() && but != Some(GameId::S3)).then(|| own3::open(gpu, format, m, &nobody, &BTreeMap::new()));
        let (s2, s3) = (s2.transpose()?, s3.transpose()?);
        if s2.is_none() && s3.is_none() {
            return Ok(None);
        }
        Ok(Some(Self { s2, s3, rows: Vec::new(), known: None, clock: 0.0, speaker: None, options }))
    }

    /// HD graphics for what was drawn last are still being loaded.
    pub fn is_loading(&self) -> bool {
        self.s2.as_ref().is_some_and(|t| t.is_loading()) || self.s3.as_ref().is_some_and(|t| t.is_loading())
    }

    /// As loud as Settlers IV; `None`: silent.
    pub fn listen(&mut self, levels: Option<crate::audio::Settings>) {
        let Some(l) = levels else {
            if let Some(speaker) = &mut self.speaker {
                speaker.mute(true);
            }
            return;
        };
        let games = [(self.s2.is_some(), GameId::S2, sounds::Game::S2), (self.s3.is_some(), GameId::S3, sounds::Game::S3)];
        let speaker = self.speaker.get_or_insert_with(|| {
            let mut speaker = Speaker::new(Levels::default());
            for (_, id, game) in games.into_iter().filter(|g| g.0) {
                if let Some(folder) = files::folder(id) {
                    speaker.open(game, &folder);
                    speaker.load(game);
                }
            }
            speaker.world(own3::HERE, own3::world(false));
            speaker
        });
        let levels = Levels { master: l.master, effects: l.fx, music: 0, work: l.work, stereo: crate::options::on("stereo_effects"), ..Default::default() };
        if speaker.settings() != levels {
            speaker.set_settings(levels);
        }
        speaker.mute(false);
    }

    /// The colours in which everybody is seen, in the order of the players.
    pub fn wear(&mut self, colors: &[[u8; 3]]) {
        if let Some(table) = &mut self.s2 {
            table.wear(|_| colors.to_vec());
        }
        if let Some(table) = &mut self.s3 {
            table.wear(|_| colors.to_vec());
        }
    }

    pub fn prepare(&mut self, gpu: &Gpu, m: &Match, camera: &Camera, size: (u32, u32), fog: Option<&Fog>, acc_ms: f32) {
        let Some(mixed) = m.mixed() else { return };
        let known = (mixed.s4.world.ground_version, fog.map_or(0, |f| f.version + 1));
        let is_new = self.known.replace(known) != Some(known);
        let clock = f64::from(m.tick()) * 1000.0 / f64::from(m.beat().per_second()) + f64::from(acc_ms);
        let dt = (clock - self.clock) / 1000.0;
        self.clock = clock;
        // Another moment: a savegame, a jump in a replay.
        let jump = !(0.0..5.0).contains(&dt);
        let (dt, part) = (dt.clamp(0.0, 0.1) as f32, acc_ms / m.beat().length());
        self.rows.clear();
        let options = crate::options::version();
        if std::mem::replace(&mut self.options, options) != options {
            if let (Some(table), Some(state)) = (&mut self.s2, mixed.s2()) {
                own2::refresh(table, gpu, state, GameId::S2);
                table.set_finer(finer(m, 1));
            }
            if let (Some(table), Some(state)) = (&mut self.s3, mixed.s3()) {
                own3::refresh(table, m, state);
                table.set_finer(finer(m, 1));
            }
        }
        if let (Some(table), Some(state)) = (&mut self.s2, mixed.s2()) {
            if is_new {
                table.set_among(state, Among2 { lift: lift(mixed), seen: fog.map(|f| seen_by_s2(mixed, f)) });
            }
            if jump {
                table.reset(state);
            }
            let camera = SECOND.there(camera);
            table.show_land(camera.center, camera.zoom);
            for o in table.frame(state, [], dt, part, size) {
                let wusel_play_s2::Out::Sound(h) = o else { continue };
                log::trace!("sound {} of Settlers II at {:?}", h.sound, h.at);
                if let Some(speaker) = &mut self.speaker {
                    speaker.sound(sounds::Game::S2, h.sound as u16, h.volume, (h.pan + 1.0) / 2.0);
                }
            }
            table.prepare_land(gpu, size, state);
            self.rows.extend(table.land_view().rows().map(|(row, which)| (row_of_cells(GameId::S2, row), Row::S2(which))));
        }
        let mut listening = wusel_play_s3::Listening::default();
        if let (Some(table), Some(state)) = (&mut self.s3, mixed.s3()) {
            if is_new {
                table.set_among(state, land_for_s3(mixed, fog));
            }
            if jump {
                table.reset(state);
            }
            let camera = THIRD.there(camera);
            table.show_land(camera.center, camera.zoom);
            table.frame(state, [], dt, part, size);
            table.prepare_land(size, state);
            listening = table.heard(own3::HERE);
            self.rows.extend(table.land_view().rows().map(|(row, which)| (row_of_cells(GameId::S3, row), Row::S3(which))));
        }
        self.rows.sort_by_key(|r| r.0);
        if let Some(speaker) = &mut self.speaker {
            speaker.update(&listening.views, &listening.heard);
        }
    }

    /// What lies on the ground.
    pub fn flat(&self, pass: &mut wgpu::RenderPass) {
        if let Some(table) = &self.s2 {
            table.land_view().paint_roads(pass);
        }
        if let Some(table) = &self.s3 {
            table.land_view().draw_flat(pass);
        }
    }

    /// What stands in front of a row of cells, up to another one. `own` paints that of Settlers
    /// IV between two rows.
    pub fn things(&self, pass: &mut wgpu::RenderPass, after: Option<i32>, upto: Option<i32>, own: impl Fn(&mut wgpu::RenderPass, Option<i32>, Option<i32>)) {
        let end = |row: i32| self.rows.partition_point(|r| r.0 <= row);
        let (from, to) = (after.map_or(0, end), upto.map_or(self.rows.len(), end));
        let mut last = after;
        for (row, which) in self.rows.get(from..to).unwrap_or_default() {
            if last != Some(*row) {
                own(pass, last, Some(*row));
                last = Some(*row);
            }
            match (which, &self.s2, &self.s3) {
                (Row::S2(which), Some(table), _) => table.land_view().paint_some(pass, which.clone()),
                (Row::S3(which), _, Some(table)) => table.land_view().draw_some(pass, which.clone()),
                _ => {}
            }
        }
        if last.is_none() || last != upto {
            own(pass, last, upto);
        }
    }

    /// What is above everything.
    pub fn top(&self, pass: &mut wgpu::RenderPass) {
        if let Some(table) = &self.s2 {
            table.land_view().paint_top(pass);
        }
        if let Some(table) = &self.s3 {
            table.land_view().draw_top(pass);
        }
    }
}

/// Settlers IV behind the views of a table of another game, and its other guests.
pub struct Backdrop {
    /// The game of the table.
    game: GameId,
    format: wgpu::TextureFormat,
    texture_set: u32,
    views: Vec<View>,
    /// What happens there is heard, in the first of the views.
    heard: bool,
    muted: bool,
    /// Pictures until the volumes are looked at again.
    levels_in: u32,
}

struct View {
    scene: Scene,
    player: Option<u8>,
    /// Which version of the fog the table knows (`Some(None)`: that there is none).
    told: Option<Option<u64>>,
}

/// A match that takes the real one's place in a scene while that is not needed there.
pub fn placeholder() -> Result<Session> {
    use wusel_s2::ground::{Land, S2Ground, Surface};
    let land = Land::S2(S2Ground::flat(Size::new(4, 4), Surface::MEADOW));
    let somebody = PlayerSetup::human(wusel_s2::data::Nation::Romans);
    let state = State::new(land, &[somebody], Default::default()).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Session::local(state.into(), 1))
}

impl Backdrop {
    /// Nothing if Settlers IV has no part in the match. `game`: that of the table.
    pub fn of(format: wgpu::TextureFormat, m: &Match, texture_set: u32, game: GameId) -> Option<Self> {
        m.mixed()?;
        Some(Self { game, format, texture_set, views: Vec::new(), heard: false, muted: false, levels_in: 0 })
    }

    /// There is a window. (The music is that of the table.)
    pub fn attach(&mut self) {
        self.heard = true;
    }

    pub fn mute(&mut self, on: bool) {
        self.muted = on;
        if let Some(view) = self.views.first_mut() {
            view.scene.audio.mute(on);
        }
    }

    fn levels(&mut self) {
        self.levels_in = self.levels_in.saturating_sub(1);
        let Some(view) = self.views.first_mut().filter(|_| self.heard && self.levels_in == 0) else { return };
        self.levels_in = 60;
        let audio = &mut view.scene.audio;
        if !std::mem::replace(&mut audio.no_music, true) {
            audio.start();
        }
        audio.set_settings(crate::settings::get().audio(audio.settings));
        audio.mute(self.muted);
    }

    fn new_view(&self, gpu: &Gpu, session: &mut Session, player: Option<u8>, owner: Option<&Scene>) -> Result<View> {
        let shared = owner.or(self.views.first().map(|v| &v.scene));
        let number = player.map_or(1, |p| p + 1);
        let parts = Parts::of_match(gpu, self.format, session.running(), number, self.texture_set, shared, Some(self.game))?;
        let real = std::mem::replace(session, placeholder()?);
        let mut scene = Scene::of_parts(parts, real, None, 1.0);
        scene.watch_only();
        std::mem::swap(session, &mut scene.session);
        Ok(View { scene, player, told: None })
    }

    /// After every tick of the match: shots, smoke and the like.
    pub fn on_tick(&mut self, m: &Match) {
        let Some(game) = m.s4() else { return };
        for view in &mut self.views {
            view.scene.mil.on_tick(game, view.scene.player);
        }
    }

    /// The match is at another time now.
    pub fn jump(&mut self, m: &Match) {
        let Some(game) = m.s4() else { return };
        for view in &mut self.views {
            view.scene.mil.jump(game, view.scene.player);
            view.scene.forget();
            view.told = None;
        }
    }

    /// The same for who steps the match without this.
    pub fn followers(&mut self) -> impl Iterator<Item = (u8, &mut MilView)> {
        self.views.iter_mut().map(|v| (v.scene.player, &mut v.scene.mil))
    }

    /// What players (counted from 0) see of the land, as far as that has changed since the last
    /// question. `None`: everything.
    pub fn sights(&mut self) -> impl Iterator<Item = (u8, Option<&Fog>)> {
        self.views.iter_mut().filter_map(|v| {
            let (player, fog) = (v.player?, v.scene.mil.fog.as_ref());
            let now = Some(fog.map(|f| f.version));
            (std::mem::replace(&mut v.told, now) != now).then_some((player, fog))
        })
    }

    /// Pixels of the screen for one of Settlers IV, in the nearest of the views.
    pub fn nearest(&self, views: &[WorldView]) -> f32 {
        views.iter().map(|v| Fit::of(self.game).back(&v.camera).zoom).fold(0.0, f32::max)
    }

    /// `views`: those of the table. The match is only borrowed. `owner`: a scene in the
    /// same window that has begun the picture; its sprites are used.
    pub fn prepare(&mut self, gpu: &Gpu, session: &mut Session, views: &[WorldView], acc_ms: f32, mut owner: Option<&mut Scene>) -> Result<()> {
        while self.views.len() < views.len() {
            let view = self.new_view(gpu, session, views[self.views.len()].player, owner.as_deref())?;
            self.views.push(view);
        }
        self.levels();
        let (nearest, fit) = (self.nearest(views), Fit::of(self.game));
        for (i, at) in views.iter().enumerate() {
            let (before, rest) = self.views.split_at_mut(i);
            let view = &mut rest[0];
            view.look(session.running(), at.player);
            let mut lender = owner.as_deref_mut().or(before.first_mut().map(|v| &mut v.scene));
            if let Some(lender) = &mut lender {
                view.scene.land_pipe.follow(&gpu.device, &lender.land_pipe);
                lender.lend_sprites(&mut view.scene);
            }
            std::mem::swap(session, &mut view.scene.session);
            // (as the other game rounds it: the pictures of both keep their distance)
            view.scene.part_of(fit.back(&at.camera.on_pixels((at.area[2], at.area[3]))), acc_ms);
            if lender.is_none() {
                view.scene.begin_frame(gpu, nearest);
            }
            view.scene.prepare_in(gpu, at.area);
            std::mem::swap(session, &mut view.scene.session);
            if let Some(lender) = &mut lender {
                lender.lend_sprites(&mut view.scene);
            }
        }
        Ok(())
    }

    /// The prepared pictures, for each of the table's views.
    pub fn worlds<'a>(&'a self, gpu: &'a Gpu, owner: Option<&'a Scene>) -> impl Iterator<Item = Box<dyn Other + 'a>> {
        let atlas = owner.or(self.views.first().map(|v| &v.scene)).map(Scene::atlas);
        self.views.iter().filter_map(move |v| Some(Box::new(v.scene.world(gpu, atlas?, self.game)) as Box<dyn Other + 'a>))
    }
}

impl View {
    /// Whose fog is to be seen.
    fn look(&mut self, m: &Match, player: Option<u8>) {
        let Some(mixed) = m.mixed() else { return };
        let mil = &mut self.scene.mil;
        if player != self.player {
            (self.player, self.told) = (player, None);
            self.scene.player = player.map_or(1, |p| p + 1);
            mil.fog = None;
        }
        self.scene.outside = player.is_none();
        match player.map(|p| p + 1).filter(|&p| !sees_everything(mixed, p)) {
            Some(player) if mil.fog.is_none() => mil.fog = fog_of(mixed, player),
            Some(_) => {}
            None => mil.fog = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one game rounds to whole pixels stays there in the other, wherever the view glides.
    #[test]
    fn games_glide_together() {
        let size = (1920, 1080);
        let origin = |c: &Camera| [c.center[0] * c.zoom - 960.0, c.center[1] * c.zoom - 540.0];
        let whole = |c: &Camera| origin(c).iter().all(|v| (v - v.round()).abs() < 0.05);
        for fit in [SECOND, THIRD] {
            // (at 1.125 the first node would lie between two pixels)
            for zoom in [1.0, 1.125, 1.2, 1.5, 1.6, 0.83] {
                for n in 0..50 {
                    let c = Camera { center: [5000.0 + n as f32 * 0.21, 3000.0 - n as f32 * 0.13], zoom }.on_pixels(size);
                    assert!(whole(&fit.there(&c)) && whole(&fit.back(&c)), "{fit:?} {zoom} {n}");
                }
            }
        }
    }

    /// Both cameras show the same place at the same size.
    #[test]
    fn cameras_agree() {
        let c = Camera { center: [1000.0, 700.0], zoom: 1.5 };
        for fit in [SECOND, THIRD] {
            let back = fit.back(&fit.there(&c));
            assert!((back.zoom - c.zoom).abs() < 1e-4 && (back.center[0] - c.center[0]).abs() < 1e-2);
        }
        // the middle of node (0, 0) is cell (1, 1)
        let cell = landscape::point_pos(1, 1, 0);
        let there = SECOND.there(&Camera { center: cell, zoom: 1.0 });
        assert!(there.center.iter().all(|v| v.abs() < 6.0), "{there:?}");
        // and a point of Settlers III lies on its cell
        let cell = Camera { center: landscape::point_pos(130, 77, 0), zoom: 1.0 };
        let point = Rows(landscape::TILE_H / THIRD.pixel).to_land(130.0, 77.0, 0.0);
        let there = THIRD.there(&cell).center;
        assert!((there[0] - point[0]).abs() < 1e-2 && (there[1] - point[1]).abs() < 1e-2, "{there:?} {point:?}");
    }

    /// Player 1 with a tribe of another game, player 2 with Mayans, on a map of Settlers IV.
    fn guest_of(game: GameId) -> Option<Match> {
        use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
        let games = vec![GameId::S4, game];
        let Some(folder) = files::folder(GameId::S4).filter(|_| files::folder(game).is_some()) else {
            eprintln!("skipped: no Settlers IV or no {}", game.title());
            return None;
        };
        let path = folder.join("Map/Multiplayer/Rush Me.map");
        let map = MapData::open(GameId::S4, &path).unwrap();
        let rules = wusel_game::rules::Rules::load(&folder, true).unwrap();
        let book = wusel_match::Rulebook { s4: Some(std::sync::Arc::new(rules)), wl: None };
        let mut setup = Setup::for_map(&map, "Test", "Host", games).unwrap();
        for (local, tribe) in [Tribe { game, number: 1 }, Tribe { game: GameId::S4, number: 2 }].into_iter().enumerate() {
            let (n, local) = (local + 1, local as u8);
            setup.apply(0, Wish::Join { local, name: format!("P{n}"), device: Device::Mouse });
            setup.apply(0, Wish::Tribe { local, tribe: Some(tribe) });
            setup.places[n - 1].team = n as u8;
        }
        let mut m = setup.begin(&map, Some(&path), &book, 3).unwrap();
        for _ in 0..40 {
            m.step(&[]);
        }
        Some(m)
    }

    /// Whatever tribe one plays, on a map of Settlers IV one sees by its rules, and what one has
    /// explored before stays known.
    #[test]
    fn one_fog_for_everybody() {
        for game in [GameId::S2, GameId::S3] {
            let Some(m) = guest_of(game) else { continue };
            let mixed = m.mixed().unwrap();
            let (guest, pure) = (fog_of(mixed, 1).unwrap(), Fog::new(&mixed.s4, 1));
            let homes = [0, 1].map(|n: usize| mixed.s4.players[n].start);
            assert!(guest.visible(homes[0]) && !guest.visible(homes[1]), "{game:?}");
            let of_iv = fog_of(mixed, 2).unwrap();
            assert!(of_iv.visible(homes[1]) && !of_iv.visible(homes[0]), "{game:?}");
            // Visible is what Settlers IV shows, no more and no less.
            let is_seen = |v: &u8| *v < 3;
            assert!(guest.shown.iter().map(is_seen).eq(pure.shown.iter().map(is_seen)), "{game:?}");
            // The tables of the other games get the same.
            let (third, second) = (seen_by_s3(&guest), seen_by_s2(mixed, &guest));
            assert!(third.iter().zip(&guest.shown).all(|(s, v)| (*s == VISIBLE) == is_seen(v) && (*s == UNEXPLORED) == (*v > 6)));
            let nodes: Vec<Pt> = mixed.grid().size().points().collect();
            assert!(nodes.iter().zip(&second).all(|(p, s)| *s == guest.visible(mixed.grid().cell(*p))));
            assert!(second.iter().filter(|s| **s).count() > 20);
        }
    }

    /// What the guest's own game knows of the land is known, whoever sees it now.
    #[test]
    fn explored_land_stays_known() {
        let Some(m) = guest_of(GameId::S2) else { return };
        let mixed = m.mixed().unwrap();
        let (state, fog) = (mixed.s2().unwrap(), fog_of(mixed, 1).unwrap());
        let known = |p: &Pt| *state.fog_with_allies(*p, 0) != Knows::Unseen;
        let nodes: Vec<Pt> = mixed.grid().size().points().filter(known).collect();
        assert!(nodes.len() > 20 && nodes.iter().all(|&p| fog.value(mixed.grid().cell(p)) < 7));
        // One who has explored everything before.
        let mut fog = Fog::new(&mixed.s4, 1);
        let (far, before) = (mixed.s4.players[1].start, fog.version);
        assert_eq!(fog.value(far), 7);
        fog.know([far, Pos::new(-1, 5)]);
        assert_eq!((fog.value(far), fog.visible(far), fog.version > before), (3, false, true));
    }
}
