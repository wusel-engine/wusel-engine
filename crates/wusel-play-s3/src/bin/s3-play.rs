// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays a match of The Settlers III on this machine, or draws pictures of one
//! without a window.
//!
//! ```text
//! s3-play --map "Map/SINGLE/Italy.map" --opening --ticks 24000 --shot out.png
//! s3-play --map meadow:256x256 --war 200 --window
//! ```
//!
//! The game's folder comes from `WUSEL_DATA_S3` or `--data`. The map is looked
//! up there; `--map meadow:256x256` is an invented one of any size.
//!
//! - `--ticks N`: game frames before the first picture, 20 are a second
//! - `--opening`: all players build a settlement, one house after the other
//! - `--war N`: everybody gets N soldiers and sends them to the others
//! - `--siege N`: everybody has N machines at a tower of the others
//! - `--seats N`: people at the screen, for the players in turn
//! - `--players N`: fewer players than the map has places for
//! - `--people roman,egyptian,asian,amazon`: instead of those of the map
//! - `--guise roman,viking,mayan,trojan,own`: how the players look, one after another, with the
//!   pictures of Settlers IV (its folder: `WUSEL_DATA` or `--data4`)
//! - `--look buildings,settlers,goods,nature,ground`: these with the pictures of Settlers IV for
//!   everybody
//! - `--watch`: the first seat sees everything and plays nobody
//! - `--no-fog`: everybody sees everything
//! - `--shot FILE`, `--size WxH`, `--zoom Z`, `--center X,Y` (a point) or
//!   `--center battle`: where soldiers fight
//! - `--frames DIR --every N --count C`: a picture every N game frames
//! - `--preset vanilla|plus|recommended`, `--language en|de|fr|...`
//! - `--open PAGE`: food, military, stock, tools, shares, transport,
//!   population, jobs, army, output, players, system, map, quit, saves,
//!   settings, message; or `build:lumberjack` for placing something,
//!   `soldiers` for selecting all, `house:tower` for a building's page,
//!   `large-map` (twice for the largest)
//! - `--live`: the small map is always up to date
//! - `--device mouse|pad|touch`: what the people play with
//! - `--bench N`: measures N pictures
//! - `--window`: a real window

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wusel_formats_s3::contents::ui::player_color;
use wusel_formats_s3::map::MapFile;
use wusel_gpu::Gpu;
use wusel_input::device::{EventKind, MOUSE, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Devices, Found, Handle, Raw, Source, Unit};
use wusel_looks::equals::Tribe;
use wusel_play_s3::options::{Language, Style};
use wusel_play_s3::table::FRAME_MS;
use wusel_play_s3::trial::{self, Builders};
use wusel_play_s3::{Files, Mode, Options, Out, Seat, Table, Who};
use wusel_s3::battle;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{Action, BuildingKind, People};
use wusel_s3::load::{Setup, start};
use wusel_s3::notify::Notice;
use wusel_s3::state::{Options as Rules, State};
use wusel_ui_s3::pages::Page;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Args {
    data: PathBuf,
    map: String,
    ticks: u32,
    opening: bool,
    war: usize,
    siege: usize,
    seats: usize,
    players: Option<usize>,
    people: Vec<People>,
    watch: bool,
    fog: bool,
    shot: Option<PathBuf>,
    size: (u32, u32),
    zoom: Option<f32>,
    center: Option<(u16, u16)>,
    battle: bool,
    frames: Option<PathBuf>,
    every: u32,
    count: u32,
    options: Options,
    /// Tribes of Settlers IV for the players, one after another.
    guise: Vec<Option<Tribe>>,
    data4: Option<PathBuf>,
    open: Vec<String>,
    device: String,
    bench: u32,
    live: bool,
    window: bool,
}

fn pair<T: std::str::FromStr>(text: &str, by: char) -> Result<(T, T)> {
    let both = text.split_once(by).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    both.with_context(|| format!("not two numbers: {text}"))
}

fn first_folder(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).and_then(|v| std::env::split_paths(&v).next())
}

fn tribe(name: &str) -> Result<Option<Tribe>> {
    Ok(Some(match name {
        "roman" => Tribe::Roman,
        "viking" => Tribe::Viking,
        "mayan" => Tribe::Mayan,
        "trojan" => Tribe::Trojan,
        "own" => return Ok(None),
        other => bail!("no such tribe: {other}"),
    }))
}

fn people(name: &str) -> Result<People> {
    Ok(match name {
        "roman" => People::Roman,
        "egyptian" => People::Egyptian,
        "asian" => People::Asian,
        "amazon" => People::Amazon,
        "viking" => People::Viking,
        "mayan" => People::Mayan,
        "trojan" => People::Trojan,
        "roman4" => People::RomanFour,
        other => bail!("no such people: {other}"),
    })
}

fn args() -> Result<Args> {
    let mut a = Args {
        data: first_folder("WUSEL_DATA_S3").unwrap_or_default(),
        map: String::new(),
        ticks: 0,
        opening: false,
        war: 0,
        siege: 0,
        seats: 1,
        players: None,
        people: Vec::new(),
        watch: false,
        fog: true,
        shot: None,
        size: (1920, 1080),
        zoom: None,
        center: None,
        battle: false,
        frames: None,
        every: 1,
        count: 100,
        options: Options::recommended(),
        guise: Vec::new(),
        data4: first_folder("WUSEL_DATA"),
        open: Vec::new(),
        device: "mouse".into(),
        bench: 0,
        live: false,
        window: false,
    };
    let mut language = Language::English;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--data" => a.data = value()?.into(),
            "--map" => a.map = value()?,
            "--ticks" => a.ticks = value()?.parse()?,
            "--opening" => a.opening = true,
            "--war" => a.war = value()?.parse()?,
            "--siege" => a.siege = value()?.parse()?,
            "--seats" => a.seats = value()?.parse()?,
            "--players" => a.players = Some(value()?.parse()?),
            "--people" => a.people = value()?.split(',').map(people).collect::<Result<_>>()?,
            "--watch" => a.watch = true,
            "--no-fog" => a.fog = false,
            "--live" => a.live = true,
            "--shot" => a.shot = Some(value()?.into()),
            "--size" => a.size = pair(&value()?, 'x')?,
            "--zoom" => a.zoom = Some(value()?.parse()?),
            "--center" => {
                let at = value()?;
                a.battle = at == "battle";
                a.center = if a.battle { None } else { Some(pair(&at, ',')?) };
            }
            "--frames" => a.frames = Some(value()?.into()),
            "--every" => a.every = value()?.parse::<u32>()?.max(1),
            "--count" => a.count = value()?.parse()?,
            "--preset" => {
                a.options = match value()?.as_str() {
                    "vanilla" => Options::vanilla(),
                    "plus" | "vanilla-plus" | "classic" => Options::vanilla_plus(),
                    "recommended" | "modern" => Options::recommended(),
                    other => bail!("no such preset: {other}"),
                }
            }
            "--language" => {
                language = match value()?.as_str() {
                    "en" => Language::English,
                    "de" => Language::German,
                    "fr" => Language::French,
                    "it" => Language::Italian,
                    "pl" => Language::Polish,
                    "es" => Language::Spanish,
                    "ko" => Language::Korean,
                    "ja" => Language::Japanese,
                    other => bail!("no texts in {other}"),
                }
            }
            "--guise" => a.guise = value()?.split(',').map(tribe).collect::<Result<_>>()?,
            "--data4" => a.data4 = Some(value()?.into()),
            "--look" => {
                for name in value()?.split(',') {
                    let group = ["buildings", "settlers", "goods", "nature", "ground"].iter().position(|g| *g == name);
                    a.options.styles[group.with_context(|| format!("no such group: {name}"))?] = Style::SettlersFour;
                }
            }
            "--open" => a.open.push(value()?),
            "--device" => a.device = value()?,
            "--bench" => a.bench = value()?.parse()?,
            "--window" => a.window = true,
            _ => bail!("unknown option {arg}"),
        }
    }
    if a.map.is_empty() {
        bail!("--map FILE is missing");
    }
    a.options.language = language;
    Ok(a)
}

/// A file below a folder, whatever the case of its letters.
fn resolve(folder: &Path, name: &str) -> PathBuf {
    let mut path = folder.to_path_buf();
    for part in Path::new(name).components() {
        let wanted = part.as_os_str().to_string_lossy();
        let same = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().eq_ignore_ascii_case(&wanted);
        let found = std::fs::read_dir(&path).ok().and_then(|d| d.flatten().find(same));
        path = found.map_or_else(|| path.join(part), |e| e.path());
    }
    path
}

fn world(a: &Args) -> Result<State> {
    let rules = Rules { fog: a.fog, ..Rules::default() };
    if let Some(size) = a.map.strip_prefix("meadow:") {
        let all = People::NATIVE;
        let all = if a.people.is_empty() { &all[..] } else { &a.people };
        // Somebody to look at, for each seat, and an enemy.
        let count = a.players.unwrap_or(a.people.len().max(a.seats).max(2));
        let peoples: Vec<People> = all.iter().copied().cycle().take(count.clamp(1, wusel_s3::player::MAX_PLAYERS)).collect();
        return Ok(trial::meadow(pair(size, 'x')?, &peoples, rules));
    }
    let path = resolve(&a.data, &a.map);
    let path = if path.exists() { path } else { PathBuf::from(&a.map) };
    let map = MapFile::open(&path).with_context(|| path.display().to_string())?;
    let mut setup = Setup { options: rules, seed: 1, mission: false, ..Setup::of_map(&map)? };
    let places = setup.seats.len();
    setup.seats.truncate(a.players.unwrap_or(places).clamp(1, places.max(1)));
    for (i, seat) in setup.seats.iter_mut().enumerate() {
        if let (Some(seat), Some(&people)) = (seat, a.people.get(i % a.people.len().max(1))) {
            seat.people = people;
        }
    }
    let (state, left_out) = start(&map, &setup)?;
    if !left_out.is_empty() {
        println!("{} things of the map have no place", left_out.len());
    }
    Ok(state)
}

/// A match on one machine: the rules, and how time passes.
struct Match {
    state: State,
    /// Milliseconds of the running game frame.
    within: f32,
    mode: Mode,
    news: Vec<Notice>,
    /// Players who go on building by themselves.
    builders: Option<Builders>,
}

impl Match {
    fn step(&mut self) {
        // A game frame is two steps of the rules.
        for _ in 0..2 {
            if let Some(b) = &mut self.builders {
                b.go_on(&mut self.state);
            }
            self.state.step();
        }
        self.news.extend(self.state.take_notices());
    }

    /// Lets real time pass.
    fn pass(&mut self, dt: f32) {
        if self.mode.paused {
            return;
        }
        self.within += dt * 1000.0 * self.mode.speed;
        // A slow machine plays slower and does not freeze.
        for _ in 0..20 {
            if self.within < FRAME_MS as f32 {
                break;
            }
            self.within -= FRAME_MS as f32;
            self.step();
        }
        self.within = self.within.min(FRAME_MS as f32);
    }

    fn part(&self) -> f32 {
        self.within / FRAME_MS as f32
    }
}

struct Play {
    game: Match,
    table: Table,
}

impl Play {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat, a: &Args) -> Result<Self> {
        let mut state = world(a)?;
        let builders = (a.opening || a.war > 0).then(|| Builders::new(&mut state, a.war));
        if a.siege > 0 {
            battle::besiege(&mut state, a.siege);
        }
        let count = state.players.len();
        let who = (0..count).map(|i| Who {
            name: format!("Player {}", i + 1),
            color: player_color(i as u8),
            human: i < a.seats,
            gone: false,
            guise: a.guise.get(i % a.guise.len().max(1)).copied().flatten(),
        });
        let seats = (0..a.seats.max(1)).map(|i| Seat {
            player: (!a.watch || i > 0).then_some((i % count) as u8),
            name: format!("Player {}", i + 1),
        });
        let files = Files { s3: a.data.clone(), s4: a.data4.clone() };
        let table = Table::new(gpu, format, &files, &state, who.collect(), seats.collect(), a.options.clone())?;
        let mut play = Self { game: Match { state, within: 0.0, mode: Mode::default(), news: Vec::new(), builders }, table };
        let begin = Instant::now();
        for i in 0..a.ticks {
            play.game.step();
            // The messages and what the players have seen are the table's.
            if i % 20 == 19 {
                play.frame(0.0, a.size);
            }
        }
        if a.ticks > 0 {
            println!("{} game frames in {:.1?}", a.ticks, begin.elapsed());
        }
        Ok(play)
    }

    /// One picture's worth of time. `true`: the player wants to leave.
    fn frame(&mut self, dt: f32, size: (u32, u32)) -> bool {
        self.game.pass(dt);
        let news = std::mem::take(&mut self.game.news);
        self.table.mode(self.game.mode);
        let mut leave = false;
        for out in self.table.frame(&self.game.state, &news, dt, self.game.part(), size) {
            match out {
                Out::Order { player, command } => {
                    if let Err(why) = self.game.state.apply(player, &command) {
                        self.table.refused(player, &command, why);
                    }
                }
                Out::Pause(on) => self.game.mode.paused = on,
                Out::Speed(speed) => self.game.mode.speed = speed,
                Out::Say { seat, text, .. } => {
                    let player = self.table.seats().nth(seat).and_then(|s| s.player);
                    self.table.chat(player, &text, &[]);
                }
                Out::Leave => leave = true,
                _ => {}
            }
        }
        // News of the orders come with the next picture.
        self.game.news.extend(self.game.state.take_notices());
        leave
    }

    /// Everybody sits down with the device from the command line.
    fn sit(&mut self, a: &Args) {
        let seats = self.table.seats().count();
        let areas: Vec<_> = (0..seats).map(|i| self.table.place(i).area).collect();
        for (i, area) in areas.into_iter().enumerate() {
            let (x, y) = ((area.x + area.w * 3 / 5) as f32, (area.y + area.h * 3 / 5) as f32);
            let several = seats > 1 && a.device == "mouse";
            let devices = &mut self.table.input.devices;
            match a.device.as_str() {
                "touch" if seats == 1 => {
                    for phase in [TouchPhase::Down, TouchPhase::Cancel] {
                        devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x, y });
                    }
                }
                "mouse" if !several => devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 }),
                _ => {
                    let handle = Handle(Source::Fed, i as u64);
                    let found = Found {
                        name: format!("pad {i}"),
                        vendor: 0x45e,
                        product: 0xb12,
                        unit: Unit::Port(format!("usb-{i}")),
                        order: i as u32,
                        ..Found::default()
                    };
                    devices.feed(handle, Raw::Plugged(found));
                    for down in [true, false] {
                        devices.feed(handle, Raw::Event(EventKind::Pad { button: PadButton::Menu, down }));
                    }
                }
            }
            self.frame(0.0, a.size);
            // The first press only sat somebody down, or opened something.
            self.table.place_mut(i).ui.close_all();
        }
        // The panel makes room for what fits the device.
        self.frame(0.0, a.size);
        self.game.mode = Mode::default();
    }

    /// Where most soldiers fight.
    fn battle(&self) -> Option<Pos> {
        let fights = |m: &&wusel_s3::movable::Movable| m.kind.is_soldier() && m.visible && m.action == Action::Action1;
        let all: Vec<Pos> = self.game.state.movables.iter().filter(fights).map(|m| m.pos).collect();
        let near = |p: &Pos| all.iter().filter(|q| q.distance(*p) < 15).count();
        all.iter().copied().max_by_key(near)
    }

    /// What the command line wants to see.
    fn arrange(&mut self, a: &Args) -> Result<()> {
        self.table.client().live_map = a.live;
        let battle = self.battle().filter(|_| a.battle);
        for i in 0..self.table.seats().count() {
            let place = self.table.place_mut(i);
            if let Some(zoom) = a.zoom {
                place.me.eye.zoom = zoom;
            }
            if let Some(center) = a.center.or(battle.map(|p| (p.x as u16, p.y as u16))) {
                place.me.eye.look_at(center);
            }
        }
        for i in 0..self.table.seats().count() {
            for name in &a.open {
                open(&mut self.table, &self.game.state, i, name)?;
            }
        }
        Ok(())
    }
}

/// Opens a page, or does something else that is good to see in a picture.
fn open(table: &mut Table, state: &State, seat: usize, name: &str) -> Result<()> {
    let kind = |name: &str| BuildingKind::ALL.iter().copied().find(|k| k.name().eq_ignore_ascii_case(name));
    if let Some(name) = name.strip_prefix("build:") {
        let kind = kind(name).with_context(|| format!("no such building: {name}"))?;
        table.begin_building(state, seat, kind);
        return Ok(());
    }
    if let Some(name) = name.strip_prefix("house:") {
        let kind = kind(name).with_context(|| format!("no such building: {name}"))?;
        let place = table.place_mut(seat);
        let own = state.buildings.iter().find(|b| Some(b.player) == place.me.seat.player && b.kind == kind);
        if let Some(b) = own {
            place.me.selection.choose_building(b.id);
            place.me.eye.jump((b.pos.x as u16, b.pos.y as u16));
        }
        return Ok(());
    }
    if name == "large-map" {
        table.enlarge_map(state, seat);
        return Ok(());
    }
    if name == "soldiers" {
        let place = table.place_mut(seat);
        let own = |m: &&wusel_s3::movable::Movable| Some(m.player) == place.me.seat.player && m.kind.is_soldier();
        let ids = state.movables.iter().filter(own).filter(|m| m.visible).map(|m| m.id).collect();
        place.me.selection.choose(state, ids, false);
        return Ok(());
    }
    let page = match name {
        "resources" => Page::Build(0),
        "food" => Page::Build(1),
        "military" => Page::Build(2),
        "others" => Page::Build(3),
        "stock" => Page::Stock,
        "tools" => Page::Tools,
        "shares" => Page::Shares,
        "transport" => Page::Transport,
        "population" => Page::Population,
        "jobs" => Page::Jobs,
        "army" => Page::Army,
        "output" => Page::Output,
        "players" => Page::Players,
        "system" => Page::System,
        "map" => Page::Map,
        "quit" => Page::Quit,
        "saves" => Page::Saves,
        "settings" => Page::Settings,
        "letters" => Page::Letters,
        "message" => {
            let place = table.place(seat);
            let last = table.shared().letters(place.me.seat.player).list().len() as u32;
            table.place_mut(seat).ui.show_message(last);
            return Ok(());
        }
        other => bail!("no such page: {other}"),
    };
    table.place_mut(seat).show(page);
    Ok(())
}

fn shoot(gpu: &Gpu, play: &mut Play, size: (u32, u32), path: &Path) -> Result<()> {
    if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    wusel_gpu::shot::render_to_png(gpu, FORMAT, size, path, |target, w, h| {
        play.table.render(gpu, target, (w, h), &play.game.state);
    })
}

fn offscreen(a: &Args) -> Result<()> {
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let mut play = Play::new(&gpu, FORMAT, a)?;
    play.frame(0.0, a.size);
    play.sit(a);
    play.arrange(a)?;
    play.frame(0.0, a.size);
    if let Some(path) = &a.shot {
        // Half way between two game frames, as most pictures of a match are.
        play.frame(0.025, a.size);
        shoot(&gpu, &mut play, a.size, path)?;
        println!("{}", path.display());
    }
    if let Some(folder) = &a.frames {
        for i in 0..a.count {
            for _ in 0..a.every {
                play.frame(FRAME_MS as f32 / 1000.0, a.size);
            }
            shoot(&gpu, &mut play, a.size, &folder.join(format!("{i:05}.png")))?;
        }
        println!("{} pictures in {}", a.count, folder.display());
    }
    if a.bench > 0 {
        bench(&gpu, &mut play, a)?;
    }
    Ok(())
}

/// The time this thread has really worked: other programs do not count.
fn worked() -> Option<Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    text.split(' ').next()?.parse().ok().map(Duration::from_nanos)
}

/// What a picture costs, while all views move over the map.
fn bench(gpu: &Gpu, play: &mut Play, a: &Args) -> Result<()> {
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: a.size.0, height: a.size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&Default::default());
    let mut times: [Vec<Duration>; 5] = Default::default();
    let seats = play.table.seats().count();
    const WARM: u32 = 30;
    for i in 0..a.bench + WARM {
        let dt = 1.0 / 60.0;
        play.game.pass(dt);
        let (start, before) = (Instant::now(), worked().unwrap_or_default());
        let news = std::mem::take(&mut play.game.news);
        play.table.frame(&play.game.state, &news, dt, play.game.part(), a.size);
        let (thought, between) = (start.elapsed(), worked().unwrap_or_default());
        play.table.render(gpu, &target, a.size, &play.game.state);
        let (drawn, after) = (start.elapsed(), worked().unwrap_or_default());
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        if i >= WARM {
            let one = [thought, drawn - thought, start.elapsed(), between - before, after - between];
            for (list, time) in times.iter_mut().zip(one) {
                list.push(time);
            }
        }
        for seat in 0..seats {
            let by = [4.0, if i / 60 % 2 == 0 { 2.0 } else { -2.0 }];
            play.table.place_mut(seat).me.eye.scroll(by);
        }
    }
    println!("{}, {} views, {}x{}", gpu.name, seats, a.size.0, a.size.1);
    let names = ["frame", "render", "with the graphics card", "frame, work", "render, work"];
    for (name, list) in names.iter().zip(&mut times) {
        list.sort();
        let at = |part: usize| list[(list.len() - 1) * part / 100];
        // The kernel counts work in steps of up to a millisecond: only the
        // average of many pictures is exact.
        let mean = list.iter().sum::<Duration>() / list.len() as u32;
        println!("{name}: average {mean:.2?}, median {:.2?}, 95 % {:.2?}, slowest {:.2?}", at(50), at(95), at(100));
    }
    let (sprites, pictures) = play.table.statistics();
    println!("{sprites} sprites in the last picture, {pictures} pictures on the graphics card");
    Ok(())
}

mod window {
    use super::*;
    use std::sync::Arc;
    use winit::application::ApplicationHandler;
    use winit::event::{DeviceEvent, DeviceId, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::window::{Fullscreen, Window, WindowId};

    struct Running {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        gpu: Gpu,
        play: Play,
        last: Instant,
    }

    struct App {
        args: Args,
        running: Option<Running>,
        failed: Option<anyhow::Error>,
    }

    pub fn run(args: Args) -> Result<()> {
        let mut app = App { args, running: None, failed: None };
        EventLoop::new()?.run_app(&mut app)?;
        app.failed.map_or(Ok(()), Err)
    }

    fn open(el: &ActiveEventLoop, args: &Args) -> Result<Running> {
        let size = winit::dpi::PhysicalSize::new(args.size.0, args.size.1);
        let title = Window::default_attributes().with_title("s3-play").with_inner_size(size);
        let window = Arc::new(el.create_window(title)?);
        let instance = Gpu::instance(Some(Box::new(el.owned_display_handle())));
        let surface = instance.create_surface(window.clone())?;
        let gpu = Gpu::new(Some(&surface), instance)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let mut play = Play::new(&gpu, format, args)?;
        play.table.set_devices(Devices::open(Default::default()));
        play.frame(0.0, (config.width, config.height));
        play.arrange(args)?;
        window.set_cursor_visible(!play.table.hides_pointer());
        Ok(Running { window, surface, config, gpu, play, last: Instant::now() })
    }

    impl Running {
        /// `true`: the end.
        fn draw(&mut self) -> bool {
            let dt = self.last.elapsed().as_secs_f32().min(0.25);
            self.last = Instant::now();
            let size = (self.config.width, self.config.height);
            let leave = self.play.frame(dt, size);
            let frame = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    self.surface.configure(&self.gpu.device, &self.config);
                    return leave;
                }
                _ => return leave,
            };
            let view = frame.texture.create_view(&Default::default());
            self.play.table.render(&self.gpu, &view, size, &self.play.game.state);
            self.gpu.queue.present(frame);
            leave
        }
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.running.is_some() {
                return;
            }
            match open(el, &self.args) {
                Ok(running) => self.running = Some(running),
                Err(error) => {
                    self.failed = Some(error);
                    el.exit();
                }
            }
        }

        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            let Some(r) = &mut self.running else { return };
            r.play.table.window_event(&event);
            match event {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Resized(size) => {
                    (r.config.width, r.config.height) = (size.width.max(1), size.height.max(1));
                    r.surface.configure(&r.gpu.device, &r.config);
                }
                WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                    use winit::keyboard::{KeyCode, PhysicalKey};
                    if event.physical_key == PhysicalKey::Code(KeyCode::F11) {
                        let full = r.window.fullscreen().is_none();
                        r.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
                    }
                }
                WindowEvent::RedrawRequested => {
                    if r.draw() {
                        el.exit();
                    }
                }
                _ => {}
            }
        }

        fn device_event(&mut self, _: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
            if let Some(r) = &mut self.running {
                r.play.table.device_event(id, &event);
            }
        }

        fn about_to_wait(&mut self, _: &ActiveEventLoop) {
            if let Some(r) = &self.running {
                r.window.request_redraw();
            }
        }
    }
}

fn main() -> Result<()> {
    let args = args()?;
    if args.window { window::run(args) } else { offscreen(&args) }
}
