//! Matches of the games that are not Settlers IV. Each of them has a crate
//! that draws it, reads the players' devices and gives their orders: a
//! [`Table`]. The client keeps the window, the match, the network and the
//! files, in a [`Play`]. (Settlers IV has its own, older [`crate::scene`].)

use crate::gpu::Gpu;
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
}

/// The match needs a table instead of the Settlers IV scene.
pub fn wanted(session: &Session) -> bool {
    session.running().games() != [GameId::S4]
}

impl Play {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, session: Session, seats: Vec<Seat>) -> Result<Self> {
        let seats = if seats.is_empty() { local_seats(&session) } else { seats };
        let mut table = open(gpu, format, session.running(), &seats)?;
        table.mode(Mode { paused: false, speed: 1.0, network: session.is_multiplayer() });
        Ok(Self { table, session, seats, acc: 0.0, speed: 1.0, paused: false, said: 0, resyncs: 0, banner: None })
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
        self.session.advance(ms, &mut self.acc);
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
    pub fn replace(&mut self, m: Match) -> bool {
        let Session::Local { game, pending, .. } = &mut self.session else { return false };
        **game = m;
        pending.clear();
        self.acc = 0.0;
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
