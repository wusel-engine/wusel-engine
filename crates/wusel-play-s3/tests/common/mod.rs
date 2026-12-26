// SPDX-License-Identifier: GPL-3.0-or-later

//! A table with simulated devices, and the match it shows.
#![allow(dead_code)]

use std::path::PathBuf;
use wusel_formats_s3::contents::ui::player_color;
use wusel_gpu::Gpu;
use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadAxis, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Found, Handle, Raw, Source, Unit};
use wusel_input::key::Key;
use wusel_play_s3::table::FRAME_MS;
use wusel_play_s3::{Files, Guise, Options, Out, Seat, Table, Who};
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::notify::Notice;
use wusel_s3::state::State;
use wusel_ui_s3::item::Act;

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The folder with the game's files.
pub fn folder() -> Option<PathBuf> {
    let list = std::env::var_os("WUSEL_DATA_S3").unwrap_or_default();
    let found = std::env::split_paths(&list).find(|p| p.join("GFX").is_dir());
    if found.is_none() {
        eprintln!("skipped: WUSEL_DATA_S3 names no folder of The Settlers III");
    }
    found
}

/// The folder with the files of Settlers IV.
pub fn folder4() -> Option<PathBuf> {
    let list = std::env::var_os("WUSEL_DATA").unwrap_or_default();
    let found = std::env::split_paths(&list).find(|p| p.is_dir());
    if found.is_none() {
        eprintln!("skipped: WUSEL_DATA names no folder of The Settlers IV");
    }
    found
}

/// A graphics card, or a program that acts as one.
pub fn gpu() -> Option<Gpu> {
    Gpu::new(None, Gpu::instance(None)).inspect_err(|e| eprintln!("skipped: no graphics: {e:#}")).ok()
}

/// Somebody's fingers: a table, the match it plays, and simulated devices.
pub struct Desk {
    pub gpu: Gpu,
    pub state: State,
    pub table: Table,
    pub size: (u32, u32),
    pub news: Vec<Notice>,
    pub orders: Vec<(u8, Command)>,
    /// Orders the rules did not take.
    pub refused: usize,
    /// Everything else.
    pub outs: Vec<Out>,
    pictures: u32,
}

impl Desk {
    pub fn new(gpu: Gpu, folder: PathBuf, state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Self {
        Self::dressed(gpu, Files { s3: folder, s4: None }, state, seats, options, size, &[])
    }

    /// The same with players who look like tribes of Settlers IV.
    pub fn dressed(
        gpu: Gpu,
        files: Files,
        state: State,
        seats: &[Option<u8>],
        options: Options,
        size: (u32, u32),
        guises: &[Option<Guise>],
    ) -> Self {
        let guise = |i: usize| guises.get(i).copied().flatten();
        let who = |i: usize| Who { name: format!("P{i}"), color: player_color(i as u8), human: true, gone: false, guise: guise(i) };
        let who = (0..state.players.len()).map(who).collect();
        let seat = |(i, &player): (usize, &Option<u8>)| Seat { player, name: format!("S{i}") };
        let seats = seats.iter().enumerate().map(seat).collect();
        let table = Table::new(&gpu, FORMAT, &files, &state, who, seats, options).unwrap();
        let (news, orders, outs) = Default::default();
        let mut desk = Self { gpu, state, table, size, news, orders, refused: 0, outs, pictures: 0 };
        desk.frame();
        desk
    }

    /// One picture at 60 a second. The rules go on with every third.
    pub fn frame(&mut self) {
        self.pictures += 1;
        if self.pictures.is_multiple_of(3) {
            for _ in 0..2 {
                self.state.step();
            }
            self.news.extend(self.state.take_notices());
        }
        let part = (self.pictures % 3) as f32 / 3.0;
        let news = std::mem::take(&mut self.news);
        for out in self.table.frame(&self.state, &news, 1.0 / 60.0, part, self.size) {
            match out {
                Out::Order { player, command } => {
                    if let Err(why) = self.state.apply(player, &command) {
                        self.table.refused(player, &command, why);
                        self.refused += 1;
                    }
                    self.orders.push((player, command));
                }
                other => self.outs.push(other),
            }
        }
        self.news.extend(self.state.take_notices());
    }

    pub fn wait(&mut self, seconds: f32) {
        (0..(seconds * 60.0).ceil() as u32).for_each(|_| self.frame());
    }

    /// Time of the game passes with only a few pictures.
    pub fn play(&mut self, seconds: u32) {
        for _ in 0..seconds {
            for _ in 0..1000 / FRAME_MS * 2 {
                self.state.step();
            }
            self.news.extend(self.state.take_notices());
            self.frame();
        }
    }

    /// The picture, for errors and for whoever wants to look.
    pub fn draw(&mut self, name: &str) -> Vec<u8> {
        let folder = std::env::var_os("PLAY_S3_SHOTS").map(PathBuf::from);
        // Several checkouts may be tested at the same time.
        let begin = if folder.is_some() { "play-s3".to_owned() } else { format!("play-s3-{}", std::process::id()) };
        let path = folder.clone().unwrap_or_else(std::env::temp_dir).join(format!("{begin}-{name}.png"));
        let (table, state) = (&mut self.table, &self.state);
        wusel_gpu::shot::render_to_png(&self.gpu, FORMAT, self.size, &path, |target, w, h| {
            table.render(&self.gpu, target, (w, h), state);
        })
        .unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).unwrap();
        if folder.is_none() {
            std::fs::remove_file(&path).unwrap();
        }
        pixels
    }

    /// Milliseconds until a picture is drawn, without looking at it.
    pub fn milliseconds(&mut self) -> f32 {
        let (width, height) = self.size;
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        let begun = std::time::Instant::now();
        self.table.render(&self.gpu, &target, self.size, &self.state);
        self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        begun.elapsed().as_secs_f32() * 1000.0
    }

    // --- What people aim at ---

    pub fn at_point(&self, seat: usize, p: Pos) -> (f32, f32) {
        self.table.screen(seat, p)
    }

    pub fn has_control(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> bool {
        self.find_control(seat, wanted).is_some()
    }

    pub fn find_control(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> Option<(f32, f32)> {
        let place = self.table.place(seat);
        let shown = place.ui.shown(&place.me.answers(self.table.shared(), &self.state));
        let item = shown.items.iter().find(|i| i.is_live() && wanted(&i.act))?;
        let (x, y) = item.at.center();
        let scale = place.ui.scale() as f32;
        let area = place.area;
        Some((area.x as f32 + (x as f32 + 0.5) * scale, area.y as f32 + (y as f32 + 0.5) * scale))
    }

    /// Where the control is that does this, on the open page.
    pub fn at_control(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> (f32, f32) {
        let page = self.table.place(seat).ui.page();
        self.find_control(seat, wanted).unwrap_or_else(|| panic!("{page:?} has no such button"))
    }

    // --- Mouse ---

    pub fn mouse(&mut self, (x, y): (f32, f32)) {
        self.table.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
        self.frame();
    }

    pub fn button(&mut self, button: MouseButton, down: bool) {
        self.table.input.devices.window(MOUSE, EventKind::Button { button, down });
        self.frame();
    }

    pub fn click_with(&mut self, button: MouseButton, at: (f32, f32)) {
        self.mouse(at);
        self.button(button, true);
        self.button(button, false);
        // The second click of a double click means something else.
        self.wait(0.6);
    }

    pub fn click(&mut self, at: (f32, f32)) {
        self.click_with(MouseButton::Left, at);
    }

    /// A frame around something.
    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.mouse(from);
        self.button(MouseButton::Left, true);
        for i in 1..=10 {
            let part = i as f32 / 10.0;
            self.mouse((from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        }
        self.button(MouseButton::Left, false);
    }

    // --- Keyboard ---

    /// A key without a letter.
    pub fn key(&mut self, key: Key) {
        for down in [true, false] {
            self.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch: None, down, repeat: false });
            self.frame();
        }
    }

    /// A letter while Shift, Ctrl or Alt is held.
    pub fn key_with(&mut self, held: Key, key: Key) {
        let mut send = |key: Key, ch, down| {
            self.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: false });
            self.frame();
        };
        send(held, None, true);
        send(key, key.us_char(), true);
        send(key, key.us_char(), false);
        send(held, None, false);
    }

    /// A letter goes down or up.
    pub fn hold_key(&mut self, key: Key, down: bool) {
        self.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch: key.us_char(), down, repeat: false });
        self.frame();
    }

    // --- Fingers ---

    pub fn finger(&mut self, finger: u64, phase: TouchPhase, (x, y): (f32, f32)) {
        self.table.input.devices.window(TOUCH, EventKind::Touch { finger, phase, x, y });
        self.frame();
    }

    pub fn tap(&mut self, at: (f32, f32)) {
        self.finger(1, TouchPhase::Down, at);
        self.finger(1, TouchPhase::Up, at);
        // Not a double tap.
        self.wait(0.6);
    }

    // --- Controllers ---

    fn pad(&mut self, n: u64, event: EventKind) {
        self.table.input.devices.feed(Handle(Source::Fed, n), Raw::Event(event));
    }

    pub fn plug(&mut self, n: u64) {
        let unit = Unit::Port(format!("usb-{n}"));
        let found = Found { name: format!("pad {n}"), vendor: 0x45e, product: 0xb12, unit, order: n as u32, ..Found::default() };
        self.table.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
        self.frame();
    }

    pub fn unplug(&mut self, n: u64) {
        self.table.input.devices.feed(Handle(Source::Fed, n), Raw::Unplugged);
        self.frame();
    }

    pub fn hold(&mut self, n: u64, button: PadButton, down: bool) {
        self.pad(n, EventKind::Pad { button, down });
        self.frame();
    }

    pub fn press(&mut self, n: u64, button: PadButton) {
        self.hold(n, button, true);
        self.hold(n, button, false);
    }

    pub fn stick(&mut self, n: u64, (x, y): (f32, f32)) {
        for (axis, value) in [(PadAxis::LeftX, x), (PadAxis::LeftY, y)] {
            self.pad(n, EventKind::Axis { axis, value });
        }
        self.frame();
    }

    /// Moves the view with the right stick until `is_there`.
    pub fn look(&mut self, n: u64, (x, y): (f32, f32), is_there: impl Fn(&Self) -> bool) {
        for _ in 0..600 {
            let there = is_there(self);
            let (x, y) = if there { (0.0, 0.0) } else { (x, y) };
            for (axis, value) in [(PadAxis::RightX, x), (PadAxis::RightY, y)] {
                self.pad(n, EventKind::Axis { axis, value });
            }
            self.frame();
            if there {
                return;
            }
        }
        panic!("the view does not get there");
    }

    /// Moves the pointer with the left stick until it is close to a place that
    /// may move.
    #[track_caller]
    pub fn steer(&mut self, seat: usize, n: u64, near: f32, to: impl Fn(&Self) -> (f32, f32)) {
        let away = |desk: &Self| {
            let (from, to) = (desk.table.place(seat).pointer, to(desk));
            (to.0 - from.0, to.1 - from.1)
        };
        for _ in 0..1500 {
            let (dx, dy) = away(self);
            let far = dx.hypot(dy);
            if far > near {
                let push = (far / 150.0).clamp(0.35, 1.0);
                self.stick(n, (dx / far * push, dy / far * push));
                continue;
            }
            self.stick(n, (0.0, 0.0));
            self.wait(0.2);
            let (dx, dy) = away(self);
            if dx.hypot(dy) <= near {
                return;
            }
        }
        self.draw("lost");
        panic!("the pointer is at {:?} and does not get to {:?}", self.table.place(seat).pointer, to(self));
    }
}
