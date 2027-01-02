// SPDX-License-Identifier: GPL-3.0-or-later

//! Small worlds, and a table with simulated devices.
#![allow(dead_code)]

use std::path::PathBuf;
use wusel_formats_s2::terrain::Landscape;
use wusel_gpu::Gpu;
use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadAxis, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Found, Handle, Raw, Source, Unit};
use wusel_input::key::Key;
use wusel_play_s2::{Beside, Files, Heard, Options, Out, Seat, Table, Terrain, Who};
use wusel_s2::State;
use wusel_s2::animals::Species;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, FRAME_MS, Nation};
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Ground, LEVEL, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::notes::Note;
use wusel_s2::rng::Rng;
use wusel_s2::settings::{Options as Rules, Pace, PlayerSetup, Settings, StartWares};
use wusel_ui_s2::item::{Act, Item, Kind};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const SIZE: Size = Size::new(64, 64);
pub const HOMES: [Pt; 3] = [Pt { x: 12, y: 14 }, Pt { x: 40, y: 18 }, Pt { x: 28, y: 48 }];

/// The folders with the game's files, all of them.
pub fn folders() -> Vec<PathBuf> {
    let list = std::env::var_os("WUSEL_DATA_S2").unwrap_or_default();
    let all: Vec<_> = std::env::split_paths(&list).filter(|p| p.join("DATA").is_dir()).collect();
    if all.is_empty() {
        eprintln!("skipped: WUSEL_DATA_S2 names no folder of The Settlers II");
    }
    all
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

/// The folder with the files of Settlers III.
pub fn folder3() -> Option<PathBuf> {
    let list = std::env::var_os("WUSEL_DATA_S3").unwrap_or_default();
    std::env::split_paths(&list).find(|p| p.is_dir())
}

/// A graphics card, or a program that acts as one.
pub fn gpu() -> Option<Gpu> {
    Gpu::new(None, Gpu::instance(None)).inspect_err(|e| eprintln!("skipped: no graphics: {e:#}")).ok()
}

/// Meadow with nothing on it.
pub fn meadow() -> State {
    let land = Land::S2(S2Ground::flat(SIZE, Surface::MEADOW));
    let players = [Nation::Romans, Nation::Vikings, Nation::Japanese].map(PlayerSetup::human);
    let mut state = State::new(land, &players, Settings::default()).unwrap();
    state.start(&HOMES.map(Some)).unwrap();
    state
}

/// Hills, mountains with something in them, a lake, trees, stones, animals.
pub fn wild(seed: u64) -> State {
    wild_at(seed, Pace::default())
}

pub fn wild_at(seed: u64, pace: Pace) -> State {
    let mut dice = Rng::new(seed + 1);
    let mut any = |n: usize| dice.rand(n as u32) as usize;
    let mut land = S2Ground::flat(SIZE, Surface::MEADOW);
    for home in HOMES {
        for (dx, dy, radius, surface) in [(8, -4, 3, Surface::MOUNTAIN), (-8, 5, 2, Surface::WATER)] {
            let center = SIZE.wrap(home.x as i32 + dx, home.y as i32 + dy + any(3) as i32);
            for p in SIZE.around(center, radius) {
                land.set_around(p, surface);
            }
        }
    }
    use ResourceKind::*;
    for p in SIZE.points() {
        let kind = [Iron, Gold, Coal, Granite, Water, Fish][any(6)];
        land.set_resource(p, Resource::new(kind, 1 + any(6) as u8));
    }
    for _ in 0..60 {
        let top = SIZE.point(any(SIZE.count()));
        if HOMES.iter().all(|&home| SIZE.distance(home, top) > 4) {
            land.set_height(top, LEVEL + 1 + any(3) as u8);
        }
    }
    let nations = [Nation::Romans, Nation::Vikings, Nation::Japanese, Nation::Africans];
    let players = [0, 1, 2].map(|i| PlayerSetup::human(nations[(i + seed as usize) % nations.len()]));
    let options = Rules { pace, ..Rules::default() };
    let settings = Settings { seed, options, start_wares: StartWares::Alot, ..Settings::default() };
    let mut state = State::new(Land::S2(land), &players, settings).unwrap();
    state.start(&HOMES.map(Some)).unwrap();
    for _ in 0..300 {
        let p = SIZE.point(any(SIZE.count()));
        let near = HOMES.iter().any(|&home| SIZE.distance(home, p) < 5);
        if near || state.world.object(p).is_some() || state.world.is_water(p) {
            continue;
        }
        // Pineapples are only there grown up.
        let kind = any(9) as u8;
        state.plant_tree(p, kind, if kind == 5 { 3 } else { any(4) as u8 });
        if any(4) == 0 {
            use Species::*;
            state.spawn_animal(p, [Deer, Sheep, Duck, Fox, GreyRabbit, Stag][any(6)]);
        }
    }
    state
}

/// Somebody's fingers: a table, the match it plays, and simulated devices.
pub struct Desk {
    pub gpu: Gpu,
    pub state: State,
    pub table: Table,
    pub size: (u32, u32),
    pub notes: Vec<Note>,
    pub orders: Vec<(u8, Command)>,
    pub sounds: Vec<Heard>,
    /// Everything else.
    pub outs: Vec<Out>,
    /// The milliseconds of [`Desk::milliseconds`] in which this program was at work, not others.
    pub worked: f32,
    pictures: u32,
}

impl Desk {
    pub fn new(gpu: Gpu, s2: PathBuf, state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Self {
        Self::with(gpu, s2, None, state, seats, options, size)
    }

    /// A match of the first game, with nothing of the others.
    pub fn first(gpu: Gpu, s1: PathBuf, state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Self {
        let files = Files { s2: PathBuf::new(), more: Vec::new(), s3: None, s4: None, s1: Some(s1) };
        Self::of_files(gpu, files, state, seats, options, size)
    }

    /// With the folder of Settlers IV.
    pub fn with(
        gpu: Gpu,
        s2: PathBuf,
        s4: Option<PathBuf>,
        state: State,
        seats: &[Option<u8>],
        options: Options,
        size: (u32, u32),
    ) -> Self {
        Self::of_files(gpu, Files { s2, more: Vec::new(), s3: folder3(), s4, s1: None }, state, seats, options, size)
    }

    pub fn of_files(gpu: Gpu, files: Files, state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Self {
        let terrain = Terrain::guess(&state, Landscape::Greenland);
        let colors = [[16, 96, 255], [230, 30, 30], [240, 220, 40], [40, 200, 100]];
        let who = |i: usize| Who { name: format!("P{i}"), color: colors[i % 4], ping: None };
        let beside = Beside { terrain, who: (0..state.players.len()).map(who).collect(), among: None };
        let seat = |(i, &player): (usize, &Option<u8>)| Seat { player, name: format!("S{i}") };
        let seats = seats.iter().enumerate().map(seat).collect();
        let table = Table::new(&gpu, FORMAT, &files, &state, beside, seats, options).unwrap();
        let (notes, orders, sounds, outs) = Default::default();
        let mut desk = Self { gpu, state, table, size, notes, orders, sounds, outs, worked: 0.0, pictures: 0 };
        desk.frame();
        desk
    }

    /// One picture at 60 a second. The rules go on with every third.
    pub fn frame(&mut self) {
        self.pictures += 1;
        if self.pictures.is_multiple_of(3) {
            self.state.step();
            self.notes.extend(self.state.take_notes());
        }
        let part = (self.pictures % 3) as f32 / 3.0;
        let notes = std::mem::take(&mut self.notes);
        for out in self.table.frame(&self.state, &notes, 1.0 / 60.0, part, self.size) {
            match out {
                Out::Order { player, command } => {
                    if let Err(why) = self.state.command(player, &command) {
                        self.table.refused(player, &command, why);
                    }
                    self.orders.push((player, command));
                }
                Out::Sound(heard) => self.sounds.push(heard),
                other => self.outs.push(other),
            }
        }
        self.notes.extend(self.state.take_notes());
    }

    pub fn wait(&mut self, seconds: f32) {
        (0..(seconds * 60.0).ceil() as u32).for_each(|_| self.frame());
    }

    /// The picture, for errors and for whoever wants to look.
    pub fn draw(&mut self, name: &str) -> Vec<u8> {
        let folder = std::env::var_os("PLAY_S2_SHOTS").map(PathBuf::from);
        // Several checkouts may be tested at the same time.
        let begin = if folder.is_some() { "play-s2".to_owned() } else { format!("play-s2-{}", std::process::id()) };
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
        let (begun, before) = (std::time::Instant::now(), worked());
        self.table.render(&self.gpu, &target, self.size, &self.state);
        self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let all = begun.elapsed();
        self.worked = worked().zip(before).map_or(all, |(now, before)| now - before).as_secs_f32() * 1000.0;
        all.as_secs_f32() * 1000.0
    }

    // --- What people aim at ---

    pub fn at_node(&self, seat: usize, p: Pt) -> (f32, f32) {
        self.table.screen(seat, p)
    }

    /// Where the control is that does this, in the topmost window.
    pub fn at_control(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> (f32, f32) {
        let open = self.table.place(seat).ui.windows().last().copied();
        self.find_control(seat, wanted).unwrap_or_else(|| panic!("{open:?} has no such button"))
    }

    pub fn find_control(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> Option<(f32, f32)> {
        self.find_item(seat, |i| wanted(&i.act))
    }

    /// Where the button is that does this, among those that are always there.
    pub fn find_in_bar(&self, seat: usize, wanted: impl Fn(&Act) -> bool) -> Option<(f32, f32)> {
        let place = self.table.place(seat);
        let shared = self.table.shared();
        let bar = place.ui.bar(&shared.answers(&self.state, place.viewpoint(shared)));
        let (x, y) = bar.iter().find(|i| wanted(&i.act))?.at.center();
        let (scale, area) = (place.ui.scale() as f32, place.area);
        Some((area.x as f32 + (x as f32 + 0.5) * scale, area.y as f32 + (y as f32 + 0.5) * scale))
    }

    /// The field for a name in the topmost window.
    pub fn at_field(&self, seat: usize) -> (f32, f32) {
        self.find_item(seat, |i| matches!(i.kind, Kind::Edit { .. })).expect("no field")
    }

    fn find_item(&self, seat: usize, wanted: impl Fn(&Item) -> bool) -> Option<(f32, f32)> {
        let place = self.table.place(seat);
        let shared = self.table.shared();
        let shown = place.ui.shown(&shared.answers(&self.state, place.viewpoint(shared)));
        let window = shown.last()?;
        let mut items = window.placed.items.iter();
        let item = items.find(|i| i.is_live() && wanted(i))?;
        let (x, y) = item.at.moved(window.at.x, window.at.y).center();
        let scale = place.ui.scale() as f32;
        let area = place.area;
        Some((area.x as f32 + (x as f32 + 0.5) * scale, area.y as f32 + (y as f32 + 0.5) * scale))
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

    pub fn click(&mut self, at: (f32, f32)) {
        self.mouse(at);
        self.button(MouseButton::Left, true);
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

    /// While Shift, Ctrl or Alt is held.
    pub fn key_with(&mut self, held: Key, key: Key) {
        for (key, down) in [(held, true), (key, true), (key, false), (held, false)] {
            self.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch: None, down, repeat: false });
            self.frame();
        }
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
        self.wait(0.5);
    }

    // --- Controllers ---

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

    pub fn press(&mut self, n: u64, button: PadButton) {
        for down in [true, false] {
            let event = EventKind::Pad { button, down };
            self.table.input.devices.feed(Handle(Source::Fed, n), Raw::Event(event));
            self.frame();
        }
    }

    pub fn stick(&mut self, n: u64, (x, y): (f32, f32)) {
        for (axis, value) in [(PadAxis::LeftX, x), (PadAxis::LeftY, y)] {
            self.table.input.devices.feed(Handle(Source::Fed, n), Raw::Event(EventKind::Axis { axis, value }));
        }
        self.frame();
    }

    /// Moves the pointer with the left stick until it is at a node.
    pub fn steer(&mut self, seat: usize, n: u64, p: Pt) {
        for _ in 0..1200 {
            let place = self.table.place(seat);
            let node = place.node(self.table.shared());
            if (node.x, node.y) == (p.x, p.y) {
                self.stick(n, (0.0, 0.0));
                self.wait(0.2);
                let place = self.table.place(seat);
                let node = place.node(self.table.shared());
                if (node.x, node.y) == (p.x, p.y) {
                    return;
                }
                continue;
            }
            let (from, to) = (place.pointer, self.at_node(seat, p));
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let far = dx.hypot(dy).max(1.0);
            let push = (far / 150.0).clamp(0.35, 1.0);
            self.stick(n, (dx / far * push, dy / far * push));
        }
        panic!("the pointer does not get to {p:?}");
    }
}

/// How many game frames a second has.
pub const PER_SECOND: u32 = 1000 / FRAME_MS;

/// The first place near a headquarters for this building.
pub fn free_place(state: &State, player: u8, typ: BuildingType, from: u32) -> Pt {
    let home = state.players[player as usize].hq.unwrap();
    let size = state.world.size();
    let mut near = size.around(home, 9).filter(|&p| size.distance(home, p) >= from);
    near.find(|&p| state.may_build(player, typ, p).is_ok()).expect("no place for the building")
}

/// A new match of the first game, before the castle stands, if its files are there.
pub fn new_land() -> Option<(std::path::PathBuf, State)> {
    use wusel_formats_s1::map::World;
    use wusel_s2::first::Level;
    let folder = std::env::var_os("WUSEL_DATA_S1").map(std::path::PathBuf::from).filter(|p| p.is_dir());
    let Some(folder) = folder else {
        eprintln!("skipped: WUSEL_DATA_S1 names no folder of The Settlers");
        return None;
    };
    let world = World::from_path("8667715887436237-3.s1world".as_ref()).unwrap();
    let level = Some(Level { supplies: 20, growth: 20 });
    let party = PlayerSetup { first: level, ..PlayerSetup::human(Nation::Romans) };
    let options = wusel_s2::settings::Options { influence: true, ..Default::default() };
    let settings = Settings { exploration: wusel_s2::settings::Exploration::Disabled, options, ..Default::default() };
    let (none, usual) = Default::default();
    Some((folder, State::from_world(&world.map(), &[None], &[party], settings, &none, &usual).unwrap()))
}

/// How long this thread has been at work, without the time in which other programs had its place
/// (where the system tells).
fn worked() -> Option<std::time::Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(std::time::Duration::from_nanos(text.split(' ').next()?.parse().ok()?))
}
