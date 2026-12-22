//! In-game chat and pause (multiplayer; pause also in single player).

use crate::session::Session;
use crate::text::{Align, TextRenderer};
use std::time::{Duration, Instant};
use winit::keyboard::{KeyCode, PhysicalKey};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ReplayButton {
    Back,
    Slower,
    Pause,
    Faster,
    Forward,
    /// Whose view: the whole map or a player's.
    View,
    /// Play on from here (opens the seat choice).
    PlayOn,
    /// Seat choice: a player's row (cycles who plays it).
    Seat(u8),
    /// Seat choice: start.
    Start,
    /// Seat choice: back to watching.
    Cancel,
}

/// How long a chat line stays on screen.
const SHOW: Duration = Duration::from_secs(15);

#[derive(Default)]
pub struct NetUi {
    /// Chat line being typed (Enter opens, Enter sends, Esc cancels).
    pub input: Option<String>,
    /// When each chat line arrived.
    times: Vec<Instant>,
    /// Single player pause.
    pub local_paused: bool,
    last_autosave: Option<Instant>,
    saving: Option<std::thread::JoinHandle<()>>,
    /// The replay viewer's seat choice was confirmed: play on (main.rs).
    pub play_on: bool,
    /// Achievements unlocked here (name), and when: shown for a while.
    pub toasts: Vec<(String, Instant)>,
}

/// Network games are saved this often (any player can host the save again).
const AUTOSAVE: Duration = Duration::from_secs(300);

impl NetUi {
    /// The replay viewer's buttons (game pixels), with what each does:
    /// along the bottom, and the seat choice in the middle while it is open.
    fn replay_buttons(v: &crate::replay::Viewer, w: u32, h: u32) -> Vec<(ReplayButton, [f32; 4])> {
        let (bw, bh, gap) = (96.0, 28.0, 6.0);
        let mut out = Vec::new();
        if let Some(seats) = &v.seats {
            let (rw, rh) = (360.0, 26.0);
            let x = (w as f32 - rw) / 2.0;
            let y0 = (h as f32 - (seats.len() as f32 + 3.0) * rh) / 2.0;
            for i in 0..seats.len() {
                out.push((ReplayButton::Seat(i as u8 + 1), [x, y0 + (i as f32 + 1.0) * rh, rw, rh - 2.0]));
            }
            let y = y0 + (seats.len() as f32 + 1.5) * rh;
            out.push((ReplayButton::Start, [x, y, rw / 2.0 - gap, bh]));
            out.push((ReplayButton::Cancel, [x + rw / 2.0 + gap, y, rw / 2.0 - gap, bh]));
            return out;
        }
        let all: &[ReplayButton] = if v.is_live() {
            &[ReplayButton::View]
        } else {
            &[
                ReplayButton::Back,
                ReplayButton::Slower,
                ReplayButton::Pause,
                ReplayButton::Faster,
                ReplayButton::Forward,
                ReplayButton::View,
                ReplayButton::PlayOn,
            ]
        };
        let total = all.len() as f32 * (bw + gap) - gap;
        let x0 = (w as f32 - total) / 2.0;
        let y = h as f32 - bh - 40.0;
        out.extend(all.iter().enumerate().map(|(i, b)| (*b, [x0 + i as f32 * (bw + gap), y, bw, bh])));
        out
    }

    fn replay_do(&mut self, v: &mut crate::replay::Viewer, b: ReplayButton) {
        match b {
            ReplayButton::Back => v.jump(-30),
            ReplayButton::Forward => v.jump(30),
            ReplayButton::Slower => v.slower(),
            ReplayButton::Faster => v.faster(),
            ReplayButton::Pause => {
                if v.ended {
                    v.restart();
                    v.paused = false;
                } else {
                    v.paused = !v.paused;
                }
            }
            ReplayButton::View => v.next_view(),
            ReplayButton::PlayOn => v.choose_seats(),
            ReplayButton::Seat(p) => v.cycle_seat(p),
            ReplayButton::Start => self.play_on = true,
            ReplayButton::Cancel => v.seats = None,
        }
    }

    /// A click or touch at game pixel (x, y): a replay button? Acts on it.
    pub fn replay_click(&mut self, session: &mut Session, x: f32, y: f32, view: (u32, u32)) -> bool {
        let Session::Replay(v) = session else { return false };
        for (b, r) in Self::replay_buttons(v, view.0, view.1) {
            if x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3] {
                self.replay_do(v, b);
                return true;
            }
        }
        false
    }

    /// Keyboard in game; returns true if the key was used here.
    pub fn key(&mut self, session: &mut Session, key: PhysicalKey, text: Option<&str>) -> bool {
        if let Session::Replay(v) = session {
            let b = match key {
                PhysicalKey::Code(KeyCode::Space | KeyCode::KeyP | KeyCode::Pause) => ReplayButton::Pause,
                PhysicalKey::Code(KeyCode::Equal | KeyCode::NumpadAdd | KeyCode::BracketRight) => ReplayButton::Faster,
                PhysicalKey::Code(KeyCode::Minus | KeyCode::NumpadSubtract | KeyCode::BracketLeft) => ReplayButton::Slower,
                PhysicalKey::Code(KeyCode::Comma | KeyCode::PageUp) => ReplayButton::Back,
                PhysicalKey::Code(KeyCode::Period | KeyCode::PageDown) => ReplayButton::Forward,
                PhysicalKey::Code(KeyCode::KeyV | KeyCode::Tab) => ReplayButton::View,
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if v.seats.is_some() => ReplayButton::Start,
                PhysicalKey::Code(KeyCode::Escape) if v.seats.is_some() => ReplayButton::Cancel,
                _ => return false,
            };
            self.replay_do(v, b);
            return true;
        }
        if let Some(line) = &mut self.input {
            match key {
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                    let line = std::mem::take(line);
                    self.input = None;
                    if !line.trim().is_empty() {
                        session.say(line.trim());
                    }
                }
                PhysicalKey::Code(KeyCode::Escape) => self.input = None,
                PhysicalKey::Code(KeyCode::Backspace) => {
                    line.pop();
                }
                _ => {
                    for c in text.unwrap_or("").chars() {
                        if !c.is_control() && line.len() < 120 {
                            line.push(c);
                        }
                    }
                }
            }
            return true;
        }
        match key {
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if session.chat_allowed() => {
                self.input = Some(String::new());
                true
            }
            PhysicalKey::Code(KeyCode::KeyP | KeyCode::Pause) => {
                if session.is_multiplayer() {
                    session.toggle_pause();
                } else {
                    self.local_paused = !self.local_paused;
                }
                true
            }
            _ => false,
        }
    }

    /// Save a network game every few minutes (in the background) to
    /// `saves/network/autosave.s4mp`.
    pub fn autosave(&mut self, session: &Session, texture_set: u32) {
        let Some(roster) = session.roster() else {
            return;
        };
        let due = self.last_autosave.get_or_insert_with(Instant::now);
        if due.elapsed() < AUTOSAVE || self.saving.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        self.last_autosave = Some(Instant::now());
        let (game, crew) = (session.running().clone(), session.crew_memory());
        self.saving = Some(std::thread::spawn(move || {
            let path = crate::savegame::network_dir().join("autosave.s4mp");
            match crate::savegame::save_network(&path, &game, &crew, texture_set, &roster) {
                Ok(()) => log::info!("autosaved {}", path.display()),
                Err(e) => log::warn!("autosave failed: {e:#}"),
            }
        }));
    }

    /// Whether a single player game is paused (the scene skips advancing).
    pub fn paused(&self, session: &Session) -> bool {
        self.local_paused && !session.is_multiplayer()
    }

    /// Chat lines and the input line, top centre.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        session: &Session,
        text: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut crate::sprite::Atlas,
        batch: &mut crate::sprite::Batch,
        w: u32,
        h: u32,
    ) {
        let chat = session.chat();
        while self.times.len() < chat.len() {
            self.times.push(Instant::now());
        }
        let open = self.input.is_some();
        let lines: Vec<String> = chat
            .iter()
            .zip(&self.times)
            .filter(|(_, t)| open || t.elapsed() < SHOW)
            .map(|((from, msg), _)| format!("{from}: {msg}"))
            .collect();
        let (x, y0) = (280.0, 12.0);
        let mut y = y0;
        for l in lines.iter().rev().take(6).rev() {
            text.draw(
                device,
                queue,
                atlas,
                batch,
                l,
                9,
                [x, y, w as f32 - x - 20.0, 20.0],
                Align::Left,
                true,
                false,
            );
            y += 20.0;
        }
        if let Some(line) = &self.input {
            let s = tr!("chat-say", line = line.as_str()) + "_";
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &s,
                9,
                [x, y, w as f32 - x - 20.0, 22.0],
                Align::Left,
                true,
                false,
            );
        }
        // achievements just unlocked
        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_secs(6));
        for (i, (name, _)) in self.toasts.iter().enumerate() {
            let line = tr!("achievement-unlocked", name = name.as_str());
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &line,
                1,
                [0.0, h as f32 * 0.12 + i as f32 * 30.0, w as f32, 30.0],
                Align::Center,
                true,
                false,
            );
        }
        if let Session::Replay(v) = session {
            let (pos, len) = v.time();
            let speed = crate::replay::SPEEDS[v.speed];
            let speed = if speed < 1.0 { "½×".to_string() } else { format!("{speed}×") };
            let state = if v.ended {
                tr!("replay-ended")
            } else if v.paused {
                tr!("replay-paused")
            } else {
                speed.clone()
            };
            let view = match v.view {
                0 => tr!("replay-view-all"),
                p => tr!("net-player", player = p as u32),
            };
            let line = if v.is_live() {
                let gone = v.ended.then(|| tr!("watch-ended"));
                tr!(
                    "watch-status",
                    map = v.map.as_str(),
                    time = crate::replay::clock(pos).as_str(),
                    view = view.as_str()
                ) + &gone.map(|g| format!(" — {g}")).unwrap_or_default()
            } else {
                tr!(
                    "replay-status",
                    map = v.map.as_str(),
                    time = crate::replay::clock(pos).as_str(),
                    length = crate::replay::clock(len).as_str(),
                    state = state.as_str()
                ) + &format!(" — {view}")
            };
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &line,
                1,
                [0.0, h as f32 - 108.0, w as f32, 30.0],
                Align::Center,
                true,
                false,
            );
            let buttons = Self::replay_buttons(v, w, h);
            if let (Some(_), Some((_, first))) = (&v.seats, buttons.first()) {
                let r = [first[0], first[1] - first[3] - 2.0, first[2], first[3]];
                text.draw(device, queue, atlas, batch, &tr!("resume-title"), 1, r, Align::Center, true, false);
            }
            for (b, r) in buttons {
                let label = match b {
                    ReplayButton::Back => tr!("replay-back"),
                    ReplayButton::Forward => tr!("replay-forward"),
                    ReplayButton::Slower => tr!("replay-slower"),
                    ReplayButton::Faster => tr!("replay-faster"),
                    ReplayButton::Pause if v.ended => tr!("replay-again"),
                    ReplayButton::Pause if v.paused => tr!("replay-play"),
                    ReplayButton::Pause => tr!("replay-pause"),
                    ReplayButton::View => tr!("replay-view"),
                    ReplayButton::PlayOn => tr!("replay-play-on"),
                    ReplayButton::Seat(p) => {
                        let who = match v.seats.as_ref().and_then(|s| s.get(p as usize - 1)) {
                            Some(crate::replay::SeatChoice::Me) => tr!("resume-me"),
                            Some(crate::replay::SeatChoice::Ai) => tr!("resume-ai"),
                            Some(crate::replay::SeatChoice::Open) => tr!("resume-open"),
                            _ => tr!("resume-idle"),
                        };
                        format!("{}: {who}", tr!("net-player", player = p as u32))
                    }
                    ReplayButton::Start => {
                        if v.seats.as_ref().is_some_and(|s| s.contains(&crate::replay::SeatChoice::Open)) {
                            tr!("resume-host")
                        } else {
                            tr!("resume-start")
                        }
                    }
                    ReplayButton::Cancel => tr!("resume-cancel"),
                };
                text.draw(device, queue, atlas, batch, &format!("[ {label} ]"), 7, r, Align::Center, true, false);
            }
            return;
        }
        if self.paused(session) {
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &tr!("game-paused"),
                1,
                [0.0, h as f32 * 0.2, w as f32, 30.0],
                Align::Center,
                true,
                false,
            );
        }
    }
}
