// SPDX-License-Identifier: GPL-3.0-or-later

//! One picture of two games: a match of tribes of Settlers II and Settlers IV on a map of
//! Settlers IV. Its land and all that grows there is drawn by Settlers IV, and each game draws
//! its own buildings and people, row by row from back to front.
//!
//! Everybody has the screen of the game that he plays. So one of the two is a guest in the
//! other's picture: [`Guests`] is Settlers II in the [`Scene`] of a player of Settlers IV,
//! [`Backdrop`] is Settlers IV behind the table of a player of Settlers II.
//!
//! A pixel of Settlers II is 9/7 as large as one of Settlers IV, see [`wusel_match::mixed::Grid`].

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::landscape;
use crate::mil_view::MilView;
use crate::scene::{Parts, Scene};
use crate::session::Session;
use crate::table::{Seat, s2 as own};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use wusel_game::fog::Fog;
use wusel_game::grid::Pos;
use wusel_match::{GameId, Match, files};
use wusel_match::mixed::{CELLS, Mixed};
use wusel_play_s2::Out;
use wusel_play_s2::eyes::Among;
use wusel_play_s2::table::{Table, WorldView};
use wusel_s2::State;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::settings::PlayerSetup;
use wusel_s2::visibility::Fog as Knows;
use wusel_sound::{self as sounds, speaker::{Settings as Levels, Speaker}};
use wusel_view_s2::view::Other;

/// Pixels of Settlers IV for one of Settlers II.
const PIXEL: f32 = 9.0 / 7.0;
/// Where the first node of Settlers II lies in pixels of Settlers IV.
const FIRST: f32 = 12.0;

/// The part of Settlers II as the camera of Settlers IV sees it, and back.
fn for_s2(c: &Camera) -> Camera {
    Camera { center: c.center.map(|v| (v - FIRST) / PIXEL), zoom: c.zoom * PIXEL }
}

fn for_s4(c: &Camera) -> Camera {
    Camera { center: c.center.map(|v| v * PIXEL + FIRST), zoom: c.zoom / PIXEL }
}

/// By how many pixels of Settlers II the land lifts each node.
pub fn lift(mixed: &Mixed) -> Vec<f32> {
    let (grid, world) = (mixed.grid(), &mixed.s4.world);
    let lift = |p: Pt| {
        let c = grid.cell(p);
        let c = Pos::new(c.x.clamp(0, world.w - 1), c.y.clamp(0, world.h - 1));
        (f32::from(world.height[world.idx(c)]) * landscape::HEIGHT_PX).floor() / PIXEL
    };
    grid.size().points().map(lift).collect()
}

/// Settlers II in the picture of a player of Settlers IV, who sees what his own fog lets him.
pub struct Guests {
    table: Table,
    /// Versions of the land and the fog when they were looked at last.
    known: Option<(u64, u64)>,
    /// Milliseconds of the match at the last picture.
    clock: f64,
    /// For what is heard of them.
    speaker: Option<Speaker>,
}

impl Guests {
    /// Nothing if Settlers II has no part in the match.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat, m: &Match) -> Result<Option<Self>> {
        if m.mixed().is_none() {
            return Ok(None);
        }
        let nobody = [Seat::default()];
        let table = own::open(gpu, format, m, &nobody, &BTreeMap::new())?;
        Ok(Some(Self { table, known: None, clock: 0.0, speaker: None }))
    }

    /// As loud as Settlers IV; `None`: silent.
    pub fn listen(&mut self, levels: Option<crate::audio::Settings>) {
        let Some(l) = levels else {
            if let Some(speaker) = &mut self.speaker {
                speaker.mute(true);
            }
            return;
        };
        let speaker = self.speaker.get_or_insert_with(|| {
            let mut speaker = Speaker::new(Levels::default());
            if let Some(folder) = files::folder(GameId::S2) {
                speaker.open(sounds::Game::S2, &folder);
                speaker.load(sounds::Game::S2);
            }
            speaker
        });
        let levels = Levels { master: l.master, effects: l.fx, music: 0, stereo: crate::options::on("stereo_effects"), ..Default::default() };
        if speaker.settings() != levels {
            speaker.set_settings(levels);
        }
        speaker.mute(false);
    }

    pub fn prepare(&mut self, gpu: &Gpu, m: &Match, camera: &Camera, size: (u32, u32), fog: Option<&Fog>, acc_ms: f32) {
        let Some(mixed) = m.mixed() else { return };
        let state = &mixed.s2;
        let known = (mixed.s4.world.ground_version, fog.map_or(0, |f| f.version + 1));
        if self.known != Some(known) {
            self.known = Some(known);
            let sees = |fog: &Fog| state.world.size().points().map(|p| fog.visible(mixed.grid().cell(p))).collect();
            self.table.set_among(state, Among { lift: lift(mixed), seen: fog.map(sees) });
        }
        let clock = f64::from(m.tick()) * f64::from(m.tick_ms()) + f64::from(acc_ms);
        let dt = (clock - self.clock) / 1000.0;
        self.clock = clock;
        if !(0.0..5.0).contains(&dt) {
            // another moment: a savegame, a jump in a replay
            self.table.reset(state);
        }
        let camera = for_s2(camera);
        self.table.show_land(camera.center, camera.zoom);
        let out = self.table.frame(state, [], dt.clamp(0.0, 0.1) as f32, acc_ms / m.tick_ms() as f32, size);
        for o in out {
            let Out::Sound(h) = o else { continue };
            log::trace!("sound {} of Settlers II at {:?}", h.sound, h.at);
            if let Some(speaker) = &mut self.speaker {
                speaker.sound(sounds::Game::S2, h.sound as u16, h.volume, (h.pan + 1.0) / 2.0);
            }
        }
        if let Some(speaker) = &mut self.speaker {
            speaker.update(&[], &[]);
        }
        self.table.prepare_land(gpu, size, state);
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass, other: &dyn Other) {
        self.table.paint_land(pass, other);
    }
}

/// Settlers IV behind the views of a table of Settlers II.
pub struct Backdrop {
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
    /// What the player knows of each node, by [`knowledge`].
    known: Vec<u8>,
}

/// A match that takes the real one's place in a scene while that is not needed there.
pub fn placeholder() -> Result<Session> {
    use wusel_s2::ground::{Land, S2Ground, Surface};
    let land = Land::S2(S2Ground::flat(Size { w: 4, h: 4 }, Surface::MEADOW));
    let somebody = PlayerSetup::human(wusel_s2::data::Nation::Romans);
    let state = State::new(land, &[somebody], Default::default()).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Session::local(state.into(), 1))
}

impl Backdrop {
    /// Nothing if Settlers IV has no part in the match.
    pub fn of(format: wgpu::TextureFormat, m: &Match, texture_set: u32) -> Option<Self> {
        m.mixed()?;
        Some(Self { format, texture_set, views: Vec::new(), heard: false, muted: false, levels_in: 0 })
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
        let game = session.running().s4().context("no match of Settlers IV")?;
        let parts = Parts::load(gpu, self.format, game, number, self.texture_set, shared)?;
        let real = std::mem::replace(session, placeholder()?);
        let mut scene = Scene::of_parts(parts, real, None, 1.0);
        scene.watch_only();
        std::mem::swap(session, &mut scene.session);
        Ok(View { scene, player, known: Vec::new() })
    }

    /// After every tick of the match: shots, smoke and the like.
    pub fn on_tick(&mut self, m: &Match) {
        let Some(game) = m.s4() else { return };
        for view in &mut self.views {
            view.scene.mil.on_tick(game, view.scene.player);
        }
    }

    /// The same for who steps the match without this.
    pub fn followers(&mut self) -> impl Iterator<Item = (u8, &mut MilView)> {
        self.views.iter_mut().map(|v| (v.scene.player, &mut v.scene.mil))
    }

    /// Pixels of the screen for one of Settlers IV, in the nearest of the views.
    pub fn nearest(views: &[WorldView]) -> f32 {
        views.iter().map(|v| for_s4(&v.camera).zoom).fold(0.0, f32::max)
    }

    /// `views`: those of the table. The match is only borrowed. `owner`: a scene in the
    /// same window that has begun the picture; its sprites are used.
    pub fn prepare(&mut self, gpu: &Gpu, session: &mut Session, views: &[WorldView], acc_ms: f32, mut owner: Option<&mut Scene>) -> Result<()> {
        while self.views.len() < views.len() {
            let view = self.new_view(gpu, session, views[self.views.len()].player, owner.as_deref())?;
            self.views.push(view);
        }
        self.levels();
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
            view.scene.part_of(for_s4(&at.camera), acc_ms);
            if lender.is_none() {
                view.scene.begin_frame(gpu, Self::nearest(views));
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
        self.views.iter().filter_map(move |v| Some(Box::new(v.scene.world(gpu, atlas?)) as Box<dyn Other + 'a>))
    }
}

impl View {
    /// Brings the fog up to what the player knows by the rules of Settlers II.
    fn look(&mut self, m: &Match, player: Option<u8>) {
        let Some(mixed) = m.mixed() else { return };
        let mil = &mut self.scene.mil;
        if player != self.player {
            self.player = player;
            self.scene.player = player.map_or(1, |p| p + 1);
            mil.fog = None;
        }
        let Some(player) = player else {
            mil.fog = None;
            return;
        };
        let fog = mil.fog.get_or_insert_with(|| {
            self.known.clear();
            Fog::given(&mixed.s4, player + 1)
        });
        let now = knowledge(&mixed.s2, player);
        let grid = mixed.grid();
        let size = grid.size();
        let first = self.known.len() != now.len();
        let old = std::mem::replace(&mut self.known, now);
        for (i, p) in size.points().enumerate() {
            if first || old[i] != self.known[i] {
                let middle = grid.cell(p);
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let c = middle.offset(dx, dy);
                        fog.set(c, between(mixed, &self.known, c));
                    }
                }
            }
        }
    }
}

/// What a player of Settlers II knows of each node, in the values of Settlers IV's fog.
fn knowledge(state: &State, player: u8) -> Vec<u8> {
    let value = |p: Pt| match state.fog_with_allies(p, player) {
        Knows::Visible => 0,
        Knows::Remembered(_) => 3,
        Knows::Unseen => 7,
    };
    state.world.size().points().map(value).collect()
}

/// The fog at a cell between the nodes.
fn between(mixed: &Mixed, known: &[u8], c: Pos) -> u8 {
    let grid = mixed.grid();
    let (u, v) = (c.x - 1, c.y - 1);
    let first = (u.div_euclid(CELLS), v.div_euclid(CELLS));
    let (fu, fv) = (u.rem_euclid(CELLS), v.rem_euclid(CELLS));
    let at = |du: i32, dv: i32| {
        let c = Pos::new((first.0 + du) * CELLS + 1, (first.1 + dv) * CELLS + 1);
        // (beyond the map: as at its end)
        let c = if grid.on_map(c) { c } else { Pos::new(c.x.clamp(0, mixed.s4.world.w - 1), c.y.clamp(0, mixed.s4.world.h - 1)) };
        i32::from(known[grid.size().index(grid.node(c))])
    };
    let row = |dv: i32| at(0, dv) * (CELLS - fu) + if fu > 0 { at(1, dv) * fu } else { 0 };
    let sum = row(0) * (CELLS - fv) + if fv > 0 { row(1) * fv } else { 0 };
    ((sum + CELLS * CELLS / 2) / (CELLS * CELLS)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both cameras show the same place at the same size.
    #[test]
    fn cameras_agree() {
        let c = Camera { center: [1000.0, 700.0], zoom: 1.5 };
        let back = for_s4(&for_s2(&c));
        assert!((back.zoom - c.zoom).abs() < 1e-4 && (back.center[0] - c.center[0]).abs() < 1e-2);
        // the middle of node (0, 0) is cell (1, 1)
        let cell = landscape::point_pos(1, 1, 0);
        let there = for_s2(&Camera { center: cell, zoom: 1.0 });
        assert!(there.center.iter().all(|v| v.abs() < 6.0), "{there:?}");
    }
}
