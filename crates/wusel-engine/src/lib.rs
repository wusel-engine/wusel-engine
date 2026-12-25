//! The game client.

pub use wusel_gpu::{camera, gpu, shot, sprite, text, upscale};

#[cfg(target_os = "android")]
pub mod android;
#[macro_use]
pub mod tr;
pub mod fps;
pub mod fresh;
pub mod releases;
pub mod replay;
mod among;
mod along;
mod worn;
mod guise;
mod disguise;
mod glance;
pub mod audio;
pub mod campaign;
pub mod cheats;
pub mod computers;
pub mod crash;
pub mod critters;
pub mod cursor;
mod debug_view;
pub mod dates;
pub mod look;
pub mod game_flow;
pub mod hd;
mod ahead;
pub mod end_table;
pub mod goal;
pub mod front;
pub mod home;
pub mod label;
pub mod landscape;
pub mod menu;
pub mod mil_view;
pub mod minimap;
pub mod lan;
pub mod mapsearch;
pub mod memory;
pub mod online;
pub mod platform;
pub mod input;
mod fingers;
mod hands;
mod hold;
mod secret;
mod signals;
pub mod keys;
pub mod netui;
pub mod notice;
pub mod options;
pub mod outside;
pub mod remembered;
pub mod rooms;
pub mod settings_ui;
pub mod objects;
pub mod pace;
pub mod painter;
pub mod pictures;
pub mod pulse;
#[cfg(not(target_os = "android"))]
pub mod pad;
pub mod split;
pub mod paths;
pub mod savegame;
pub mod scene;
pub mod session;
pub mod settings;
pub mod table;
pub mod spmenu;
pub mod touch;
pub mod ui;
pub mod updater;
pub mod whatsnew;
pub mod video;
pub mod warnings;

use anyhow::{Context, Result};
use gpu::Gpu;
use wusel_formats::install;
use wusel_game::game::Command;
use scene::hand::Mods;
use scene::Scene;
use std::path::PathBuf;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

pub struct Args {
    map: PathBuf,
    shot: Option<PathBuf>,
    size: (u32, u32),
    center: Option<[f32; 2]>,
    zoom: f32,
    ticks: u32,
    wander: bool,
    build: Vec<String>,
    host: bool,
    join: Option<String>,
    headless: Option<u64>,
    select: Option<String>,
    load: Option<PathBuf>,
    /// What a launcher asked for (join its game, host).
    pub intent: Option<menu::LaunchIntent>,
    /// A map/host/join/load was given: skip the menu.
    pub explicit: bool,
    /// Start fullscreen (`--fullscreen`/`--windowed`, the setting, Gaming Mode).
    fullscreen: bool,
    /// Somebody wants the window in `size`. Else it is maximized whenever it is not fullscreen.
    sized: bool,
    /// The platform starts this game straight away (`platform::Start`).
    start_launch: Option<spmenu::Launch>,
    /// `load` is a game the platform resumes (on failure it starts anew).
    resume: bool,
    /// Watch this replay (`--replay <file>`).
    replay: Option<PathBuf>,
    /// Play on from `replay` at this tick: the seat choice opens there
    /// (`--resume-tick <n>`).
    resume_tick: Option<u64>,
    /// Watch a game as a spectator (`--watch <room code>`).
    watch: Option<String>,
}

#[cfg_attr(target_os = "android", allow(dead_code))]
fn parse_args() -> Result<Args> {
    parse_args_from(std::env::args().skip(1))
}

/// The options from a list of arguments (Android has none of its own).
pub fn parse_args_from(args: impl Iterator<Item = String>) -> Result<Args> {
    let args: Vec<String> = args.collect();
    let platform = platform::get();
    let start = platform.start(&args);
    let mut intent = start.intent;
    let mut map = None;
    let mut shot = None;
    // the window size a launcher chose, else 1600×900
    let mut size = platform.defaults().size.unwrap_or((1600, 900));
    let mut sized = platform.defaults().size.is_some();
    let mut center = None;
    let mut zoom = 1.0;
    let mut ticks = 0;
    let mut wander = false;
    let mut build = Vec::new();
    let mut host = false;
    let mut headless = None;
    let mut select = None;
    let mut load = None;
    let mut join = None;
    let mut fullscreen = None;
    let mut resume_tick = None;
    let mut watch = None;
    if start.replay_tick.is_some() {
        resume_tick = start.replay_tick;
    }
    let mut replay = start.replay;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if let Some(takes_value) = platform.own_arg(&a) {
            if takes_value {
                it.next();
            }
            continue;
        }
        match a.as_str() {
            "--shot" => shot = Some(PathBuf::from(it.next().context("--shot <png>")?)),
            "--size" => {
                let v = it.next().context("--size WxH")?;
                let (w, h) = v.split_once('x').context("--size WxH")?;
                (size, sized) = ((w.parse()?, h.parse()?), true);
            }
            "--center" => {
                let v = it.next().context("--center X,Y (map coords)")?;
                let (x, y) = v.split_once(',').context("--center X,Y")?;
                center = Some([x.parse()?, y.parse()?]);
            }
            "--zoom" => zoom = it.next().context("--zoom F")?.parse()?,
            "--ticks" => ticks = it.next().context("--ticks N")?.parse()?,
            "--wander" => wander = true,
            "--host" => host = true,
            "--repeat" => online::set_repeat(&it.next().context("--repeat 2x3")?)?,
            "--fullscreen" => fullscreen = Some(true),
            "--windowed" => fullscreen = Some(false),
            "--replay" => replay = Some(PathBuf::from(it.next().context("--replay FILE")?)),
            "--resume-tick" => resume_tick = Some(it.next().context("--resume-tick N")?.parse()?),
            "--watch" => watch = Some(it.next().context("--watch CODE")?),
            "--load" => load = Some(PathBuf::from(it.next().context("--load FILE")?)),
            "--select" => select = Some(it.next().context("--select BUILDING_NAME")?),
            "--headless" => headless = Some(it.next().context("--headless SECONDS")?.parse()?),
            "--no-world" => options::start_without_world(),
            // (`fresh::clean` has seen to it)
            "--clean" => {}
            // (into the lobby, and with the menu; another release starts this one like that)
            "--invite" => intent = Some(menu::LaunchIntent::Join(online::Target::Code(it.next().context("--invite ADDRESS")?))),
            "--join" => join = Some(it.next().context("--join CODE")?),
            "--build" => build.push(it.next().context("--build BUILDING_NAME")?),
            "--audio-test" => {
                let data = install::find().context("game data not found; set WUSEL_DATA")?;
                audio::self_test(&data)?;
                std::process::exit(0);
            }
            _ => map = Some(PathBuf::from(a)),
        }
    }
    // the platform starts a game itself (resumed, or new with its settings)
    let mut start_launch = None;
    let mut resume = false;
    if intent.is_none() && replay.is_none() && map.is_none() && load.is_none() && !host && join.is_none() {
        if let Some(p) = start.load {
            log::info!("platform: resuming {}", p.display());
            load = Some(p);
            resume = start.resume;
        } else if let Some(l) = start.launch {
            log::info!("platform: new game on {}", l.map.display());
            map = Some(l.map.clone());
            start_launch = Some(l);
        }
    }
    if shot.is_some() || headless.is_some() {
        // test runs leave no replays behind
        replay::set_recording(false);
    }
    let explicit = map.is_some()
        || replay.is_some()
        || watch.is_some()
        || host
        || join.is_some()
        || load.is_some()
        || shot.is_some()
        || headless.is_some();
    let map = match map {
        Some(m) => m,
        // without game data the window shows how to provide it
        None => install::find()
            .map(|d| d.join("Map/Campaign/roman01.map"))
            .unwrap_or_default(),
    };
    Ok(Args {
        map,
        shot,
        size,
        center,
        zoom,
        ticks,
        wander,
        build,
        host,
        join,
        headless,
        select,
        intent,
        load,
        explicit,
        fullscreen: fullscreen.unwrap_or_else(default_fullscreen),
        sized,
        start_launch,
        resume,
        replay,
        resume_tick,
        watch,
    })
}

/// Fullscreen unless asked otherwise: in the Steam Deck's Gaming Mode (where
/// a window makes no sense), or when the player chose it (F11, Back).
fn default_fullscreen() -> bool {
    #[cfg(not(target_os = "android"))]
    if pad::gaming_mode() {
        return true;
    }
    settings::get()
        .fullscreen
        .or(platform::get().defaults().fullscreen)
        .unwrap_or(true)
}

/// The settings changed the window: resizing as the options say, and
/// fullscreen when it was switched.
fn apply_display(r: &Running, fullscreen: Option<bool>) {
    if cfg!(target_os = "android") {
        return;
    }
    if let Some(on) = fullscreen.filter(|&on| on != r.window.fullscreen().is_some()) {
        fill_screen(r, on);
    }
    if !r.growing.get() {
        r.window.set_resizable(options::on("resizable_window"));
    }
}

/// Fullscreen, or a window. The first time that is a maximized one, unless somebody wants it in a
/// size; after that the system knows how large it was.
fn fill_screen(r: &Running, on: bool) {
    r.window.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
    if !on && r.maximize.take() {
        r.window.set_resizable(true);
        r.window.set_maximized(true);
        r.growing.set(true);
    }
}

/// Some systems do not maximize what cannot be resized: only now it is as the options say.
fn has_grown(r: &Running) {
    if r.growing.get() && r.window.is_maximized() {
        r.growing.set(false);
        r.window.set_resizable(options::on("resizable_window"));
    }
}

/// F11 / the pad's Back button: fullscreen on or off, kept for next time.
pub fn toggle_fullscreen(r: &Running) {
    if cfg!(target_os = "android") {
        return;
    }
    let on = r.window.fullscreen().is_none();
    log::info!("fullscreen: {on}");
    fill_screen(r, on);
    settings::update(|s| s.fullscreen = Some(on));
}

/// Military view (fog, selection) for the scene's current player.
fn view_for(scene: &Scene) -> mil_view::MilView {
    mil_view::MilView::new(scene.game(), scene.player)
}

/// `WUSEL_DEBUG_GUISE` (offscreen): players with the pictures of a tribe of Settlers III.
fn debug_guises(scene: &mut Scene, list: &str) {
    let Some(m) = scene.session.running_mut() else { return };
    let mut guises: Vec<_> = (1..=m.players()).map(|p| m.guise(p)).collect();
    for (player, tribe) in list.split(',').filter_map(|i| i.split_once('=')) {
        let (Ok(player), Ok(number)) = (player.trim().parse::<usize>(), tribe.trim().parse()) else { continue };
        if let Some(g) = player.checked_sub(1).and_then(|p| guises.get_mut(p)) {
            *g = Some(wusel_match::setup::Tribe { game: wusel_match::GameId::S3, number });
        }
    }
    m.set_guises(guises);
}

/// Offscreen test set-ups (`WUSEL_DEBUG_SPAWN`, items separated by `;`):
/// `v<type>` vehicle, `b<NAME>` finished building (`BUILDING_` omitted),
/// `s<type>` settler (soldiers become units), `k` manakopter, `a<species>`
/// animal, `g<NAME>:<n>` goods, `m<n>` mana, `l<player>` in one team with them; each optionally `@x,y` (else near the
/// player's start), `:p<player>`, `:a<ammo>` (vehicles). `c<cmd>` runs a
/// command on the newest spawned entity: `cwork:<type>:<n>` workshop order,
/// `ctrade:<GOOD>:<n>` export order, `ctarget` trade target = previous
/// building, `chide[:<GOOD>]` a disguise, for a thief with his loot. Returns the first spawn position.
fn debug_spawn(scene: &mut Scene, list: &str) -> Option<wusel_game::grid::Pos> {
    use wusel_game::grid::{Pos, Spiral};
    let local = scene.player;
    let game = scene.session.game_mut()?;
    game.ensure_water();
    log::info!(
        "spawn: player tribes {:?}",
        game.players.iter().map(|p| p.tribe).collect::<Vec<_>>()
    );
    let mut first = None;
    let mut spawned: Vec<wusel_game::entity::Id> = Vec::new();
    for item in list.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let mut parts = item.split(':');
        let head = parts.next().unwrap_or("");
        let (head, at) = match head.split_once('@') {
            Some((h, xy)) => {
                let (x, y) = xy.split_once(',').unwrap_or(("0", "0"));
                (
                    h,
                    Some(Pos::new(x.parse().unwrap_or(0), y.parse().unwrap_or(0))),
                )
            }
            None => (head, None),
        };
        let mut player = local;
        let mut ammo = 16u16;
        let rest: Vec<&str> = parts.collect();
        for r in &rest {
            if let Some(p) = r.strip_prefix('p').and_then(|p| p.parse().ok()) {
                player = p;
            } else if let Some(a) = r.strip_prefix('a').and_then(|a| a.parse().ok()) {
                ammo = a;
            }
        }
        let start = game
            .players
            .get(player.saturating_sub(1) as usize)
            .map_or(Pos::new(game.world.w / 2, game.world.h / 2), |p| {
                p.start
            });
        let near = |game: &wusel_game::game::Game, ok: &dyn Fn(Pos) -> bool| -> Option<Pos> {
            if let Some(p) = at {
                return Some(p);
            }
            Spiral::get()
                .up_to(70)
                .iter()
                .map(|e| start.offset(e.dx as i32, e.dy as i32))
                .find(|&c| game.world.inside(c) && ok(c))
        };
        let (kind, arg) = head.split_at(head.len().min(1));
        let id = match kind {
            "v" => {
                let t: u8 = arg.parse().unwrap_or(4);
                let ship = wusel_game::vehicle::is_ship(t);
                let p = near(game, &|c| {
                    if ship {
                        game.ship_nav(c) > 0 && game.world.map_obj[game.world.idx(c)] == 0
                    } else {
                        game.wheeler_fits(c, 0) && game.wheeler_passable(c) && c.dist(start) > 6
                    }
                })?;
                let id = game.add_vehicle(player, t, p, -1)?;
                if let Some(v) = game.entities.vehicle_mut(id) {
                    v.ammo = ammo;
                }
                Some((id, p))
            }
            "b" => {
                let bt = game.rules().names().g(&format!("BUILDING_{arg}"));
                if bt <= 0 {
                    log::warn!("unknown building {arg}");
                    None
                } else {
                    let bt = bt as u16;
                    let p = match at {
                        Some(p) => Some(p),
                        None => near(game, &|c| game.check_build(player, bt, c).is_some()),
                    };
                    p.and_then(|p| {
                        let bt = game.check_build(player, bt, p).map_or_else(|| game.facing(player, bt, p), |c| c.btype);
                        Some((game.place_finished_building(player, bt, p)?, p))
                    })
                }
            }
            "s" => {
                let t: u16 = arg.parse().unwrap_or(29);
                let p = near(game, &|c| game.world.free(c))?;
                let id = game.spawn_settler(player, t, p)?;
                if (29..=45).contains(&t) || (61..=63).contains(&t) || t == 54 {
                    game.make_unit(id);
                }
                Some((id, p))
            }
            "k" => {
                let p = near(game, &|c| game.world.free(c))?;
                Some((game.create_kopter(player, p, 0)?, p))
            }
            "m" => {
                if let Some(p) = game.players.get_mut(player.saturating_sub(1) as usize) {
                    p.mana = arg.parse().unwrap_or(100);
                }
                None
            }
            "l" => {
                let team = game.alliance(arg.parse().unwrap_or(player));
                if let Some(p) = game.mil_player(player) {
                    p.alliance = team;
                }
                None
            }
            "a" => {
                let sp: u8 = arg.parse().unwrap_or(4);
                let p = near(game, &|c| game.world.free(c) && c.dist(start) > 8)?;
                game.add_animal(sp, p);
                None
            }
            "g" => {
                let good = game.rules().names().g(&format!("GOOD_{arg}")) as u8;
                let n: u8 = rest.first().and_then(|n| n.parse().ok()).unwrap_or(8);
                let p = near(game, &|c| {
                    game.world.free(c)
                        && game.world.pile[game.world.idx(c)] == 0
                        && game.world.owner[game.world.idx(c)] == player
                        && c.dist(start) > 4
                })?;
                game.create_pile(p, good, n.min(8), wusel_game::entity::PileRole::Storage, 0);
                None
            }
            "c" => {
                let last = spawned.last().copied().unwrap_or(0);
                let cmd = match arg {
                    "work" => Some(Command::WorkshopOrder {
                        id: last,
                        vtype: rest.first().and_then(|t| t.parse().ok()).unwrap_or(4),
                        delta: rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(1),
                    }),
                    "trade" => Some(Command::SetTradeOrder {
                        id: last,
                        good: game
                            .rules()
                            .names()
                            .g(&format!("GOOD_{}", rest.first().unwrap_or(&"BOARD")))
                            as u8,
                        count: rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(10),
                    }),
                    "board" => {
                        let t = rest.first().and_then(|t| t.parse().ok()).unwrap_or(29);
                        let n = rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(3);
                        game.add_settlers_to_ferry(last, t, n);
                        None
                    }
                    "hide" => {
                        let uid = game.entities.get(last).map_or(0, |e| e.uid);
                        game.specialists.disguised.insert(last, uid);
                        let good = rest.first().map_or(0, |g| game.rules().names().g(&format!("GOOD_{g}")).max(0));
                        if let Some(s) = game.entities.settler_mut(last) {
                            s.carrying = good as u8;
                        }
                        None
                    }
                    "target" => Some(Command::SetTradeTarget {
                        id: last,
                        target: spawned.iter().rev().nth(1).copied().unwrap_or(0),
                    }),
                    _ => None,
                };
                if let Some(c) = cmd {
                    let owner = game.entities.get(last).map_or(0, |e| e.owner);
                    log::info!("debug command {c:?}");
                    game.apply(owner, &c);
                }
                None
            }
            _ => None,
        };
        if let Some((id, p)) = id {
            log::info!("spawned {item} → id {id} at {p:?}");
            spawned.push(id);
            first.get_or_insert(p);
        }
    }
    first
}

/// Place the named buildings at the first valid spots near player 1's start.
/// Soak testing: one random building order near our start (goes through
/// the session like a player's click).
fn soak_command(session: &mut session::Session, seed: &mut u64) {
    let mut rnd = |n: usize| {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed % n.max(1) as u64) as usize
    };
    let p = session.player();
    let g = session.game();
    let rules = g.rules();
    let name = DEBUG_BUILDINGS[rnd(DEBUG_BUILDINGS.len())];
    let btype = rules.names().g(name);
    if btype <= 0 {
        return;
    }
    let Some(ps) = g.players.get(p as usize - 1) else {
        return;
    };
    let ring = wusel_game::grid::Spiral::get().up_to(25);
    let skip = rnd(ring.len());
    let spot = ring
        .iter()
        .cycle()
        .skip(skip)
        .take(ring.len())
        .map(|e| ps.start.offset(e.dx as i32, e.dy as i32))
        .find(|&at| g.check_build(p, btype as u16, at).is_some());
    if let Some(at) = spot {
        log::info!("soak: player {p} orders {name} at {at:?}");
        session.command(
            p,
            Command::Build {
                player: p,
                btype: btype as u16,
                at,
            },
        );
    }
}

/// `WUSEL_DEBUG_FOLLOW=<good>,<frames>` (offscreen): run until a carrier
/// carries `good` while walking, then render `frames` frames 1/60 s apart
/// to `<shot stem>_NNN.png`, the camera fixed where he started.
fn follow_frames(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    scene: &mut Scene,
    spec: &str,
    args: &Args,
    path: &std::path::Path,
) -> Result<()> {
    let (good, n) = spec.split_once(',').unwrap_or((spec, "60"));
    let good: u8 = good.trim().parse()?;
    let n: u32 = n.trim().parse()?;
    let walking = |scene: &Scene| {
        let g = scene.game();
        g.entities.iter().find_map(|e| match &e.kind {
            wusel_game::entity::Kind::Settler(s)
                if e.owner == scene.player && s.carrying == good && s.is_carrier() && g.tick < s.step_start + s.step_ticks as u32 =>
            {
                Some((e.pos, e.id))
            }
            _ => None,
        })
    };
    let mut at = None;
    for _ in 0..30_000 {
        if let Some(p) = walking(scene) {
            at = Some(p);
            break;
        }
        scene.run_ticks(1);
    }
    let (at, id) = at.context("no carrier walked with that good")?;
    log::info!("following settler {id}");
    if std::env::var_os("WUSEL_DEBUG_TRACE_ID").is_none() {
        // SAFETY: offscreen debug run; no other thread reads the environment
        unsafe { std::env::set_var("WUSEL_DEBUG_TRACE_ID", id.to_string()) };
    }
    scene.center_on(at);
    let stem = path.with_extension("");
    for i in 0..n {
        let out = std::path::PathBuf::from(format!("{}_{i:03}.png", stem.display()));
        shot::render_to_png(gpu, format, args.size, &out, |view, w, h| scene.render(gpu, view, w, h))?;
        scene.advance(1000.0 / 60.0);
    }
    Ok(())
}

fn demo_builds(scene: &mut Scene, names: &[String]) {
    let Some(game) = scene.session.game_mut() else {
        return;
    };
    let rules = game.rules();
    for name in names {
        let btype = rules.names().g(name);
        if btype <= 0 {
            log::warn!("unknown building {name}");
            continue;
        }
        let btype = wusel_game::ids::building::plain(btype as u16);
        let start = game.players[0].start;
        let spot = wusel_game::grid::Spiral::get()
            .up_to(30)
            .iter()
            .map(|e| start.offset(e.dx as i32, e.dy as i32))
            .find(|&p| game.check_build(1, btype, p).is_some());
        if let Some(at) = spot {
            log::info!("building {name} at {at:?}");
            // apply immediately so the next placement sees this one
            game.apply(
                1,
                &Command::Build {
                    player: 1,
                    btype,
                    at,
                },
            );
        }
    }
}

/// Create the session (local, host or guest) and its landscape texture set.
fn make_session(args: &Args) -> Result<(session::Session, u32)> {
    if let Some(p) = &args.replay {
        let mut v = replay::Viewer::open(p)?;
        if let Some(t) = args.resume_tick {
            v.seek(t as u32);
            v.choose_seats();
            // WUSEL_RESUME_SEATS=me,open,ai,idle: play on at once (tests)
            if let Ok(list) = std::env::var("WUSEL_RESUME_SEATS") {
                v.seats = Some(
                    list.split(',')
                        .map(|c| match c.trim() {
                            "me" => replay::SeatChoice::Me,
                            "open" => replay::SeatChoice::Open,
                            "idle" => replay::SeatChoice::Idle,
                            _ => replay::SeatChoice::Ai,
                        })
                        .collect(),
                );
                let r = v.resumed()?;
                if !r.open.is_empty() {
                    return online::provider().host_replay(r);
                }
                let ts = r.texture_set;
                return Ok((session::Session::local(r.game, r.me), ts));
            }
        }
        v.as_last_time();
        let ts = v.texture_set;
        return Ok((session::Session::Replay(Box::new(v)), ts));
    }
    if let Some(code) = &args.watch {
        return online::provider().spectate(&online::Target::Code(code.clone()));
    }
    if let Some(other) = other_match(args)? {
        return Ok(other);
    }
    if let Some(code) = &args.join {
        return online::provider().join(code, online::rulebook(true)?);
    }
    if args.host {
        if args.map.extension().is_some_and(|e| e == "s4mp") {
            return online::provider().host_resume(&args.map, online::rulebook(true)?);
        }
        return online::provider().host(&args.map);
    }
    let data = install::find().context("game data not found; set WUSEL_DATA")?;
    let rules = Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    if let Some(path) = &args.load {
        let saved = match savegame::load(path, rules.clone()) {
            Ok(g) => g,
            Err(e) if args.resume => {
                log::warn!("resuming: {e:#}; starting anew");
                let l = platform::get().resume_failed().context(e)?;
                platform::get().game_started(Some(&l));
                return launch_game(&l, rules);
            }
            Err(e) => return Err(e),
        };
        let texture_set = saved.texture_set;
        let me = saved.people()[0].0;
        return Ok((session::Session::loaded(saved, me), texture_set));
    }
    if let Some(l) = &args.start_launch {
        platform::get().game_started(Some(l));
        return launch_game(l, rules);
    }
    let mut l = spmenu::Launch {
        map: args.map.clone(),
        difficulty: settings::get().difficulty,
        slots: None,
        tribes: Vec::new(),
        start_resources: None,
        mode: None,
        views: Vec::new(),
        changes: options::numbers(wusel_match::GameId::S4),
    };
    if let Ok(d) = std::env::var("WUSEL_DIFFICULTY") {
        l.difficulty = d.parse().unwrap_or(0);
    }
    // "5,0": the tribes of the players, for tests
    if let Ok(t) = std::env::var("WUSEL_TRIBES") {
        l.tribes = t.split(',').filter_map(|t| t.trim().parse().ok()).collect();
    }
    platform::get().game_started(Some(&l));
    launch_game(&l, rules)
}

/// The name of the map or savegame on the command line, for replays.
fn title_of(args: &Args) -> String {
    savegame::display_name(args.load.as_ref().unwrap_or(&args.map))
}

/// A savegame or map of another game than Settlers IV named on the command
/// line; `None`: it is Settlers IV.
fn other_match(args: &Args) -> Result<Option<(session::Session, u32)>> {
    use wusel_match::setup::{Device, MapData, Setup, Wish};
    if let Some(path) = &args.load {
        return match savegame::is_match(path) {
            true => {
                let saved = savegame::load(path, online::rulebook(false)?)?;
                let (me, texture_set) = (saved.people()[0].0, saved.texture_set);
                Ok(Some((session::Session::loaded(saved, me), texture_set)))
            }
            false => Ok(None),
        };
    }
    let game = wusel_catalog::format_of(&args.map, &wusel_catalog::FORMATS).map(|f| f.game);
    // (the worlds of Settlers I and random maps are no files)
    let there = args.map.exists() || game == Some(wusel_match::GameId::S1) || wusel_match::setup::random::is_name(&args.map);
    if args.host || args.join.is_some() || !there {
        return Ok(None);
    }
    // a repeated map is played like one of a lobby with somebody on every place
    if online::is_repeated() {
        let map = online::HostMap::open(&args.map)?;
        let game = map.begin_open()?;
        return Ok(Some((session::Session::local(game, 1), map.texture_set().into())));
    }
    let Some(game) = game.filter(|&g| g != wusel_match::GameId::S4) else { return Ok(None) };
    let title = args.map.file_stem().unwrap_or_default().to_string_lossy();
    let text = |e: String| anyhow::anyhow!("{}: {e}", args.map.display());
    let map = MapData::open(game, &args.map).map_err(text)?;
    let mut setup = Setup::for_map(&map, &title, "", wusel_match::files::installed()).map_err(text)?;
    setup.apply(0, Wish::Join { local: 0, name: platform::get().player_name(), device: Device::Mouse });
    // the same picture every time in tests
    let seed = match args.shot.is_some() || args.headless.is_some() {
        true => 1,
        false => std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64),
    };
    // "4,5": the tribes of the players on a map of Settlers II, for tests of Widelands on it
    if let Some(tribes) = std::env::var("WUSEL_WL_TRIBES").ok().filter(|_| setup.set_rules(wusel_match::GameId::Wl)) {
        for (place, number) in setup.places.iter_mut().zip(tribes.split(',').filter_map(|t| t.trim().parse().ok())) {
            place.tribe = Some(wusel_match::setup::Tribe { game: wusel_match::GameId::Wl, number });
        }
    }
    let me = setup.players().first().copied().unwrap_or(1);
    setup.options = options::rules(&[setup.rules()]);
    invite_computers(&mut setup);
    let mut game = setup.begin(&map, Some(&args.map), &Default::default(), seed).map_err(text)?;
    seat_computers(&mut game);
    Ok(Some((session::Session::local(game, me), 0)))
}

/// Start a single-player game from the menu's choice: the map's own
/// set-up (scripts, campaign/tutorial detection) with the chosen
/// difficulty and, for free games, slots, tribes and start resources.
/// Border scrolling (options page, `BorderScroll`): the pointer within a
/// few pixels of the window edge moves the map that way.
fn border_scroll(r: &mut Running, dt: f32) {
    let st = settings::get();
    if r.is_split() || !st.border_scroll
        || r.hold.from().is_some()
        || !r.pointer_in
        || !r.focused
        || r.mode.mode() != input::InputMode::KeyboardMouse
    {
        return;
    }
    let size = r.window.inner_size();
    let edge = 3.0 * r.window.scale_factor();
    let (x, y) = r.mouse;
    let dir = |p: f64, len: u32| {
        if p < edge {
            -1.0
        } else if p >= len as f64 - edge {
            1.0
        } else {
            0.0
        }
    };
    let (dx, dy) = (dir(x, size.width), dir(y, size.height));
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    // 300..1500 design pixels per second, like holding an arrow key
    let speed = 300.0 + st.scroll_speed as f32 * 12.0;
    let d = speed * dt.min(0.1);
    if let Some(sc) = r.scene.as_mut() {
        let cam = &mut sc.camera;
        cam.center[0] += dx as f32 * d / cam.zoom;
        cam.center[1] += dy as f32 * d / cam.zoom;
    }
    r.window.request_redraw();
}

pub fn launch_game(
    l: &spmenu::Launch,
    rules: Arc<wusel_game::rules::Rules>,
) -> Result<(session::Session, u32)> {
    let map = wusel_match::setup::random::settlers_iv(&l.map)
        .with_context(|| format!("loading {}", l.map.display()))?;
    let texture_set = if map.general()?.mcd2_textures() {
        41
    } else {
        2
    };
    let mut setup = wusel_game::script::GameSetup::for_map_path(&map, &l.map, &rules.game_dir);
    setup.difficulty = l.difficulty;
    match &l.slots {
        Some(slots) => setup.slots = slots.clone(),
        // campaign difficulty: hard computer players are type 3
        None if l.difficulty > 0 => {
            for s in setup.slots.iter_mut().filter(|s| s.kind == 2) {
                s.kind = 3;
            }
        }
        None => {}
    }
    if !l.tribes.is_empty() {
        setup.tribes = l.tribes.clone();
    }
    if let Some(r) = l.start_resources {
        setup.start_resources = r;
    }
    if let Some(m) = l.mode {
        setup.mode = m;
    }
    if setup.mode == 3 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        setup.draw_economy_goods(now.subsec_nanos());
    }
    // a campaign mission is played with the original numbers
    let is_mission = wusel_match::setup::is_campaign_map(&l.map);
    let rules = if is_mission { rules } else { wusel_match::changed_rules(&rules, &l.changes) };
    // (the menu of Settlers IV has modes of its own, only the usual one leaves the goal open)
    let is_free = !is_mission && !setup.tutorial && matches!(l.mode, None | Some(1));
    let mut game = wusel_game::game::Game::from_map_with(&map, rules, setup)?;
    game.tweaks = options::tweaks();
    if is_mission {
        // (nobody has agreed on anything there)
        game.tweaks.agreed = Default::default();
    }
    let mut m: wusel_match::Match = game.into();
    if is_free {
        m.set_goal(&options::rules(&[wusel_match::GameId::S4]));
    }
    Ok((session::Session::local(m, 1), texture_set))
}

/// `WUSEL_AI_SEATS="1:2,2:lazy:1"`: computer players for tests, see
/// [`wusel_match::ai::seats_from_text`].
pub fn seat_computers(m: &mut wusel_match::Match) {
    let text = std::env::var("WUSEL_AI_SEATS").unwrap_or_default();
    for (player, computer) in wusel_match::ai::seats_from_text(&text, m) {
        m.set_computer(player, Some(computer));
    }
}

/// The same on the free places of a match that has not begun: nobody begins on a place that stays
/// free.
fn invite_computers(setup: &mut wusel_match::setup::Setup) {
    use wusel_match::ai::Computer;
    for seat in std::env::var("WUSEL_AI_SEATS").unwrap_or_default().split(',') {
        let parts: Vec<&str> = seat.trim().split(':').collect();
        let number = |at: usize| parts.get(at).and_then(|n| n.parse::<u8>().ok());
        let (Some(player), Some(level)) = (number(0), number(parts.len() - 1)) else { continue };
        let ai = match parts.len() {
            2 => setup.usual_computer(player).map(|c| c.ai),
            3 => Some(parts[1].to_owned()),
            _ => None,
        };
        if let Some(ai) = ai.filter(|_| !setup.taken(player)) {
            setup.set_computer(player, Some(Computer::new(&ai, level)));
        }
    }
}

/// Buildings offered by the debug build key.
const DEBUG_BUILDINGS: &[&str] = &[
    "BUILDING_WOODCUTTERHUT",
    "BUILDING_FORESTERHUT",
    "BUILDING_STONECUTTERHUT",
    "BUILDING_SAWMILL",
    "BUILDING_RESIDENCESMALL",
    "BUILDING_GUARDTOWERSMALL",
    "BUILDING_STORAGEAREA",
];

pub struct Running {
    pub window: Arc<Window>,
    /// It has been fullscreen since the start: the window under it is maximized the first time.
    maximize: std::cell::Cell<bool>,
    /// Until it is maximized: [`has_grown`].
    growing: std::cell::Cell<bool>,
    /// None while the app is in the background (Android drops the window).
    pub surface: Option<wgpu::Surface<'static>>,
    /// The last picture taken from it was not shown (yet), see [`next_frame`].
    unshown: bool,
    pub config: wgpu::SurfaceConfiguration,
    pub gpu: Gpu,
    pub format: wgpu::TextureFormat,
    pub scene: Option<Scene>,
    /// A match of another game than Settlers IV, in place of the scene.
    pub table: Option<table::Play>,
    /// Local split screen: the further players' views (split.rs).
    pub views: Vec<split::View>,
    /// People at this screen who play another game of the scene's match.
    pub beside: Option<split::Beside>,
    /// The bar of somebody who watches a replay in the scene.
    bar: Option<home::playback::Playback>,
    /// They want to play on from here.
    play_on: bool,
    pub menu: Option<menu::Menu>,
    /// The menu for all games, in place of the one of Settlers IV.
    pub home: Option<home::Home>,
    /// The settings over the match at the table.
    pub(crate) over: Option<home::over::Over>,
    /// The match has ended for the people here.
    pub(crate) after: home::after::After,
    /// Whose event is being handled in a split screen: their part of the window.
    pub(crate) part: home::over::Share,
    /// A match was left, and the menu is not there yet.
    pub(crate) leaving: Option<home::leave::Leaving>,
    /// For the menu that opens next.
    prepared: Option<home::Prepared>,
    /// The mouse is a finger ([`touch::imitated`]), and it is down.
    finger: bool,
    /// The campaign mission that runs, and whether it is written down as won.
    pub mission: Option<(home::Mission, bool)>,
    /// A map somebody works on, while a match tries it.
    pub bench: Option<Box<home::bench::Bench>>,
    pub drag: Option<(f64, f64)>,
    pub cursor: (f64, f64),
    pub last_frame: std::time::Instant,
    /// Nothing of the window is seen: it is covered, or on another desktop.
    unseen: bool,
    /// Frame-time log (fps.rs).
    pub fps: fps::FrameStats,
    pub last_title: std::time::Instant,
    /// Debug build mode: index into DEBUG_BUILDINGS.
    pub building: Option<usize>,
    /// Left button pressed on the map at this position (click or box).
    pub press: Option<(f64, f64)>,
    /// Right button pressed at this position (click = move order).
    pub right: Option<(f64, f64)>,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Buttons, and keys in their place, that are down in the match.
    pub(crate) begun: Vec<hands::Begun>,
    /// What the player has bound to what.
    pub(crate) known: hands::Known,
    /// The part of a wheel's step that is left over.
    pub(crate) turned: f32,
    pub(crate) debug: debug_view::DebugView,
    /// In-game cursors.
    pub cursors: cursor::Cursors,
    /// Shown instead of the menu when the game data is missing.
    pub notice: Option<notice::Notice>,
    pub touch: touch::TouchInput,
    /// Screen pixels per game pixel (> 1 on phones and tablets: the game is
    /// drawn smaller and stretched, see `upscale`).
    pub scale: f32,
    pub upscale: Option<upscale::Upscale>,
    /// What is seen while the match goes ahead.
    pub(crate) still: Option<ahead::Still>,
    /// A local game was paused because the app went to the background.
    pub paused_by_suspend: bool,
    /// The match draws the pointers of its people itself.
    pointer_hidden: bool,
    /// It stands still while the map is dragged.
    hold: hold::Hold,
    /// The on-screen keyboard is requested (a text field has the focus).
    pub ime: bool,
    /// Cut-scenes playing over the menu or before the game.
    pub video: Option<video::Player>,
    /// Game controllers as a mouse.
    #[cfg(not(target_os = "android"))]
    pub pad: pad::Pad,
    #[cfg(not(target_os = "android"))]
    pub pad_scroll: f32,
    /// Controller, keyboard/mouse or touch: which button hints to show.
    pub mode: input::Tracker,
    /// The last real mouse position (input mode: jitter is not a move).
    pub mouse: (f64, f64),
    /// The system pointer is over the window and the window has focus
    /// (border scrolling).
    pub pointer_in: bool,
    pub focused: bool,
    /// Quitting: waiting for the platform (`Platform::exit`) since then.
    pub exiting: Option<std::time::Instant>,
    /// The platform's own state for this window (`Platform::open`).
    pub ext: Option<Box<dyn std::any::Any>>,
    /// Why the program ends without having begun.
    failed: Option<anyhow::Error>,
}

struct App {
    /// The event being handled came from a controller (pad.rs).
    from_pad: bool,
    /// What the controller holds besides its button.
    pad_mods: scene::hand::Mods,
    /// The event is being handled for one view of a split screen.
    in_view: bool,
    /// What comes in are the mouse events that a finger was made into.
    of_finger: bool,
    args: Args,
    session: Option<(session::Session, u32)>,
    run: Option<Running>,
    error: Option<anyhow::Error>,
}

impl App {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let maximized = !self.args.sized && !cfg!(target_os = "android");
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Wusel Engine")
                    .with_inner_size(winit::dpi::PhysicalSize::new(
                        self.args.size.0,
                        self.args.size.1,
                    ))
                    .with_maximized(maximized)
                    .with_fullscreen(
                        self.args
                            .fullscreen
                            .then_some(winit::window::Fullscreen::Borderless(None)),
                    )
                    .with_resizable(options::on("resizable_window") || maximized || cfg!(target_os = "android"))
                    // the platform may keep the window hidden at first
                    .with_visible(!platform::get().start_hidden()),
            )?,
        );
        cursor::measure(&window);
        if self.args.fullscreen {
            log::info!("fullscreen");
        }
        let instance = Gpu::instance(Some(Box::new(el.owned_display_handle())));
        let surface = instance.create_surface(window.clone())?;
        let gpu = Gpu::new(Some(&surface), instance)?;
        crash::set_adapter(&gpu.name);
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if platform::get().defaults().vsync.unwrap_or(true) {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let (mut other, mut pages) = (None, false);
        let (scene, menu) = match self.session.take() {
            // (as from the menu, when everything else is there)
            Some((session, texture_set)) if session.running().only_s4().is_none() => {
                other = Some((session, texture_set));
                (None, None)
            }
            Some((session, texture_set)) => {
                let mut scene = Scene::new(
                    &gpu,
                    format,
                    session,
                    texture_set,
                    self.args.center,
                    self.args.zoom,
                )?;
                if self.args.wander {
                    for p in 1..=8 {
                        scene.command(Command::Wander {
                            player: p,
                            on: true,
                        });
                    }
                }
                demo_builds(&mut scene, &self.args.build);
                let map = (self.args.load.is_none() && !self.args.host && self.args.join.is_none())
                    .then_some(self.args.map.as_path());
                scene.init_flow(map);
                if !platform::get().start_hidden() {
                    scene.audio.start();
                }
                (Some(scene), None)
            }
            None if home::window::wanted() => {
                pages = true;
                (None, None)
            }
            None if !data_ready() => (None, None),
            None => {
                let mut m = menu::Menu::new(&gpu, format)?;
                if !platform::get().start_hidden() {
                    m.start_audio();
                }
                if let Some(i) = &self.args.intent {
                    m.apply_launch(i);
                } else if !settings::first_launch_done() {
                    // once: what updates, what's new and crash reports do
                    m.open_first_launch();
                    // the very first start has no news yet; this version counts as seen
                    let _ = whatsnew::question();
                } else if let Some(q) = whatsnew::question() {
                    m.set_question(Some(q));
                }
                (None, Some(m))
            }
        };
        let notice = if scene.is_none() && menu.is_none() && other.is_none() && !pages {
            Some(notice::Notice::new(&gpu, format, no_data_text())?)
        } else {
            None
        };
        let mut touch = touch::TouchInput::default();
        touch.set_screen(config.height);
        let scale = upscale::factor(config.height);
        self.run = Some(Running {
            window,
            maximize: (maximized && self.args.fullscreen).into(),
            growing: (maximized && !self.args.fullscreen).into(),
            surface: Some(surface),
            unshown: false,
            config,
            gpu,
            format,
            scene,
            table: None,
            menu,
            home: None,
            over: None,
            after: Default::default(),
            part: home::over::WHOLE,
            leaving: None,
            prepared: None,
            finger: false,
            mission: None,
            bench: None,
            views: Vec::new(),
            beside: None,
            bar: None,
            play_on: false,
            drag: None,
            cursor: (0.0, 0.0),
            last_frame: std::time::Instant::now(),
            unseen: false,
            fps: fps::FrameStats::new(),
            last_title: std::time::Instant::now(),
            building: None,
            press: None,
            right: None,
            shift: false,
            ctrl: false,
            alt: false,
            begun: Vec::new(),
            known: Default::default(),
            turned: 0.0,
            debug: Default::default(),
            cursors: Default::default(),
            notice,
            touch,
            scale,
            upscale: None,
            still: None,
            paused_by_suspend: false,
            pointer_hidden: false,
            hold: hold::Hold::default(),
            ime: false,
            video: None,
            #[cfg(not(target_os = "android"))]
            pad: pad::Pad::new(),
            #[cfg(not(target_os = "android"))]
            pad_scroll: 0.0,
            mode: input::Tracker::new(cfg!(target_os = "android")),
            mouse: (0.0, 0.0),
            pointer_in: false,
            focused: true,
            exiting: None,
            ext: None,
            failed: None,
        });
        let r = self.run.as_mut().unwrap();
        if let Some((session, texture_set)) = other {
            let (seats, title) = (table::people(&session), title_of(&self.args));
            let begin = home::Begin { session, texture_set, title, map: None, seats, mission: None, trial: false };
            home::window::begin(r, self.args.zoom, begin)?;
        }
        if pages && !platform::get().start_hidden() {
            home::leave::start(r, self.args.intent.clone());
            return Ok(());
        }
        if pages {
            return first_pages(r, self.args.intent.as_ref());
        }
        opened(r, self.args.intent.is_some());
        Ok(())
    }
}

/// The pages for the first time, and what a launcher asked for.
fn first_pages(r: &mut Running, intent: Option<&menu::LaunchIntent>) -> Result<()> {
    match home::window::open(r) {
        Ok(()) => {}
        // (whoever has a game sees what went wrong, all others what to do)
        Err(e) if data_ready() => return Err(e),
        Err(e) => {
            log::error!("menu: {e:#}");
            r.notice = Some(notice::Notice::new(&r.gpu, r.format, no_data_text())?);
        }
    }
    if let (Some(h), Some(i)) = (r.home.as_mut(), intent) {
        h.launch(i);
    }
    opened(r, intent.is_some());
    r.window.request_redraw();
    Ok(())
}

/// There is something to see: the platform, the controllers and the start-up videos come in.
fn opened(r: &mut Running, asked: bool) {
    platform::get().open(r);
    #[cfg(not(target_os = "android"))]
    for _ in 0..r.pad.connected() {
        r.mode.pad_connected(r.pad.family());
    }
    // the start-up videos, on every start as in the original (the
    // "videos" option turns them off)
    if menu_audio(r).is_some()
        && !asked
        && !releases::is_on_the_way()
        && !platform::get().hidden(r)
        && let Some(dir) = wusel_formats::install::find()
    {
        r.video = video::Player::of(&dir, &video::STARTUP);
        if r.video.is_some() {
            menu_audio(r).unwrap().stop_music();
        }
    }
}

/// The sound of the menu that is shown.
fn menu_audio(r: &mut Running) -> Option<&mut audio::Audio> {
    match (r.menu.as_mut(), r.home.as_mut()) {
        (Some(m), _) => Some(m.audio_mut()),
        (None, h) => h?.audio_mut(),
    }
}

impl Running {
    /// The size of the game's screen in game pixels.
    fn view_size(&self) -> (u32, u32) {
        upscale::game_size((self.config.width, self.config.height), self.scale)
    }
}

/// The engine plays the original game only: the Vanilla preset, or a
/// launcher that asks for it.
pub fn vanilla() -> bool {
    options::forced_vanilla() || options::active().id == options::BUILTIN[options::VANILLA]
}

/// What to do when the game data was not found.
/// The game data is there and complete enough to start the menu.
fn data_ready() -> bool {
    #[cfg(target_os = "android")]
    if android::exe_missing().is_some() {
        return false;
    }
    install::find().is_some()
}

fn no_data_text() -> Vec<String> {
    // (one paragraph: `Notice` breaks it where the window ends)
    let lines = |key: &str| -> Vec<String> {
        let mut all = String::new();
        for l in tr!(key).lines() {
            // (no space between Chinese letters)
            if all.chars().next_back().is_some_and(|c| c < '\u{2e80}') {
                all.push(' ');
            }
            all += l;
        }
        vec![all]
    };
    #[cfg(target_os = "android")]
    if let Some(d) = android::exe_missing() {
        let mut v = lines("nodata-exe-title");
        v.push(String::new());
        v.extend(lines("nodata-exe-found"));
        v.push(d.display().to_string());
        v.extend(lines("nodata-exe-body"));
        v.push(String::new());
        v.extend(lines(if android::needs_all_files_access() { "nodata-tap-allow" } else { "nodata-tap-again" }));
        return v;
    }
    let mut v = lines("nodata-title");
    v.push(String::new());
    v.extend(lines("nodata-body"));
    v.push(String::new());
    #[cfg(target_os = "android")]
    {
        // (three are enough: a long list makes the letters small)
        let all = android::data_candidates();
        let short = |p: &&PathBuf| ["0/WuselEngine", "0/Download/S4"].iter().any(|e| p.ends_with(e));
        v.extend(all.iter().take(1).chain(all.iter().skip(1).filter(short)).map(|p| p.display().to_string()));
    }
    #[cfg(not(target_os = "android"))]
    v.extend(lines("nodata-env"));
    v.push(String::new());
    v.extend(lines("nodata-folders"));
    #[cfg(target_os = "android")]
    {
        v.push(String::new());
        v.extend(lines(if android::needs_all_files_access() { "nodata-all-files" } else { "nodata-tap-again" }));
    }
    v
}

#[cfg(not(target_os = "android"))]
impl App {
    /// Controllers: their mouse events go through `window_event`, the rest
    /// (scrolling, Escape, fullscreen) is done here.
    fn poll_pad(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_mut() else { return };
        if r.table.is_some() || r.home.is_some() {
            return; // they read the devices themselves
        }
        if home::over::is_open(r) {
            return r.pad.drop_input(); // (and the pages do)
        }
        if r.is_split() && r.scene.is_some() {
            self.poll_pads_split(el);
            return;
        }
        let k = if r.scene.is_some() { r.scale as f64 } else { 1.0 };
        r.pad.set_pos(r.cursor.0 * k, r.cursor.1 * k);
        if r.scene.is_some() {
            hands::keys(r);
        }
        let known = std::mem::take(&mut r.known);
        let actions = r.pad.poll((r.config.width, r.config.height), known.keys().filter(|_| r.scene.is_some()));
        r.known = known;
        // controllers switched off: their input is read and dropped
        if actions.is_empty() || !settings::get().controller {
            return;
        }
        let id = r.window.id();
        r.mode.pad_input(r.pad.family());
        // an overlay of the platform takes the buttons themselves, not
        // their mouse clicks
        let overlay = platform::get().overlay_open(r);
        for a in actions {
            let Some(r) = self.run.as_mut() else { return };
            if let (pad::Action::Button(b, true), Some(m)) = (&a, r.menu.as_mut()) {
                if m.question_button(*b) {
                    continue;
                }
            }
            let nav = match &a {
                pad::Action::Button(b, down) => Some(input::PadNav::Button(*b, *down)),
                pad::Action::Nav(d) => Some(input::PadNav::Nav(*d)),
                pad::Action::NavX(d) => Some(input::PadNav::NavX(*d)),
                _ => None,
            };
            if let (Some(n), true) = (nav, overlay) {
                platform::get().pad(r, el, n);
                continue;
            }
            match (&a, overlay) {
                (pad::Action::ToggleFullscreen, _) => {}
                (_, true) | (pad::Action::Button(..) | pad::Action::Nav(_) | pad::Action::NavX(_), false) => continue,
                _ => {}
            }
            match a {
                pad::Action::Button(..) | pad::Action::Nav(_) | pad::Action::NavX(_) => {}
                pad::Action::Event(ev) => {
                    if let WindowEvent::CursorMoved { position, .. } = &ev {
                        // the system pointer follows (where the platform allows)
                        let _ = r.window.set_cursor_position(*position);
                    }
                    self.from_pad = true;
                    self.window_event(el, id, ev);
                    self.from_pad = false;
                }
                pad::Action::Hand(button, down, mods) => {
                    self.pad_mods = mods;
                    self.from_pad = true;
                    self.window_event(el, id, pad::button_event(button, down));
                    self.from_pad = false;
                    self.pad_mods = Default::default();
                }
                pad::Action::Do(action) => hands::act(r, el, action),
                pad::Action::Before(act) => bar_act(r, 0, &act),
                pad::Action::Pan(dx, dy) => {
                    if let Some(sc) = r.scene.as_mut() {
                        let k = r.scale;
                        let cam = &mut sc.camera;
                        cam.center[0] += dx / k / cam.zoom;
                        cam.center[1] += dy / k / cam.zoom;
                    } else if let Some(m) = r.menu.as_mut() {
                        // lists: a line per ~40 pixels of push
                        r.pad_scroll += dy;
                        let lines = (r.pad_scroll / 40.0) as i32;
                        if lines != 0 {
                            r.pad_scroll -= lines as f32 * 40.0;
                            m.scroll(-lines);
                        }
                    }
                }
                pad::Action::Escape => {
                    if r.video.is_some() || r.notice.is_some() {
                        // a click skips / acts the same
                    } else if r.scene.is_some() {
                        game_escape(r, el);
                    } else if let Some(m) = r.menu.as_mut() {
                        // the main menu stays (no quitting by accident)
                        m.escape();
                    }
                }
                pad::Action::ToggleFullscreen if options::on("fullscreen_key") => toggle_fullscreen(r),
                pad::Action::ToggleFullscreen => {}
            }
            if let Some(r) = self.run.as_mut() {
                r.window.request_redraw();
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
impl App {
    /// Split screen: controller n drives view n.
    fn poll_pads_split(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_mut() else { return };
        let sizes: Vec<(u32, u32)> = r.layout().views.iter().map(|q| (q[2], q[3])).collect();
        let others = r.beside.as_ref().map_or(0, |b| b.play.seats.len());
        hands::keys(r);
        let known = std::mem::take(&mut r.known);
        let actions = known.keys().map_or_else(Vec::new, |keys| r.pad.poll_split(&sizes, others, keys));
        r.known = known;
        // a table reads its people's controllers itself, once it knows them
        for (seat, device) in r.pad.take_handed_out() {
            if let Some(b) = &mut r.beside {
                b.play.hand_out(seat, &device);
            }
        }
        if actions.is_empty() || !settings::get().controller {
            return;
        }
        r.mode.pad_input(r.pad.family());
        for (slot, a) in actions {
            let Some(r) = self.run.as_mut() else { return };
            if r.scene.is_none() {
                return;
            }
            match a {
                pad::Action::Event(ev) => {
                    self.from_pad = true;
                    self.view_event(el, slot, ev, true);
                    self.from_pad = false;
                }
                pad::Action::Hand(button, down, mods) => {
                    self.pad_mods = mods;
                    self.from_pad = true;
                    self.view_event(el, slot, pad::button_event(button, down), true);
                    self.from_pad = false;
                    self.pad_mods = Default::default();
                }
                pad::Action::Before(act) => bar_act(r, slot, &act),
                pad::Action::Do(action) => self.as_view(el, slot, |app, el| {
                    if let Some(r) = app.run.as_mut() {
                        hands::act(r, el, action);
                    }
                }),
                pad::Action::Pan(dx, dy) => {
                    let k = sizes.get(slot).map_or(1.0, |s| upscale::factor(s.1));
                    let cam = if slot == 0 {
                        r.scene.as_mut().map(|s| &mut s.camera)
                    } else {
                        r.views.get_mut(slot - 1).map(|v| &mut v.scene.camera)
                    };
                    if let Some(cam) = cam {
                        cam.center[0] += dx / k / cam.zoom;
                        cam.center[1] += dy / k / cam.zoom;
                    }
                }
                pad::Action::Escape => {
                    game_escape(r, el);
                }
                pad::Action::ToggleFullscreen if options::on("fullscreen_key") => toggle_fullscreen(r),
                pad::Action::ToggleFullscreen => {}
                pad::Action::Button(..) | pad::Action::Nav(_) | pad::Action::NavX(_) => {}
            }
            if let Some(r) = self.run.as_mut() {
                r.window.request_redraw();
            }
        }
    }
}

impl App {
    /// Handle a pointer or key event in view `i` of a split screen: the
    /// view's scene and pointer state take the window's place while it
    /// runs (`local`: the event is in view pixels already).
    fn view_event(&mut self, el: &ActiveEventLoop, i: usize, event: WindowEvent, local: bool) {
        let Some(r) = self.run.as_mut() else { return };
        let id = r.window.id();
        let Some(rect) = r.layout().views.get(i).copied() else { return };
        let event = match event {
            WindowEvent::CursorMoved { device_id, position } if !local => WindowEvent::CursorMoved {
                device_id,
                position: winit::dpi::PhysicalPosition::new(position.x - rect[0] as f64, position.y - rect[1] as f64),
            },
            e => e,
        };
        self.as_view(el, i, |app, el| app.window_event(el, id, event));
    }

    /// The mouse is there now, says somebody else than the system.
    fn pointer_at(&mut self, el: &ActiveEventLoop, (x, y): hold::At) {
        let Some(r) = self.run.as_ref() else { return };
        let position = winit::dpi::PhysicalPosition::new(x, y);
        self.window_event(el, r.window.id(), WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position });
    }

    /// Do something while view `i` has the window's place.
    fn as_view(&mut self, el: &ActiveEventLoop, i: usize, what: impl FnOnce(&mut App, &ActiveEventLoop)) {
        let Some(r) = self.run.as_mut() else { return };
        let (fw, fh) = (r.config.width, r.config.height);
        let Some(rect) = r.layout().views.get(i).copied() else { return };
        let swap = |r: &mut Running, v: usize| {
            let Running { scene, views, drag, cursor, press, right, building, begun, .. } = r;
            let (Some(sc), Some(view)) = (scene.as_mut(), views.get_mut(v)) else { return };
            std::mem::swap(sc, &mut view.scene);
            // the game's session stays in the active scene
            std::mem::swap(&mut sc.session, &mut view.scene.session);
            let inp = &mut view.input;
            std::mem::swap(drag, &mut inp.drag);
            std::mem::swap(cursor, &mut inp.cursor);
            std::mem::swap(press, &mut inp.press);
            std::mem::swap(right, &mut inp.right);
            std::mem::swap(building, &mut inp.building);
            std::mem::swap(begun, &mut inp.begun);
        };
        if i > 0 {
            swap(r, i - 1);
        }
        let active = r.scene.as_ref().map(|s| s.uid);
        r.config.width = rect[2];
        r.config.height = rect[3];
        r.scale = upscale::factor(rect[3]);
        r.part = home::over::share(rect, (fw, fh));
        self.in_view = true;
        what(self, el);
        self.in_view = false;
        let Some(r) = self.run.as_mut() else { return };
        r.config.width = fw;
        r.config.height = fh;
        r.scale = upscale::factor(fh);
        r.part = home::over::WHOLE;
        if r.scene.as_ref().map(|s| s.uid) != active {
            // the game was left or another one started: no more views
            r.views.clear();
        } else if i > 0 {
            swap(r, i - 1);
        }
    }
}

/// People on other devices are in a match or a room with this one: it has to go on when nobody
/// looks.
fn others_wait(r: &Running) -> bool {
    r.table.as_ref().is_some_and(|t| t.session.is_shared())
        || r.scene.as_ref().is_some_and(|s| s.session.is_shared())
        || r.home.as_ref().is_some_and(|h| h.in_room())
        || r.menu.as_ref().is_some_and(|m| m.in_lobby())
}

/// A phone shows another app, and there is next to nothing to do here.
fn is_away(r: &Running) -> bool {
    r.surface.is_none() && !others_wait(r)
}

/// A downloaded update: ask once in the menu whether to restart now.
fn update_question(m: &mut menu::Menu) {
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    updater::look_again();
    if m.take_answer("update") == Some(0) {
        updater::restart_now();
    }
    if let updater::Status::Ready(v) = updater::status()
        && m.question.is_none()
        && !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        m.set_question(Some(whatsnew::restart_question(&v)));
    }
}

/// Split screen: the views belong to the scene shown (else they go).
fn check_views(r: &mut Running) {
    let shown = r.scene.as_ref().map(|s| s.uid);
    r.views.retain(|v| Some(v.primary) == shown);
    r.beside.take_if(|b| Some(b.primary) != shown);
}

impl Running {
    /// Several people share the window, and one of them has the scene.
    fn is_split(&self) -> bool {
        !self.views.is_empty() || self.beside.is_some()
    }

    fn layout(&self) -> split::Layout {
        split::layout(self.views.len() + 1, self.beside.as_ref(), self.config.width, self.config.height)
    }
}

/// The buttons for fingers take one for themselves, in any view of Settlers IV.
fn on_buttons(r: &mut Running, t: &winit::event::Touch) -> bool {
    let (rects, idle) = (r.layout().views, r.touch.idle());
    let starts = t.phase == winit::event::TouchPhase::Started;
    let (x, y) = (t.location.x, t.location.y);
    let mut on = None;
    for (sc, rect) in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)).zip(rects) {
        let [left, top, w, h] = rect.map(f64::from);
        let here = x >= left && x < left + w && y >= top && y < top + h;
        if starts && here {
            sc.touch_ui = true;
        }
        // (the second finger on the land zooms)
        if on.is_none() && (!starts || here && idle) {
            let k = f64::from(upscale::factor(rect[3]));
            let mut own = *t;
            own.location = ((x - left) / k, (y - top) / k).into();
            on = sc.press_button(&own);
        }
        if here {
            r.touch.select = sc.select_mode;
        }
    }
    if on == Some(Some(fingers::Key::Minute)) {
        r.scene.as_mut().map(scene::Scene::skip_minute);
    }
    on.is_some()
}

/// Advance the game (and every view of a split screen).
fn advance_scene(r: &mut Running, ms: f32) {
    check_views(r);
    let Some(sc) = r.scene.as_mut() else { return };
    split::pass(sc, &mut r.views, r.beside.as_mut(), ms);
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        match self.run.as_mut() {
            None => {
                if let Err(e) = self.start(el) {
                    self.error = Some(e);
                    el.exit();
                }
            }
            Some(r) if r.surface.is_none() => {
                // back from the background: the window is new (Android)
                match r.gpu.instance.create_surface(r.window.clone()) {
                    Ok(s) => {
                        let size = r.window.inner_size();
                        r.config.width = size.width.max(1);
                        r.config.height = size.height.max(1);
                        s.configure(&r.gpu.device, &r.config);
                        r.surface = Some(s);
                        r.unshown = false;
                        r.window.request_redraw();
                        wusel_sound::device::rest(false);
                        if r.notice.is_some() {
                            // back from the settings or the file manager
                            retry_data(r);
                        }
                        if let Some(m) = r.menu.as_mut() {
                            m.mute(false);
                        }
                        if let Some(h) = r.home.as_mut() {
                            h.mute(false);
                            // the player may have copied a game, or allowed us to see it
                            h.returned();
                        }
                        if let Some(h) = home::over::pages_mut(r) {
                            h.returned();
                        }
                        if let Some(t) = r.table.as_mut() {
                            t.mute(false);
                            if std::mem::take(&mut r.paused_by_suspend) {
                                t.pause(false);
                            }
                            r.last_frame = std::time::Instant::now();
                        }
                        if let Some(b) = r.beside.as_mut() {
                            b.play.mute(false);
                        }
                        if let Some(sc) = r.scene.as_mut() {
                            sc.audio.mute(false);
                            if std::mem::take(&mut r.paused_by_suspend) {
                                sc.net.local_paused = false;
                            }
                            r.last_frame = std::time::Instant::now();
                        }
                    }
                    Err(e) => log::error!("surface: {e}"),
                }
            }
            Some(_) => {}
        }
    }

    /// The app went to the background (Android): no window. A local game
    /// is saved and paused, sound is muted; `resumed` undoes it.
    fn suspended(&mut self, _el: &ActiveEventLoop) {
        let Some(r) = self.run.as_mut() else { return };
        r.surface = None;
        if let Some(m) = r.menu.as_mut() {
            m.mute(true);
        }
        if let Some(h) = r.home.as_mut() {
            h.mute(true);
        }
        if let Some(t) = r.table.as_mut() {
            t.mute(true);
            t.autosave_now(true);
            if !t.session.is_shared() && !t.paused() {
                t.pause(true);
                r.paused_by_suspend = true;
            }
        }
        if r.scene.is_some() {
            if r.scene.as_ref().is_some_and(|s| !s.session.is_shared()) {
                quick_save(r);
                let sc = r.scene.as_mut().unwrap();
                if !sc.net.local_paused {
                    sc.net.local_paused = true;
                    r.paused_by_suspend = true;
                }
            }
            r.scene.as_mut().unwrap().audio.mute(true);
            if let Some(b) = r.beside.as_mut() {
                b.play.mute(true);
            }
        }
        // (last: it is quiet, and then there is no sound at all)
        if !others_wait(r) {
            wusel_sound::device::rest(true);
        }
    }

    /// Keep the simulation and the network going when no frames are drawn
    /// (minimized or hidden window): other players would wait for us.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_mut() else { return };
        r.touch.pass();
        let now = std::time::Instant::now();
        let mut sleep = std::time::Duration::from_millis(50);
        if r.leaving.is_some() {
            home::leave::idle(r, el);
            sync_ime(r);
            return el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(now + sleep));
        }
        // the platform's turn: launcher, online services, switching games
        match platform::get().frame(r, el) {
            Some(platform::Action::Start(session, ts)) => start_scene(r, &self.args, session, ts),
            Some(platform::Action::Menu(a)) if r.home.is_some() => {
                home::window::act(r, &self.args, el, home::Act::Platform(a));
            }
            Some(platform::Action::Menu(a)) if r.menu.is_some() => menu_action(r, &self.args, el, a),
            _ => {}
        }
        let Some(r) = self.run.as_mut() else { return };
        check_views(r);
        if r.video.is_some() {
            r.window.request_redraw();
        } else if home::over::is_open(r) {
            if now - r.last_frame > std::time::Duration::from_millis(100) {
                let id = r.window.id();
                for missed in home::over::step(r, &self.args, el) {
                    self.window_event(el, id, missed);
                }
            }
        } else if let Some(t) = r.table.as_mut() {
            if now - r.last_frame > std::time::Duration::from_millis(100) {
                t.advance((now - r.last_frame).as_secs_f32() * 1000.0);
                r.last_frame = now;
            }
        } else if r.scene.is_some() {
            if now - r.last_frame > std::time::Duration::from_millis(100) {
                advance_scene(r, (now - r.last_frame).as_secs_f32() * 1000.0);
                r.last_frame = now;
            }
            game_housekeeping(r, el);
        } else if r.home.is_some() {
            // (out of sight and with nobody waiting the pages stand still)
            if !is_away(r) {
                sleep = home::window::idle(r, &self.args, el);
            }
        } else if let Some(menu) = r.menu.as_mut() {
            update_question(menu);
            if menu.label_due() {
                r.window.request_redraw();
            }
            if let Some(menu::MenuAction::Started(session, ts)) = menu.update() {
                start_scene(r, &self.args, session, ts);
            }
        }
        let Some(r) = self.run.as_mut() else { return };
        change_menu(r, el);
        #[cfg(not(target_os = "android"))]
        if !self.run.as_ref().is_some_and(|r| platform::get().hidden(r)) {
            self.poll_pad(el);
        }
        if let Some(back) = self.run.as_mut().and_then(hold::look) {
            self.pointer_at(el, back);
        }
        // a tap on a text field: the keyboard comes up right away
        if let Some(r) = self.run.as_mut() {
            sync_ime(r);
            update_cursor(r, el);
        }
        if self.run.as_ref().is_some_and(is_away) {
            sleep = std::time::Duration::from_secs(1);
        }
        el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(now + sleep));
    }

    fn device_event(&mut self, el: &ActiveEventLoop, id: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        let Some(r) = self.run.as_mut() else { return };
        if let winit::event::DeviceEvent::MouseMotion { delta } = event {
            // (points of a Mac, pixels elsewhere)
            let k = if cfg!(target_os = "macos") { r.window.scale_factor() } else { 1.0 };
            if let Some(to) = r.hold.motion((delta.0 * k, delta.1 * k)) {
                return self.pointer_at(el, to);
            }
        }
        if home::over::is_open(r) {
            if let Some(h) = home::over::pages_mut(r) {
                h.device_event(id, &event);
            }
        } else if let Some(t) = r.table.as_mut() {
            t.device_event(id, &event);
        } else if let Some(b) = r.beside.as_mut() {
            b.play.device_event(id, &event);
        } else if let Some(h) = r.home.as_mut() {
            h.device_event(id, &event);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(r) = self.run.as_mut() else { return };
        if matches!(event, WindowEvent::Resized(_)) {
            has_grown(r);
        }
        // hidden by the platform, or a game being left for another: no
        // input, nothing drawn
        if platform::get().hidden(r) || r.scene.as_ref().is_some_and(|s| s.frozen) {
            if matches!(event, WindowEvent::CloseRequested) {
                el.exit();
            }
            return;
        }
        let event = match touch::imitated() && !self.in_view && !self.of_finger {
            true => match touch::imitate(event, &mut r.mouse, &mut r.finger) {
                Some(e) => e,
                None => return,
            },
            false => event,
        };
        let event = match event {
            WindowEvent::CursorMoved { device_id, position } if !self.from_pad && !self.of_finger && !self.in_view => {
                let (x, y) = r.hold.moved(&*r.window, (position.x, position.y));
                WindowEvent::CursorMoved { device_id, position: winit::dpi::PhysicalPosition::new(x, y) }
            }
            e => e,
        };
        if !self.from_pad {
            match &event {
                WindowEvent::KeyboardInput { .. } => r.mode.key_input(),
                WindowEvent::CursorMoved { position, .. } => {
                    let d = (position.x - r.mouse.0, position.y - r.mouse.1);
                    r.mouse = (position.x, position.y);
                    r.pointer_in = true;
                    r.mode.mouse_moved(d.0 as f32, d.1 as f32);
                }
                WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } => {
                    r.mode.mouse_button()
                }
                WindowEvent::Touch(_) => r.mode.touch(),
                WindowEvent::CursorLeft { .. } => r.pointer_in = false,
                WindowEvent::Focused(f) => r.focused = *f,
                WindowEvent::Occluded(o) => r.unseen = *o,
                _ => {}
            }
        }
        if (r.table.is_some() || r.scene.is_some()) && !home::over::is_open(r)
            && let Some(press) = r.debug.event(&event)
        {
            match press {
                debug_view::Press::Look { back } => look_further(r, back),
                debug_view::Press::Own => look_at(r, None),
                debug_view::Press::Done => {}
            }
            r.window.request_redraw();
            return;
        }
        if r.video.is_some() {
            video_event(r, el, event);
            return;
        }
        if r.leaving.is_some() {
            home::leave::event(r, el, event);
            return;
        }
        if home::over::is_open(r) {
            // (the match does not know what happened meanwhile)
            for missed in home::over::event(r, &self.args, el, event) {
                self.window_event(el, id, missed);
            }
            return;
        }
        if r.table.is_some() {
            table_event(r, el, event);
            return;
        }
        if r.home.is_some() {
            home::window::event(r, &self.args, el, event);
            return;
        }
        // the bar of a replay lies over all views
        if !self.in_view && !self.of_finger && bar_event(r, &event) {
            r.window.request_redraw();
            return;
        }
        // people who play another game have a part of the window, and what
        // happens there is not for the scene
        let mouse = r.hold.from().unwrap_or(r.mouse);
        if !self.in_view && r.scene.is_some()
            && let Some(area) = r.layout().table
            && let Some(b) = r.beside.as_mut()
            && b.event(&event, area, mouse)
        {
            r.window.request_redraw();
            return;
        }
        // split screen: pointer events go to the view under the mouse,
        // keys to the first view
        if !self.in_view && r.is_split() && r.scene.is_some() {
            let rects = r.layout().views;
            let route = match &event {
                // (a hand that drags a map stays in its view)
                WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } => {
                    Some(split::view_at(&rects, mouse.0, mouse.1))
                }
                WindowEvent::KeyboardInput { .. } => Some(0),
                _ => None,
            };
            if let Some(i) = route {
                self.view_event(el, i, event, false);
                return;
            }
        }
        if let WindowEvent::Touch(t) = event {
            let menu = r.scene.is_none();
            if on_buttons(r, &t) {
                r.window.request_redraw();
                return;
            }
            let events = r.touch.handle(t, menu);
            #[cfg(target_os = "android")]
            if events.iter().any(|e| {
                matches!(
                    e,
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        button: MouseButton::Left | MouseButton::Right,
                        ..
                    }
                )
            }) {
                android::haptic_tick();
            }
            self.of_finger = true;
            for ev in events {
                self.window_event(el, id, ev);
            }
            self.of_finger = false;
            return;
        }
        if let WindowEvent::Resized(s) = &event {
            r.touch.set_screen(s.height);
            r.scale = upscale::factor(s.height);
        }
        // the game works in game pixels (the menu scales itself)
        let event = match event {
            WindowEvent::CursorMoved {
                device_id,
                position,
            } if r.scene.is_some() && r.scale != 1.0 => WindowEvent::CursorMoved {
                device_id,
                position: winit::dpi::PhysicalPosition::new(
                    position.x / r.scale as f64,
                    position.y / r.scale as f64,
                ),
            },
            e => e,
        };
        // Android's back key acts as Escape
        let event = match event {
            WindowEvent::KeyboardInput {
                device_id,
                mut event,
                is_synthetic,
            } => {
                if event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack)
                {
                    event.physical_key = PhysicalKey::Code(KeyCode::Escape);
                }
                WindowEvent::KeyboardInput {
                    device_id,
                    event,
                    is_synthetic,
                }
            }
            e => e,
        };
        if r.notice.is_some() {
            notice_event(r, el, event);
            return;
        }
        sync_ime(r);
        if r.scene.is_none() {
            menu_event(r, &self.args, el, event);
            return;
        }
        if platform::get().window_event(r, el, &event) {
            r.window.request_redraw();
            return;
        }
        if hands::stops(r, &event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => request_exit(r, el),
            WindowEvent::Resized(s) => {
                r.config.width = s.width.max(1);
                r.config.height = s.height.max(1);
                if let Some(sf) = &r.surface {
                    sf.configure(&r.gpu.device, &r.config);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let sc = r.scene.as_mut().unwrap();
                // the save page's name field has the keyboard
                if let PhysicalKey::Code(code) = event.physical_key {
                    if !sc.wants_text() && sc.ui.asks_to_load() {
                        let answer = match code {
                            KeyCode::Enter | KeyCode::NumpadEnter if !event.repeat => sc.ui.answer(true),
                            KeyCode::Escape => sc.ui.answer(false),
                            _ => None,
                        };
                        if answer.is_some() {
                            ui_event(r, answer);
                            r.window.request_redraw();
                            return;
                        }
                    }
                    let sc = r.scene.as_mut().unwrap();
                    if !sc.wants_text() && sc.cheat_key(code, Mods::new(r.shift, r.ctrl, r.alt), event.repeat) {
                        r.window.request_redraw();
                        return;
                    }
                    if let Some(ev) = sc.ui.edit_key(code) {
                        ui_event(r, ev);
                        return;
                    }
                }
                let sc = r.scene.as_mut().unwrap();
                if let Some(t) = event.text.as_deref() {
                    if !matches!(event.physical_key, PhysicalKey::Code(KeyCode::Escape))
                        && sc.ui.type_text(t)
                    {
                        return;
                    }
                }
                if sc
                    .net
                    .key(&mut sc.session, event.physical_key, event.text.as_deref())
                {
                    r.window.request_redraw();
                    return;
                }
                hands::key_down(r, el, &event);
            }
            WindowEvent::KeyboardInput { event, .. } => hands::key_up(r, el, &event),
            WindowEvent::Focused(false) => hands::let_go(r),
            WindowEvent::MouseInput { state, button, .. } => {
                // (a finger and a controller say themselves what they mean)
                let fixed = (self.from_pad || self.of_finger).then_some(self.pad_mods);
                hands::mouse(r, el, state, button, fixed);
            }
            WindowEvent::ModifiersChanged(m) => {
                r.shift = m.state().shift_key();
                r.ctrl = m.state().control_key();
                r.alt = m.state().alt_key();
            }
            WindowEvent::CursorMoved { position, .. } => {
                if hands::drag(r, (position.x, position.y)) {
                    return;
                }
                r.cursor = (position.x, position.y);
                if let Some((x, y)) = r.press {
                    // selection box once the pointer moved a bit
                    let sc = r.scene.as_mut().unwrap();
                    let far = (position.x - x).abs() + (position.y - y).abs() > 6.0;
                    if far || sc.mil.drag_box.is_some() {
                        sc.mil.drag_box =
                            Some([x as f32, y as f32, position.x as f32, position.y as f32]);
                    }
                }
                r.scene.as_mut().unwrap().cursor = (position.x as f32, position.y as f32);
                r.scene
                    .as_mut()
                    .unwrap()
                    .ui
                    .mouse_move(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => hands::wheel(r, el, delta, self.from_pad || self.of_finger),
            WindowEvent::RedrawRequested => {
                home::over::look(r);
                if ahead::frame(r, el) {
                    return;
                }
                let Some(frame) = next_frame(r) else { return };
                let now = std::time::Instant::now();
                let interval = now - r.last_frame;
                border_scroll(r, interval.as_secs_f32());
                watch_scene(r, interval.as_secs_f32());
                advance_scene(r, interval.as_secs_f32() * 1000.0);
                let sim = now.elapsed();
                r.last_frame = now;
                if game_housekeeping(r, el) {
                    return;
                }
                beside_frame(r, interval.as_secs_f32());
                if r.scene.is_none() {
                    return;
                }
                if now - r.last_title > std::time::Duration::from_secs(1) {
                    r.last_title = now;
                    let status = r.scene.as_mut().unwrap().session.status();
                    r.window.set_title(&format!(
                        "Wusel Engine — player {}{status}",
                        r.scene.as_mut().unwrap().player
                    ));
                }
                let sc = r.scene.as_mut().unwrap();
                sc.hints = r.mode.hints();
                sc.finger = r.mode.mode() == input::InputMode::Touch;
                let rects = r.layout().views;
                let scenes = r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene));
                split::stretch(scenes, &rects);
                platform::get().before_draw(r, el);
                if r.scene.is_none() {
                    return;
                }
                let view = frame.texture.create_view(&Default::default());
                draw_match(r, &view);
                draw_debug(r, &view);
                show(r, frame);
                r.fps.frame(interval, now.elapsed(), sim);
                r.debug.frame(interval, now.elapsed());
                r.window.request_redraw();
            }
            _ => {}
        }
    }
}

/// The match in the window, as all who share it see it.
fn draw_match(r: &mut Running, view: &wgpu::TextureView) {
    let (w, h) = (r.config.width, r.config.height);
    if let Some(t) = r.table.as_mut() {
        return t.render(&r.gpu, view, (w, h));
    }
    check_views(r);
    let (split, (vw, vh)) = (r.is_split(), r.view_size());
    let Some(sc) = r.scene.as_mut() else { return };
    let bar = r.bar.as_mut().filter(|_| sc.session.is_replay());
    if split {
        split::render(&r.gpu, view, w, h, sc, &mut r.views, r.beside.as_mut());
    } else if r.scale > 1.0 {
        let up = r.upscale.get_or_insert_with(|| upscale::Upscale::new(&r.gpu, r.format));
        let target = up.target(&r.gpu, (vw, vh));
        sc.render(&r.gpu, &target, vw, vh);
        up.present(&r.gpu, view);
    } else {
        sc.render(&r.gpu, view, w, h);
    }
    if let Some(bar) = bar {
        bar.render(&r.gpu, view, (w, h));
    }
}

/// An event of the window for the bar of a replay. False: it is for the match.
fn bar_event(r: &mut Running, event: &WindowEvent) -> bool {
    let (Some(sc), Some(bar)) = (r.scene.as_mut(), r.bar.as_mut()) else { return false };
    let typing = sc.wants_text();
    let session::Session::Replay(v) = &mut sc.session else { return false };
    bar.window_event(v, event, typing, &mut r.play_on)
}

/// Somebody uses it with a controller.
#[cfg(not(target_os = "android"))]
fn bar_act(r: &mut Running, seat: usize, act: &wusel_input::mapper::Act) {
    let (Some(sc), Some(bar)) = (r.scene.as_mut(), r.bar.as_mut()) else { return };
    if let session::Session::Replay(v) = &mut sc.session {
        r.play_on |= bar.pad(v, seat, act);
    }
}

/// Before a frame of the scene: if it is a replay, its bar, and where everybody looks.
fn watch_scene(r: &mut Running, dt: f32) {
    let (size, rects) = ((r.config.width, r.config.height), r.layout().views);
    let scale = if r.is_split() { 1.0 } else { r.scale.max(1.0) };
    let replay = r.scene.as_mut().and_then(|sc| if let session::Session::Replay(v) = &mut sc.session { Some(v) } else { None });
    let Some(v) = replay else {
        r.bar = None;
        #[cfg(not(target_os = "android"))]
        r.pad.before.clear();
        return;
    };
    let bar = r.bar.get_or_insert_with(|| home::playback::Playback::new(&r.gpu, r.format));
    r.play_on |= bar.frame(v, dt, size);
    #[cfg(not(target_os = "android"))]
    {
        r.pad.before = (0..rects.len()).map(|i| bar.contexts(i)).collect();
    }
    let below = bar.bottom() / scale;
    if let Some(sc) = r.scene.as_mut() {
        split::look_along(sc, &mut r.views, &rects, below, dt);
    }
}

/// For pictures without a window: whom the debug view looks at.
fn looked_at() -> Option<u8> {
    std::env::var("WUSEL_LOOK").ok()?.parse().ok()
}

/// Whom the people at this screen look at with the debug view.
fn looks(r: &Running) -> debug_view::Looks {
    match (&r.table, &r.scene) {
        (Some(t), _) => debug_view::Looks { may: t.may_look(), at: t.looks_at(), plays: !t.session.is_replay(), speed: t.speed() },
        (_, Some(sc)) => {
            let (may, plays) = (sc.may_look() && !r.is_split(), !sc.session.is_replay());
            debug_view::Looks { may, at: sc.looks_at(), plays, speed: sc.speed_now() }
        }
        _ => debug_view::Looks::default(),
    }
}

fn look_at(r: &mut Running, player: Option<u8>) {
    if let Some(t) = &mut r.table {
        t.look_at(player);
    } else if let Some(sc) = &mut r.scene {
        r.building = None;
        sc.look_at(player);
    }
}

/// At the next player, or the one before; after the last one it is the own view again.
fn look_further(r: &mut Running, back: bool) {
    let looks = looks(r);
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    if let Some(next) = session.filter(|_| looks.may).map(|s| look::next(s, looks.at, back)) {
        look_at(r, next);
    }
}

/// The page for whoever looks for a fault, over the match.
fn draw_debug(r: &mut Running, view: &wgpu::TextureView) {
    let (size, looks) = ((r.config.width, r.config.height), looks(r));
    if looks.plays && looks.at.is_some() && !options::on("debug_view") {
        look_at(r, None);
    }
    let (session, under) = if let Some(t) = &r.table {
        let games = t.session.running().games();
        let at = t.node_at(0, r.mouse.0 as f32, r.mouse.1 as f32);
        (&t.session, games.first().zip(at).map(|(&game, at)| debug_view::Under { game, at }))
    } else if let Some(sc) = &r.scene {
        (&sc.session, debug_view::Under::of_scene(sc, r.cursor))
    } else {
        return;
    };
    r.debug.draw(&r.gpu, r.format, view, size, session, under, looks);
}

/// A match could not begin: the menu says why.
fn not_started(r: &mut Running, why: &str) {
    if let Some(m) = r.menu.as_mut() {
        m.status = why.to_owned();
    }
    if let Some(h) = r.home.as_mut() {
        h.error(why);
    }
}

/// The next picture of the window to draw on; `None`: not now. [`show`] it when it is done.
///
/// One that is dropped instead, because a match began or ended just then, is lost: Vulkan does
/// not take it back. There are only two or three, so on a phone the window stood still for good
/// after a few matches. Setting the surface up again makes new ones.
fn next_frame(r: &mut Running) -> Option<wgpu::SurfaceTexture> {
    use wgpu::CurrentSurfaceTexture as Got;
    let surface = r.surface.as_ref()?;
    let renew = || surface.configure(&r.gpu.device, &r.config);
    if std::mem::take(&mut r.unshown) {
        renew();
    }
    let mut got = surface.get_current_texture();
    if let Got::Suboptimal(f) = got {
        // (not while it is still out)
        drop(f);
        renew();
        got = surface.get_current_texture();
    }
    match got {
        Got::Success(f) | Got::Suboptimal(f) => {
            r.unshown = true;
            Some(f)
        }
        Got::Outdated | Got::Lost | Got::Timeout => {
            renew();
            r.window.request_redraw();
            None
        }
        _ => None,
    }
}

/// The picture of [`next_frame`] is done.
fn show(r: &mut Running, frame: wgpu::SurfaceTexture) {
    paint_pointer(r, &frame.texture.create_view(&Default::default()));
    r.gpu.queue.present(frame);
    r.unshown = false;
}

/// An event of the window while a match of another game runs.
fn table_event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    let Some(t) = r.table.as_mut() else { return };
    t.window_event(&event);
    match event {
        WindowEvent::CloseRequested => request_exit(r, el),
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            r.touch.set_screen(s.height);
            r.scale = upscale::factor(s.height);
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
        }
        WindowEvent::RedrawRequested => {
            home::over::look(r);
            let Some(frame) = next_frame(r) else { return };
            let size = (r.config.width, r.config.height);
            let now = std::time::Instant::now();
            let interval = now - r.last_frame;
            r.last_frame = now;
            let Some(t) = r.table.as_mut() else { return };
            let wishes = t.frame(interval.as_secs_f32(), size);
            let sim = now.elapsed();
            for w in wishes {
                table_wish(r, el, w);
            }
            home::window::follow(r);
            let Some(t) = r.table.as_mut() else { return };
            let view = frame.texture.create_view(&Default::default());
            t.render(&r.gpu, &view, size);
            draw_debug(r, &view);
            show(r, frame);
            r.fps.frame(interval, now.elapsed(), sim);
            r.debug.frame(interval, now.elapsed());
            r.window.request_redraw();
        }
        _ => r.window.request_redraw(),
    }
}

/// What the people in a match of another game asked the client for.
fn table_wish(r: &mut Running, el: &ActiveEventLoop, wish: table::Out) {
    let Some(t) = r.table.as_mut() else { return };
    #[cfg(target_os = "android")]
    let _busy = matches!(wish, table::Out::Load(_)).then(android::Busy::new);
    let result = match wish {
        table::Out::Save(name) => t
            .save(&name)
            .map(|path| tr!("game-saved", name = savegame::display_name(&path).as_str()))
            .map_err(|e| tr!("game-save-failed", error = format!("{e:#}").as_str())),
        table::Out::Load(path) => match online::rulebook(false).and_then(|b| savegame::load(&path, b)) {
            // the screen belongs to the game: another one needs a new table
            Ok(m)
                if (m.game.games() != t.session.running().games() || m.game.mixed().is_some())
                    && !t.session.is_multiplayer() =>
            {
                let (seats, texture_set) = (table::seats_of(&m), m.texture_set);
                let me = seats[0].player.unwrap_or(1);
                return show_match(r, session::Session::loaded(m, me), texture_set, &savegame::display_name(&path), seats, 1.0);
            }
            Ok(m) => match t.replace(m) {
                true => return,
                false => Err(tr!("game-load-network")),
            },
            Err(e) => Err(tr!("game-load-failed", error = format!("{e:#}").as_str())),
        },
        table::Out::Volumes(v) => {
            return settings::update(|s| (s.fx, s.music) = (Some(v.effects), Some(v.music)));
        }
        table::Out::Fullscreen => return toggle_fullscreen(r),
        table::Out::Screenshot => {
            let path = paths::screenshot();
            let size = (r.config.width, r.config.height);
            shot::render_to_png(&r.gpu, r.format, size, &path, |view, w, h| t.render(&r.gpu, view, (w, h)))
                .map(|()| tr!("screenshot-saved", file = path.display().to_string().as_str()))
                .map_err(|e| tr!("screenshot-failed", error = format!("{e:#}").as_str()))
        }
        table::Out::Pointer { x, y } => return hold::put(r, (x.into(), y.into())),
        table::Out::PlayOn => {
            let session::Session::Replay(v) = &mut t.session else { return };
            let title = v.map.clone();
            return match v.resumed() {
                Ok(res) => go_on_from(r, el, res, &title, 1.0),
                Err(e) => log::warn!("playing on: {e:#}"),
            };
        }
        table::Out::Leave => {
            t.session.leave_ranked();
            let outcome = home::window::outcome(r);
            let table = r.table.take();
            return home::leave::begin(r, home::leave::Old { table, ..Default::default() }, None, outcome);
        }
        table::Out::SwitchLook => match pictures::switch_lands(&t.session.running().games()) {
            Some(text) => Ok(text),
            None => return,
        },
        table::Out::Settings => return home::over::open(r, home::over::Goal::Settings),
        table::Out::Chains { player, house, area } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            let goal = home::over::chains(t.session.running(), player, house, part);
            return home::over::open(r, goal);
        }
        table::Out::Order(..) | table::Out::Say(_) | table::Out::Tell(..) | table::Out::Pause(_) | table::Out::Speed(_) | table::Out::Skip(_) => return,
        // (the table has asked)
        table::Out::QuickLoad(_) => return,
        table::Out::Point(..) | table::Out::Bar(..) => return,
    };
    match result {
        Ok(text) => t.message(&text),
        Err(text) => {
            log::warn!("{text}");
            t.message(&text);
        }
    }
}

/// One frame of the table beside the scene, and what its people want.
fn beside_frame(r: &mut Running, dt: f32) {
    let size = (r.config.width, r.config.height);
    let area = r.layout().table;
    let (Some(sc), Some(b), Some(area)) = (r.scene.as_mut(), r.beside.as_mut(), area) else { return };
    for wish in b.frame(sc, dt, size, area) {
        beside_wish(r, wish);
    }
}

/// The scene runs the match, so it does what they ask for.
fn beside_wish(r: &mut Running, wish: table::Out) {
    let Some(sc) = r.scene.as_mut() else { return };
    let alone = !sc.session.is_multiplayer();
    let text = match wish {
        table::Out::Pause(on) => {
            if alone {
                sc.net.local_paused = on;
            } else if on != (sc.session.paused_by() != 0) {
                sc.session.toggle_pause();
            }
            return;
        }
        table::Out::Speed(speed) => {
            if alone {
                let asked = speed.round().clamp(1.0, scene::MAX_SPEED.into());
                sc.speed = pace::step(sc.game_speed().into(), asked, pace::beyond()) as u16;
            }
            return;
        }
        table::Out::Skip(ms) => {
            if alone {
                sc.skip_ahead(ms as u64);
            }
            return;
        }
        table::Out::Volumes(v) => {
            settings::update(|s| (s.fx, s.music) = (Some(v.effects), Some(v.music)));
            return sc.audio.set_settings(settings::get().audio(sc.audio.settings));
        }
        table::Out::Save(name) => save_as(r, &name),
        table::Out::Load(path) => return load_into(r, &path),
        table::Out::QuickLoad(path) => return quick_load(r, &path),
        table::Out::Screenshot => screenshot(r),
        table::Out::Fullscreen => return toggle_fullscreen(r),
        table::Out::Pointer { x, y } => return hold::put(r, (x.into(), y.into())),
        table::Out::Leave => return leave_match(r, None),
        table::Out::SwitchLook => match pictures::switch_lands(&sc.session.running().games()) {
            Some(text) => text,
            None => return,
        },
        table::Out::Settings => {
            if !home::over::ask(r, home::over::Goal::Settings) {
                return;
            }
            tr!("settings-coming")
        }
        table::Out::Chains { player, house, area } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            let goal = home::over::chains(sc.session.running(), player, house, part);
            if !home::over::ask(r, goal) {
                return;
            }
            tr!("settings-coming")
        }
        table::Out::Order(..) | table::Out::Say(_) | table::Out::Tell(..) | table::Out::PlayOn | table::Out::Point(..) | table::Out::Bar(..) => return,
    };
    if let Some(b) = r.beside.as_mut() {
        b.play.message(&text);
    }
}

/// Keeps what the window shows of a match with a scene as a file, and says where.
fn screenshot(r: &mut Running) -> String {
    let Some(sc) = r.scene.as_mut() else { return String::new() };
    let size = (r.config.width, r.config.height);
    let path = paths::screenshot();
    let (gpu, views, beside) = (&r.gpu, &mut r.views, &mut r.beside);
    shot::render_to_png(gpu, r.format, size, &path, |view, w, h| split::render(gpu, view, w, h, sc, views, beside.as_mut())).map_or_else(
        |e| tr!("screenshot-failed", error = format!("{e:#}").as_str()),
        |()| tr!("screenshot-saved", file = path.display().to_string().as_str()),
    )
}

/// Draw a picture again until all HD graphics in it are there; after 20 seconds, or
/// `WUSEL_DEBUG_PATIENCE` ones, it is taken as it is.
fn until_loaded(mut draw: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    let patience = std::env::var("WUSEL_DEBUG_PATIENCE").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    while draw() && started.elapsed().as_secs() < patience {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    log::info!("drawn after {:?}", started.elapsed());
}

#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn run() -> Result<()> {
    memory::begin();
    env_logger::Builder::from_env(
        env_logger::Env::default()
            .default_filter_or("info,wgpu_core=warn,wgpu_hal=warn,symphonia_bundle_mp3=warn"),
    )
    .init();
    fresh::clean(std::env::args());
    crash::install();
    platform::get().init();
    fresh::begin();
    let args = parse_args()?;
    home::window::use_folders();
    home::minds::install();
    if let Ok(script) = std::env::var("WUSEL_PAGES") {
        return home::script::run(&script, args.size);
    }
    if let Some(path) = std::env::var_os("WUSEL_MENU_SHOT") {
        // offscreen picture of the main menu (WUSEL_MENU_SCREEN=maps|join for others)
        let gpu = Gpu::new(None, Gpu::instance(None))?;
        crash::set_adapter(&gpu.name);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut m = menu::Menu::new(&gpu, format)?;
        m.render_size(args.size);
        match std::env::var("WUSEL_MENU_SCREEN").as_deref() {
            Ok("maps") => {
                let (k, ox) = (
                    args.size.1 as f32 / 600.0,
                    (args.size.0 as f32 - 800.0 * args.size.1 as f32 / 600.0) / 2.0,
                );
                m.click(ox + 600.0 * k, 320.0 * k);
            }
            Ok("host") => {
                let (k, ox) = (
                    args.size.1 as f32 / 600.0,
                    (args.size.0 as f32 - 800.0 * args.size.1 as f32 / 600.0) / 2.0,
                );
                m.click(ox + 600.0 * k, 355.0 * k);
                m.click(ox + 630.0 * k, 395.0 * k);
            }
            Ok("join") => {
                let (k, ox) = (
                    args.size.1 as f32 / 600.0,
                    (args.size.0 as f32 - 800.0 * args.size.1 as f32 / 600.0) / 2.0,
                );
                m.click(ox + 600.0 * k, 355.0 * k);
            }
            Ok("replays") => m.open_replays(),
            Ok("first-launch") => m.open_first_launch(),
            Ok(cmd) if cmd.starts_with("settings") => {
                // settings[:<category>[:<search>]]
                m.open_settings(false);
                let mut parts = cmd.split(':').skip(1);
                if let Some(s) = m.settings_screen() {
                    if let Some(c) = parts.next().and_then(|c| c.parse().ok()) {
                        s.open_category(c);
                    }
                    if let Some(q) = parts.next() {
                        s.set_search(q);
                    }
                }
                // "x,y;x,y" design-space clicks ("r" before x: right button)
                for c in std::env::var("WUSEL_MENU_CLICKS").unwrap_or_default().split(';').filter(|c| !c.is_empty()) {
                    let (right, c) = c.strip_prefix('r').map_or((false, c), |c| (true, c));
                    if let Some((x, y)) = c.split_once(',') {
                        let (x, y) = (x.trim().parse().unwrap_or(0.0), y.trim().parse().unwrap_or(0.0));
                        if right {
                            let (k, ox) = (args.size.1 as f32 / 600.0, (args.size.0 as f32 - 800.0 * args.size.1 as f32 / 600.0) / 2.0);
                            m.right_click(ox + x * k, y * k);
                        } else {
                            m.design_click(x, y);
                        }
                    }
                }
            }
            Ok("friends") => {
                // the friend list comes from the server: wait for it
                m.open_join();
                m.open_friends();
                let wait = std::env::var("WUSEL_MENU_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
                let t = std::time::Instant::now();
                while t.elapsed() < std::time::Duration::from_secs(wait) {
                    let _ = m.update();
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if let Ok(clicks) = std::env::var("WUSEL_MENU_CLICKS") {
                    for c in clicks.split(';').filter(|c| !c.is_empty()) {
                        if let Some((x, y)) = c.split_once(',') {
                            let a = m.design_click(x.trim().parse().unwrap_or(0.0), y.trim().parse().unwrap_or(0.0));
                            if let Some(menu::MenuAction::Join(t)) = a {
                                println!("JOIN {t}");
                            }
                        }
                    }
                }
            }
            Ok(cmd) if menu_debug_screen(&mut m, cmd) => {
                if let Some(l) = DEBUG_LAUNCH.lock().unwrap().take() {
                    // the scripted clicks started a game: picture of it
                    let data = install::find().context("game data not found")?;
                    let rules = Arc::new(wusel_game::rules::Rules::load(&data, false)?);
                    let (session, ts) = launch_game(&l, rules)?;
                    let setup = &session.game().script.setup;
                    println!(
                        "launched {} difficulty {} resources {} slots {:?} tribes {:?}",
                        l.map.display(),
                        setup.difficulty,
                        setup.start_resources,
                        setup.slots,
                        session
                            .game()
                            .players
                            .iter()
                            .map(|p| p.tribe)
                            .collect::<Vec<_>>()
                    );
                    let mut scene = Scene::new(&gpu, format, session, ts, None, args.zoom)?;
                    scene.init_flow(Some(&l.map));
                    scene.run_ticks(args.ticks);
                    // split screen set up in the menu
                    let mut views = split::make_views(&gpu, format, &scene, &l.views, args.zoom);
                    return shot::render_to_png(
                        &gpu,
                        format,
                        args.size,
                        std::path::Path::new(&path),
                        |view, w, h| split::render(&gpu, view, w, h, &mut scene, &mut views, None),
                    );
                }
            }
            Ok(cmd)
                if cmd.starts_with("lobby-")
                    || cmd.starts_with("public-host:")
                    || cmd.starts_with("friends-host:")
                    || cmd == "friend-join"
                    || cmd == "ranked"
                    || cmd == "browse"
                    || cmd == "launch" =>
            {
                // scripted lobby against a real server:
                // lobby-host:<map> or lobby-join:<code>
                return lobby_script(
                    &gpu,
                    format,
                    &mut m,
                    cmd,
                    &args,
                    std::path::Path::new(&path),
                );
            }
            _ => {}
        }
        // WUSEL_MENU_TYPE="text": typed on the screen ("↓", "⇟", "⇞", "↖", "↘":
        // arrow down, page down/up, home, end)
        for c in std::env::var("WUSEL_MENU_TYPE").unwrap_or_default().chars() {
            use settings_ui::Key as K;
            let k = match c {
                '↓' => Some(K::Down),
                '↑' => Some(K::Up),
                '⇟' => Some(K::PageDown),
                '⇞' => Some(K::PageUp),
                '↖' => Some(K::Home),
                '↘' => Some(K::End),
                _ => None,
            };
            match k {
                Some(k) => drop(m.key(k)),
                None => drop(m.type_char(c)),
            }
        }
        if let Ok(p) = std::env::var("WUSEL_MENU_POINTER") {
            // "x,y" in design pixels: what the description shows
            if let Some((x, y)) = p.split_once(',') {
                let (k, ox) = (
                    args.size.1 as f32 / 600.0,
                    (args.size.0 as f32 - 800.0 * args.size.1 as f32 / 600.0) / 2.0,
                );
                m.mouse_move(ox + x.trim().parse::<f32>().unwrap_or(0.0) * k, y.trim().parse::<f32>().unwrap_or(0.0) * k);
                m.label_at_once();
            }
        }
        return shot::render_to_png(
            &gpu,
            format,
            args.size,
            std::path::Path::new(&path),
            |view, w, h| m.render(&gpu, view, w, h),
        );
    }
    if let (Some(path), Ok(spec)) = (&args.shot, std::env::var("WUSEL_VIDEO_SHOT")) {
        let gpu = Gpu::new(None, Gpu::instance(None))?;
        crash::set_adapter(&gpu.name);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut res = Ok(());
        shot::render_to_png(&gpu, format, args.size, path, |view, w, h| {
            res = video::shot(&gpu, format, &spec, view, w, h);
        })?;
        return res;
    }
    if let Some(path) = &args.shot {
        let gpu = Gpu::new(None, Gpu::instance(None))?;
        crash::set_adapter(&gpu.name);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (session, texture_set) = make_session(&args)?;
        let seats = table::people(&session);
        if table::wanted(&session, &seats) {
            let mut t = table::Play::new(&gpu, format, session, texture_set, &title_of(&args), seats)?;
            t.patient();
            let mut debug = debug_view::DebugView::for_picture();
            t.run_ticks(args.ticks);
            // (else the land of The Settlers III would get its light only little by little)
            t.jumped();
            if let Some(player) = looked_at() {
                t.look_at(Some(player));
                t.follow_view(&gpu);
            }
            if let Some([x, y]) = args.center {
                t.show_place(x as u16, y as u16);
            }
            t.frame(0.0, args.size);
            return shot::render_to_png(&gpu, format, args.size, path, |view, w, h| {
                t.render(&gpu, view, (w, h));
                let games = t.session.running().games();
                let at = t.node_at(0, w as f32 / 2.0, h as f32 / 2.0);
                let under = games.first().zip(at).map(|(&game, at)| debug_view::Under { game, at });
                debug.draw(&gpu, format, view, (w, h), &t.session, under, debug_view::Looks { may: t.may_look(), at: t.looks_at(), plays: true, speed: t.speed() });
            });
        }
        let mut debug = debug_view::DebugView::for_picture();
        let mut scene = Scene::new(&gpu, format, session, texture_set, args.center, args.zoom)?;
        scene.init_flow(args.load.is_none().then_some(args.map.as_path()));
        if args.wander {
            for p in 1..=8 {
                scene.command(Command::Wander {
                    player: p,
                    on: true,
                });
            }
        }
        demo_builds(&mut scene, &args.build);
        if let Ok(p) = std::env::var("WUSEL_PLAYER") {
            // view the game as another player (offscreen tests); 0: without fog
            match p.parse().unwrap_or(1) {
                0 => scene.set_view(0),
                n => {
                    scene.player = n;
                    scene.mil = view_for(&scene);
                }
            }
        }
        if let Some(mode) = std::env::var("WUSEL_DEBUG_MODE").ok().and_then(|m| m.parse().ok()) {
            // the mode of the match, as the menu would set it
            if let Some(g) = scene.session.game_mut() {
                g.script.setup.mode = mode;
                if mode == 3 {
                    g.script.setup.draw_economy_goods(1);
                }
            }
        }
        if let Ok(list) = std::env::var("WUSEL_DEBUG_GUISE") {
            // "<player>=<tribe of Settlers III>,…": whose pictures they have
            debug_guises(&mut scene, &list);
        }
        if let Some(m) = scene.session.running_mut() {
            seat_computers(m);
        }
        if let Ok(list) = std::env::var("WUSEL_DEBUG_SPAWN") {
            let first = debug_spawn(&mut scene, &list);
            if args.center.is_none() {
                if let Some(p) = first {
                    scene.center_on(p);
                }
            }
        }
        // messages that come on the way open their window at the right place
        scene.ui.screen = args.size;
        scene.run_ticks(args.ticks);
        if let Some(player) = looked_at() {
            scene.look_at(Some(player));
        }
        if let Ok(spec) = std::env::var("WUSEL_DEBUG_FOLLOW") {
            // "<good id>,<frames>": wait for a carrier carrying that good to
            // walk, then write <shot>_NNN.png at 60 fps around him (checks
            // walk animations for stutter)
            return follow_frames(&gpu, format, &mut scene, &spec, &args, path);
        }
        log::info!(
            "selected: {} missiles, {} effects at tick {}",
            scene.mil.missiles.len(),
            scene.mil.effects.len(),
            scene.game().tick
        );
        if let Ok(name) = std::env::var("WUSEL_DEBUG_CONTEXT") {
            // open the context panel of the newest own building (of a type)
            let want = scene.game().rules().names().g(&name);
            let id = scene
                .game()
                .entities
                .iter()
                .filter(|e| {
                    e.owner == scene.player
                        && matches!(&e.kind, wusel_game::entity::Kind::Building(b)
                            if want <= 0 || b.btype as i32 == want)
                })
                .map(|e| e.id)
                .max();
            if let Some(id) = id {
                scene.select(id);
            }
        }
        if std::env::var_os("WUSEL_DEBUG_NETUI").is_some() {
            // chat input line and pause overlay
            scene.net.input = Some("hello there".into());
            scene.net.local_paused = true;
        }
        if let Ok(m) = std::env::var("WUSEL_DEBUG_MESSAGE") {
            // messages ('|'-separated) with a map position (icon / window)
            let at = scene.game().players.first().map(|p| p.start);
            for m in m.split('|') {
                scene.ui.push_message(m.to_string(), at, false);
            }
        }
        if let Ok(list) = std::env::var("WUSEL_DEBUG_CLICKS") {
            // "x,y;x,y;x,y>x2,y2": UI clicks (or drags) before the screenshot
            let xy = |s: &str| {
                let (x, y) = s.split_once(',').unwrap_or(("0", "0"));
                (
                    x.trim().parse().unwrap_or(0.0),
                    y.trim().parse().unwrap_or(0.0),
                )
            };
            scene.ui.screen = args.size;
            scene.ui.fit_window();
            scene.ui_frame();
            // (played with a finger)
            scene.finger |= std::env::var_os("WUSEL_DEBUG_TOUCH").is_some();
            for item in list.split(';').filter(|s| !s.is_empty()) {
                if let Some(at) = item.strip_prefix('r') {
                    // "rX,Y": a click with the right button
                    let (x, y) = xy(at);
                    scene.right_click(x, y, args.size, Mods::default());
                    scene.run_ticks(1);
                    scene.ui_frame();
                    continue;
                }
                if let Some(n) = item.strip_prefix('t') {
                    // "tN": let N game ticks pass
                    scene.run_ticks(n.trim().parse().unwrap_or(0));
                    scene.ui_frame();
                    continue;
                }
                if let Some(save) = item.strip_prefix("load ") {
                    // "load FILE": the question before a quick load
                    let path = PathBuf::from(save);
                    if let Some(words) = savegame::question(&path, scene.session.running(), 0) {
                        scene.ui.ask_to_load(path, words);
                    }
                    scene.ui_frame();
                    continue;
                }
                if item == "+" || item == "-" {
                    // game speed up/down
                    scene.change_speed(item == "+");
                    continue;
                }
                if let Some((m, shift)) = item.strip_prefix('m').map(|m| (m, false)).or(item.strip_prefix('M').map(|m| (m, true))) {
                    // "mX,Y": a left click on the game view ("M": with Shift)
                    let (x, y) = xy(m);
                    scene.click(x, y, args.size, Mods { shift, ..Mods::default() }, None);
                    scene.run_ticks(1);
                    scene.ui_frame();
                    continue;
                }
                let (from, to) = item.split_once('>').unwrap_or((item, item));
                let ((x, y), (x2, y2)) = (xy(from), xy(to));
                let ev = scene.ui.click(x, y);
                debug_ui_event(&mut scene, ev);
                scene.ui.mouse_move(x2, y2);
                let ev = scene.ui.mouse_up(x2, y2);
                debug_ui_event(&mut scene, ev);
                scene.ui_frame();
            }
            scene.run_ticks(2);
            // all free sites at once, not over some frames
            scene.select_building(scene.ui.selected_building, args.size);
            if let Ok(h) = std::env::var("WUSEL_DEBUG_HOVER") {
                let (x, y) = xy(&h);
                scene.cursor = (x, y);
                scene.ui.mouse_move(x, y);
                scene.ui.label.at_once();
            }
        }
        if let Ok(v) = std::env::var("WUSEL_DEBUG_PICK") {
            // "x,y;…": log the map cell (and what is on it) under pixels
            for xy in v.split(';') {
                let (x, y) = xy.split_once(',').unwrap_or(("0", "0"));
                let (x, y) = (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                if let Some(p) = scene.pick(x, y, args.size.0, args.size.1) {
                    let w = &scene.game().world;
                    let i = w.idx(p);
                    log::info!(
                        "pick {x},{y} -> {p:?} deco {} map_obj {}",
                        w.deco[i],
                        w.map_obj[i]
                    );
                    for dy in 0..8 {
                        for dx in -3..6 {
                            let q = wusel_game::grid::Pos::new(p.x + dx, p.y + dy);
                            if w.inside(q) && w.deco[w.idx(q)] != 0 {
                                log::info!("  deco {} at {q:?}", w.deco[w.idx(q)]);
                            }
                        }
                    }
                }
            }
        }
        if let Ok(b) = std::env::var("WUSEL_DEBUG_SELECT") {
            // "x0,y0,x1,y1": box-select units; WUSEL_DEBUG_ORDER="x,y[,ticks]": move them
            let v: Vec<f32> = b.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() == 4 {
                let n = scene.select_units_in([v[0], v[1], v[2], v[3]], args.size, false);
                log::info!("selected {n}");
            }
            if let Ok(o) = std::env::var("WUSEL_DEBUG_ORDER") {
                // "x,y[,ticks]" (window pixel) or "p<N>[,ticks]" (player N's start)
                let (target, rest) = o.split_once(',').unwrap_or((&o, ""));
                let at = match target.strip_prefix('p') {
                    Some(n) => n
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| scene.game().players.get(n.saturating_sub(1)))
                        .map(|p| p.start),
                    None => {
                        let (y, r) = rest.split_once(',').unwrap_or((rest, ""));
                        let at = scene.pick(
                            target.parse().unwrap_or(0.0),
                            y.parse().unwrap_or(0.0),
                            args.size.0,
                            args.size.1,
                        );
                        let _ = r;
                        at
                    }
                };
                let ticks = o
                    .rsplit(',')
                    .next()
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(100);
                if let Some(at) = at {
                    scene.order_units(at, Mods::default());
                }
                scene.run_ticks(ticks);
                scene.follow_selection();
                log::info!(
                    "after order: {} missiles, {} angels in flight",
                    scene.mil.missiles.len(),
                    scene.mil.angels.len()
                );
            }
            scene.ui_frame();
            if let Ok(list) = std::env::var("WUSEL_DEBUG_CLICKS_AFTER") {
                // UI clicks with the selection made (side bars of units);
                // an item "tN" runs N ticks (applies the clicked commands)
                for item in list.split(';').filter(|s| !s.is_empty()) {
                    if let Some(n) = item.strip_prefix('t').and_then(|n| n.parse().ok()) {
                        scene.run_ticks(n);
                        scene.ui_frame();
                        continue;
                    }
                    if let Some((x, y)) = item.strip_prefix('h').and_then(|at| at.split_once(',')) {
                        // "hX,Y": the pointer rests there
                        let (x, y) = (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                        scene.cursor = (x, y);
                        scene.ui.mouse_move(x, y);
                        scene.ui.label.at_once();
                        continue;
                    }
                    if let Some(n) = item.strip_prefix('g').and_then(|n| n.parse().ok()) {
                        // "gN": the selected become group N
                        scene.press_group(n, true);
                        scene.ui_frame();
                        continue;
                    }
                    let (x, y) = item.split_once(',').unwrap_or(("0", "0"));
                    let (x, y) = (
                        x.trim().parse().unwrap_or(0.0),
                        y.trim().parse().unwrap_or(0.0),
                    );
                    let ev = scene.ui.click(x, y);
                    debug_ui_event(&mut scene, ev);
                    let ev = scene.ui.mouse_up(x, y);
                    debug_ui_event(&mut scene, ev);
                    scene.ui_frame();
                }
            }
        }
        if let Some(name) = &args.select {
            let b = scene.game().rules().names().g(name);
            scene.select_building((b > 0).then_some(b as u16), args.size);
        }
        if let Ok(v) = std::env::var("WUSEL_DEBUG_END") {
            // win/loss banner (won|lost)
            scene.debug_end(v == "won");
            scene.ui_frame();
        }
        if let (Ok(clicks), Some(path)) = (std::env::var("WUSEL_DEBUG_TABLE"), &args.shot) {
            // the numbers after the match, "x,y;x,y": clicks on them
            let mut m = menu::Menu::new(&gpu, format)?;
            m.render_size(args.size);
            m.show_result(scene.result());
            for (x, y) in clicks.split(';').filter_map(|c| c.split_once(',')) {
                m.design_click(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
            }
            if let Some((x, y)) = std::env::var("WUSEL_MENU_POINTER").ok().as_deref().and_then(|p| p.split_once(',')) {
                let k = args.size.1 as f32 / 600.0;
                let left = (args.size.0 as f32 - 800.0 * k) / 2.0;
                m.mouse_move(left + x.parse::<f32>().unwrap_or(0.0) * k, y.parse::<f32>().unwrap_or(0.0) * k);
                m.label_at_once();
            }
            return shot::render_to_png(&gpu, format, args.size, path, |view, w, h| m.render(&gpu, view, w, h));
        }
        if std::env::var_os("WUSEL_DEBUG_TOUCH").is_some() {
            // the touch buttons (Android) on a desktop screenshot
            scene.touch_ui = true;
        }
        if let Ok(v) = std::env::var("WUSEL_DEBUG_FOCUS") {
            // "SETTLER_TYPE[:ANIM]": centre on the first settler of that type
            // (showing that animation): look at someone at work
            let (t, anim) = v.split_once(':').unwrap_or((&v, ""));
            let st = wusel_formats::defines::value(wusel_formats::defines::SETTLER_TYPES, t).unwrap_or(-1);
            let an = wusel_formats::defines::value(
                wusel_formats::defines::SETTLER_JOB_PARTS_ANIMATIONS,
                anim,
            );
            let find = |scene: &Scene| {
                scene.game().entities.iter().find_map(|e| match &e.kind {
                    wusel_game::entity::Kind::Settler(s)
                        if e.owner == scene.player && s.stype as i32 == st && an.is_none_or(|a| s.anim as i32 == a) =>
                    {
                        Some(e.pos)
                    }
                    _ => None,
                })
            };
            // not yet: play on (up to 20000 ticks) until somebody does it
            let mut at = find(&scene);
            for _ in 0..20000 {
                if at.is_some() {
                    break;
                }
                scene.run_ticks(1);
                at = find(&scene);
            }
            match at {
                Some(p) => {
                    log::info!("focus on {v} at {p:?}");
                    scene.center_on(p);
                }
                None => log::warn!("focus: no {v}"),
            }
        }
        if let Ok(v) = std::env::var("WUSEL_DEBUG_FRAMES") {
            // "every,count": a frame sequence (animations) <shot>-NNN.png,
            // `every` game ticks apart (in halves: "1" = half a tick)
            let (e, n) = v.split_once(',').unwrap_or((&v, "20"));
            let every: f32 = e.trim().parse().unwrap_or(2.0);
            let count: usize = n.trim().parse().unwrap_or(20);
            let stem = path.with_extension("");
            for k in 0..count {
                let p = std::path::PathBuf::from(format!("{}-{k:03}.png", stem.display()));
                shot::render_to_png(&gpu, format, args.size, &p, |view, w, h| {
                    scene.render(&gpu, view, w, h)
                })?;
                scene.advance(every * wusel_game::game::MS_PER_TICK as f32);
            }
            return Ok(());
        }
        if let Ok(list) = std::env::var("WUSEL_DEBUG_SPLIT") {
            // "2,3": split screen, the further views' players (1 = shared)
            let players: Vec<u8> = list.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            let mut views = split::make_views(&gpu, format, &scene, &players, args.zoom);
            for _ in 0..20 {
                split::advance(&mut scene, &mut views, None, wusel_game::game::MS_PER_TICK as f32);
            }
            return shot::render_to_png(&gpu, format, args.size, path, |view, w, h| {
                until_loaded(|| {
                    split::render(&gpu, view, w, h, &mut scene, &mut views, None);
                    scene.loading()
                })
            });
        }
        return shot::render_to_png(&gpu, format, args.size, path, |view, w, h| {
            until_loaded(|| {
                scene.render(&gpu, view, w, h);
                scene.loading()
            });
            let middle = (f64::from(w) / 2.0, f64::from(h) / 2.0);
            let looks = debug_view::Looks { may: scene.may_look(), at: scene.looks_at(), plays: true, speed: scene.speed_now() };
            debug.draw(&gpu, format, view, (w, h), &scene.session, debug_view::Under::of_scene(&scene, middle), looks);
            if cursor::painted() {
                let id = Some(cursor::choose(&scene, Default::default()));
                let mut pointer = cursor::Cursors::default();
                pointer.choose(cursor::Look { id, percent: cursor::percent(), painted: true });
                pointer.paint(&gpu, format, view, (w, h), scene.cursor);
            }
        });
    }
    if let Some(secs) = args.headless {
        // run the session without a window (network tests, dedicated host)
        let (mut session, texture_set) = make_session(&args)?;
        // WUSEL_AI_SEATS="1:2,2:2" (seat:level) in a local game too, and
        // WUSEL_SAVE_AT=<seconds>:<file>: a savegame then (busy late-game saves
        // for frame-time checks on devices: `--load` it there)
        if let session::Session::Local { game: g, .. } = &mut session {
            seat_computers(g.get_mut());
        }
        let mut save_at = std::env::var("WUSEL_SAVE_AT").ok().and_then(|v| {
            let (t, f) = v.split_once(':')?;
            Some((
                std::time::Instant::now() + std::time::Duration::from_secs(t.parse().ok()?),
                std::path::PathBuf::from(f),
            ))
        });
        // WUSEL_RECORD=1: record (and, hosting, serve spectators) like the window does
        let mut rec = (replay::recording() && !session.is_replay())
            .then(|| replay::Recorder::start(session.running(), session.is_multiplayer(), texture_set, "headless", &[], session.is_host()))
            .and_then(|r| r.map_err(|e| log::warn!("no replay: {e:#}")).ok())
            .map(|r| r.of(session.token()));
        // WUSEL_HASH_EVERY=<ticks>: print the state hash at those ticks (hosts,
        // guests and spectators compare)
        let hash_every: u32 = std::env::var("WUSEL_HASH_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        if args.wander {
            let p = session.player();
            session.command(
                p,
                Command::Wander {
                    player: p,
                    on: true,
                },
            );
        }
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        // WUSEL_SOAK=1: place a random building near our start every 3 s
        let soak = std::env::var_os("WUSEL_SOAK").is_some() && session.running().s4().is_some();
        let mut next_soak = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut soak_seed = (std::process::id() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        // WUSEL_NET_SAVE=<seconds>:<file>: write a network save then (testing)
        let mut net_save = std::env::var("WUSEL_NET_SAVE").ok().and_then(|v| {
            let (t, f) = v.split_once(':')?;
            Some((
                std::time::Instant::now() + std::time::Duration::from_secs(t.parse().ok()?),
                std::path::PathBuf::from(f),
            ))
        });
        // WUSEL_HEADLESS_SPEED=<n>: a local game runs n times as fast
        let speed: f32 = std::env::var("WUSEL_HEADLESS_SPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let mut acc = 0.0;
        let mut last = std::time::Instant::now();
        let mut next_log = std::time::Instant::now();
        while std::time::Instant::now() < end {
            let now = std::time::Instant::now();
            session.advance_with((now - last).as_secs_f32() * 1000.0 * speed, &mut acc, |g, cmds| {
                if let Some(r) = rec.as_mut() {
                    r.tick(cmds, g);
                }
                if hash_every > 0 && g.tick() % hash_every == 0 {
                    println!("at tick {} hash {:016x}", g.tick(), g.state_hash());
                }
            });
            if let Some(r) = rec.as_mut() {
                session.serve_spectators(r);
            }
            last = now;
            if net_save.as_ref().is_some_and(|(t, _)| now >= *t) {
                let (_, f) = net_save.take().unwrap();
                if let Some(roster) = session.roster() {
                    let g = session.running();
                    savegame::save_network(&f, session.running(), &session.crew_memory(), 2, &roster)?;
                    println!(
                        "saved {} at tick {} hash {:016x}",
                        f.display(),
                        g.tick(),
                        g.state_hash()
                    );
                }
            }
            if save_at.as_ref().is_some_and(|(t, _)| now >= *t) {
                let (_, f) = save_at.take().unwrap();
                let g = session.running();
                savegame::save(&f, session.running(), &session.crew_memory(), texture_set)?;
                println!("saved {} at tick {}", f.display(), g.tick());
            }
            if soak && now >= next_soak {
                next_soak = now + std::time::Duration::from_secs(3);
                soak_command(&mut session, &mut soak_seed);
            }
            if now >= next_log {
                let status = session.status();
                let g = session.running();
                println!("tick {} hash {:016x}{status}", g.tick(), g.state_hash());
                next_log = now + std::time::Duration::from_secs(5);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return Ok(());
    }
    if args.shot.is_none() && args.headless.is_none() {
        // a downloaded update is installed now (this process then ends)
        updater::install_pending();
        updater::start();
        releases::collect();
    }
    let el = EventLoop::new()?;
    run_window(el, args)?;
    // another release, if somebody has chosen a match or a replay that needs it
    releases::run_next();
    fresh::run_again();
    Ok(())
}

/// Open the game window and run until it closes.
pub fn run_window(el: EventLoop<()>, args: Args) -> Result<()> {
    let session = if args.explicit {
        match make_session(&args) {
            Ok(s) => Some(s),
            Err(e) => {
                platform::get().start_failed(&format!("{e:#}"));
                return Err(e);
            }
        }
    } else {
        None
    };
    let mut app = App {
        from_pad: false,
        pad_mods: Default::default(),
        in_view: false,
        of_finger: false,
        session,
        args,
        run: None,
        error: None,
    };
    session::set_watched(true);
    el.run_app(&mut app)?;
    platform::get().shutdown();
    app.error.or(app.run.and_then(|r| r.failed)).map_or(Ok(()), Err)
}

/// Escape in the game: leave the end screen, drop a pick or a selection,
/// else ask whether to go back to the menu. False when the scene is gone.
pub fn game_escape(r: &mut Running, el: &ActiveEventLoop) -> bool {
    let sc = r.scene.as_mut().unwrap();
    let ended = sc.flow.ended.is_some();
    if ended && (sc.session.is_replay() || !home::after::is_wanted()) {
        sc.flow.exit = true;
        return true;
    }
    if sc.ui.answer_crush(false).is_some() || sc.close_large_map() || sc.leave_modes() || r.building.take().is_some() || platform::get().escape(r, el) {
        return true;
    }
    if ended && home::after::ask(r) {
        return true;
    }
    // the side panel asks before a match ends, as in the original
    let sc = r.scene.as_mut().unwrap();
    let watching = matches!(sc.session, session::Session::Replay(_));
    if !watching && let Some(ev) = sc.ui.ask_to_quit() {
        ui_event(r, Some(ev));
        return true;
    }
    leave_match(r, None);
    false
}

/// Quit: the platform may finish something first (it then closes the
/// window itself, `exit_now`); a second close request quits at once.
pub fn request_exit(r: &mut Running, el: &ActiveEventLoop) {
    if r.exiting.is_none() && platform::get().exit(r, el) {
        r.exiting = Some(std::time::Instant::now());
        return;
    }
    el.exit();
}

/// The type of a building of the key that goes through some of them.
fn debug_building(sc: &Scene, i: usize) -> u16 {
    sc.game().rules().names().g(DEBUG_BUILDINGS[i]) as u16
}

/// The in-game mouse cursor for the current mode and selection.
fn update_cursor(r: &mut Running, el: &ActiveEventLoop) {
    cursor::measure(&r.window);
    let beside = r.beside.as_ref().is_some_and(|b| b.pointed && b.play.hides_pointer());
    let over = home::over::is_open(r).then(|| home::over::pages(r)).flatten();
    let table = || r.table.as_ref().is_some_and(|t| t.hides_pointer());
    let covered = over.is_some();
    let elsewhere = over.map_or_else(|| beside || table(), |h| h.hides_pointer()) || r.home.as_ref().is_some_and(|h| h.hides_pointer());
    let painted = !elsewhere && cursor::painted();
    let hidden = elsewhere || painted || r.hold.from().is_some();
    if hidden != r.pointer_hidden {
        r.pointer_hidden = hidden;
        r.window.set_cursor_visible(!hidden);
    }
    let raw = keys::held(r.shift, r.ctrl, r.alt);
    let held = if r.scene.is_some() { hands::keys(r).would_mean(keys::Hand::Order, raw) } else { Mods::default() };
    let id = r.scene.as_ref().filter(|_| !covered).map(|sc| {
        let scrolling = r.drag.is_some() && (r.right.is_none() || hands::has_moved(&r.begun));
        cursor::choose(
            sc,
            cursor::Input {
                shift: held.shift,
                ctrl: held.ctrl,
                alt: held.alt,
                scrolling,
            },
        )
    });
    if let Some(sc) = r.scene.as_mut() {
        sc.scrolling = id == Some(cursor::res::SCROLL);
    }
    r.cursors.show(el, &r.window, cursor::Look { id, percent: cursor::percent(), painted });
}

/// The pointer over the finished picture, if it is ours to paint.
fn paint_pointer(r: &mut Running, frame: &wgpu::TextureView) {
    if let Some((x, y)) = r.hold.from() {
        // (the tables of the other games paint what is theirs)
        let ours = r.scene.is_some() && !home::over::is_open(r) && r.beside.as_ref().is_none_or(|b| b.play.holds_pointer().is_none());
        if ours && !options::on("drag_hides_pointer") {
            r.cursors.paint_mark(&r.gpu, r.format, frame, (r.config.width, r.config.height), (x as f32, y as f32));
        }
        return;
    }
    let own = r.scene.is_some() && !r.is_split() && !home::over::is_open(r);
    // (a controller moves the one of the match, which the system need not follow)
    let at = if own { (r.cursor.0 * f64::from(r.scale), r.cursor.1 * f64::from(r.scale)) } else { r.mouse };
    let here = r.pointer_in || own && r.mode.mode() == input::InputMode::Controller;
    if r.pointer_hidden && here && r.video.is_none() && r.mode.mode() != input::InputMode::Touch {
        r.cursors.paint(&r.gpu, r.format, frame, (r.config.width, r.config.height), (at.0 as f32, at.1 as f32));
    }
}

/// The menu in the place of a match that another one follows at once: nothing
/// is saved or told, see [`back_to_menu`].
pub fn drop_to_menu(r: &mut Running) -> Result<()> {
    (r.scene, r.table, r.beside, r.mission) = (None, None, None, None);
    r.over = None;
    r.after = Default::default();
    if home::window::wanted() {
        return home::window::open(r);
    }
    r.menu = Some(menu::Menu::new(&r.gpu, r.format)?);
    Ok(())
}

/// Leave the game for the main menu (also leaves a network game).
pub fn back_to_menu(r: &mut Running, el: &ActiveEventLoop) {
    back_to_menu_with(r, el, None);
}

/// Leave the game; with a result the end-of-game screen comes first.
pub fn back_to_menu_with(r: &mut Running, el: &ActiveEventLoop, result: Option<spmenu::GameResult>) {
    leave_match(r, result);
    home::leave::now(r, el);
}

/// The same for the player: the menu opens as soon as it is ready, and until then
/// something says so.
fn leave_match(r: &mut Running, result: Option<spmenu::GameResult>) {
    if r.leaving.is_some() {
        return;
    }
    if r.scene.is_some() {
        platform::get().leave_game(r, result.is_some());
    }
    if let Some(sc) = r.scene.as_mut() {
        sc.audio.stop_music();
        sc.session.leave_ranked();
    }
    // (won with cheats: the mission is done, but its time counts for nothing)
    if let (Some((mission, written @ false)), Some(sc), Some(res)) = (&mut r.mission, &r.scene, &result)
        && res.won
        && sc.session.running().cheats().used()
    {
        *written = true;
        home::won(mission, None);
    }
    let told = r.scene.as_ref().is_some_and(|s| s.flow.told);
    let result = result.filter(|_| !told);
    let outcome = result.as_ref().map(|res| home::window::outcome_s4(r, res));
    let old = home::leave::Old { table: r.table.take(), scene: r.scene.take(), views: std::mem::take(&mut r.views), beside: r.beside.take() };
    home::leave::begin(r, old, result, outcome);
}

/// The window has another size.
fn resized(r: &mut Running, s: winit::dpi::PhysicalSize<u32>) {
    r.config.width = s.width.max(1);
    r.config.height = s.height.max(1);
    r.touch.set_screen(s.height);
    r.scale = upscale::factor(s.height);
    if let Some(sf) = &r.surface {
        sf.configure(&r.gpu.device, &r.config);
    }
}

/// The other main menu, once the player has chosen it in the options and is
/// back at the beginning.
fn change_menu(r: &mut Running, el: &ActiveEventLoop) {
    let other = match (&r.menu, &r.home) {
        (Some(m), None) => m.at_beginning() && home::window::wanted(),
        (None, Some(h)) => h.at_beginning() && !home::window::wanted(),
        _ => false,
    };
    if other && r.scene.is_none() && r.exiting.is_none() {
        (r.menu, r.home) = (None, None);
        show_menu(r, el, None, None);
    }
}

/// The menu, after a match (`result`: of Settlers IV, for its own menu).
fn show_menu(r: &mut Running, el: &ActiveEventLoop, result: Option<spmenu::GameResult>, outcome: Option<wusel_menu::world::Outcome>) {
    // the host's shared options end with its game
    options::set_session_rules(None);
    options::set_campaign(None);
    if home::window::wanted() {
        let closing = result.as_ref().filter(|r| r.won).and_then(|r| r.campaign).and_then(|(c, i)| video::after_win(c, i));
        if let Err(e) = home::window::back(r, outcome) {
            log::error!("{e:#}");
            return el.exit();
        }
        if let (Some(v), Some(dir)) = (closing, wusel_formats::install::find())
            && let Some(a) = menu_audio(r)
        {
            a.stop_music();
            r.video = video::Player::of(&dir, &[v]);
        }
        platform::get().menu_opened(r);
        return r.window.request_redraw();
    }
    r.mission = None;
    match menu::Menu::new(&r.gpu, r.format) {
        Ok(mut m) => {
            m.start_audio();
            if let Some(res) = result {
                // the campaign's closing videos come before the result screen
                if let (true, Some((c, i)), Some(dir)) =
                    (res.won, res.campaign, wusel_formats::install::find())
                {
                    if let Some(v) = video::after_win(c, i) {
                        r.video = video::Player::of(&dir, &[v]);
                        if r.video.is_some() {
                            m.audio_mut().stop_music();
                        }
                    }
                }
                m.show_result(res);
            }
            r.menu = Some(m);
            platform::get().menu_opened(r);
        }
        Err(e) => {
            log::error!("{e:#}");
            el.exit();
        }
    }
    r.window.request_redraw();
}

/// After the simulation advanced: autosave, end of the game. Returns true
/// if the game was left.
/// The on-screen keyboard / IME while a text field has the focus.
fn sync_ime(r: &mut Running) {
    let wants = r.menu.as_ref().is_some_and(|m| m.wants_text())
        || r.table.as_ref().is_some_and(|t| t.is_typing())
        || home::over::pages(r).is_some_and(|h| h.is_typing())
        || r.beside.as_ref().is_some_and(|b| b.play.is_typing())
        || r.home.as_ref().is_some_and(|h| h.is_typing())
        || r.scene.as_ref().is_some_and(|s| s.wants_text());
    if wants != r.ime {
        r.ime = wants;
        r.window.set_ime_allowed(wants);
        #[cfg(target_os = "android")]
        android::soft_keyboard(wants);
    }
}

/// The replay viewer's "Play on": the game from here with the chosen
/// seats, on this machine or, with seats for players online, hosted in a
/// code room (through the menu, which connects in the background).
fn play_on(r: &mut Running, el: &ActiveEventLoop) -> bool {
    let Some(sc) = r.scene.as_mut() else { return false };
    if !std::mem::take(&mut r.play_on) {
        return false;
    }
    let zoom = sc.camera.zoom;
    let session::Session::Replay(v) = &mut sc.session else { return false };
    let title = v.map.clone();
    let res = v.resumed();
    let res = match res {
        Ok(res) => res,
        Err(e) => {
            log::warn!("playing on: {e:#}");
            return false;
        }
    };
    if let Some(sc) = r.scene.as_mut() {
        sc.audio.stop_music();
    }
    go_on_from(r, el, res, &title, zoom);
    true
}

/// A match that goes on from a replay.
fn go_on_from(r: &mut Running, el: &ActiveEventLoop, res: replay::Resumed, title: &str, zoom: f32) {
    if !res.open.is_empty() {
        back_to_menu(r, el);
        if let Some(m) = r.menu.as_mut() {
            m.host_replay(res);
        } else if let Some(h) = r.home.as_mut() {
            h.host_replay(res);
        }
        return;
    }
    let session = session::Session::local(res.game, res.me);
    (r.scene, r.table) = (None, None);
    show_match(r, session, res.texture_set, title, Vec::new(), zoom);
    if r.scene.is_none() && r.table.is_none() {
        show_menu(r, el, None, None);
    }
}

fn game_housekeeping(r: &mut Running, el: &ActiveEventLoop) -> bool {
    if play_on(r, el) {
        return true;
    }
    let Some(sc) = r.scene.as_mut() else {
        return false;
    };
    if sc.autosave_due() {
        // written in the background (that takes a moment)
        let path = savegame::path_of("autosave", sc.session.running());
        let (kept, ts) = (sc.session.kept(), sc.texture_set);
        let local = sc.session.roster().is_none();
        let desk = split::desk(sc, &r.views, r.beside.as_mut());
        std::thread::spawn(move || {
            let done = kept.crew().and_then(|crew| savegame::save_with(&path, &kept.game, &crew, ts, &desk));
            savegame::autosaved(&path, &done);
            if done.is_ok() && local {
                platform::get().saved(&path);
            }
        });
    }
    if let Some(e) = &sc.flow.ended {
        let won = e.won;
        sc.session.report_ranked(won);
    }
    if sc.finished() {
        let res = sc.result();
        // a tutorial or campaign left by its script without a result
        let show = sc.flow.ended.is_some() || res.tutorial;
        platform::get().game_finished(sc.session.roster().is_some());
        leave_match(r, show.then_some(res));
        return true;
    }
    false
}

pub fn quick_save(r: &mut Running) {
    let Some(sc) = r.scene.as_ref() else { return };
    if let Some(roster) = sc.session.roster() {
        // network game: a save any of its players can host again
        let path = savegame::network_dir().join("quicksave.s4mp");
        match savegame::save_network(&path, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &roster) {
            Ok(()) => log::info!("saved {}", path.display()),
            Err(e) => log::warn!("save failed: {e:#}"),
        }
        return;
    }
    save_as(r, "quicksave");
}

/// Save the running game under a name (save page, quick save).
/// and say how that went.
pub fn save_as(r: &mut Running, name: &str) -> String {
    let Some(sc) = r.scene.as_mut() else { return String::new() };
    r.cursors.busy(&r.window);
    let desk = split::desk(sc, &r.views, r.beside.as_mut());
    let path = savegame::path_of(name, sc.session.running());
    let result = match sc.session.roster() {
        // network game: with its seats, resumable by any of its players
        Some(roster) => {
            let p = savegame::network_dir().join(path.with_extension("s4mp").file_name().unwrap());
            savegame::save_network_with(&p, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &desk, &roster)
        }
        None => savegame::save_with(&path, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &desk),
    };
    let msg = match result {
        Ok(()) => {
            log::info!("saved {}", path.display());
            sc.saved_at = sc.session.running().seconds();
            if sc.session.roster().is_none() {
                platform::get().saved(&path);
            }
            tr!("game-saved", name = savegame::display_name(&path).as_str())
        }
        Err(e) => {
            log::warn!("save failed: {e:#}");
            tr!("game-save-failed", error = format!("{e:#}").as_str())
        }
    };
    sc.ui.push_forced(msg.clone());
    sc.ui.refresh_saves();
    msg
}

/// The key for it: asks first if that would lose more than a moment of the match. The same key
/// once more is a yes.
pub fn quick_load(r: &mut Running, path: &std::path::Path) {
    let Some(sc) = r.scene.as_mut() else { return };
    let words = match sc.session.is_multiplayer() || sc.ui.asks_to_load() {
        true => None,
        false => savegame::question(path, sc.session.running(), sc.saved_at),
    };
    let ev = match words {
        Some(words) => sc.ui.ask_to_load(path.to_path_buf(), words),
        None => sc.ui.answer(true).or_else(|| Some(ui::UiEvent::LoadSave(path.to_path_buf()))),
    };
    ui_event(r, ev);
}

/// Replace the running local game by a savegame.
fn load_into(r: &mut Running, path: &std::path::Path) {
    let Some(sc) = r.scene.as_mut() else { return };
    r.cursors.busy(&r.window);
    #[cfg(target_os = "android")]
    let _busy = android::Busy::new();
    let Some(rules) = sc.session.game_mut().map(|g| g.rules()) else {
        sc.ui.push_message(
            tr!("game-load-network"),
            None,
            true,
        );
        return;
    };
    match savegame::load(path, rules) {
        // with another game the match may need another screen
        Ok(saved) if saved.game.only_s4().is_none() || sc.session.running().mixed().is_some() => {
            let (seats, zoom, texture_set) = (table::seats_of(&saved), sc.camera.zoom, saved.texture_set);
            let me = seats[0].player.unwrap_or(1);
            log::info!("loaded {}", path.display());
            show_match(r, session::Session::loaded(saved, me), texture_set, &savegame::display_name(path), seats, zoom);
        }
        Ok(saved) => {
            sc.session.replace(saved);
            sc.saved_at = sc.session.running().seconds();
            log::info!("loaded {}", path.display());
            sc.flow = Default::default();
            sc.ui.script = Default::default();
            sc.init_flow(None);
        }
        Err(e) => {
            log::warn!("load failed: {e:#}");
            sc.ui
                .push_message(tr!("game-load-failed", error = format!("{e:#}").as_str()), None, true);
        }
    }
}

/// React to an interface event; true if the game was left.
fn ui_event(r: &mut Running, ev: Option<ui::UiEvent>) -> bool {
    let Some(ev) = ev else { return false };
    if let Some(sc) = r.scene.as_mut() {
        sc.audio.gui_click();
    }
    match ev {
        ui::UiEvent::PlaceBuilding(b) => {
            r.building = None;
            if let (Some(b), Some(sc)) = (b, r.scene.as_mut()) {
                sc.tutorial_event(8, &[b as i32]);
            }
        }
        ui::UiEvent::Clicked => {}
        // (they have been asked already, and it counts as played to the end)
        ui::UiEvent::QuitToMenu if r.scene.as_ref().is_some_and(|s| s.flow.ended.is_some() && !s.session.is_replay()) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.flow.exit = true;
            }
        }
        ui::UiEvent::QuitToMenu => {
            leave_match(r, None);
            return true;
        }
        ui::UiEvent::GoTo(p) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.center_on(p);
            }
        }
        ui::UiEvent::Visit(p, house) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.visit(p, house);
            }
        }
        ui::UiEvent::Write => {
            if let Some(sc) = r.scene.as_mut() {
                sc.net.open_chat(&sc.session);
            }
        }
        ui::UiEvent::Hearers => {
            if let Some(sc) = r.scene.as_mut() {
                sc.net.next_hearers(&sc.session);
            }
        }
        ui::UiEvent::TutorialNext => {
            if let Some(sc) = r.scene.as_mut() {
                // COMMAND with DLG_TUTORIAL_CMD_NEXT
                sc.tutorial_event(16, &[1712]);
            }
        }
        ui::UiEvent::TutorialReset => {
            if let Some(sc) = r.scene.as_mut() {
                sc.tutorial_event(16, &[1711]);
            }
        }
        ui::UiEvent::EndGame if home::after::ask(r) => {}
        ui::UiEvent::EndGame => {
            if let Some(sc) = r.scene.as_mut() {
                if sc.flow.ended.is_some() {
                    sc.flow.exit = true;
                }
            }
        }
        ui::UiEvent::SaveAs(name) => drop(save_as(r, &name)),
        ui::UiEvent::SelectGroup(n) => {
            let make = r.ctrl;
            if let Some(sc) = r.scene.as_mut() {
                sc.press_group(n, make);
            }
        }
        ui::UiEvent::FindSettler(t, m) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.find_settlers(t, m);
            }
        }
        ui::UiEvent::SwitchLook => {
            if let (Some(text), Some(sc)) = (pictures::switch_four(), r.scene.as_mut()) {
                sc.ui.push_state(text);
            }
        }
        ui::UiEvent::GiveUp => {
            let player = r.scene.as_ref().map_or(0, |sc| sc.player);
            home::over::ask_give_up(r, player);
        }
        ui::UiEvent::Settings => home::over::open(r, home::over::Goal::Settings),
        ui::UiEvent::Chains(house) => {
            let Some(sc) = r.scene.as_ref() else { return false };
            let house = house.and_then(ui::rule_name);
            let goal = home::over::chains(sc.session.running(), sc.player, house, r.part);
            home::over::open(r, goal);
        }
        ui::UiEvent::LoadSave(p) => load_into(r, &p),
        ui::UiEvent::DeleteSave(p) => {
            if let Err(e) = std::fs::remove_file(&p) {
                log::warn!("deleting {}: {e}", p.display());
            }
            if let Some(sc) = r.scene.as_mut() {
                sc.ui.refresh_saves();
            }
        }
    }
    false
}

/// Look for the game data again: open the menu when it is there (true),
/// else refresh the notice.
fn retry_data(r: &mut Running) -> bool {
    #[cfg(target_os = "android")]
    android::locate_data();
    let mut ok = false;
    wusel_match::files::forget();
    if home::window::wanted() {
        match home::window::open(r) {
            Ok(()) => (r.notice, ok) = (None, true),
            Err(e) => log::error!("menu: {e:#}"),
        }
    } else if data_ready() {
        match menu::Menu::new(&r.gpu, r.format) {
            Ok(mut m) => {
                m.start_audio();
                r.menu = Some(m);
                r.notice = None;
                ok = true;
            }
            Err(e) => log::error!("menu: {e:#}"),
        }
    } else if let Some(n) = r.notice.as_mut() {
        n.lines = no_data_text();
    }
    r.window.request_redraw();
    ok
}

/// Window events while the "game data not found" screen is shown: a click
/// or tap looks again and opens the menu once the data is there.
fn notice_event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    match event {
        WindowEvent::CloseRequested => el.exit(),
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
        }
        WindowEvent::KeyboardInput { event, .. }
            if event.state == ElementState::Pressed
                && event.physical_key == PhysicalKey::Code(KeyCode::Escape) =>
        {
            el.exit()
        }
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } => {
            if !retry_data(r) {
                // the data may sit in shared storage: let the player allow it
                #[cfg(target_os = "android")]
                if android::needs_all_files_access() {
                    android::ask_files_access();
                }
            }
        }
        WindowEvent::RedrawRequested => {
            let Some(frame) = next_frame(r) else { return };
            let view = frame.texture.create_view(&Default::default());
            if let Some(n) = r.notice.as_mut() {
                n.render(&r.gpu, &view, r.config.width, r.config.height);
            }
            show(r, frame);
        }
        _ => {}
    }
}

/// Window events while a video plays: a click, a tap or Esc ends it.
fn video_event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    let skip = match &event {
        WindowEvent::CloseRequested => {
            el.exit();
            return;
        }
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            r.touch.set_screen(s.height);
            r.scale = upscale::factor(s.height);
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
            false
        }
        WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
        WindowEvent::Touch(t) => t.phase == winit::event::TouchPhase::Started,
        WindowEvent::KeyboardInput { event, .. } => {
            event.state == ElementState::Pressed
                && (matches!(
                    event.physical_key,
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::Space | KeyCode::Enter)
                ) || event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack))
        }
        _ => false,
    };
    let Some(player) = r.video.as_mut() else { return };
    let audio = match (r.scene.as_mut(), r.menu.as_mut(), r.home.as_mut().and_then(|h| h.audio_mut())) {
        (Some(sc), _, _) => &mut sc.audio,
        (None, Some(m), _) => m.audio_mut(),
        (None, None, Some(a)) => a,
        (None, None, None) => {
            r.video = None;
            return;
        }
    };
    if skip {
        player.skip(audio);
    }
    if !player.update(audio) {
        r.video = None;
        if r.scene.is_none()
            && let Some(a) = menu_audio(r)
        {
            a.menu_music();
        }
        r.last_frame = std::time::Instant::now();
        r.window.request_redraw();
        return;
    }
    if let WindowEvent::RedrawRequested = event {
        let Some(frame) = next_frame(r) else { return };
        let Some(player) = r.video.as_mut() else { return };
        let view = frame.texture.create_view(&Default::default());
        player.render(&r.gpu, r.format, &view, r.config.width, r.config.height);
        show(r, frame);
        r.window.request_redraw();
    }
}

/// What a click in the menu asked for: start, load, host, join, quit.
fn menu_action(r: &mut Running, args: &Args, el: &ActiveEventLoop, action: menu::MenuAction) {
    let Some(menu) = r.menu.as_mut() else { return };
    if let menu::MenuAction::Download(name) = &action {
        // a savegame of the player's from another machine: load it once here
        let name = name.clone();
        let status = platform::get().download_save(r, &name);
        if let Some(m) = r.menu.as_mut() {
            m.status = status;
        }
        return;
    }
        match action {
            menu::MenuAction::Exit => {
                request_exit(r, el);
                return;
            }
            menu::MenuAction::Video(v) => {
                if let Some(dir) = wusel_formats::install::find() {
                    r.video = video::Player::of(&dir, &[v]);
                    if r.video.is_some() {
                        if let Some(m) = r.menu.as_mut() {
                            m.audio_mut().stop_music();
                        }
                    }
                }
                return;
            }
            menu::MenuAction::Started(session, ts) => {
                start_scene(r, args, session, ts);
                return;
            }
            menu::MenuAction::Display(fullscreen) => {
                apply_display(r, fullscreen);
                return;
            }
            menu::MenuAction::Watch(p) => {
                match replay::Viewer::open(&p).and_then(|mut v| {
                    v.as_last_time();
                    let ts = v.texture_set;
                    Scene::new(&r.gpu, r.format, session::Session::Replay(Box::new(v)), ts, None, args.zoom)
                }) {
                    Ok(mut scene) => {
                        scene.init_flow(None);
                        scene.audio.start();
                        r.scene = Some(scene);
                        r.menu = None;
                        r.last_frame = std::time::Instant::now();
                    }
                    Err(e) => {
                        log::warn!("{e:#}");
                        menu.status = format!("{e:#}");
                    }
                }
                return;
            }
            menu::MenuAction::Host(p) if p.extension().is_some_and(|e| e == "s4mp") => {
                menu.host_resume(&p);
                return;
            }
            menu::MenuAction::Join(target) => {
                menu.join_lobby(&target);
                return;
            }
            menu::MenuAction::Host(p) => {
                if let Err(e) = menu.host_lobby(&p) {
                    log::warn!("{e:#}");
                    menu.status = format!("{e:#}");
                }
                return;
            }
            _ => {}
        }
        menu.status = tr!("menu-loading");
        let result = (|| -> Result<(session::Session, u32)> {
            let data = install::find().context("game data not found")?;
            let rules = Arc::new(wusel_game::rules::Rules::load(&data, false)?);
            Ok(match &action {
                menu::MenuAction::Launch(l) => {
                    let started = launch_game(l, rules)?;
                    platform::get().game_started(Some(l));
                    started
                }
                menu::MenuAction::Started(..) | menu::MenuAction::Host(_) | menu::MenuAction::Join(_) => unreachable!(),
                menu::MenuAction::Load(p) => {
                    let g = match savegame::load(p, rules.clone()) {
                        Ok(g) => g,
                        // a game the platform resumes: start anew instead
                        Err(e) => match platform::get().resume_failed() {
                            Some(l) => {
                                log::warn!("resuming: {e:#}; starting anew");
                                platform::get().game_started(Some(&l));
                                return launch_game(&l, rules);
                            }
                            None => return Err(e),
                        },
                    };
                    let ts = g.texture_set;
                    let me = g.people()[0].0;
                    (session::Session::loaded(g, me), ts)
                }
                menu::MenuAction::Exit
                | menu::MenuAction::Download(_)
                | menu::MenuAction::Watch(_)
                | menu::MenuAction::Video(_)
                | menu::MenuAction::Display(_) => unreachable!(),
            })
        })();
        let map = match &action {
            menu::MenuAction::Launch(l) => Some(l.map.clone()),
            _ => None,
        };
        let views = match &action {
            menu::MenuAction::Launch(l) if r.scale <= 1.0 => l.views.clone(),
            _ => Vec::new(),
        };
        match result.and_then(|(session, ts)| {
            Scene::new(&r.gpu, r.format, session, ts, None, args.zoom)
        }) {
            Ok(mut scene) => {
                scene.init_flow(map.as_deref());
                scene.audio.start();
                r.views = split::make_views(&r.gpu, r.format, &scene, &views, args.zoom);
                r.scene = Some(scene);
                r.after = Default::default();
                r.menu = None;
                r.last_frame = std::time::Instant::now();
            }
            Err(e) => {
                log::warn!("{e:#}");
                menu.status = format!("{e:#}");
            }
        }
}

/// Window events while the main menu is shown.
fn menu_event(r: &mut Running, args: &Args, el: &ActiveEventLoop, event: WindowEvent) {
    let Some(menu) = r.menu.as_mut() else { return };
    // the sync question takes the keys
    if menu.question.is_some() {
        if let WindowEvent::KeyboardInput { event, .. } = &event {
            if event.state == ElementState::Pressed && !event.repeat {
                use menu::QuestionKey as Key;
                let key = match event.physical_key {
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => Some(Key::Enter),
                    PhysicalKey::Code(KeyCode::Escape) => Some(Key::Esc),
                    _ => event
                        .text
                        .as_deref()
                        .and_then(|t| t.chars().next())
                        .map(|c| Key::Char(c.to_ascii_uppercase())),
                };
                if let Some(k) = key {
                    menu.question_key(k);
                }
            }
            return;
        }
    }
    match event {
        WindowEvent::CloseRequested => request_exit(r, el),
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
        }
        WindowEvent::CursorMoved { position, .. } => {
            r.cursor = (position.x, position.y);
            menu.mouse_move(position.x as f32, position.y as f32);
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let d = match delta {
                MouseScrollDelta::LineDelta(_, y) => y as i32,
                MouseScrollDelta::PixelDelta(p) => (p.y / 30.0) as i32,
            };
            menu.scroll(d);
        }
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            use settings_ui::Key as K;
            let nav = match event.physical_key {
                PhysicalKey::Code(KeyCode::ArrowUp) => Some(K::Up),
                PhysicalKey::Code(KeyCode::ArrowDown) => Some(K::Down),
                PhysicalKey::Code(KeyCode::ArrowLeft) => Some(K::Left),
                PhysicalKey::Code(KeyCode::ArrowRight) => Some(K::Right),
                PhysicalKey::Code(KeyCode::PageUp) => Some(K::PageUp),
                PhysicalKey::Code(KeyCode::PageDown) => Some(K::PageDown),
                PhysicalKey::Code(KeyCode::Home) => Some(K::Home),
                PhysicalKey::Code(KeyCode::End) => Some(K::End),
                PhysicalKey::Code(KeyCode::Tab) => Some(K::Tab),
                _ => None,
            };
            if let Some(k) = nav {
                if let Some(action) = menu.key(k) {
                    menu_action(r, args, el, action);
                }
                return;
            }
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Backspace) => menu.backspace(),
                PhysicalKey::Code(KeyCode::F11) if options::on("fullscreen_key") => toggle_fullscreen(r),
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                    if let Some(action) = menu.type_char('\n') {
                        menu_action(r, args, el, action);
                    }
                }
                PhysicalKey::Code(KeyCode::Escape) => {
                    // Esc steps back through the screens but does not quit
                    // the game from the main screen (Exit does): an Esc
                    // after answering the upload question, or a held one,
                    // closed everything. Android's back key still leaves.
                    if !menu.escape() && cfg!(target_os = "android") && !event.repeat {
                        request_exit(r, el);
                    }
                }
                _ => {
                    if let Some(t) = &event.text {
                        let mut action = None;
                        for c in t.chars() {
                            action = menu.type_char(c).or(action);
                        }
                        if let Some(a) = action {
                            menu_action(r, args, el, a);
                        }
                    }
                }
            }
        }
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } => {
            let Some(action) = menu.click(r.cursor.0 as f32, r.cursor.1 as f32) else {
                return;
            };
            menu_action(r, args, el, action);
        }
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Right,
            ..
        } => {
            if let Some(action) = menu.right_click(r.cursor.0 as f32, r.cursor.1 as f32) {
                menu_action(r, args, el, action);
            }
        }
        WindowEvent::RedrawRequested => {
            if let Some(menu::MenuAction::Started(session, ts)) = menu.update() {
                start_scene(r, args, session, ts);
                r.window.request_redraw();
                return;
            }
            let Some(frame) = next_frame(r) else { return };
            let Some(menu) = r.menu.as_mut() else { return };
            let view = frame.texture.create_view(&Default::default());
            menu.render(&r.gpu, &view, r.config.width, r.config.height);
            show(r, frame);
            r.window.request_redraw();
        }
        _ => {}
    }
}

/// Switch from the menu to a running game.
fn start_scene(r: &mut Running, args: &Args, session: session::Session, texture_set: u32) {
    show_match(r, session, texture_set, &title_of(args), Vec::new(), args.zoom);
}

/// A match takes over the window, with the screen of the game that its (first)
/// player plays. No `seats`: as the session says.
fn show_match(r: &mut Running, session: session::Session, texture_set: u32, title: &str, seats: Vec<table::Seat>, zoom: f32) {
    let begin = home::Begin { session, texture_set, title: title.to_owned(), map: None, seats, mission: None, trial: false };
    if let Err(e) = home::window::begin(r, zoom, begin) {
        log::warn!("{e:#}");
        not_started(r, &format!("{e:#}"));
    }
    // the screen before may have been in the middle of its last picture
    r.window.request_redraw();
}

/// Debug: drive the menu lobby without a window (WUSEL_MENU_SCREEN=lobby-…).
/// The host waits for one guest, chats, takes a screenshot and starts; both
/// sides then run `--ticks` ticks and print their state hash.
fn lobby_script(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    m: &mut menu::Menu,
    cmd: &str,
    args: &Args,
    shot_path: &std::path::Path,
) -> Result<()> {
    let wait = |m: &mut menu::Menu,
                what: &str,
                ok: &dyn Fn(&mut menu::Menu) -> bool|
     -> Result<Option<menu::MenuAction>> {
        let t0 = std::time::Instant::now();
        loop {
            if let Some(a) = m.update() {
                return Ok(Some(a));
            }
            if ok(m) {
                return Ok(None);
            }
            anyhow::ensure!(
                t0.elapsed().as_secs() < 60,
                "timeout waiting for {what} ({})",
                m.status
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    if cmd == "ranked" {
        // queue for a ranked 1v1, play --ticks ticks, then report a result
        // (WUSEL_RANKED_WIN=1: we won)
        m.toggle_ranked();
        anyhow::ensure!(m.in_ranked_queue(), "could not queue: {}", m.status);
        let started = wait(m, "a ranked match", &|_| false)?.context("no match")?;
        let menu::MenuAction::Started(mut session, _) = started else {
            anyhow::bail!("unexpected action")
        };
        anyhow::ensure!(session.is_ranked(), "not a ranked session");
        println!("ranked started as player {}", session.player());
        let target = args.ticks.max(50);
        let (mut acc, mut last) = (0.0f32, std::time::Instant::now());
        let t0 = std::time::Instant::now();
        while session.game().tick < target {
            anyhow::ensure!(t0.elapsed().as_secs() < 120, "stuck at tick {}", session.game().tick);
            let now = std::time::Instant::now();
            session.advance((now - last).as_secs_f32() * 1000.0, &mut acc);
            last = now;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!("tick {} hash {:016x}", session.game().tick, session.game().state_hash());
        let won = std::env::var("WUSEL_RANKED_WIN").is_ok_and(|v| v == "1");
        session.report_ranked(won);
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < 4 {
            session.advance(0.0, &mut acc);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        println!("reported {}", if won { "win" } else { "loss" });
        return Ok(());
    }
    if cmd == "friend-join" {
        // the friends page: join the first friend who is in a game
        m.open_join();
        m.open_friends();
        wait(m, "a friend's game", &|m| m.friend_with_room().is_some())?;
        let row = m.friend_with_room().unwrap();
        m.design_click(70.0, 70.0 + row as f32 * 22.0 + 5.0);
        shot::render_to_png(gpu, format, args.size, shot_path, |view, w, h| m.render(gpu, view, w, h))?;
        let Some(menu::MenuAction::Join(t)) = m.design_click(630.0, 315.0) else {
            anyhow::bail!("no Join button for the friend ({})", m.status)
        };
        println!("JOIN {t}");
        m.join_room(t);
        let started = wait(m, "game start", &|_| false)?.context("no start")?;
        let menu::MenuAction::Started(session, _) = started else {
            anyhow::bail!("unexpected action")
        };
        println!("joined a friend's game as player {}", session.player());
        return Ok(());
    }
    if let Some((vis, map)) = cmd
        .strip_prefix("public-host:")
        .map(|m| (online::HostVis::Public, m))
        .or_else(|| cmd.strip_prefix("friends-host:").map(|m| (online::HostVis::Friends, m)))
    {
        // host a listed room (public or friends-only) and wait for a guest
        m.host_vis = vis;
        m.host_lobby(std::path::Path::new(map))?;
        wait(m, "the lobby", &|m| m.lobby_players() >= 1)?;
        println!("HOSTED");
        wait(m, "a guest", &|m| m.lobby_players() >= 2)?;
        println!("guest arrived");
        let started = m.start_hosted_game()?;
        let menu::MenuAction::Started(mut session, _) = started else {
            anyhow::bail!("unexpected action")
        };
        let mut acc = 0.0;
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < 5 {
            session.advance(20.0, &mut acc);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        println!("tick {}", session.game().tick);
        return Ok(());
    }
    if cmd == "launch" {
        // what the launcher asked for: join and start
        let i = args.intent.clone().context("no launch intent")?;
        m.apply_launch(&i);
        let started = wait(m, "game start", &|_| false)?.context("no start")?;
        let menu::MenuAction::Started(session, _) = started else {
            anyhow::bail!("unexpected action")
        };
        println!("launcher join: player {}", session.player());
        return Ok(());
    }
    if cmd == "browse" {
        // the public room list: join the first playable room
        m.open_join();
        wait(m, "a listed room", &|m| m.listed_rooms().iter().any(|r| r.playable()))?;
        let rooms = m.listed_rooms();
        for r in &rooms {
            println!(
                "ROOM {} | {} | {}/{} | {}{}",
                r.name,
                r.map,
                r.players,
                r.max_players,
                r.version,
                if r.modded { " | mods" } else { "" }
            );
        }
        shot::render_to_png(gpu, format, args.size, shot_path, |view, w, h| m.render(gpu, view, w, h))?;
        let r = rooms.iter().find(|r| r.playable()).unwrap();
        m.join_room(online::Target::Room { id: r.id.clone(), secret: None });
        let started = wait(m, "game start", &|_| false)?.context("no start")?;
        let menu::MenuAction::Started(session, _) = started else {
            anyhow::bail!("unexpected action")
        };
        println!("joined from the list as player {}", session.player());
        return Ok(());
    }
    let started = if let Some(map) = cmd.strip_prefix("lobby-host:") {
        m.host_lobby(std::path::Path::new(map))?;
        wait(m, "room code", &|m| m.lobby_code().is_some())?;
        println!("CODE {}", m.lobby_code().unwrap());
        m.lobby_tribe(1);
        wait(m, "a guest", &|m| m.lobby_players() >= 2)?;
        for c in "hello from the host\n".chars() {
            m.type_char(c);
        }
        let t = std::time::Instant::now();
        wait(m, "chat", &|_| t.elapsed().as_millis() > 1500)?;
        shot::render_to_png(gpu, format, args.size, shot_path, |view, w, h| {
            m.render(gpu, view, w, h)
        })?;
        m.start_hosted_game()?
    } else {
        let code = cmd
            .strip_prefix("lobby-join:")
            .context("lobby-host:<map> or lobby-join:<code>")?;
        m.join_lobby(&online::Target::Code(code.into()));
        let t = std::time::Instant::now();
        wait(m, "lobby", &|m| {
            m.lobby_players() >= 2 && t.elapsed().as_millis() > 300
        })?;
        m.lobby_tribe(4);
        for c in "hi, trojans here\n".chars() {
            m.type_char(c);
        }
        wait(m, "game start", &|_| false)?.context("no start")?
    };
    let menu::MenuAction::Started(mut session, _) = started else {
        anyhow::bail!("unexpected action")
    };
    let tribes: Vec<u8> = session.game().players.iter().map(|p| p.tribe).collect();
    println!("started at tick {}, tribes {tribes:?}", session.game().tick);
    let target = args.ticks.max(50);
    let (mut acc, mut last) = (0.0f32, std::time::Instant::now());
    let t0 = std::time::Instant::now();
    while session.game().tick < target {
        anyhow::ensure!(
            t0.elapsed().as_secs() < 120,
            "stuck at tick {}",
            session.game().tick
        );
        let now = std::time::Instant::now();
        session.advance((now - last).as_secs_f32() * 1000.0, &mut acc);
        last = now;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!(
        "tick {} hash {:016x}",
        session.game().tick,
        session.game().state_hash()
    );
    // let the other side catch up before the transport closes
    let t = std::time::Instant::now();
    while t.elapsed().as_secs() < 3 {
        session.advance(0.0, &mut acc);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Ok(())
}

/// Offscreen menu pictures (WUSEL_MENU_SCREEN): single, three, dark, tutorial,
/// addon[:N], mcd[:N], newworld, great, briefing:<campaign>:<mission>,
/// load, free, options, result-won, result-lost.
fn menu_debug_screen(m: &mut menu::Menu, cmd: &str) -> bool {
    use spmenu::{Dat, GameResult, Sp};
    let mut parts = cmd.split(':');
    let head = parts.next().unwrap_or("");
    let n: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let s = match head {
        "single" => Sp::LocalType,
        "three" => Sp::ThreeRaces,
        "dark" => Sp::Dark,
        "tutorial" => Sp::Tutorials,
        "addon" => Sp::Pack(Dat::AddOn, n),
        "mcd" => Sp::Pack(Dat::MissionCd, n),
        "newworld" => Sp::Pack(Dat::NewWorld, 0),
        "great" => Sp::Pack(Dat::Great, 0),
        "load" => Sp::Load,
        "free" => Sp::FreeMaps,
        "options" => Sp::Options,
        "briefing" => {
            let mut p = cmd.split(':').skip(1);
            let c = p.next().and_then(campaign::by_id);
            let i: usize = p.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            match c {
                Some(c) => Sp::Briefing {
                    campaign: c.id,
                    mission: i,
                },
                None => return false,
            }
        }
        "result-won" | "result-lost" => {
            m.show_result(GameResult {
                won: head == "result-won",
                campaign: Some(("roman", 0)),
                tutorial: false,
                title: "Threat from the North".into(),
                table: None,
                message: None,
            });
            return true;
        }
        _ => return false,
    };
    m.open_single(s);
    if let Ok(clicks) = std::env::var("WUSEL_MENU_CLICKS") {
        // "x,y;x,y" design-space clicks after opening
        for c in clicks.split(';').filter(|c| !c.is_empty()) {
            if let Some((x, y)) = c.split_once(',') {
                let (x, y) = (
                    x.trim().parse().unwrap_or(0.0),
                    y.trim().parse().unwrap_or(0.0),
                );
                if let Some(menu::MenuAction::Launch(l)) = m.design_click(x, y) {
                    *DEBUG_LAUNCH.lock().unwrap() = Some(l);
                    break;
                }
            }
        }
    }
    true
}

/// UI events of scripted offscreen clicks (WUSEL_DEBUG_CLICKS).
fn debug_ui_event(scene: &mut Scene, ev: Option<ui::UiEvent>) {
    match ev {
        Some(ui::UiEvent::TutorialNext) => {
            scene.tutorial_event(16, &[1712]);
            scene.run_ticks(4);
        }
        Some(ui::UiEvent::TutorialReset) => scene.tutorial_event(16, &[1711]),
        Some(ui::UiEvent::GoTo(p)) => scene.center_on(p),
        Some(ui::UiEvent::SelectGroup(n)) => scene.press_group(n, false),
        Some(ui::UiEvent::Visit(p, house)) => scene.visit(p, house),
        Some(ui::UiEvent::Write) => scene.net.open_chat(&scene.session),
        Some(ui::UiEvent::Hearers) => scene.net.next_hearers(&scene.session),
        Some(ui::UiEvent::FindSettler(t, m)) => scene.find_settlers(t, m),
        Some(ui::UiEvent::SaveAs(name)) => {
            let path = savegame::path_of(&name, scene.session.running());
            match scene.save(&path) {
                Ok(()) => scene
                    .ui
                    .push_message(tr!("game-saved", name = name.as_str()), None, false),
                Err(e) => log::warn!("{e:#}"),
            }
            scene.ui.refresh_saves();
        }
        Some(ui::UiEvent::SwitchLook) => {
            if let Some(text) = pictures::switch_four() {
                scene.ui.push_state(text);
            }
        }
        Some(ui::UiEvent::DeleteSave(p)) => {
            let _ = std::fs::remove_file(p);
            scene.ui.refresh_saves();
        }
        _ => {}
    }
}

/// A game started by scripted menu clicks (WUSEL_MENU_CLICKS).
static DEBUG_LAUNCH: std::sync::Mutex<Option<spmenu::Launch>> = std::sync::Mutex::new(None);
