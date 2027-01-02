// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays a match of The Settlers II on this machine, or draws pictures of one
//! without a window.
//!
//! ```text
//! s2-play --map DATA/MAPS2/EUROPE.WLD --opening --ticks 24000 --shot out.png
//! s2-play --map DATA/MAPS/MISS200.WLD --window
//! ```
//!
//! The game's folder comes from `WUSEL_DATA_S2` or `--data`, that of Settlers
//! IV from `WUSEL_DATA` or `--data4`. The map is looked up in the former;
//! `--map meadow:256x256` is an invented one of any size.
//!
//! - `--ticks N`: game frames before the first picture, 20 are a second
//! - `--opening`: all players build a settlement, one house after the other
//! - `--addons`: with the buildings, goods and marks of the addons, also in `--opening`
//! - `--mission roman:1`, `world:europe` and so on: a mission instead of a map
//! - `--seats N`: people at the screen, for the players in turn
//! - `--players N`: fewer players than the map has places for
//! - `--wares low|normal|high`: what the headquarters begin with
//! - `--watch`: the first seat sees everything and plays nobody
//! - `--shot FILE`, `--size WxH`, `--zoom Z`, `--center X,Y` (a node)
//! - `--frames DIR --every N --count C`: a picture every N game frames
//! - `--look s4`, `--preset vanilla|classic|modern`, `--language en|de|fr`
//! - `--client`: with the buttons that need the game around it, such as its settings
//! - `--open WINDOW`: main, map, stock, node, house and so on; again for more
//! - `--device mouse|pad|touch`: what the people play with
//! - `--script "STEPS"`: what the first seat does, one step after the other:
//!   `X,Y` a click (`c` instead of numbers: where the pointer is), `r:X,Y` a right one, `d:X,Y` a double one, `m:X,Y` moves the
//!   pointer, `down:X,Y` and `up:X,Y` drag, `k:KEY` presses a key (`k:q`,
//!   `k:alt+q`, `k:F2`), `w:SECONDS` plays and draws, `t:TICKS` only plays,
//!   `s:FILE` takes a picture; with `--device touch` the mouse is a finger
//! - `--aid`, `--names`, `--productivity`, `--road`: things shown on the map
//! - `--bench N`: measures N pictures
//! - `--window`: a real window

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wusel_formats_s1::map::World;
use wusel_formats_s2::Map;
use wusel_formats_s2::terrain::Landscape;
use wusel_gpu::Gpu;
use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Devices, Found, Handle, Raw, Source, Unit};
use wusel_input::key::Key;
use wusel_play_s2::options::{Language, Military};
use wusel_play_s2::{Beside, Files, Mode, Options, Out, Seat, Style, Table, Terrain, Who};
use wusel_s2::State;
use wusel_s2::campaign;
use wusel_s2::data::{BuildingType, FRAME_MS, Nation};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, LEVEL, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::notes::Note;
use wusel_s2::opening::{Economy, build_near_headquarters};
use wusel_s2::rng::Rng;
use wusel_s2::settings::{Objective, PlayerSetup, Settings, StartWares};
use wusel_ui_s2::game::Point;
use wusel_ui_s2::window::{Leaf, Window as Panel};
use wusel_view_s2::s2look::S2Look;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Args {
    data: PathBuf,
    data4: Option<PathBuf>,
    map: String,
    ticks: u32,
    opening: bool,
    addons: bool,
    /// The campaign and the number of the mission.
    mission: Option<(String, String)>,
    seats: usize,
    players: Option<usize>,
    watch: bool,
    shot: Option<PathBuf>,
    size: (u32, u32),
    zoom: Option<f32>,
    center: Option<(u16, u16)>,
    frames: Option<PathBuf>,
    every: u32,
    count: u32,
    options: Options,
    open: Vec<String>,
    device: String,
    aid: bool,
    names: bool,
    productivity: bool,
    road: bool,
    bench: u32,
    window: bool,
    script: Vec<String>,
    wares: StartWares,
}

fn pair<T: std::str::FromStr>(text: &str, by: char) -> Result<(T, T)> {
    let both = text.split_once(by).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    both.with_context(|| format!("not two numbers: {text}"))
}

fn first_folder(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).and_then(|v| std::env::split_paths(&v).next())
}

fn args() -> Result<Args> {
    let mut a = Args {
        data: first_folder("WUSEL_DATA_S2").unwrap_or_default(),
        data4: first_folder("WUSEL_DATA"),
        map: String::new(),
        ticks: 0,
        opening: false,
        addons: false,
        mission: None,
        seats: 1,
        players: None,
        watch: false,
        shot: None,
        size: (1920, 1080),
        zoom: None,
        center: None,
        frames: None,
        every: 1,
        count: 100,
        options: Options::recommended(),
        open: Vec::new(),
        device: "mouse".into(),
        aid: false,
        names: false,
        productivity: false,
        road: false,
        bench: 0,
        window: false,
        script: Vec::new(),
        wares: StartWares::Normal,
    };
    let (mut style, mut language) = (Style::Original, Language::English);
    let mut client = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--data" => a.data = value()?.into(),
            "--data4" => a.data4 = Some(value()?.into()),
            "--map" => a.map = value()?,
            "--ticks" => a.ticks = value()?.parse()?,
            "--opening" => a.opening = true,
            "--addons" => a.addons = true,
            "--mission" => {
                let name = value()?;
                let (campaign, number) = name.split_once(':').context("--mission roman:1 or world:europe")?;
                a.mission = Some((format!("s2:{campaign}"), number.to_string()));
            }
            "--seats" => a.seats = value()?.parse()?,
            "--players" => a.players = Some(value()?.parse()?),
            "--watch" => a.watch = true,
            "--shot" => a.shot = Some(value()?.into()),
            "--size" => a.size = pair(&value()?, 'x')?,
            "--zoom" => a.zoom = Some(value()?.parse()?),
            "--center" => a.center = Some(pair(&value()?, ',')?),
            "--frames" => a.frames = Some(value()?.into()),
            "--every" => a.every = value()?.parse::<u32>()?.max(1),
            "--count" => a.count = value()?.parse()?,
            "--look" => {
                style = match value()?.as_str() {
                    "s2" => Style::Original,
                    "s4" => Style::SettlersFour,
                    "s3" => Style::SettlersThree,
                    other => bail!("no such look: {other}"),
                }
            }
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
                    other => bail!("no texts in {other}"),
                }
            }
            "--client" => client = true,
            "--open" => a.open.push(value()?),
            "--device" => a.device = value()?,
            "--aid" => a.aid = true,
            "--names" => a.names = true,
            "--productivity" => a.productivity = true,
            "--road" => a.road = true,
            "--bench" => a.bench = value()?.parse()?,
            "--window" => a.window = true,
            "--wares" => {
                a.wares = match value()?.as_str() {
                    "minimal" => StartWares::Minimal,
                    "minimal+" => StartWares::MinimalPlus,
                    "low" => StartWares::Low,
                    "normal" => StartWares::Normal,
                    "high" => StartWares::Alot,
                    other => bail!("no such wares: {other}"),
                }
            }
            "--script" => a.script.extend(value()?.split_whitespace().map(str::to_string)),
            _ => bail!("unknown option {arg}"),
        }
    }
    if a.map.is_empty() && a.mission.is_none() {
        bail!("--map FILE or --mission NAME is missing");
    }
    a.options = Options { language, ..a.options.with_style(style) };
    if client {
        (a.options.ui.settings, a.options.ui.chains, a.options.ui.help, a.options.ui.look_switch) = (true, true, true, true);
        a.options.ui.report = true;
    }
    if a.addons {
        (a.options.national_catapults, a.options.military_aid) = (true, Military::Attack);
        (a.options.ui.ranges, a.options.ui.thoughts) = (true, true);
    }
    Ok(a)
}

/// The beginning of a settlement. This is no computer player: nobody goes on
/// when it stands.
const OPENING: [BuildingType; 13] = [
    BuildingType::Woodcutter,
    BuildingType::Forester,
    BuildingType::Sawmill,
    BuildingType::Quarry,
    BuildingType::Woodcutter,
    BuildingType::Barracks,
    BuildingType::Storehouse,
    BuildingType::Well,
    BuildingType::Farm,
    BuildingType::Mill,
    BuildingType::Bakery,
    BuildingType::Hunter,
    BuildingType::Fishery,
];

/// What `--addons` builds besides.
const ADDONS: [BuildingType; 9] = [
    BuildingType::Vineyard,
    BuildingType::Winery,
    BuildingType::Temple,
    BuildingType::Skinner,
    BuildingType::Tannery,
    BuildingType::LeatherWorks,
    BuildingType::Charburner,
    BuildingType::Catapult,
    BuildingType::Fortress,
];

/// The rules, with `--addons` those that bring something to see.
fn settings(a: &Args) -> Settings {
    let mut settings = Settings { start_wares: a.wares, ..Settings::default() };
    if a.addons {
        let options = &mut settings.options;
        (options.wine, options.leather, options.charburner) = (true, true, true);
        (options.custom_build_order, options.trade, options.tool_ordering) = (true, true, true);
        settings.start_wares = StartWares::Alot;
        settings.objective = Objective::Economy { minutes: 120 };
    }
    settings
}

/// Meadows with woods, and a mountain and a lake for everybody.
fn meadow(size: Size, players: &[PlayerSetup], settings: Settings) -> Result<State> {
    let mut dice = Rng::new(4);
    let mut land = S2Ground::flat(size, Surface::MEADOW);
    let rows = if players.len() > 3 { 2 } else { 1 };
    let columns = players.len().div_ceil(rows);
    let home = |i: usize| Pt {
        x: ((2 * (i % columns) + 1) * size.w as usize / (2 * columns)) as u16,
        y: ((2 * (i / columns) + 1) * size.h as usize / (2 * rows)) as u16,
    };
    let homes: Vec<Pt> = (0..players.len()).map(home).collect();
    for home in &homes {
        for (dx, surface) in [(8, Surface::MOUNTAIN), (-9, Surface::WATER)] {
            for p in size.around(size.wrap(home.x as i32 + dx, home.y as i32 - 4), 3) {
                land.set_around(p, surface);
            }
        }
    }
    use ResourceKind::{Coal, Fish, Gold, Granite, Iron, Water};
    for p in size.points() {
        let kind = [Iron, Gold, Coal, Granite, Water, Fish][dice.rand(6) as usize];
        land.set_resource(p, Resource::new(kind, 7));
        if dice.rand(20) == 0 && homes.iter().all(|&home| size.distance(home, p) > 4) {
            land.set_height(p, LEVEL + 1 + dice.rand(2) as u8);
        }
    }
    let mut state = State::new(Land::S2(land), players, settings)?;
    state.start(&homes.iter().copied().map(Some).collect::<Vec<_>>())?;
    for p in size.points() {
        let near = homes.iter().any(|&home| size.distance(home, p) < 6);
        // Trees stand in groups.
        let wood = (p.x / 7 + p.y / 5) % 3 == 0;
        if !near && wood && dice.rand(4) == 0 && state.world.object(p).is_none() && !state.world.is_water(p) {
            state.plant_tree(p, [0, 1, 2, 6, 7, 8][dice.rand(6) as usize], 3);
        }
    }
    Ok(state)
}

/// A match on one machine: the rules, and how time passes.
struct Match {
    state: State,
    /// Milliseconds of the running game frame.
    within: f32,
    mode: Mode,
    notes: Vec<Note>,
    /// Players who go on building by themselves.
    economies: Vec<Economy>,
}

impl Match {
    fn step(&mut self) {
        if self.state.now() % 200 == 199 {
            self.economies.iter_mut().for_each(|e| e.go_on(&mut self.state));
        }
        self.state.step();
        self.notes.extend(self.state.take_notes());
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
        let nations = [Nation::Romans, Nation::Vikings, Nation::Africans, Nation::Japanese];
        let players = |count| (0..count).map(|i| PlayerSetup::human(nations[i % nations.len()])).collect::<Vec<_>>();
        let (mut state, terrain) = match a.map.strip_prefix("meadow:") {
            Some(size) => {
                let (w, h) = pair(size, 'x')?;
                let count = a.players.unwrap_or(1).clamp(1, wusel_s2::loader::MAX_PLAYERS);
                let state = meadow(Size::new(w, h), &players(count), settings(a))?;
                let terrain = Terrain::guess(&state, Landscape::Greenland);
                (state, terrain)
            }
            None if a.mission.is_some() => {
                let (campaign, number) = a.mission.as_ref().context("which mission")?;
                let mission = campaign::find(campaign, number).context("there is no such mission")?;
                let path = wusel_formats_s2::resolve(&a.data, mission.map);
                let map = Map::open(&path).with_context(|| path.display().to_string())?;
                let state = campaign::start(&map, mission, campaign::Preset::Recommended, 1)?;
                (state, Terrain::from_map(&map)?)
            }
            None if World::from_path(Path::new(&a.map)).is_some() => {
                let world = World::from_path(Path::new(&a.map)).context("which world")?;
                let count = a.players.unwrap_or(2).clamp(1, wusel_s2::loader::MAX_PLAYERS);
                let level = wusel_s2::first::Level { supplies: 30, growth: 40 };
                let mut players = players(count);
                players.iter_mut().for_each(|p| (p.nation, p.first) = (Nation::Romans, Some(level)));
                let mut settings = Settings::default();
                settings.options.influence = true;
                settings.exploration = wusel_s2::settings::Exploration::Disabled;
                let changes = Default::default();
                let castles = vec![None; count];
                let mut state = State::from_world(&world.map(), &castles, &players, settings, &changes, &changes)?;
                for player in 0..count as u8 {
                    let place = state.best_castle().context("no room for a castle")?;
                    state.place_castle(player, place).map_err(|e| anyhow::anyhow!("a castle: {e:?}"))?;
                }
                let terrain = Terrain::guess(&state, Landscape::Greenland);
                (state, terrain)
            }
            None => {
                let path = wusel_formats_s2::resolve(&a.data, &a.map);
                let path = if path.exists() { path } else { PathBuf::from(&a.map) };
                let map = Map::open(&path).with_context(|| path.display().to_string())?;
                let places = map.start_positions().len().max(1);
                let count = a.players.unwrap_or(places).clamp(1, places);
                (State::from_map(&map, &players(count), settings(a))?, Terrain::from_map(&map)?)
            }
        };
        let count = state.players.len();
        if a.opening {
            for player in 0..count as u8 {
                let more = ADDONS.into_iter().filter(|_| a.addons);
                for typ in OPENING.into_iter().chain(more) {
                    build_near_headquarters(&mut state, player, typ);
                }
            }
        }
        let economies = (0..count as u8).filter(|_| a.opening).map(Economy::new).collect();
        let mut game = Match { state, within: 0.0, mode: Mode::default(), notes: Vec::new(), economies };
        let begin = Instant::now();
        (0..a.ticks).for_each(|_| game.step());
        if a.ticks > 0 {
            println!("{} game frames in {:.1?}", a.ticks, begin.elapsed());
        }

        // Blue, yellow, red, violet and so on.
        let colors = S2Look::open(&a.data, terrain.landscape).ok();
        let color = |i: usize| match &colors {
            Some(own) => own.player(wusel_formats_s2::content::Nation::Romans, i).color,
            None => [[60, 60, 220], [220, 40, 40], [240, 220, 40], [40, 180, 40]][i % 4],
        };
        let who = (0..count)
            .map(|i| Who { name: format!("Player {}", i + 1), color: color(i), ping: None })
            .collect();
        let seats = (0..a.seats.max(1)).map(|i| Seat {
            player: (!a.watch || i > 0).then_some((i % count) as u8),
            name: format!("Player {}", i + 1),
        });
        let files = Files { s2: a.data.clone(), more: Vec::new(), s3: first_folder("WUSEL_DATA_S3"), s4: a.data4.clone(), s1: first_folder("WUSEL_DATA_S1") };
        let beside = Beside { terrain, who, among: None };
        let table = Table::new(gpu, format, &files, &game.state, beside, seats.collect(), a.options.clone())?;
        Ok(Self { game, table })
    }

    /// One picture's worth of time. `true`: the player wants to leave.
    fn frame(&mut self, dt: f32, size: (u32, u32)) -> bool {
        self.game.pass(dt);
        let notes = std::mem::take(&mut self.game.notes);
        self.table.mode(self.game.mode);
        let mut leave = false;
        for out in self.table.frame(&self.game.state, &notes, dt, self.game.part(), size) {
            match out {
                Out::Order { player, command } => {
                    if let Err(why) = self.game.state.command(player, &command) {
                        self.table.refused(player, &command, why);
                    }
                }
                Out::Pause(on) => self.game.mode.paused = on,
                Out::Speed(speed) => self.game.mode.speed = speed,
                Out::Say { seat, text, .. } => {
                    let name = self.table.seats().nth(seat).map(|s| s.name.clone()).unwrap_or_default();
                    self.table.message(&format!("{name}: {text}"));
                }
                Out::Leave => leave = true,
                _ => {}
            }
        }
        // Notes of the orders come with the next picture.
        self.game.notes.extend(self.game.state.take_notes());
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
            let unread = self.table.place(i).pages.clone();
            self.frame(0.0, a.size);
            // The first press only sat somebody down, or opened something.
            let place = self.table.place_mut(i);
            place.ui.close_all();
            place.lines.clear();
            (place.pages, place.reading) = (unread, false);
        }
        self.game.mode = Mode::default();
    }

    /// What the command line wants to see.
    fn arrange(&mut self, a: &Args) -> Result<()> {
        let state = &self.game.state;
        for i in 0..self.table.seats().count() {
            let player = self.table.place(i).seat.player.unwrap_or(0);
            let hq = state.players[player as usize].hq;
            let place = self.table.place_mut(i);
            (place.names, place.productivity) = (a.names, a.productivity);
            place.aid = a.aid.then_some(true);
            if let Some(zoom) = a.zoom {
                place.eye.zoom = zoom;
            }
            if let Some(center) = a.center {
                let land = self.table.shared().viewers[self.table.place(i).viewer].eyes.scene.land.clone();
                self.table.place_mut(i).eye.look_at(&land, center);
            }
            let Some(hq) = hq else { continue };
            let flag = state.world.next(hq, Dir::SE);
            let point = |p: Pt| Point { x: p.x, y: p.y };
            // With commas: a window for each seat.
            let own = a.open.iter().filter_map(|list| list.split(',').nth(if list.contains(',') { i } else { 0 }));
            for name in own {
                let house = |typ: BuildingType| {
                    let mut all = state.objects().filter_map(|(_, o)| match &o.kind {
                        wusel_s2::object::Kind::Building(b) if b.node.player == player && b.typ == typ => Some(o.pos),
                        _ => None,
                    });
                    Panel::House(point(all.next().unwrap_or(hq)))
                };
                let leaf = Panel::First;
                let panel = match name {
                    "main" => Panel::MainMenu,
                    "distribution" => Panel::Distribution,
                    "transport" => Panel::Transport,
                    "tools" => Panel::Tools,
                    "stock" => Panel::Stock,
                    "buildings" => Panel::Buildings,
                    "productivity" => Panel::Productivity,
                    "military" => Panel::Military,
                    "statistics" => Panel::Statistics,
                    "merchandise" => Panel::Merchandise,
                    "post" => Panel::Post,
                    "mission" => Panel::Mission,
                    "map" => Panel::Map,
                    "game" => Panel::GameMenu,
                    "save" => Panel::Save,
                    "load" => Panel::Load,
                    "end" => Panel::EndGame,
                    "keyboard" => Panel::Keyboard,
                    "readme" => Panel::ReadMe,
                    "ships" => Panel::Ships(0),
                    "music" => Panel::Music,
                    "diplomacy" => Panel::Diplomacy,
                    "world" => Panel::World(wusel_ui_s2::windows::node::NEW_WORLD),
                    "build-order" => Panel::BuildOrder,
                    "economy" => Panel::Economy,
                    "temple" => house(BuildingType::Temple),
                    "vineyard" => house(BuildingType::Vineyard),
                    "fortress" => house(BuildingType::Fortress),
                    "node" => Panel::Node(point(flag)),
                    "site" => {
                        let near = state.world.size().around(hq, 14);
                        let mut free = near.filter(|&p| state.quality(p, player) >= wusel_s2::data::Quality::House);
                        Panel::Node(point(free.next().unwrap_or(flag)))
                    }
                    "mine" => {
                        let near = state.world.size().around(hq, 60);
                        let mut free = near.filter(|&p| state.quality(p, player) == wusel_s2::data::Quality::Mine);
                        Panel::Node(point(free.next().unwrap_or(flag)))
                    }
                    "first" => leaf(Leaf::Statistics),
                    "settlers" => leaf(Leaf::Settlers),
                    "idle" => leaf(Leaf::Idle),
                    "foodchain" => leaf(Leaf::FoodChain),
                    "materialchain" => leaf(Leaf::MaterialChain),
                    "food" => leaf(Leaf::Food),
                    "boards" => leaf(Leaf::Boards),
                    "coal" => leaf(Leaf::Coal),
                    "knights" => leaf(Leaf::Knights),
                    "ground" => leaf(Leaf::Ground(point(flag))),
                    "letters" => Panel::Letters,
                    "demolish" => Panel::Demolish(point(flag)),
                    "headquarters" => Panel::House(point(hq)),
                    "sawmill" => house(BuildingType::Sawmill),
                    "woodcutter" => house(BuildingType::Woodcutter),
                    "farm" => house(BuildingType::Farm),
                    "barracks" => house(BuildingType::Barracks),
                    other => bail!("no such window: {other}"),
                };
                self.table.open(state, i, panel);
            }
            if a.road {
                self.table.start_road(state, i, flag);
            }
        }
        Ok(())
    }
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
    for step in &a.script {
        perform(&gpu, &mut play, a.size, step).with_context(|| format!("step {step}"))?;
    }
    if a.bench > 0 {
        bench(&gpu, &mut play, a)?;
    }
    Ok(())
}

/// One step of `--script`.
fn perform(gpu: &Gpu, play: &mut Play, size: (u32, u32), step: &str) -> Result<()> {
    const TICK: f32 = FRAME_MS as f32 / 1000.0;
    const LEFT: MouseButton = MouseButton::Left;
    const RIGHT: MouseButton = MouseButton::Right;
    let (what, value) = step.split_once(':').unwrap_or(("", step));
    let here = play.table.place(0).pointer;
    let presses: &[(MouseButton, bool)] = match what {
        "" => &[(LEFT, true), (LEFT, false)],
        "d" => &[(LEFT, true), (LEFT, false), (LEFT, true), (LEFT, false)],
        "r" => &[(RIGHT, true), (RIGHT, false)],
        "down" => &[(LEFT, true)],
        "up" => &[(LEFT, false)],
        "m" => &[],
        "k" => {
            let (alt, name) = value.strip_prefix("alt+").map_or((false, value), |name| (true, name));
            let ch = name.chars().next().filter(|_| name.len() == 1);
            let long = ch.map(|c| format!("{}{}", if c.is_ascii_digit() { "Digit" } else { "Key" }, c.to_ascii_uppercase()));
            let key = Key::from_name(long.as_deref().unwrap_or(name)).context("no such key")?;
            let mut keys = vec![(Key::AltLeft, None); alt as usize];
            keys.push((key, ch));
            let all = keys.iter().map(|k| (k, true)).chain(keys.iter().rev().map(|k| (k, false)));
            for (&(key, ch), down) in all {
                play.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: false });
                play.frame(TICK / 4.0, size);
            }
            return Ok(());
        }
        "w" => {
            let ticks = (value.parse::<f32>()? / TICK).round() as u32;
            (0..ticks).for_each(|_| _ = play.frame(TICK, size));
            return Ok(());
        }
        "t" => {
            (0..value.parse::<u32>()?).for_each(|_| play.game.step());
            play.frame(0.0, size);
            return Ok(());
        }
        "s" => {
            play.frame(0.0, size);
            return shoot(gpu, play, size, Path::new(value));
        }
        _ => bail!("no such step"),
    };
    let (x, y) = if value == "c" { here } else { pair::<f32>(value, ',')? };
    if play.table.place(0).touch {
        // The finger stays long enough to be seen, and does not tap twice.
        let phases = presses.iter().map(|p| if p.1 { TouchPhase::Down } else { TouchPhase::Up });
        let phases: Vec<_> = if what == "m" { vec![TouchPhase::Move] } else { phases.collect() };
        for phase in phases {
            play.table.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x, y });
            (0..2).for_each(|_| _ = play.frame(TICK, size));
        }
        (0..10).for_each(|_| _ = play.frame(TICK, size));
        return Ok(());
    }
    let there = [EventKind::Cursor { x, y, dx: 1.0, dy: 1.0 }];
    for kind in there.into_iter().chain(presses.iter().map(|&(button, down)| EventKind::Button { button, down })) {
        play.table.input.devices.window(MOUSE, kind);
        play.frame(TICK / 4.0, size);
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
        let notes = std::mem::take(&mut play.game.notes);
        play.table.frame(&play.game.state, &notes, dt, play.game.part(), a.size);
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
            play.table.scroll(seat, by);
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
    let (pictures, memory) = play.table.statistics();
    println!("{pictures} pictures, {} MB on the graphics card", memory >> 20);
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
        let title = Window::default_attributes().with_title("s2-play").with_inner_size(size);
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
