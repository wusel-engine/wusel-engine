// SPDX-License-Identifier: GPL-3.0-or-later

//! The screen of a match: the scene of Settlers IV, or the table of another game. Whoever watches a
//! replay in which several games are played together sees that of the game whose player they look
//! at, with everything on it: panels, buildings, goods, small map. The other ones wait meanwhile
//! without the match, so that going back takes no time.

use crate::Running;
use crate::gpu::Gpu;
use crate::home::playback::Playback;
use crate::session::Session;
use crate::split::Screen;
use crate::table::{Play, Seat};
use anyhow::{Context, Result};
use wusel_match::{GameId, Match};

pub enum On {
    Scene(Box<Screen>),
    Table(Box<Play>),
}

impl On {
    pub fn session(&self) -> &Session {
        match self {
            On::Scene(s) => &s.scene.session,
            On::Table(t) => &t.session,
        }
    }

    pub fn session_mut(&mut self) -> &mut Session {
        match self {
            On::Scene(s) => &mut s.scene.session,
            On::Table(t) => &mut t.session,
        }
    }

    fn bar(&mut self) -> &mut Option<Playback> {
        match self {
            On::Scene(s) => &mut s.bar,
            On::Table(t) => &mut t.playback,
        }
    }

    /// Whose screen it is.
    pub fn game(&self) -> GameId {
        match self {
            On::Scene(_) => GameId::S4,
            On::Table(t) => t.game(),
        }
    }

    fn title(&self) -> String {
        match self {
            On::Scene(s) => s.scene.flow.info.title.clone(),
            On::Table(t) => t.title.clone(),
        }
    }

    fn texture_set(&self) -> u32 {
        match self {
            On::Scene(s) => s.scene.texture_set,
            On::Table(t) => t.texture_set,
        }
    }

    /// Nobody sees it any more: nothing is heard of it, and nothing stays pressed.
    fn rest(&mut self) {
        match self {
            On::Scene(s) => s.scene.audio.mute(true),
            On::Table(t) => {
                t.mute(true);
                t.window_event(&winit::event::WindowEvent::Focused(false));
            }
        }
    }

    /// It has the match again, at another time than before.
    fn begin_anew(&mut self) {
        match self {
            On::Scene(s) => {
                s.scene.audio.mute(false);
                s.scene.look_anew();
            }
            On::Table(t) => {
                t.mute(false);
                t.look_anew();
            }
        }
    }
}

/// The game whose screen shows what this player sees: that of Settlers II has those of
/// Settlers I, too.
fn game_of(m: &Match, player: u8) -> GameId {
    match m.game_of(player) {
        GameId::S1 => GameId::S2,
        game => game,
    }
}

/// The player for whom the screen has to change from that of `now`, if somebody watches here alone.
/// Several at one screen stay with that of the first game: it has all their parts.
pub fn due(session: &Session, now: GameId) -> Option<u8> {
    let Session::Replay(v) = session else { return None };
    // (with the whole map one keeps the screen of whom one looked at last)
    let player = Some(v.view()).filter(|p| *p > 0 && v.views.len() == 1)?;
    (v.game().mixed().is_some() && game_of(v.game(), player) != now).then_some(player)
}

/// The screens that wait.
#[derive(Default)]
pub struct Waiting(Vec<On>);

impl Waiting {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The match goes from `old` to the screen of this player's game. True: that one is new. If it
    /// cannot be opened, `old` goes on.
    pub fn turn(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, old: &mut On, player: u8, people: &[Seat]) -> Result<bool> {
        let game = game_of(old.session().running(), player);
        let (mut on, new) = match self.0.iter().position(|w| w.game() == game) {
            Some(at) => (self.0.swap_remove(at), false),
            None => {
                let who = people.first();
                let seat = Seat {
                    player: Some(player),
                    name: who.map(|s| s.name.clone()).unwrap_or_default(),
                    device: who.map(|s| s.device.clone()).unwrap_or_default(),
                };
                // (a replay with Settlers IV in it begins with its scene)
                anyhow::ensure!(game != GameId::S4, "the scene is not here");
                let table = Play::beside(gpu, format, old.session(), old.texture_set(), &old.title(), vec![seat]);
                (On::Table(Box::new(table.with_context(|| game.title())?)), true)
            }
        };
        std::mem::swap(old.session_mut(), on.session_mut());
        std::mem::swap(old.bar(), on.bar());
        old.rest();
        on.begin_anew();
        self.0.push(std::mem::replace(old, on));
        Ok(new)
    }
}

/// The game whose screen the window shows.
fn shown(r: &Running) -> Option<GameId> {
    match (&r.table, &r.scene) {
        (Some(t), _) => Some(t.game()),
        (_, Some(_)) => Some(GameId::S4),
        _ => None,
    }
}

/// Before a picture: the screen of the game whose player somebody looks at. False: it was that
/// already.
pub fn follow(r: &mut Running) -> bool {
    let Some(now) = shown(r).filter(|_| r.views.is_empty() && r.beside.is_none()) else { return false };
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    let Some(player) = session.and_then(|s| due(s, now)) else { return false };
    let mut on = match (r.table.take(), r.scene.take()) {
        (Some(t), _) => On::Table(Box::new(t)),
        (_, Some(scene)) => On::Scene(Box::new(Screen { scene, views: Vec::new(), beside: None, bar: r.bar.take() })),
        _ => return false,
    };
    let result = r.waiting.turn(&r.gpu, r.format, &mut on, player, &r.people);
    let new = result.unwrap_or_else(|e| {
        log::warn!("no screen for player {player}: {e:#}");
        // (else it would be tried again with every picture)
        if let Session::Replay(v) = on.session_mut() {
            v.look_at(None);
        }
        false
    });
    match on {
        On::Table(mut t) => {
            if new {
                t.attach();
            }
            r.table = Some(*t);
        }
        On::Scene(s) => {
            let Screen { scene, bar, .. } = *s;
            (r.scene, r.bar) = (Some(scene), bar);
        }
    }
    r.asides.clear();
    crate::home::over::change_hands(r);
    r.window.request_redraw();
    true
}
