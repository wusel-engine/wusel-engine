// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands at this screen: what `wusel-play-wl` shows and asks for, put
//! together with the client's match, settings and savegames.

use super::{Land, Mode, Out, Seat, Table};
use crate::gpu::Gpu;
use crate::options::on;
use crate::savegame;
use anyhow::{Context, Result, anyhow};
use std::collections::BTreeMap;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use wusel_formats::gfx::PLAYER_COLORS;
use wusel_match::chronicle::Number;
use wusel_match::{GameId, Match, Order, files};
use wusel_play_wl::options::{Drag, PadStyle};
use wusel_play_wl::table as play;
use wusel_play_wl::{self as wl, Beside, Count, Who};
use wusel_sound::speaker::Settings as Levels;
use wusel_sound::wl::{Speaker, Wanted, pieces};

pub struct Screen {
    table: play::Table,
    people: Vec<Seat>,
    /// The tick whose news were shown last.
    seen: u32,
    /// The minute of the last point of the curves.
    minute: Option<u32>,
    /// Only when there is a window.
    speaker: Option<Speaker>,
    /// Seconds until the volumes of the settings are looked at again.
    levels_in: f32,
}

/// The table alone.
pub(crate) fn open(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &Match,
    seats: &[Seat],
    names: &BTreeMap<u8, String>,
) -> Result<play::Table> {
    let state = m.wl().context("no match of Widelands")?;
    let own = files::widelands().map_err(|e| anyhow!(e))?;
    let who = (1..=m.players()).map(|p| who(m, p, names)).collect();
    let beside = Beside { files: own.files.clone(), texts: own.texts.clone(), who };
    let people = seats.iter().map(|s| wl::Seat { player: s.player, name: s.name.clone() }).collect();
    play::Table::new(gpu, format, state, beside, people, options())
}

impl Land for play::Table {
    fn sights(&self, m: &Match) -> Vec<[f32; 2]> {
        m.wl().map(|state| self.sights(state)).unwrap_or_default()
    }

    fn look(&mut self, m: &Match, center: [f32; 2], zoom: f32, dt: f32, part: f32, size: (u32, u32)) {
        if let Some(state) = m.wl() {
            self.show_land(center, zoom);
            self.frame(state, [], dt, part, size);
        }
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(state) = m.wl() {
            self.render(gpu, target, size, state);
        }
    }
}

impl Screen {
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        m: &Match,
        seats: &[Seat],
        names: &BTreeMap<u8, String>,
    ) -> Result<Self> {
        let table = open(gpu, format, m, seats, names)?;
        Ok(Self { table, people: seats.to_vec(), seen: m.tick(), minute: None, speaker: None, levels_in: 0.0 })
    }

    /// The volumes of the settings, for the speaker.
    fn levels(&mut self) {
        self.levels_in = 1.0;
        let Some(speaker) = &mut self.speaker else { return };
        let now = crate::settings::get().audio(Default::default());
        let levels = Levels { master: now.master, effects: now.fx, music: now.music, ..Default::default() };
        if speaker.settings() != levels {
            speaker.set_settings(levels);
        }
    }

    /// `None`: done here.
    fn translate(&mut self, out: wl::Out) -> Option<Out> {
        Some(match out {
            wl::Out::Order { player, order } => Out::Order(player, Order::Wl(order)),
            wl::Out::Say { seat, text, team } => {
                if team {
                    // everybody would read it
                    self.table.message(&tr!("chat-no-team"));
                    return None;
                }
                // several people at one screen have one line to the others
                match self.people.get(seat).filter(|_| self.people.len() > 1) {
                    Some(who) => Out::Say(format!("{}: {text}", who.name)),
                    None => Out::Say(text),
                }
            }
            wl::Out::Pause(on) => Out::Pause(on),
            wl::Out::Speed(speed) => Out::Speed(speed),
            wl::Out::Save => Out::Save(String::new()),
            wl::Out::Load => {
                let newest = savegame::list_matches().into_iter().find(|(_, head, _)| head.has(GameId::Wl));
                let Some((path, ..)) = newest else {
                    self.table.message(&tr!("no-saves"));
                    return None;
                };
                Out::Load(path)
            }
            wl::Out::Settings => Out::Settings,
            wl::Out::Fullscreen => Out::Fullscreen,
            wl::Out::Screenshot => Out::Screenshot,
            wl::Out::Leave => Out::Leave,
            wl::Out::Pointer { x, y } => Out::Pointer { x, y },
            wl::Out::Sound(h) => {
                if let Some(speaker) = &mut self.speaker {
                    speaker.play(Wanted {
                        name: &h.sound,
                        priority: h.priority,
                        several: h.several,
                        interface: h.interface,
                        gain: h.volume,
                        pan: (h.pan + 1.0) / 2.0,
                    });
                }
                return None;
            }
            wl::Out::Seat { seat, event } => {
                log::info!("seat {}: {event:?}", seat + 1);
                return None;
            }
        })
    }

    /// What the match remembers of everybody, for the general statistics.
    fn curves(&mut self, m: &Match) {
        let minute = (m.seconds() / 60) as u32;
        if self.minute.replace(minute) == Some(minute) {
            return;
        }
        let number = |count: &Count| match count {
            Count::Land => Number::Land,
            Count::Workers => Number::Settlers,
            Count::Buildings => Number::Buildings,
            Count::Wares => Number::Goods,
            Count::Kills => Number::Beaten,
            Count::Military => Number::Soldiers,
        };
        let line = |player, of| m.chronicle().curve(player, of).map(|(t, n)| (t as f32, n as f32)).collect();
        let everybody = |of: Number| (1..=m.players()).map(|p| line(p, of)).collect();
        self.table.client().curves = Count::ALL.iter().map(|c| everybody(number(c))).collect();
    }
}

impl Table for Screen {
    fn show_place(&mut self, x: u16, y: u16) {
        self.table.show_place(x, y);
    }

    fn hand_out(&mut self, seat: usize, device: &str) {
        self.table.hand_out(seat, device);
    }

    fn keep_to(&mut self, area: [u32; 4]) {
        self.table.keep_to(area);
    }

    fn attach(&mut self, music: bool, others: bool) {
        if let Ok(own) = files::widelands() {
            let files = own.files.clone();
            let read = move |name: &str| {
                let all = ["", "_?", "_??"].map(|n| files.numbered(&format!("{name}{n}.ogg")));
                let some = all.into_iter().find(|f| !f.is_empty()).unwrap_or_default();
                some.iter().filter_map(|f| files.read(f).ok()).collect()
            };
            let mut speaker = Speaker::new(Levels::default(), Box::new(read));
            speaker.load("sound/click");
            if let Some(folder) = files::folder(GameId::Wl).filter(|_| music) {
                speaker.music(pieces(&folder));
            }
            self.speaker = Some(speaker);
            self.levels();
        }
        self.table.set_controls(crate::home::controls::read());
        let pads = crate::settings::get().controller;
        self.table.set_devices(wusel_input::devices::Devices::open(wusel_input::devices::Options {
            pads,
            // a pointer for everybody who has a mouse (Settlers IV cannot)
            several_mice: self.people.len() > 1 && !others,
        }));
        let devices: Vec<String> = self.people.iter().map(|s| s.device.clone()).collect();
        self.table.expect(&devices, others);
    }

    fn watch(&mut self, _gpu: &Gpu, m: &Match, player: Option<u8>) {
        let (Some(state), Some(one)) = (m.wl(), self.people.first_mut()) else { return };
        one.player = player;
        self.table.set_seats(state, vec![wl::Seat { player, name: one.name.clone() }]);
    }

    fn window_event(&mut self, event: &WindowEvent) {
        self.table.window_event(event);
    }

    fn device_event(&mut self, id: DeviceId, event: &DeviceEvent) {
        self.table.device_event(id, event);
    }

    fn frame(&mut self, m: &Match, dt: f32, part: f32, size: (u32, u32)) -> Vec<Out> {
        let Some(state) = m.wl() else { return Vec::new() };
        for r in m.refused(self.seen) {
            self.table.refused(r.player, &tr!("order-refused"));
        }
        self.curves(m);
        self.levels_in -= dt;
        if self.levels_in <= 0.0 {
            self.levels();
        }
        if let Some(speaker) = &mut self.speaker {
            speaker.update();
        }
        let wanted = self.table.frame(state, m.wl_news(self.seen), dt, part, size);
        self.seen = m.tick();
        wanted.into_iter().filter_map(|o| self.translate(o)).collect()
    }

    fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), m: &Match) {
        if let Some(state) = m.wl() {
            self.table.render(gpu, target, size, state);
        }
    }

    fn reset(&mut self, m: &Match) {
        (self.seen, self.minute) = (m.tick(), None);
        if let Some(state) = m.wl() {
            self.table.reset(state);
        }
    }

    fn mode(&mut self, Mode { paused, speed, network, chat }: Mode) {
        self.table.mode(wl::Mode { paused, speed, network, chat });
    }

    fn message(&mut self, text: &str) {
        self.table.message(text);
    }

    fn banner(&mut self, text: Option<&str>) {
        self.table.banner(text);
    }

    fn mute(&mut self, on: bool) {
        if let Some(speaker) = &mut self.speaker {
            speaker.mute(on);
        }
        self.table.mute(on);
    }

    fn hides_pointer(&self) -> bool {
        self.table.hides_pointer()
    }

    fn is_typing(&self) -> bool {
        self.table.is_typing()
    }

    /// Which messages the people at this screen have read, by player.
    fn memory(&mut self) -> Vec<(u8, String)> {
        let mut players: Vec<u8> = self.people.iter().filter_map(|s| s.player).collect();
        players.sort();
        players.dedup();
        players.into_iter().filter_map(|p| Some((p, self.table.memory(p)?))).collect()
    }

    fn remember(&mut self, m: &Match, memory: &[(u8, String)]) {
        self.reset(m);
        for (player, text) in memory {
            self.table.remember(*player, text);
        }
    }
}

fn who(m: &Match, player: u8, names: &BTreeMap<u8, String>) -> Who {
    let computer = m.computer(player);
    let name = match (&computer, names.get(&player)) {
        (Some(c), _) => crate::computers::name(c),
        (None, Some(name)) => name.clone(),
        (None, None) => tr!("player-number", n = player.to_string().as_str()),
    };
    let color = PLAYER_COLORS[m.color(player) as usize % PLAYER_COLORS.len()];
    Who { name, color, computer: computer.is_some() }
}

/// What the active preset says about the interface.
fn options() -> wl::Options {
    wl::Options {
        // (the original zooms freely)
        drag: if on("drag_land") { Drag::Land } else { Drag::View },
        edge_scroll: on("edge_scroll"),
        scroll_speed: 300.0 + crate::settings::get().scroll_speed as f32 * 12.0,
        quick_orders: on("quick_orders"),
        button_hints: on("button_hints"),
        explain_refusals: on("explain_refusals"),
        rumble: on("rumble"),
        pad: if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse },
        ..wl::Options::vanilla()
    }
}
