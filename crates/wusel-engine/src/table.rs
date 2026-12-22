//! Matches of the games that are not Settlers IV. Each of them has a crate
//! that draws it, reads the players' devices and gives their orders: a
//! [`Table`]. The client keeps the window, the match, the network and the
//! files, in a [`Play`]. (Settlers IV has its own, older [`crate::scene`].)

use crate::gpu::Gpu;
use crate::replay::{Recorder, SeatInfo};
use crate::savegame;
use crate::session::Session;
use anyhow::Result;
use wusel_match::{GameId, Match, Order};
use winit::event::{DeviceEvent, DeviceId, WindowEvent};

/// How the match runs, for what the screen shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub paused: bool,
    pub speed: f32,
    /// Others play along: no saving over it, no speed.
    pub network: bool,
}

/// What the people at this screen want from the client.
#[derive(Debug, Clone)]
pub enum Out {
    /// An order of a player (counted from 1).
    Order(u8, Order),
    Say(String),
    Pause(bool),
    /// Times normal.
    Speed(f32),
    Save(String),
    Load(std::path::PathBuf),
    /// The client's own settings screen.
    Settings,
    Fullscreen,
    Leave,
}

/// Somebody at this screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Seat {
    /// Counted from 1; `None`: watches.
    pub player: Option<u8>,
    pub name: String,
}

pub trait Table {
    fn window_event(&mut self, event: &WindowEvent);
    /// Raw events, for several mice.
    fn device_event(&mut self, _id: DeviceId, _event: &DeviceEvent) {}
    /// Once per frame, after the match has moved on. `dt`: seconds since the
    /// last one; `part`: how much of the next tick has passed, 0 to 1.
    fn frame(&mut self, m: &mut Match, dt: f32, part: f32, size: (u32, u32)) -> Vec<Out>;
    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match);
    /// The match was replaced: a savegame, or news from the host.
    fn reset(&mut self, m: &Match);
    fn mode(&mut self, mode: Mode);
    /// A line from the client: chat, somebody has left.
    fn message(&mut self, text: &str);
    /// A line that stays until it is taken away: waiting for a player.
    fn banner(&mut self, text: Option<&str>);
    fn mute(&mut self, on: bool);
}

/// The tables this version has.
fn open(gpu: &Gpu, format: wgpu::TextureFormat, m: &Match, seats: &[Seat]) -> Result<Box<dyn Table>> {
    let _ = (gpu, format, seats);
    let game = m.games().first().copied().unwrap_or_default();
    anyhow::bail!("{} has no screen yet", game.title())
}

/// A match with the people at this screen.
pub struct Play {
    pub session: Session,
    pub seats: Vec<Seat>,
    table: Box<dyn Table>,
    /// Milliseconds since the last tick.
    acc: f32,
    speed: f32,
    paused: bool,
    /// Chat lines shown so far.
    said: usize,
    resyncs: u32,
    banner: Option<String>,
    /// Name of the map or savegame, for the replay.
    title: String,
    replay: Option<Recorder>,
    /// The tick of the next autosave.
    autosave: Option<u32>,
}

/// The match needs a table instead of the Settlers IV scene.
pub fn wanted(session: &Session) -> bool {
    session.running().games() != [GameId::S4]
}

impl Play {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, session: Session, title: &str, seats: Vec<Seat>) -> Result<Self> {
        let seats = if seats.is_empty() { local_seats(&session) } else { seats };
        let mut table = open(gpu, format, session.running(), &seats)?;
        table.mode(Mode { paused: false, speed: 1.0, network: session.is_multiplayer() });
        let (title, replay, autosave) = (title.to_owned(), None, None);
        let mut play = Self {
            session, seats, table, acc: 0.0, speed: 1.0, paused: false, said: 0, resyncs: 0, banner: None, title, replay,
            autosave,
        };
        play.record();
        Ok(play)
    }

    /// Start the replay of this match, if it is to have one.
    fn record(&mut self) {
        self.replay = None;
        // the host's recording is also what spectators get
        let stream = self.session.is_host();
        let wanted = crate::options::on("replays") || (stream && crate::platform::get().replays().is_some());
        if self.session.is_replay() || !crate::replay::recording() || !wanted {
            return;
        }
        let mut names = self.session.player_names();
        names.extend(self.seats.iter().filter_map(|s| Some((s.player?, s.name.clone()))));
        let seat = |player: u8| (player, names.get(&player).cloned(), !names.contains_key(&player));
        let seats: Vec<SeatInfo> = (1..=self.session.running().players()).map(seat).collect();
        let network = self.session.is_multiplayer();
        match Recorder::start(self.session.running(), network, 0, &self.title, &seats, stream) {
            Ok(r) => self.replay = Some(r),
            Err(e) => log::warn!("no replay: {e:#}"),
        }
    }

    /// Every few minutes, as the player has set it, when playing alone.
    fn autosave(&mut self) {
        let minutes = crate::settings::get().autosave_minutes;
        if minutes == 0 || !matches!(self.session, Session::Local { .. }) {
            self.autosave = None;
            return;
        }
        let m = self.session.running();
        let period = minutes * 60_000 / m.tick_ms();
        let due = *self.autosave.get_or_insert(m.tick() + period);
        if m.tick() < due {
            return;
        }
        self.autosave = Some(m.tick() + period);
        let (m, crew) = (m.clone(), self.session.crew_memory());
        let path = savegame::path_for("autosave").with_extension(savegame::MATCH_EXT);
        std::thread::spawn(move || match savegame::save_match(&path, &m, &crew) {
            Ok(()) => {
                log::info!("autosaved {}", path.display());
                crate::platform::get().saved(&path);
            }
            Err(e) => log::warn!("autosave failed: {e:#}"),
        });
    }

    pub fn window_event(&mut self, event: &WindowEvent) {
        self.table.window_event(event);
    }

    pub fn device_event(&mut self, id: DeviceId, event: &DeviceEvent) {
        self.table.device_event(id, event);
    }

    /// The match alone, while nothing is drawn.
    pub fn advance(&mut self, ms: f32) {
        let ms = if self.paused { 0.0 } else { ms * self.speed };
        let rec = &mut self.replay;
        self.session.advance_with(ms, &mut self.acc, |m, orders| {
            if let Some(r) = rec {
                r.tick(orders, m);
            }
        });
        if let Some(r) = &mut self.replay {
            self.session.serve_spectators(r);
        }
        self.autosave();
        if self.session.resyncs() != self.resyncs {
            self.resyncs = self.session.resyncs();
            self.table.reset(self.session.running());
        }
    }

    /// Without drawing, for tests.
    pub fn run_ticks(&mut self, ticks: u32) {
        let ms = self.session.running().tick_ms() as f32;
        for _ in 0..ticks {
            self.session.advance(ms, &mut self.acc);
        }
    }

    /// One frame. What is left over in the answer is for the client.
    pub fn frame(&mut self, dt: f32, size: (u32, u32)) -> Vec<Out> {
        self.advance(dt * 1000.0);
        for (who, text) in &self.session.chat()[self.said.min(self.session.chat().len())..] {
            self.table.message(&format!("{who}: {text}"));
        }
        self.said = self.session.chat().len();
        let banner = self.session.banner();
        if banner != self.banner {
            self.table.banner(banner.as_deref());
            self.banner = banner;
        }
        let Some(m) = self.session.running_mut() else { return Vec::new() };
        let part = (self.acc / m.tick_ms() as f32).clamp(0.0, 1.0);
        let mut left = Vec::new();
        for out in self.table.frame(m, dt, part, size) {
            match out {
                Out::Order(player, order) => {
                    if self.seats.iter().any(|s| s.player == Some(player)) {
                        self.session.command(player, order);
                    }
                }
                Out::Say(text) => self.session.say(&text),
                Out::Pause(on) => self.pause(on),
                Out::Speed(speed) if !self.session.is_multiplayer() => {
                    self.speed = speed.clamp(0.25, 16.0);
                    self.tell_mode();
                }
                Out::Speed(_) => {}
                other => left.push(other),
            }
        }
        left
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32)) {
        self.table.render(gpu, target, size, self.session.running());
    }

    pub fn paused(&self) -> bool {
        self.paused || self.session.paused_by() != 0
    }

    /// In a network game for everybody.
    pub fn pause(&mut self, on: bool) {
        if self.session.is_multiplayer() {
            if on != (self.session.paused_by() != 0) {
                self.session.toggle_pause();
            }
        } else {
            self.paused = on;
        }
        self.tell_mode();
    }

    fn tell_mode(&mut self) {
        let mode = Mode { paused: self.paused(), speed: self.speed, network: self.session.is_multiplayer() };
        self.table.mode(mode);
    }

    pub fn mute(&mut self, on: bool) {
        self.table.mute(on);
    }

    pub fn message(&mut self, text: &str) {
        self.table.message(text);
    }

    /// Another match in place of the running one (a savegame).
    pub fn replace(&mut self, saved: savegame::Loaded) -> bool {
        if !self.session.replace(saved) {
            return false;
        }
        self.acc = 0.0;
        self.autosave = None;
        self.record();
        self.table.reset(self.session.running());
        true
    }
}

/// The people of this machine, as the session knows them.
fn local_seats(session: &Session) -> Vec<Seat> {
    let names = session.player_names();
    let own = crate::platform::get().player_name();
    let seat = |player: u8| Seat {
        player: (player > 0).then_some(player),
        name: names.get(&player).cloned().unwrap_or_else(|| own.clone()),
    };
    session.local_players().into_iter().map(seat).collect()
}
