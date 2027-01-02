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
pub mod rewind;
mod alert;
mod among;
mod cost;
mod far;
mod far_ground;
mod foam;
pub mod again;
mod along;
mod moments;
pub mod moving;
mod worn;
mod genuine;
mod guise;
mod disguise;
mod glance;
pub mod audio;
pub mod campaign;
pub mod cheats;
pub mod computers;
mod console;
pub mod crash;
pub mod critters;
pub mod cursor;
mod debug_view;
mod desktop;
mod desk_window;
pub mod dates;
pub mod look;
pub mod game_flow;
pub mod hd;
pub mod headless;
pub mod edition;
pub mod whereabouts;
mod absent;
mod ahead;
pub mod goal;
pub mod front;
pub mod home;
pub mod lab;
pub mod label;
pub mod launch;
pub mod landscape;
pub mod menu;
pub mod mil_view;
pub mod minimap;
pub mod lan;
mod lesson;
mod map_words;
pub mod memory;
pub mod online;
pub mod platform;
pub mod input;
mod fingers;
mod flat;
mod hands;
mod hold;
mod hurry;
mod kept;
mod secret;
mod signals;
mod pencil;
pub mod keys;
pub mod neighbours;
pub mod netui;
mod my_start;
pub mod notice;
pub mod options;
mod outputs;
pub mod owned;
mod eyes;
mod fade;
pub(crate) mod look_choice;
mod filming;
mod interface;
mod simple;
pub mod solid;
pub mod outside;
mod records;
pub mod remembered;
pub mod rooms;
pub mod objects;
pub mod pace;
pub mod painter;
pub mod pictures;
pub mod pulse;
#[cfg(not(target_os = "android"))]
pub mod pad;
pub mod panel_size;
pub mod split;
mod spots;
pub mod paths;
pub mod report;
pub mod savegame;
pub mod scene;
mod screens;
pub mod session;
pub mod settings;
pub mod setup;
pub mod table;
pub mod told;
pub mod touch;
pub(crate) mod typing;
pub(crate) mod voting;
pub mod ui;
mod entering;
mod fallen;
pub mod updater;
pub mod whatsnew;
pub mod video;
pub mod warnings;

use anyhow::{Context, Result};
use gpu::Gpu;
use wusel_formats::install;
use wusel_game::game::Command;
use wusel_game::screen::News;
use scene::hand::Mods;
use scene::Scene;
use std::path::PathBuf;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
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
    /// A match of computer players that nobody sees (`--play <minutes>`).
    play: Option<headless::Wanted>,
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
    start_launch: Option<launch::Launch>,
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
    let mut play = None;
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
        if headless::Wanted::take(&mut play, &a, || it.next())? {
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
            // (a phone's glass: so many pixels in a millimetre, with `--size`)
            "--phone" => {
                home::folders::set_density(it.next().context("--phone PIXELS_PER_MM")?.parse()?);
                touch::start_imitating();
            }
            // (paths.rs has read it)
            "--home" => _ = it.next(),
            // (setup.rs has read these)
            own if setup::own_arg(own).is_some() => (1..setup::own_arg(own).unwrap_or(1)).for_each(|_| _ = it.next()),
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
            "--debug" => options::start_with_debug(),
            "--noupdate" | "--no-update" => updater::leave_out(),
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
    // a file that somebody has opened in the system: the menu is there, too
    if !(shot.is_some() || headless.is_some() || play.is_some() || host || join.is_some() || load.is_some() || replay.is_some() || watch.is_some())
        && let Some(file) = map.take_if(|m| home::opened::what(m).is_some())
    {
        intent = Some(menu::LaunchIntent::Open(std::path::absolute(&file).unwrap_or(file)));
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
    if shot.is_some() || headless.is_some() || play.is_some() {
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
        || headless.is_some()
        || play.is_some();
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
        play,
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
    // (a setup that covers everything frightens people)
    if setup::wanted() {
        return false;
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
    let screen = options::value("screen");
    if r.screen.replace(screen) != screen {
        desk_window::change_screen(&r.window);
    }
}

/// Fullscreen, or a window. The first time that is a maximized one, unless somebody wants it in a
/// size; after that the system knows how large it was.
fn fill_screen(r: &Running, on: bool) {
    r.window.set_fullscreen(on.then(|| desk_window::whole(&r.window)));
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
/// animal, `o<object>/<stage>` what grows or stands on a map, `g<NAME>:<n>` goods, `m<n>` mana, `l<player>` in one team with them; each optionally `@x,y` (else near the
/// player's start), `f<effect>` an effect of the files, `w<job>` an animal that comes up in
/// the water, `:p<player>`, `:a<ammo>` (vehicles), `:u<percent>` (a house or ship still
/// being built, so far), `:h<percent>` (health). `c<cmd>` runs a
/// command on the newest spawned entity: `cwork:<type>:<n>` workshop order,
/// `ctrade:<GOOD>:<n>` export order, `ctarget` trade target = previous
/// building, `chide[:<GOOD>]` a disguise, for a thief with his loot, `cfill` calls soldiers into a tower. Returns the first spawn position.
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
    let mut hurt: Vec<(wusel_game::entity::Id, i32)> = Vec::new();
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
        let (mut built, mut health) = (None::<u32>, None::<i32>);
        let rest: Vec<&str> = parts.collect();
        for r in &rest {
            if let Some(p) = r.strip_prefix('p').and_then(|p| p.parse().ok()) {
                player = p;
            } else if let Some(a) = r.strip_prefix('a').and_then(|a| a.parse().ok()) {
                ammo = a;
            } else if let Some(u) = r.strip_prefix('u').and_then(|u| u.parse().ok()) {
                built = Some(u);
            } else if let Some(h) = r.strip_prefix('h').and_then(|h| h.parse().ok()) {
                health = Some(h);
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
                let parts = game.vehicle_info(game.tribe_of(player), t).map_or(2, |i| i.boards + i.iron);
                if let Some(v) = game.entities.vehicle_mut(id) {
                    v.ammo = ammo;
                    if let Some(so_far) = built {
                        v.need = [(parts as u32 * (100 - so_far.min(99)) / 100).max(1) as _, 0];
                    }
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
            "f" => {
                let p = near(game, &|c| game.world.free(c))?;
                scene.mil.show_effect(game.tick, 0, p, arg.parse().ok()?, None);
                None
            }
            "w" => {
                let p = near(game, &|c| game.ship_nav(c) > 0)?;
                let start = game.tick;
                scene.mil.critters.swimmers.push(critters::Swimmer { job: arg.parse().ok()?, at: p, dir: 2, start });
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
            "o" => {
                let (what, stage) = arg.split_once('/').unwrap_or((arg, "3"));
                let p = near(game, &|c| game.world.free(c) && c.dist(start) > 8)?;
                let i = game.world.idx(p);
                game.world.deco[i] = what.parse().unwrap_or(1);
                game.world.deco_stage[i] = stage.parse().unwrap_or(3);
                game.world.deco_version += 1;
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
                    "fill" => {
                        game.ensure_tower(last);
                        game.tower_command(last, wusel_game::military::TowerOp::Fill);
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
            if let (Some(b), Some(done)) = (game.entities.building_mut(id), built) {
                b.site = Some(wusel_game::entity::Site { stage: 5, work_total: 100, work_done: done, ..Default::default() });
            }
            hurt.extend(health.map(|h| (id, h)));
            spawned.push(id);
            first.get_or_insert(p);
        }
    }
    let game = scene.session.game_mut()?;
    for (id, percent) in hurt {
        if game.entities.building(id).is_some_and(|b| wusel_game::military::bt::is_tower(b.btype)) {
            game.ensure_tower(id);
        }
        let all = game.house_health(id).map(|h| h.1);
        if let (Some(all), Some(e)) = (all, game.entities.get_mut(id)) {
            e.health = all * percent / 100;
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

/// For pictures: messages ('|'-separated) at the first player's start; "!…": an attack; "2>Anna>…": what this player says, "2a" to the allies, "2o" only to you.
pub(crate) fn stage(scene: &mut Scene, all: &str) {
    let at = scene.game().players.first().map(|p| p.start);
    for m in all.split('|') {
        let said: Vec<&str> = m.splitn(3, '>').collect();
        if let (&[by, who, text], Some(tick)) = (&said[..], at.map(|_| scene.game().tick)) {
            scene.ui.script.tick = tick;
            use crate::ui::news::Audience;
            let to = if by.ends_with('a') { Audience::Allies } else if by.ends_with('o') { Audience::One } else { Audience::All };
            scene.ui.stage(who, by.trim_end_matches(['a', 'o']).parse().unwrap_or(1), to, text);
        } else if let (Some(text), Some(at)) = (m.strip_prefix('!'), at) {
            let what = crate::ui::news::About::Event(wusel_game::notices::Notice::Attacked);
            let spot = crate::ui::news::Spot { at, house: None, what, tick: scene.game().tick };
            scene.ui.push_kind(text.to_string(), crate::warnings::kind::BATTLE, spot);
        } else {
            scene.ui.push_message(m.to_string(), at, false);
        }
    }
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

/// The session (local, host or guest) that the command line asks for, and its landscape texture set.
fn make_session(args: &Args) -> Result<(session::Session, u32)> {
    let made = open_session(args)?;
    owned::check_session(&made.0)?;
    Ok(made)
}

fn open_session(args: &Args) -> Result<(session::Session, u32)> {
    if let Some(p) = &args.replay {
        // (the folder of a report: its match, at the moment somebody pressed the button)
        let of_report = p.is_dir();
        let mut v = replay::Viewer::open(&if of_report { p.join("match.replay") } else { p.clone() })?;
        if of_report {
            v.seek(u32::MAX);
        }
        if let Some(t) = args.resume_tick {
            v.seek(t as u32);
            v.press(replay::Control::PlayOn);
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
        if savegame::is_network(&args.map) {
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
    let mut l = launch::Launch {
        map: args.map.clone(),
        difficulty: settings::now().difficulty,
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
        return match savegame::is_match(path) || (savegame::kind_of(path).is_none() && replay::is_one(path)) {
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
    setup.apply(0, Wish::Join { local: 0, name: platform::own_name(), device: Device::Mouse });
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
    setup.language = tr::language();
    setup.clock = dates::on_the_wall();
    setup.look_beside(game, &args.map).map_err(text)?;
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
    let d = border_speed() * dt.min(0.1);
    // (whoever walks turns their head with the mouse)
    if let Some(sc) = r.scene.as_mut().filter(|sc| !sc.walks()) {
        let d = d * sc.camera.zoom / sc.zoom();
        sc.scroll([dx as f32 * d, dy as f32 * d]);
    }
    r.window.request_redraw();
}

/// 300..1500 pixels of the screen per second, like holding an arrow key
pub(crate) fn border_speed() -> f32 {
    300.0 + settings::now().scroll_speed as f32 * 12.0
}

pub fn launch_game(
    l: &launch::Launch,
    rules: Arc<wusel_game::rules::Rules>,
) -> Result<(session::Session, u32)> {
    let map = launch::open_map(&l.map).with_context(|| format!("loading {}", l.map.display()))?;
    let texture_set = if map.general()?.mcd2_textures() {
        41
    } else {
        2
    };
    let mut setup = wusel_game::script::GameSetup::for_map_path(&map, &l.map, &rules.game_dir);
    setup.difficulty = l.difficulty.min(1);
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
    let network = !wusel_match::options::values_alone(&options::rules(&[wusel_match::GameId::S4]), is_mission || setup.tutorial);
    let rules = if rules.multiplayer == network { rules } else { Arc::new(wusel_game::rules::Rules::load(&rules.game_dir, network)?) };
    let rules = if is_mission { rules } else { wusel_match::changed_rules(&rules, &l.changes) };
    // (the menu of Settlers IV has modes of its own, only the usual one leaves the goal open)
    let is_free = !is_mission && !setup.tutorial && matches!(l.mode, None | Some(1));
    let mut tweaks = options::tweaks();
    tweaks.quarter_strength &= !is_mission && !setup.tutorial;
    setup.united = tweaks.united_scripts;
    setup.began.language = tr::language();
    setup.began.clock = dates::on_the_wall();
    let mut game = wusel_game::game::Game::from_map_with(&map, rules, setup)?;
    game.tweaks = tweaks;
    if is_mission {
        // (nobody has agreed on anything there, and its computer players are those of the original)
        game.tweaks.agreed = Default::default();
        game.tweaks.sturdy_computers = false;
    }
    let mut m: wusel_match::Match = game.into();
    if is_free {
        m.set_goal(&options::rules(&[wusel_match::GameId::S4]));
    }
    if let Some(file) = wusel_match::script::beside(wusel_match::GameId::S4, &l.map).filter(|_| !is_mission) {
        let start = wusel_match::script::of_map(&file).map_err(anyhow::Error::msg)?;
        m.begin_scripts(wusel_match::script::Start { people: vec![1], difficulty: l.difficulty, seed: 1, ..start }).map_err(anyhow::Error::msg)?;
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
    /// When the last one was shown.
    shown: std::time::Instant,
    filter: eyes::Filter,
    /// From some graphics to others.
    fade: fade::Fade,
    started: interface::Begun,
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
    /// Of a replay in which several games are played: the screens nobody looks at now.
    waiting: screens::Waiting,
    /// The people at this screen, as they were when the match began.
    people: Vec<table::Seat>,
    /// The replay from which the match goes on ([`again`]).
    behind: Option<Box<replay::Viewer>>,
    /// The menu.
    pub home: Option<home::Home>,
    /// The settings over the match at the table.
    pub(crate) over: Option<home::over::Over>,
    /// The small windows over it, which do not stop it.
    pub(crate) asides: home::aside::Asides,
    /// What somebody has chosen in one of them, until the match does it.
    pub(crate) of_asides: Vec<home::Act>,
    /// Something for the match that is loaded while it goes on.
    pub(crate) fetch: Option<home::into_3d::Fetch>,
    /// Our own pictures for it, if it mixes games.
    pub(crate) drawings: home::drawings::Drawings,
    /// The choice of graphics over it.
    pub(crate) choice: look_choice::Choice,
    /// The match has ended for the people here.
    pub(crate) after: home::after::After,
    /// Whose event is being handled in a split screen: their part of the window.
    pub(crate) part: home::over::Share,
    /// Which view that is.
    pub(crate) view: usize,
    /// A match was left, and the menu is not there yet.
    pub(crate) leaving: Option<home::leave::Leaving>,
    /// For the menu that opens next.
    prepared: Option<home::Prepared>,
    /// The same while somebody is asked whether to leave the match.
    pub(crate) ahead: Option<home::leave::Ahead>,
    /// The mouse is a finger ([`touch::imitated`]), and it is down.
    finger: bool,
    /// The campaign mission that runs, and whether it is written down as won.
    pub mission: Option<(home::Mission, bool)>,
    /// Where the player goes from the lesson that was left.
    pub onward: Option<ui::lesson_window::Way>,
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
    pub(crate) report_keys: home::reporting::Keys,
    /// The part of a wheel's step that is left over.
    pub(crate) turned: f32,
    pub(crate) debug: debug_view::DebugView,
    /// In-game cursors.
    pub cursors: cursor::Cursors,
    /// Shown instead of the menu when the game data is missing.
    pub notice: Option<notice::Notice>,
    pub touch: touch::TouchInput,
    /// The keyboard of a phone.
    entering: entering::Entering,
    /// Screen pixels per game pixel (> 1 on phones and tablets: the game is
    /// drawn smaller and stretched, see `upscale`).
    pub scale: f32,
    pub upscale: Option<upscale::Upscale>,
    /// What is seen while the match goes ahead.
    pub(crate) still: Option<ahead::Still>,
    /// The last picture of a match of the other games.
    turn: ahead::Turn,
    /// A local game was paused because the app went to the background.
    pub paused_by_suspend: bool,
    /// The match draws the pointers of its people itself.
    pointer_hidden: bool,
    /// It stands still while the map is dragged.
    hold: hold::Hold,
    /// What the player wants of the window beside others.
    desk: desk_window::Desk,
    /// The screen it was put on, a value of the option `screen`.
    screen: std::cell::Cell<i32>,
    /// The on-screen keyboard is requested (a text field has the focus).
    pub ime: bool,
    /// Cut-scenes playing over the menu or before the game.
    pub video: Option<video::Player>,
    /// Game controllers as a mouse.
    #[cfg(not(target_os = "android"))]
    pub pad: pad::Pad,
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
    /// (it is large, and the stack is not: whatever happens in the window lies above this)
    run: Option<Box<Running>>,
    error: Option<anyhow::Error>,
}

/// Our picture, for systems that show the one of the window.
#[cfg(target_os = "linux")]
fn icon() -> Option<winit::window::Icon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../../packaging/icon-256.png"))).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()];
    let of = reader.next_frame(&mut rgba).ok()?;
    winit::window::Icon::from_rgba(rgba, of.width, of.height).ok()
}

/// A window with our picture. (Wayland looks it up by this name in the menu, macOS and Android have it
/// from the package.)
fn own_attributes() -> winit::window::WindowAttributes {
    let window = Window::default_attributes();
    #[cfg(target_os = "linux")]
    let window = winit::platform::wayland::WindowAttributesExtWayland::with_name(window, wusel_setup::NAME, "wusel-engine").with_window_icon(icon());
    #[cfg(windows)]
    let window = {
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        // (the one the program itself has: `packaging/windows/resources.rs`)
        let icon = |size| winit::window::Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(size, size))).ok();
        window.with_window_icon(icon(32)).with_taskbar_icon(icon(256))
    };
    window
}

/// The window of the setup, in points of the system.
const SETUP: (f64, f64) = (1140.0, 760.0);

/// A window that fits on the screen with its frame and the system's bar, however small that is.
fn fitting((w, h): (u32, u32), screen: winit::dpi::PhysicalSize<u32>) -> (u32, u32) {
    if screen.width == 0 || screen.height == 0 {
        return (w, h);
    }
    (w.min(screen.width * 94 / 100).max(320), h.min(screen.height * 86 / 100).max(240))
}

impl App {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<()> {
        if self.session.is_some() {
            home::sources::know_packs_without_menu();
        }
        let (other, pages) = self.open_window(el)?;
        let r = self.run.as_deref_mut().unwrap();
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
        opened(r);
        Ok(())
    }

    /// The window and what draws into it. The answer: a match that begins as from the menu, and
    /// whether the pages come first. (By itself, because it takes a lot of the stack, and a match
    /// would have that below it.)
    #[inline(never)]
    fn open_window(&mut self, el: &ActiveEventLoop) -> Result<(Option<(session::Session, u32)>, bool)> {
        // (the window and everything below take their time: the others of a network match wait for us)
        let mut loading = self.session.as_mut().and_then(|(session, _)| session.load());
        // (a setup is a window of its own among the others)
        let small = setup::wanted() && !self.args.sized;
        let maximized = !self.args.sized && !small && !cfg!(target_os = "android");
        let all = desk_window::screens(el.available_monitors());
        let own = desk_window::chosen(&all).filter(|_| !cfg!(target_os = "android"));
        let screen = own.clone().or_else(|| el.primary_monitor()).or_else(|| all.first().cloned());
        if small {
            let k = screen.as_ref().map_or(1.0, |s| s.scale_factor());
            self.args.size = ((SETUP.0 * k) as u32, (SETUP.1 * k) as u32);
        }
        if let Some(screen) = &screen
            && !self.args.fullscreen
            && !cfg!(target_os = "android")
            && !self.args.sized
        {
            self.args.size = fitting(self.args.size, screen.size());
        }
        let mut attributes = own_attributes();
        if let Some(own) = &own {
            let size = winit::dpi::PhysicalSize::new(self.args.size.0, self.args.size.1);
            attributes = attributes.with_position(desk_window::middle(own, size));
        }
        let window = Arc::new(
            el.create_window(
                attributes
                    .with_title("Wusel Engine")
                    .with_inner_size(winit::dpi::PhysicalSize::new(
                        self.args.size.0,
                        self.args.size.1,
                    ))
                    .with_maximized(maximized)
                    .with_fullscreen(
                        self.args
                            .fullscreen
                            .then(|| winit::window::Fullscreen::Borderless(own.clone())),
                    )
                    .with_resizable(options::on("resizable_window") || maximized || small || cfg!(target_os = "android"))
                    // the platform may keep the window hidden at first
                    .with_visible(!platform::get().start_hidden()),
            )?,
        );
        cursor::measure(&window);
        if self.args.fullscreen {
            log::info!("fullscreen");
        } else if let Some(screen) = screen.filter(|_| cfg!(windows) && !maximized) {
            // (Windows puts it a bit further down each time, and in the end behind its bar)
            let (all, own, at) = (screen.size(), window.outer_size(), screen.position());
            let middle = |all: u32, own: u32, part: i32| (all as i32 - own as i32).max(0) / part;
            window.set_outer_position(winit::dpi::PhysicalPosition::new(at.x + middle(all.width, own.width, 2), at.y + middle(all.height, own.height, 3)));
        }
        let (surface, gpu, started) = interface::open(&window, el)?;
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
        let scene = match self.session.take() {
            // (as from the menu, when everything else is there)
            Some((mut session, texture_set)) if session.running().only_s4().is_none() => {
                // (`begin` does the same again)
                session.has_loaded(loading.take());
                other = Some((session, texture_set));
                None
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
                split::ready(&gpu, (config.width, config.height), &mut scene, &mut [], None);
                scene.session.has_loaded(loading.take());
                Some(scene)
            }
            None => {
                pages = true;
                None
            }
        };
        let mut touch = touch::TouchInput::default();
        touch.set_screen(config.height);
        let scale = panel_size::scale_of((config.width, config.height));
        self.run = Some(Box::new(Running {
            window,
            maximize: (maximized && self.args.fullscreen).into(),
            growing: (maximized && !self.args.fullscreen).into(),
            surface: Some(surface),
            unshown: false,
            shown: std::time::Instant::now(),
            filter: Default::default(),
            fade: Default::default(),
            started,
            config,
            gpu,
            format,
            scene,
            table: None,
            home: None,
            over: None,
            asides: Default::default(),
            of_asides: Vec::new(),
            fetch: None,
            drawings: Default::default(),
            choice: Default::default(),
            after: Default::default(),
            part: home::over::WHOLE,
            view: 0,
            leaving: None,
            prepared: None,
            ahead: None,
            finger: false,
            mission: None,
            onward: None,
            bench: None,
            views: Vec::new(),
            beside: None,
            bar: None,
            waiting: Default::default(),
            people: Vec::new(),
            behind: None,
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
            report_keys: Default::default(),
            turned: 0.0,
            debug: Default::default(),
            cursors: Default::default(),
            notice: None,
            touch,
            scale,
            upscale: None,
            still: None,
            turn: ahead::Turn::of(std::time::Instant::now()),
            paused_by_suspend: false,
            pointer_hidden: false,
            hold: hold::Hold::default(),
            desk: Default::default(),
            screen: options::value("screen").into(),
            ime: false,
            entering: Default::default(),
            video: None,
            #[cfg(not(target_os = "android"))]
            pad: pad::Pad::new(),
            mode: input::Tracker::new(cfg!(target_os = "android")),
            mouse: (0.0, 0.0),
            pointer_in: false,
            focused: true,
            exiting: None,
            ext: None,
            failed: None,
        }));
        Ok((other, pages))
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
    opened(r);
    r.window.request_redraw();
    Ok(())
}

/// There is something to see: the platform and the controllers come in.
fn opened(r: &mut Running) {
    platform::get().open(r);
    #[cfg(not(target_os = "android"))]
    for _ in 0..r.pad.connected() {
        r.mode.pad_connected(r.pad.family());
    }
}

/// Somebody wants to see the film a game begins with.
fn show_intro(r: &mut Running, game: wusel_match::GameId) -> Result<()> {
    let Some(files) = video::intro(game) else { anyhow::bail!(tr!("intro-not-shown")) };
    show_films(r, files);
    Ok(())
}

/// These films over the menu, one after the other. What the menu was about to do waits for them.
fn show_films(r: &mut Running, files: Vec<PathBuf>) {
    let Some(home) = r.home.as_mut() else { return };
    let player = video::Player::new(files);
    r.video = Some(match home.audio_mut() {
        Some(a) => {
            a.stop_music();
            player
        }
        // (its sounds are those of another game)
        None => {
            home.mute(true);
            player.with_sound()
        }
    });
    r.window.request_redraw();
}

impl Running {
    /// The option for the size of the interface may have changed: the pointer stays where it is.
    fn enlarge(&mut self) {
        let was = std::mem::replace(&mut self.scale, panel_size::scale_of((self.config.width, self.config.height)));
        let k = f64::from(was / self.scale);
        if k != 1.0 {
            self.cursor = (self.cursor.0 * k, self.cursor.1 * k);
        }
    }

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
        let Some(r) = self.run.as_deref_mut() else { return };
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
        r.pad.ringing = vec![r.scene.as_ref().is_some_and(|s| s.rings_with_pad())];
        if r.scene.is_some() {
            hands::keys(r);
        }
        look_choice::lend_pads(r, 1);
        let known = std::mem::take(&mut r.known);
        let actions = r.pad.poll((r.config.width, r.config.height), known.keys().filter(|_| r.scene.is_some()));
        r.known = known;
        // controllers switched off: their input is read and dropped
        if actions.is_empty() || !settings::now().controller {
            return;
        }
        let id = r.window.id();
        r.mode.pad_input(r.pad.family());
        if let Some(sc) = &mut r.scene {
            sc.ui.pad = true;
        }
        // an overlay of the platform takes the buttons themselves, not
        // their mouse clicks
        let overlay = platform::get().overlay_open(r);
        for a in actions {
            let Some(r) = self.run.as_deref_mut() else { return };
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
                pad::Action::Stick(x, y) => {
                    if let Some(sc) = r.scene.as_mut() {
                        sc.point_ring(x, y);
                    }
                }
                pad::Action::Hand(button, down, mods) => {
                    self.pad_mods = mods;
                    self.from_pad = true;
                    self.window_event(el, id, pad::button_event(button, down));
                    self.from_pad = false;
                    self.pad_mods = Default::default();
                }
                pad::Action::Do(action) => hands::act(r, el, action),
                pad::Action::Signal(down) => {
                    if let Some(sc) = r.scene.as_mut() {
                        sc.signal_key(down, signals::By::Pad);
                    }
                }
                pad::Action::Before(act) => bar_act(r, 0, &act),
                pad::Action::Pan(way, pixels, seconds) => {
                    if let Some(sc) = r.scene.as_mut() {
                        sc.steer(way, pixels / r.scale, seconds);
                    }
                }
                pad::Action::Turn(way, seconds) => {
                    if let Some(sc) = r.scene.as_mut() {
                        sc.turn_on(way, seconds);
                    }
                }
                pad::Action::Escape => {
                    if r.video.is_some() || r.notice.is_some() {
                        // a click skips / acts the same
                    } else if r.scene.is_some() {
                        game_escape(r, el);
                    }
                }
                pad::Action::ToggleFullscreen if options::on("fullscreen_key") => toggle_fullscreen(r),
                pad::Action::ToggleFullscreen => {}
            }
            if let Some(r) = self.run.as_deref_mut() {
                r.window.request_redraw();
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
impl App {
    /// Split screen: controller n drives view n.
    fn poll_pads_split(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_deref_mut() else { return };
        let sizes: Vec<(u32, u32)> = r.layout().views.iter().map(|q| (q[2], q[3])).collect();
        let others = r.beside.as_ref().map_or(0, |b| b.play.seats.len());
        let scenes = r.scene.iter().chain(r.views.iter().map(|v| &v.scene));
        r.pad.ringing = scenes.map(|s| s.rings_with_pad()).collect();
        hands::keys(r);
        look_choice::lend_pads(r, sizes.len());
        let known = std::mem::take(&mut r.known);
        let actions = known.keys().map_or_else(Vec::new, |keys| r.pad.poll_split(&sizes, others, keys));
        r.known = known;
        // a table reads its people's controllers itself, once it knows them
        for (seat, device) in r.pad.take_handed_out() {
            if let Some(b) = &mut r.beside {
                b.play.hand_out(seat, &device);
            }
        }
        if actions.is_empty() || !settings::now().controller {
            return;
        }
        r.mode.pad_input(r.pad.family());
        r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)).for_each(|s| s.ui.pad = true);
        for (slot, a) in actions {
            let Some(r) = self.run.as_deref_mut() else { return };
            if r.scene.is_none() {
                return;
            }
            match a {
                pad::Action::Event(ev) if home::aside::event(r, &ev, Some(slot)) => {}
                pad::Action::Hand(button, down, _) if home::aside::event(r, &pad::button_event(button, down), Some(slot)) => {}
                pad::Action::Event(ev) => {
                    self.from_pad = true;
                    self.view_event(el, slot, ev, true);
                    self.from_pad = false;
                }
                pad::Action::Stick(x, y) => {
                    let scene = match slot {
                        0 => r.scene.as_mut(),
                        _ => r.views.get_mut(slot - 1).map(|v| &mut v.scene),
                    };
                    if let Some(sc) = scene {
                        sc.point_ring(x, y);
                    }
                }
                pad::Action::Hand(button, down, mods) => {
                    self.pad_mods = mods;
                    self.from_pad = true;
                    self.view_event(el, slot, pad::button_event(button, down), true);
                    self.from_pad = false;
                    self.pad_mods = Default::default();
                }
                pad::Action::Before(act) => bar_act(r, slot, &act),
                pad::Action::Signal(down) => {
                    let scene = match slot {
                        0 => r.scene.as_mut(),
                        _ => r.views.get_mut(slot - 1).map(|v| &mut v.scene),
                    };
                    if let Some(sc) = scene {
                        sc.signal_key(down, signals::By::Pad);
                    }
                }
                pad::Action::Do(action) => self.as_view(el, slot, |app, el| {
                    if let Some(r) = app.run.as_deref_mut() {
                        hands::act(r, el, action);
                    }
                }),
                pad::Action::Pan(..) | pad::Action::Turn(..) => {
                    let k = sizes.get(slot).map_or(1.0, |s| panel_size::scale_of(*s));
                    // (the match itself is with the first view, and in 3D its land is needed)
                    self.as_view(el, slot, |app, _| {
                        let Some(sc) = app.run.as_deref_mut().and_then(|r| r.scene.as_mut()) else { return };
                        match a {
                            pad::Action::Pan(way, pixels, seconds) => sc.steer(way, pixels / k, seconds),
                            pad::Action::Turn(way, seconds) => sc.turn_on(way, seconds),
                            _ => {}
                        }
                    });
                }
                pad::Action::Escape => self.as_view(el, slot, |app, el| {
                    if let Some(r) = app.run.as_deref_mut() {
                        game_escape(r, el);
                    }
                }),
                pad::Action::ToggleFullscreen if options::on("fullscreen_key") => toggle_fullscreen(r),
                pad::Action::ToggleFullscreen => {}
                pad::Action::Button(..) | pad::Action::Nav(_) | pad::Action::NavX(_) => {}
            }
            if let Some(r) = self.run.as_deref_mut() {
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
        let Some(r) = self.run.as_deref_mut() else { return };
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
        let Some(r) = self.run.as_deref() else { return };
        let position = winit::dpi::PhysicalPosition::new(x, y);
        self.window_event(el, r.window.id(), WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position });
    }

    /// Do something while view `i` has the window's place.
    fn as_view(&mut self, el: &ActiveEventLoop, i: usize, what: impl FnOnce(&mut App, &ActiveEventLoop)) {
        let Some(r) = self.run.as_deref_mut() else { return };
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
        r.scale = panel_size::scale_of((rect[2], rect[3]));
        (r.part, r.view) = (home::over::share(rect, (fw, fh)), i);
        self.in_view = true;
        what(self, el);
        self.in_view = false;
        let Some(r) = self.run.as_deref_mut() else { return };
        r.config.width = fw;
        r.config.height = fh;
        r.scale = panel_size::scale_of((fw, fh));
        (r.part, r.view) = (home::over::WHOLE, 0);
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
}

/// A phone shows another app, and there is next to nothing to do here.
fn is_away(r: &Running) -> bool {
    r.surface.is_none() && !others_wait(r)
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

/// The buttons for fingers take one for themselves, in any view of Settlers IV. What is left for the
/// view: more than this one if it was thought to be for a pencil before.
fn on_buttons(r: &mut Running, t: &winit::event::Touch) -> Vec<winit::event::Touch> {
    let (rects, idle) = (r.layout().views, r.touch.idle());
    let starts = t.phase == winit::event::TouchPhase::Started;
    r.touch.plain = false;
    let (x, y) = (t.location.x, t.location.y);
    let (mut on, mut drawn) = (None, None);
    for (n, (sc, rect)) in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)).zip(rects).enumerate() {
        let [left, top, w, h] = rect.map(f64::from);
        let here = x >= left && x < left + w && y >= top && y < top + h;
        if starts && here {
            sc.touch_ui = true;
        }
        // (the second finger on the land zooms)
        if on.is_none() && (!starts || here && idle) {
            let k = f64::from(panel_size::scale_of((rect[2], rect[3])));
            let mut own = *t;
            own.location = ((x - left) / k, (y - top) / k).into();
            on = sc.press_button(&own);
            if starts {
                // (the ring of orders is that of the first view, as everything a finger does without a view of its own)
                r.touch.ring = n == 0 && on.is_none() && {
                    let (x, y) = (own.location.x as f32, own.location.y as f32);
                    sc.may_wheel(x, y) || sc.may_ring(x, y)
                };
            }
            if on.is_none() && drawn.is_none() {
                let back = |t: winit::event::Touch| {
                    let location = (t.location.x * k + left, t.location.y * k + top).into();
                    winit::event::Touch { location, ..t }
                };
                drawn = sc.press_pencil(&own).map(|all| all.into_iter().map(back).collect::<Vec<_>>());
            }
        }
        if here {
            r.touch.select = sc.select_mode;
        }
    }
    let rest = if on.is_some() { Vec::new() } else { drawn.unwrap_or_else(|| vec![*t]) };
    let Some(sc) = r.scene.as_mut() else { return rest };
    match on {
        Some(Some(fingers::Key::Minute)) => {
            sc.skip_minute();
        }
        // (while the match goes ahead: one more minute there, anywhere else it stops)
        Some(Some(_)) => sc.ahead = None,
        None if starts && sc.ahead.take().is_some() => return Vec::new(),
        _ => {}
    }
    rest
}

/// A match of Settlers IV alone in the window of a phone has the interface for it, and what is left of the
/// game's own letters the size for it.
fn settle_phone(r: &mut Running) {
    let size = (r.config.width, r.config.height);
    let alone = !r.is_split() && r.table.is_none();
    scene::phone::settle(r.scene.as_mut(), size, alone);
    // (where something lies over the match nobody hears any more that a finger lifts)
    let covered = r.notice.is_some() || platform::get().hidden(r);
    if let Some(sc) = r.scene.as_mut().filter(|sc| covered || sc.frozen || sc.overlay.is_some()) {
        sc.fingers_gone();
    }
}

/// What a finger, or a mouse, does on a phone.
enum OnPhone {
    /// Nothing that the interface has anything to do with.
    Land(WindowEvent),
    Taken(Vec<scene::phone::Left>),
}

fn on_phone(r: &mut Running, event: WindowEvent) -> OnPhone {
    use winit::event::TouchPhase;
    // (a message of the program or of the platform lies over everything)
    let covered = r.notice.is_some();
    let Some(sc) = r.scene.as_mut().filter(|sc| sc.on_phone() && sc.overlay.is_none() && !covered) else { return OnPhone::Land(event) };
    let mouse = (scene::phone::MOUSE, r.mouse.0 as f32, r.mouse.1 as f32);
    let (phase, (finger, x, y)) = match &event {
        WindowEvent::Touch(t) => (t.phase, (t.id, t.location.x as f32, t.location.y as f32)),
        WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => (TouchPhase::Started, mouse),
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => (TouchPhase::Ended, mouse),
        WindowEvent::CursorMoved { .. } => (TouchPhase::Moved, mouse),
        _ => return OnPhone::Land(event),
    };
    let taken = match phase {
        TouchPhase::Started => sc.finger_down(finger, x, y).then(Vec::new),
        TouchPhase::Moved => sc.finger_moved(finger, x, y),
        TouchPhase::Ended => sc.finger_up(finger, x, y),
        TouchPhase::Cancelled => {
            sc.fingers_gone();
            None
        }
    };
    match taken {
        // (the match that goes ahead stops, whatever it was)
        Some(_) if phase == TouchPhase::Started && sc.ahead.take().is_some() => {
            sc.fingers_gone();
            OnPhone::Taken(Vec::new())
        }
        Some(left) => OnPhone::Taken(left),
        None => OnPhone::Land(event),
    }
}

/// A finger on the land of a phone: one moves it, two zoom, and nothing is ordered by holding.
fn on_land(r: &mut Running, t: winit::event::Touch) -> Vec<winit::event::Touch> {
    (r.touch.plain, r.touch.ring, r.touch.select) = (true, false, false);
    let starts = t.phase == winit::event::TouchPhase::Started;
    if starts && r.scene.as_mut().is_some_and(|sc| sc.ahead.take().is_some()) {
        return Vec::new();
    }
    vec![t]
}

/// What was pressed on a phone and is not done in the match view itself.
fn grant(r: &mut Running, el: &ActiveEventLoop, left: Vec<scene::phone::Left>) {
    use scene::phone::Left;
    for one in left {
        match one {
            Left::Event(event) => {
                if ui_event(r, Some(event)) {
                    return;
                }
            }
            Left::Act(action) => hands::act(r, el, action),
        }
        if r.scene.is_none() {
            return;
        }
    }
}

/// A tap on the line that says who is still loading: the host does not wait for them any longer, and
/// nothing below the line is touched.
fn on_loading_line(r: &mut Running, event: WindowEvent) -> WindowEvent {
    let WindowEvent::Touch(t) = event else { return event };
    let size = (r.config.width, r.config.height);
    if !r.touch.taps_line(&t, size, panel_size::scale_of(size)) {
        return event;
    }
    let session = r.table.as_mut().map(|t| &mut t.session).or(r.scene.as_mut().map(|s| &mut s.session));
    let phase = if session.is_some_and(|s| s.go_on_without()) { winit::event::TouchPhase::Cancelled } else { t.phase };
    WindowEvent::Touch(winit::event::Touch { phase, ..t })
}

/// Advance the game (and every view of a split screen).
fn advance_scene(r: &mut Running, ms: f32) {
    check_views(r);
    let Some(sc) = r.scene.as_mut() else { return };
    split::pass(sc, &mut r.views, r.beside.as_mut(), ms);
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        match self.run.as_deref_mut() {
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
                        if let Some(h) = r.home.as_mut() {
                            // (a film may have a sound of its own)
                            h.mute(r.video.as_ref().is_some_and(|v| v.has_sound()));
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
        let Some(r) = self.run.as_deref_mut() else { return };
        // (it may be ended there without a word)
        r.started.over();
        r.surface = None;
        if let Some(h) = r.home.as_mut() {
            h.mute(true);
        }
        home::saving::write_down(r);
        if let Some(t) = r.table.as_mut() {
            t.mute(true);
            // (the system may end the app, and what is to be kept is the match itself)
            t.session.leave_past();
            t.autosave_now(true);
            if !t.session.is_shared() && !t.paused() {
                t.pause(true);
                r.paused_by_suspend = true;
            }
        }
        if r.scene.is_some() {
            if let Some(s) = r.scene.as_mut().filter(|s| !s.session.is_shared()) {
                s.session.leave_past();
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
        home::saving::settle(r);
        // (last: it is quiet, and then there is no sound at all)
        if !others_wait(r) {
            wusel_sound::device::rest(true);
        }
    }

    /// Keep the simulation and the network going when no frames are drawn
    /// (minimized or hidden window): other players would wait for us.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_deref_mut() else { return };
        r.touch.pass();
        let now = std::time::Instant::now();
        let mut sleep = std::time::Duration::from_millis(50);
        if r.leaving.is_some() {
            home::leave::idle(r, el);
            sync_ime(r);
            return el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(now + home::leave::STEP));
        }
        // the platform's turn: launcher, online services, switching games
        match platform::get().frame(r, el) {
            Some(platform::Action::Start(session, ts)) => start_scene(r, &self.args, session, ts),
            Some(platform::Action::Menu(a)) if r.home.is_some() => {
                home::window::act(r, &self.args, el, home::Act::Platform(a));
            }
            _ => {}
        }
        let Some(r) = self.run.as_deref_mut() else { return };
        check_views(r);
        home::leave::expect(r);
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
        }
        #[cfg(not(target_os = "android"))]
        if !self.run.as_deref().is_some_and(|r| platform::get().hidden(r)) {
            self.poll_pad(el);
        }
        if let Some(back) = self.run.as_deref_mut().and_then(hold::look) {
            self.pointer_at(el, back);
        }
        if let Some(there) = self.run.as_deref_mut().and_then(hold::push) {
            self.pointer_at(el, there);
        }
        if let Some(r) = self.run.as_mut() {
            desk_window::look(r);
        }
        // a tap on a text field: the keyboard comes up right away
        if let Some(r) = self.run.as_deref_mut() {
            sync_ime(r);
            update_cursor(r, el);
        }
        if wusel_input::entry::SYSTEM
            && let Some(r) = self.run.as_deref_mut()
        {
            let id = r.window.id();
            if let Some(written) = entering::follow(r) {
                self.window_event(el, id, WindowEvent::Ime(winit::event::Ime::Commit(written)));
            }
            // (its keyboard does not wake the program)
            if self.run.as_deref().is_some_and(|r| r.entering.is_busy()) {
                sleep = sleep.min(std::time::Duration::from_millis(16));
            }
        }
        if self.run.as_deref().is_some_and(is_away) {
            sleep = std::time::Duration::from_secs(1);
        }
        el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(now + sleep));
    }

    fn device_event(&mut self, el: &ActiveEventLoop, id: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        let Some(r) = self.run.as_deref_mut() else { return };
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
        let Some(r) = self.run.as_deref_mut() else { return };
        if matches!(event, WindowEvent::Resized(_)) {
            has_grown(r);
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            settle_phone(r);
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
        if !r.of_asides.is_empty() && !self.in_view && !self.of_finger && !home::aside::serve(r, &self.args, el) {
            return;
        }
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
                    // (what a finger does comes here once more as what a mouse would do)
                    if !self.of_finger {
                        r.mode.mouse_moved(d.0 as f32, d.1 as f32);
                    }
                }
                WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } if !self.of_finger => {
                    r.mode.mouse_button()
                }
                WindowEvent::Touch(_) => r.mode.touch(),
                // (also while pages of the menu are open, which have keys with Ctrl, too)
                WindowEvent::ModifiersChanged(m) => {
                    (r.shift, r.ctrl, r.alt) = (m.state().shift_key(), m.state().control_key(), m.state().alt_key());
                }
                WindowEvent::CursorLeft { .. } => r.pointer_in = false,
                WindowEvent::Focused(f) => r.focused = *f,
                WindowEvent::Occluded(o) => r.unseen = *o,
                _ => {}
            }
        }
        if !self.from_pad && !self.in_view && !self.of_finger && home::reporting::heard(r, &event) {
            r.window.request_redraw();
            return;
        }
        let event = if self.from_pad || self.of_finger || self.in_view { event } else { entering::on_match(r, event) };
        if (r.table.is_some() || r.scene.is_some()) && !home::over::is_open(r) && !self.of_finger && !self.in_view && look_choice::event(r, &event) {
            r.window.request_redraw();
            return;
        }
        if (r.table.is_some() || r.scene.is_some()) && !home::over::is_open(r)
            && let Some(press) = r.debug.event(&event)
        {
            match press {
                debug_view::Press::Look { back } => look_further(r, back),
                debug_view::Press::Bar => open_bar(r),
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
        // (what happens on a small window over the match is for that alone)
        if !self.in_view && !self.of_finger && home::aside::event(r, &event, None) {
            r.window.request_redraw();
            return;
        }
        let event = if self.in_view || self.of_finger { event } else { on_loading_line(r, event) };
        if r.table.is_some() {
            table_event(r, el, event);
            return;
        }
        if r.home.is_some() {
            home::window::event(r, &self.args, el, event);
            return;
        }
        // the interface of a phone takes what is for it; the rest is for the land
        let event = if self.in_view || self.of_finger { event } else {
            match on_phone(r, event) {
                OnPhone::Land(e) => e,
                OnPhone::Taken(left) => {
                    grant(r, el, left);
                    r.window.request_redraw();
                    return;
                }
            }
        };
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
            let left = if r.scene.as_ref().is_some_and(Scene::on_phone) { on_land(r, t) } else { on_buttons(r, &t) };
            if left.is_empty() {
                r.window.request_redraw();
                return;
            }
            r.touch.turns = r.scene.as_ref().is_some_and(|sc| sc.in_3d() && !sc.on_phone());
            let events: Vec<_> = left.into_iter().flat_map(|t| r.touch.handle(t, menu)).collect();
            let turned = std::mem::take(&mut r.touch.turned);
            if turned != [0.0; 2] && let Some(sc) = r.scene.as_mut() {
                sc.turn_steps(turned, [r.cursor.0 as f32, r.cursor.1 as f32]);
            }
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
            r.scale = panel_size::scale_of((s.width, s.height));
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
            // (what went wrong is in the log)
            if matches!(event, WindowEvent::CloseRequested) {
                el.exit();
            }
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
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => entering::write(r, &text),
            WindowEvent::Focused(false) => hands::let_go(r),
            WindowEvent::MouseInput { state, button, .. } => {
                // (a finger and a controller say themselves what they mean)
                let fixed = (self.from_pad || self.of_finger).then_some(self.pad_mods);
                let down = state == ElementState::Pressed;
                // (a chord of the controller says already which order it is)
                let opens = self.from_pad && self.pad_mods == Mods::default();
                if fixed.is_some() && button == MouseButton::Right && hands::ring(r, down, opens) {
                    return r.window.request_redraw();
                }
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
                if screens::follow(r) {
                    return;
                }
                home::over::look(r);
                if ahead::frame(r, el) {
                    return;
                }
                let Some(frame) = next_frame(r) else { return };
                let now = std::time::Instant::now();
                let interval = now - r.last_frame;
                border_scroll(r, interval.as_secs_f32());
                hands::glide(r, interval.as_secs_f32());
                watch_scene(r, interval.as_secs_f32());
                advance_scene(r, interval.as_secs_f32() * 1000.0);
                let sim = now.elapsed();
                r.last_frame = now;
                if game_housekeeping(r, el) {
                    return;
                }
                beside_frame(r, interval.as_secs_f32());
                if let Some(left) = r.scene.as_mut().map(Scene::pass_phone) {
                    grant(r, el, left);
                }
                if r.scene.is_none() {
                    return;
                }
                home::aside::frame(r, interval.as_secs_f32());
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
                if !r.is_split() {
                    r.enlarge();
                }
                turn_rings(r);
                let rects = r.layout().views;
                let scenes = r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene));
                split::stretch(scenes, &rects);
                platform::get().before_draw(r, el);
                if r.scene.is_none() {
                    return;
                }
                let view = frame.view.clone();
                draw_match(r, &view);
                draw_debug(r, &view);
                show(r, frame);
                let land = r.scene.as_ref().and_then(Scene::solid_drawn);
                tell_solid(r, now.elapsed(), land);
                r.fps.frame(interval, now.elapsed(), sim);
                r.debug.frame(interval, now.elapsed());
                r.window.request_redraw();
            }
            _ => {}
        }
    }
}

/// The ring of orders of everybody here, before a picture.
fn turn_rings(r: &mut Running) {
    let [left, top, w, h] = r.layout().views[0];
    let (k, whole, size) = (f64::from(panel_size::scale_of((w, h))), f64::from(r.scale), r.view_size());
    let here = |x: f64, y: f64| (((x - f64::from(left)) / k) as f32, ((y - f64::from(top)) / k) as f32);
    let finger = r.touch.ringing().map(|(x, y)| here(x, y));
    let now = here(r.cursor.0 * whole, r.cursor.1 * whole);
    if let Some(sc) = r.scene.as_mut() {
        sc.turn_ring(finger, now, size);
    }
    for v in &mut r.views {
        v.scene.turn_ring(None, (0.0, 0.0), size);
    }
}

/// The match in the window, as all who share it see it, with the small windows that somebody has opened
/// over it, above the keyboard of a phone.
fn draw_match(r: &mut Running, view: &wgpu::TextureView) {
    let size = (r.config.width, r.config.height);
    match r.entering.picture(&r.gpu, r.format, size) {
        Some(higher) => {
            draw_whole_match(r, &higher);
            home::aside::draw(r, &higher);
            r.entering.show(&r.gpu, view, size);
        }
        None => {
            draw_whole_match(r, view);
            home::aside::draw(r, view);
        }
    }
}

fn draw_whole_match(r: &mut Running, view: &wgpu::TextureView) {
    let (w, h) = (r.config.width, r.config.height);
    if let Some(t) = r.table.as_mut() {
        return t.render(&r.gpu, view, (w, h));
    }
    check_views(r);
    let (split, stretched) = (r.is_split(), upscale::factor(h));
    let Some(sc) = r.scene.as_mut() else { return };
    let bar = r.bar.as_mut();
    if split {
        split::render(&r.gpu, view, w, h, sc, &mut r.views, r.beside.as_mut());
    } else if stretched > 1.0 {
        let (vw, vh) = upscale::game_size((w, h), stretched);
        let up = r.upscale.get_or_insert_with(|| upscale::Upscale::new(&r.gpu, r.format));
        let target = up.target(&r.gpu, (vw, vh));
        sc.render(&r.gpu, &target, vw, vh);
        up.present(&r.gpu, view);
    } else {
        sc.render(&r.gpu, view, w, h);
    }
    if !split {
        sc.draw_phone(&r.gpu, r.format, view, (w, h));
    }
    if let Some(bar) = bar {
        bar.render(&r.gpu, view, (w, h));
    }
}

/// The bar of the time opens, also where somebody has put it away.
fn open_bar(r: &mut Running) {
    let (session, bar, paused) = match (&mut r.table, &mut r.scene) {
        (Some(t), _) => t.bar(),
        (_, Some(sc)) => (&mut sc.session, r.bar.as_mut(), &mut sc.net.local_paused),
        _ => return,
    };
    session.open_bar();
    if let (Some(bar), Some(mut time)) = (bar, session.timeline(paused)) {
        bar.press(&mut *time, "bar", None);
    }
}

/// An event of the window for the bar of the time. False: it is for the match.
fn bar_event(r: &mut Running, event: &WindowEvent) -> bool {
    let (Some(sc), Some(bar)) = (r.scene.as_mut(), r.bar.as_mut()) else { return false };
    let typing = sc.wants_text();
    let Some(mut time) = sc.session.timeline(&mut sc.net.local_paused) else { return false };
    bar.window_event(&mut *time, event, typing)
}

/// Somebody uses it with a controller, or the choice of graphics before it.
#[cfg(not(target_os = "android"))]
fn bar_act(r: &mut Running, seat: usize, act: &wusel_input::mapper::Act) {
    if act.context == wusel_input::action::Context::Menu && look_choice::takes_pads(r, fade::Who::Scene) {
        return look_choice::pad(r, act);
    }
    let (Some(sc), Some(bar)) = (r.scene.as_mut(), r.bar.as_mut()) else { return };
    if let Some(mut time) = sc.session.timeline(&mut sc.net.local_paused) {
        bar.pad(&mut *time, seat, act);
    }
}

/// Before a frame of the scene: the bar of a replay, or of a match that somebody goes back in,
/// and where everybody looks.
fn watch_scene(r: &mut Running, dt: f32) {
    let (size, rects) = ((r.config.width, r.config.height), r.layout().views);
    let scale = if r.is_split() { 1.0 } else { upscale::factor(r.config.height).max(1.0) };
    let mut puts = Vec::new();
    // (nor below what says how it has ended)
    let (covered, seen) = (home::over::is_open(r) || r.asides.has_ended(), looks(r));
    let reach = r.scene.as_mut().and_then(|sc| {
        sc.session.keep_past();
        sc.session.tell_looks(seen.may, seen.at);
        sc.ui.bar_tells_time = false;
        let filled = r.asides.fills(&sc.session);
        let mut time = sc.session.timeline(&mut sc.net.local_paused)?;
        let bar = r.bar.get_or_insert_with(|| home::playback::Playback::new(&r.gpu, r.format));
        (bar.covered, bar.above) = (covered || filled, sc.ui.peace_reaches() * sc.enlarged * scale);
        bar.land = sc.ui.beside_map().map(|v| v * sc.enlarged * scale);
        bar.frame(&mut *time, dt, size);
        puts = bar.take_puts();
        #[cfg(not(target_os = "android"))]
        {
            r.pad.before = (0..rects.len()).map(|i| bar.contexts(&*time, i)).collect();
        }
        drop(time);
        sc.ui.bar_tells_time = bar.tells_time();
        Some((bar.reach().map(|v| v / scale), bar.lower() / scale))
    });
    let Some((reach, low)) = reach else {
        r.bar = None;
        if let Some(sc) = r.scene.as_mut() {
            sc.without_bar();
        }
        #[cfg(not(target_os = "android"))]
        r.pad.before.clear();
        return;
    };
    let compares = r.scene.as_mut().is_some_and(|sc| sc.session.take_compares());
    if let Some(sc) = r.scene.as_mut() {
        // (over a panel: whoever has something in hand cannot do anything there)
        if !puts.is_empty() && !sc.put_here(r.cursor.0 as f32, r.cursor.1 as f32) {
            sc.put_away();
        }
        split::look_along(sc, &mut r.views, &rects, reach, low, dt);
    }
    if compares {
        home::aside::stand(r, home::aside::Who::View(0));
    }
    look_by_bar(r);
}

/// Somebody has pressed a player in the bar of their own match.
fn look_by_bar(r: &mut Running) {
    let wish = home::over::session(r).and_then(|s| s.take_look());
    if let Some(player) = wish {
        look_at(r, player);
    }
}

/// For pictures without a window: whom the debug view looks at.
fn looked_at() -> Option<u8> {
    std::env::var("WUSEL_LOOK").ok()?.parse().ok()
}

/// Whom the people at this screen look at with the debug view.
fn looks(r: &Running) -> debug_view::Looks {
    match (&r.table, &r.scene) {
        (Some(t), _) => debug_view::Looks { may: t.may_look(), at: t.looks_at(), plays: !t.session.is_replay(), speed: t.speed_now(), aids: t.session.can_try_things() },
        (_, Some(sc)) => {
            let (may, plays) = (sc.may_look() && !r.is_split(), !sc.session.is_replay());
            debug_view::Looks { may, at: sc.looks_at(), plays, speed: sc.speed_now(), aids: sc.session.can_try_things() }
        }
        _ => debug_view::Looks::default(),
    }
}

fn look_at(r: &mut Running, player: Option<u8>) {
    let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
    if let (Some(session), Some(player)) = (session, player)
        && home::cheating::waits(session, home::cheating::Later::Look(player))
    {
        return;
    }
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

/// About how wide the panel at the left edge is, in pixels. (Only Settlers III and IV have one.)
fn left_of(session: &session::Session, (_, h): (u32, u32)) -> f32 {
    if session.running().games().contains(&wusel_match::GameId::S3) { h as f32 * 0.3 } else { 0.0 }
}

/// The page for whoever looks for a fault, over the match.
fn draw_debug(r: &mut Running, view: &wgpu::TextureView) {
    let (size, looks) = ((r.config.width, r.config.height), looks(r));
    if looks.plays && looks.at.is_some() && !looks.may {
        look_at(r, None);
    }
    let shown = r.debug.is_shown();
    if let Some(s) = r.table.as_mut().map(|t| &mut t.session).or(r.scene.as_mut().map(|s| &mut s.session)) {
        s.has_strip(shown);
    }
    let bar = r.table.as_ref().map_or(r.bar.as_ref(), |t| t.playback.as_ref());
    let (top, right, bar) = (bar.map_or(0.0, |b| b.lower()), bar.and_then(|b| b.side()), bar.is_some_and(|b| b.is_shown()));
    if let Some(t) = &r.table {
        let games = t.session.running().games();
        let at = t.node_at(0, r.mouse.0 as f32, r.mouse.1 as f32);
        let under = games.first().zip(at).map(|(&game, at)| debug_view::Under { game, at });
        let beside = debug_view::Beside { top, left: left_of(&t.session, size), right, bar, ..debug_view::Beside::NOTHING };
        r.debug.draw(&r.gpu, r.format, view, size, &t.session, || under, looks, beside);
        look_choice::draw(r, view, top);
    } else if let Some(sc) = &r.scene {
        let times = if r.is_split() { 1.0 } else { upscale::factor(size.1).max(1.0) };
        // (nor over how long the peace lasts)
        let top = top.max(sc.ui.peace_reaches() * sc.enlarged * times);
        let beside = debug_view::Beside { top, left: ui::PANEL_WIDTH * sc.enlarged * times, right, bar, names: &|word| sc.ui.called(word) };
        r.debug.draw(&r.gpu, r.format, view, size, &sc.session, || debug_view::Under::of_scene(sc, r.cursor), looks, beside);
        look_choice::draw(r, view, top);
    }
}

/// A match could not begin: the menu says why.
fn not_started(r: &mut Running, why: &str) {
    if let Some(h) = r.home.as_mut() {
        h.error(why);
    }
}

/// The next picture of the window to draw on; `None`: not now. [`show`] it when it is done.
///
/// One that is dropped instead, because a match began or ended just then, is lost: Vulkan does
/// not take it back. There are only two or three, so on a phone the window stood still for good
/// after a few matches. Setting the surface up again makes new ones.
fn next_frame(r: &mut Running) -> Option<eyes::Frame> {
    use wgpu::CurrentSurfaceTexture as Got;
    let surface = r.surface.as_ref()?;
    // (not more pictures than the player wants)
    std::thread::sleep(fps::rest(r.shown.elapsed(), fps::limit()));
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
            Some(eyes::Frame::new(r, f))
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
fn show(r: &mut Running, frame: eyes::Frame) {
    fade::over(r, &frame);
    paint_pointer(r, &frame.view);
    frame.present(r);
    fade::switch(r);
    r.started.seen();
    filming::shown();
    simple::shown();
    (r.unshown, r.shown) = (false, std::time::Instant::now());
}

/// An event of the window while a match of another game runs.
fn table_event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    // (the last picture of its screen was the one before)
    if matches!(event, WindowEvent::RedrawRequested) && screens::follow(r) {
        return;
    }
    let Some(t) = r.table.as_mut() else { return };
    t.window_event(&event);
    match event {
        WindowEvent::CloseRequested => request_exit(r, el),
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            r.touch.set_screen(s.height);
            r.scale = panel_size::scale_of((s.width, s.height));
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
        }
        WindowEvent::RedrawRequested => {
            home::over::look(r);
            // (a match that goes ahead needs the time for itself)
            if let Some(t) = r.table.as_mut() && t.goes_ahead() && !r.turn.over(ahead::FEW, 3) {
                t.advance(0.0);
                r.last_frame = std::time::Instant::now();
                r.window.request_redraw();
                return;
            }
            let began = std::time::Instant::now();
            let Some(frame) = next_frame(r) else { return };
            let size = (r.config.width, r.config.height);
            let now = std::time::Instant::now();
            let interval = now - r.last_frame;
            r.last_frame = now;
            let covered = home::over::is_open(r) || r.asides.has_ended();
            let chooses = look_choice::takes_pads(r, fade::Who::Table);
            let Some(t) = r.table.as_mut() else { return };
            t.covered = covered || r.asides.fills(&t.session);
            t.chooses = chooses;
            let wishes = t.frame(interval.as_secs_f32(), size);
            let sim = now.elapsed();
            for w in wishes {
                table_wish(r, w);
            }
            look_by_bar(r);
            if again::follow(r, el) {
                return;
            }
            home::window::follow(r);
            home::aside::frame(r, interval.as_secs_f32());
            if r.table.is_none() {
                return;
            }
            let view = frame.view.clone();
            draw_match(r, &view);
            draw_debug(r, &view);
            show(r, frame);
            r.turn = ahead::Turn::of(began);
            let land = r.table.as_ref().and_then(|t| t.solid_drawn());
            tell_solid(r, now.elapsed(), land);
            r.fps.frame(interval, now.elapsed(), sim);
            r.debug.frame(interval, now.elapsed());
            r.window.request_redraw();
        }
        _ => r.window.request_redraw(),
    }
}

/// After a picture that has taken the processor so long: how the land in 3D was drawn, if it was.
fn tell_solid(r: &mut Running, work: std::time::Duration, land: Option<wusel_gpu3d::Drawn>) {
    r.fps.land = land;
    hurry::told(work, land.is_some());
    // A phone's processor and card are both busy for most of a picture's time, and not equally long for
    // each: with one more picture waiting, a long one is not a late one.
    let waiting = if cfg!(target_os = "android") && land.is_some() { 3 } else { 2 };
    if r.config.desired_maximum_frame_latency != waiting {
        // (the window is set up again for the next picture)
        (r.config.desired_maximum_frame_latency, r.unshown) = (waiting, true);
    }
}

/// A savegame goes on only where all its games are.
fn owned_here(saved: savegame::Loaded) -> Result<savegame::Loaded> {
    owned::check(&saved.game).map(|()| saved)
}

/// What the people in a match of another game asked the client for.
fn table_wish(r: &mut Running, wish: table::Out) {
    let Some(t) = r.table.as_mut() else { return };
    #[cfg(target_os = "android")]
    let _busy = matches!(wish, table::Out::Load(_)).then(android::Busy::new);
    let result = match wish {
        table::Out::Save(name) => t
            .save(&name)
            .inspect(|path| log::info!("saved {}", path.display()))
            .map(|path| tr!("game-saved", name = savegame::display_name(&path).as_str()))
            .map_err(|e| tr!("game-save-failed", error = format!("{e:#}").as_str())),
        table::Out::Load(path) => match online::rulebook(false).and_then(|b| savegame::load(&path, b)).and_then(owned_here) {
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
                true => return r.asides.clear(),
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
            let draw = |view: &wgpu::TextureView, w, h| {
                t.render(&r.gpu, view, (w, h));
                r.asides.draw(&r.gpu, r.format, view, (w, h));
            };
            shot::render_to_png(&r.gpu, r.format, size, &path, draw)
                .map(|()| tr!("screenshot-saved", file = path.display().to_string().as_str()))
                .map_err(|e| tr!("screenshot-failed", error = format!("{e:#}").as_str()))
        }
        table::Out::Pointer { x, y } => {
            return hold::put(r, (x.into(), y.into()));
        }
        table::Out::Learnt => {
            let m = t.session.running();
            let seconds = (!m.cheats().used()).then_some(m.seconds() as u32);
            if let Some((mission, written @ false)) = &mut r.mission {
                *written = true;
                home::won(mission, seconds);
            }
            return;
        }
        table::Out::Onward(way) => {
            r.onward = Some(way);
            return home::saving::away_from(r);
        }
        table::Out::Leave => return home::saving::away_from(r),
        table::Out::AskToLeave => {
            if !home::saving::ask(r) {
                home::saving::away_from(r);
            }
            return;
        }
        table::Out::Saves { load } => return home::saving::open(r, load),
        table::Out::SwitchLook => return look_choice::turn(r, fade::Who::Table, look_choice::Kind::Looks),
        table::Out::Display(action) => return look_choice::act(r, fade::Who::Table, action),
        table::Out::Choose(act) => return look_choice::pad(r, &act),
        table::Out::RelationColours => match table::turn_colors() {
            Some(text) => Ok(text),
            None => return,
        },
        table::Out::Settings => return home::over::open(r, home::over::Goal::Settings),
        table::Out::Standing => return home::aside::stand(r, home::aside::Who::Table(0)),
        table::Out::TryThings => return t.session.try_things(false),
        table::Out::Report { player, area } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            return home::reporting::from_match(r, player, part);
        }
        table::Out::Chains { seat, player, house: Some(house), beside, .. } if beside[2] > 0.0 => {
            return r.asides.ask(home::aside::Who::Table(seat), player, house);
        }
        table::Out::Covered(seat, done) => return r.asides.done(home::aside::Who::Table(seat), done),
        table::Out::Chains { player, house, area, beside, .. } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            let goal = home::over::chains(t.session.running(), player, house, part, beside);
            return home::over::open(r, goal);
        }
        table::Out::Help(asked) => {
            let part = home::over::share(asked.area, (r.config.width, r.config.height));
            let goal = home::over::help(&t.session, *asked, &t.title, &t.words, part);
            return home::over::open(r, goal);
        }
        table::Out::Order(..) | table::Out::Say(_) | table::Out::Tell(..) | table::Out::Pause(_) | table::Out::Speed(_) | table::Out::Skip(_) => return,
        // (the table has asked)
        table::Out::QuickLoad(_) => return,
        table::Out::Point(..) | table::Out::Draw(..) | table::Out::Bar(..) => return,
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
    let (area, chooses) = (r.layout().table, look_choice::takes_pads(r, fade::Who::Beside));
    let (Some(sc), Some(b), Some(area)) = (r.scene.as_mut(), r.beside.as_mut(), area) else { return };
    b.play.chooses = chooses;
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
                sc.speed = pace::step(sc.game_speed(), speed, pace::beyond()).clamp(wusel_input::speed::RANGE.0, pace::most());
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
        table::Out::AskToLeave => {
            if !home::saving::ask(r) {
                leave_match(r, None);
            }
            return;
        }
        table::Out::Saves { load } => return home::saving::open(r, load),
        table::Out::SwitchLook => return look_choice::turn(r, fade::Who::Beside, look_choice::Kind::Looks),
        table::Out::Display(action) => return look_choice::act(r, fade::Who::Beside, action),
        table::Out::Choose(act) => return look_choice::pad(r, &act),
        table::Out::RelationColours => match table::turn_colors() {
            Some(text) => text,
            None => return,
        },
        table::Out::TryThings => return sc.session.try_things(false),
        table::Out::Report { player, area } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            return home::reporting::from_match(r, player, part);
        }
        table::Out::Settings => {
            if !home::over::ask(r, home::over::Goal::Settings) {
                return;
            }
            tr!("settings-coming")
        }
        table::Out::Standing => {
            return home::aside::stand(r, home::aside::Who::Beside(0));
        }
        table::Out::Chains { seat, player, house: Some(house), beside, .. } if beside[2] > 0.0 => {
            return r.asides.ask(home::aside::Who::Beside(seat), player, house);
        }
        table::Out::Covered(seat, done) => return r.asides.done(home::aside::Who::Beside(seat), done),
        table::Out::Chains { player, house, area, beside, .. } => {
            let part = home::over::share(area, (r.config.width, r.config.height));
            let goal = home::over::chains(sc.session.running(), player, house, part, beside);
            if !home::over::ask(r, goal) {
                return;
            }
            tr!("settings-coming")
        }
        table::Out::Help(asked) => {
            let part = home::over::share(asked.area, (r.config.width, r.config.height));
            let goal = home::over::help(&sc.session, *asked, &sc.flow.info.title, sc.map_words(), part);
            if !home::over::ask(r, goal) {
                return;
            }
            tr!("settings-coming")
        }
        // (no lesson has two games)
        table::Out::Learnt | table::Out::Onward(_) => return,
        table::Out::Order(..) | table::Out::Say(_) | table::Out::Tell(..) | table::Out::Point(..) | table::Out::Draw(..) | table::Out::Bar(..) => return,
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
    let (gpu, views, beside, asides) = (&r.gpu, &mut r.views, &mut r.beside, &mut r.asides);
    let draw = |view: &wgpu::TextureView, w, h| {
        split::render(gpu, view, w, h, sc, views, beside.as_mut());
        asides.draw(gpu, r.format, view, (w, h));
    };
    shot::render_to_png(gpu, r.format, size, &path, draw).map_or_else(
        |e| tr!("screenshot-failed", error = format!("{e:#}").as_str()),
        |()| tr!("screenshot-saved", file = path.display().to_string().as_str()),
    )
}

/// Draw a picture again until all HD graphics in it are there; after 20 seconds, or
/// `WUSEL_DEBUG_PATIENCE` ones, it is taken as it is.
pub fn until_loaded(mut draw: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    let patience = std::env::var("WUSEL_DEBUG_PATIENCE").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    while draw() && started.elapsed().as_secs() < patience {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    log::info!("drawn after {:?}", started.elapsed());
}

/// See [`simple::measure`].
fn pictures_to_measure() -> Option<u32> {
    std::env::var("WUSEL_DEBUG_PICTURES").ok()?.parse().ok()
}

#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn run() -> Result<()> {
    let done = run_all();
    setup::end();
    done
}

fn run_all() -> Result<()> {
    memory::begin();
    paths::use_argument();
    let mut notes = env_logger::Builder::from_env(
        env_logger::Env::default()
            .default_filter_or("info,wgpu_core=warn,wgpu_hal=warn,symphonia_bundle_mp3=error"),
    );
    console::begin(&mut notes);
    let notes = notes.build();
    let most = notes.filter();
    report::notes::begin(Box::new(notes), most);
    fresh::clean(std::env::args());
    crash::install();
    platform::get().init();
    if setup::begin()? {
        return Ok(());
    }
    fresh::begin();
    let args = parse_args()?;
    // (whoever starts first is the first one)
    wusel_formats::home::instance();
    if let Some(menu::LaunchIntent::Open(file)) = &args.intent
        && home::opened::pass_on(file)
    {
        return Ok(());
    }
    console::open();
    home::beside::move_along();
    let pages = std::env::var_os("WUSEL_PAGES").is_some_and(|s| !s.is_empty());
    let unseen = pages || args.shot.is_some() || args.headless.is_some() || args.play.is_some();
    if !unseen {
        home::tree::begin();
    }
    home::window::use_folders();
    home::minds::install();
    if unseen {
        return without_window(args);
    }
    // a downloaded update is installed now (this process then ends)
    updater::install_pending(args.explicit);
    updater::start();
    desktop::refresh();
    releases::collect();
    crash::ask_about_the_first_start();
    // (a map or savegame that somebody has named themselves may be anything)
    let ours = !args.explicit;
    if let Err(e) = EventLoop::new().map_err(Into::into).and_then(|el| run_window(el, args)) {
        crash::could_not_start(&e, ours);
        return Err(e);
    }
    // another release, if somebody has chosen a match or a replay that needs it
    releases::run_next();
    fresh::run_again();
    Ok(())
}

/// Pictures, tests and matches that nobody looks at. (By itself, because it takes a lot of the stack,
/// and a window would have that below it as long as it is open.)
#[inline(never)]
fn without_window(args: Args) -> Result<()> {
    solid::wait();
    if let Some(script) = std::env::var("WUSEL_PAGES").ok().filter(|s| !s.is_empty()) {
        return home::script::run(&script, args.size);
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
            if let Ok(h) = std::env::var("WUSEL_DEBUG_HOVER") {
                let (x, y) = h.split_once(',').unwrap_or(("0", "0"));
                let position = winit::dpi::PhysicalPosition::new(x.trim().parse().unwrap_or(0.0), y.trim().parse().unwrap_or(0.0));
                t.window_event(&WindowEvent::CursorMoved { device_id: winit::event::DeviceId::dummy(), position });
            }
            t.frame(0.0, args.size);
            if let Some(many) = pictures_to_measure() {
                // (without the bar of a replay)
                t.covered = true;
                (0..150).for_each(|_| drop(t.frame(0.1, args.size)));
                let (mut x, start) = (0.0, t.node_at(0, args.size.0 as f32 / 2.0, args.size.1 as f32 / 2.0));
                return simple::measure(&gpu, format, args.size, many, |what| match what {
                    simple::Do::Draw(view) => t.render(&gpu, view, args.size),
                    simple::Do::Go(dx) => {
                        t.frame(1.0 / 30.0, args.size);
                        // (from point to point of the land)
                        x += dx / 16.0;
                        if let Some((sx, y)) = start.filter(|_| dx != 0.0) {
                            t.show_place(sx.saturating_add(x as u16 % 60), y);
                        }
                    }
                });
            }
            return shot::render_to_png(&gpu, format, args.size, path, |view, w, h| {
                until_loaded(|| {
                    t.render(&gpu, view, (w, h));
                    t.is_loading()
                });
                cursor::Cursors::default().paint_all(&gpu, format, view, (w, h), &t.pointers());
                let games = t.session.running().games();
                let at = t.node_at(0, w as f32 / 2.0, h as f32 / 2.0);
                let under = games.first().zip(at).map(|(&game, at)| debug_view::Under { game, at });
                debug.draw(&gpu, format, view, (w, h), &t.session, || under, debug_view::Looks { may: t.may_look(), at: t.looks_at(), plays: true, speed: t.speed_now(), aids: t.session.can_try_things() }, debug_view::Beside { left: left_of(&t.session, (w, h)), ..debug_view::Beside::NOTHING });
            });
        }
        let mut debug = debug_view::DebugView::for_picture();
        let mut scene = Scene::new(&gpu, format, session, texture_set, args.center, args.zoom)?;
        scene::phone::settle(Some(&mut scene), args.size, std::env::var_os("WUSEL_DEBUG_SPLIT").is_none());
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
            stage(&mut scene, &m);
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
                    if let Some(words) = savegame::question(&path, scene.session.running(), Default::default()) {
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
                    let place = |s: &str| {
                        let (x, y) = s.split_once(',').unwrap_or(("0", "0"));
                        (x.trim().parse().unwrap_or(0.0f32), y.trim().parse().unwrap_or(0.0f32))
                    };
                    if let Some(at) = item.strip_prefix('r') {
                        // "r[s|c|a]X,Y": an order there, with Shift, Ctrl or Alt
                        let has = |c| at.starts_with(c);
                        let keys = keys::Keys::new(keys::Rules::now(true), &home::controls::read());
                        let held = keys.would_mean(keys::Hand::Order, keys::held(has('s'), has('c'), has('a')));
                        let (x, y) = place(at.trim_start_matches(['s', 'c', 'a']));
                        scene.right_click(x, y, args.size, held);
                        scene.run_ticks(1);
                        scene.ui_frame();
                        continue;
                    }
                    if let Some((from, to)) = item.strip_prefix('o').and_then(|o| o.split_once('>')) {
                        // "oX,Y>X,Y": a finger held there and moved to the other place
                        for _ in 0..2 {
                            scene.turn_ring(Some(place(from)), place(to), args.size);
                        }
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
                    if item == "drag" {
                        // the land is being dragged
                        scene.scrolling = true;
                        continue;
                    }
                    if let Some(n) = item.strip_prefix('g').and_then(|n| n.parse().ok()) {
                        // "gN": the selected become group N (then "t4": it is so)
                        scene.press_group(n, true);
                        scene.ui_frame();
                        continue;
                    }
                    if let Some(b) = item.strip_prefix('b') {
                        // "bX,Y,X2,Y2": a box around others
                        let v: Vec<f32> = b.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if let Ok(v) = <[f32; 4]>::try_from(v) {
                            scene.select_units_in(v, args.size, false);
                            scene.ui_frame();
                        }
                        continue;
                    }
                    let (x, y) = place(item);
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
        if let Ok(list) = std::env::var("WUSEL_DEBUG_TAPS") {
            // with `--phone`: "x,y;x,y": a finger taps there, in pixels of the picture; an item "tN" runs N ticks, "@file"
            // is a picture of its own, and "#Open(Stock)" taps the button that does that, "?" lists those there are
            for item in list.split(';').filter(|s| !s.is_empty()) {
                shot::render_to_png(&gpu, format, args.size, path, |view, w, h| scene.render(&gpu, view, w, h))?;
                if let Some(file) = item.strip_prefix('@') {
                    shot::render_to_png(&gpu, format, args.size, std::path::Path::new(file), |view, w, h| {
                        scene.render(&gpu, view, w, h);
                        scene.draw_phone(&gpu, format, view, (w, h));
                    })?;
                } else if let Some(n) = item.strip_prefix('t').and_then(|n| n.parse().ok()) {
                    scene.run_ticks(n);
                } else if item == "?" {
                    log::info!("buttons: {:?}", scene.phone_buttons().iter().map(|b| &b.0).collect::<Vec<_>>());
                } else if let Some((x, y)) = match item.strip_prefix('#') {
                    Some(does) => {
                        let at = scene.phone_buttons().into_iter().find(|b| b.0.starts_with(does));
                        if at.is_none() {
                            log::warn!("no button {does}");
                        }
                        at.map(|b| b.1)
                    }
                    None => item.split_once(',').map(|(x, y)| (x.trim().parse().unwrap_or(0.0), y.trim().parse().unwrap_or(0.0))),
                } {
                    for left in scene.try_tap(x, y) {
                        match left {
                            scene::phone::Left::Event(ev) => debug_ui_event(&mut scene, Some(ev)),
                            scene::phone::Left::Act(a) => {
                                let known = keys::Keys::new(keys::Rules::now(true), &home::controls::read());
                                if let scene::hand::Pressed::Event(ev) = scene.act(&known, a) {
                                    debug_ui_event(&mut scene, Some(ev));
                                }
                            }
                        }
                    }
                }
                scene.ui_frame();
            }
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
        if let Some(many) = cost::asked() {
            return cost::tell(&gpu, format, args.size, &mut scene, many);
        }
        if let Some(many) = pictures_to_measure() {
            return simple::measure(&gpu, format, args.size, many, |what| match what {
                simple::Do::Draw(view) => scene.render(&gpu, view, args.size.0, args.size.1),
                simple::Do::Go(dx) => {
                    scene.advance(1000.0 / 30.0);
                    scene.camera.center[0] += dx / scene.zoom();
                }
            });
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
                if let Ok(list) = std::env::var("WUSEL_DEBUG_CLICKS_DRAWN") {
                    // "x,y;x,y|hX,Y": clicks after the first picture, after the second … on what has
                    // its place only when it is drawn; "hX,Y": the pointer rests there
                    for item in list.split('|').nth(k).unwrap_or_default().split(';') {
                        let (rests, at) = item.strip_prefix('h').map_or((false, item), |at| (true, at));
                        let Some((x, y)) = at.split_once(',') else { continue };
                        let (x, y) = (x.trim().parse().unwrap_or(0.0), y.trim().parse().unwrap_or(0.0));
                        if rests {
                            scene.cursor = (x, y);
                            scene.ui.mouse_move(x, y);
                            scene.ui.label.at_once();
                            continue;
                        }
                        let ev = scene.ui.click(x, y);
                        debug_ui_event(&mut scene, ev);
                        let ev = scene.ui.mouse_up(x, y);
                        debug_ui_event(&mut scene, ev);
                        scene.ui_frame();
                    }
                }
                if let Some(player) = std::env::var("WUSEL_DEBUG_TEAR").ok().filter(|_| k == 0).and_then(|p| p.parse::<u8>().ok()) {
                    // "0": after the first picture all houses of this player are torn down
                    if let Some(game) = scene.session.game_mut() {
                        let of = |e: &&wusel_game::entity::Entity| e.alive && e.owner == player && matches!(e.kind, wusel_game::entity::Kind::Building(_));
                        let ids: Vec<_> = game.entities.iter().filter(of).map(|e| e.id).collect();
                        ids.into_iter().for_each(|id| game.apply(player, &wusel_game::game::Command::Demolish { id }));
                    }
                }
                scene.advance(every * wusel_game::game::BEAT.length());
            }
            return Ok(());
        }
        if let Ok(list) = std::env::var("WUSEL_DEBUG_SPLIT") {
            // "2,3": split screen, the further views' players (1 = shared)
            let players: Vec<u8> = list.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            let mut views = split::make_views(&gpu, format, &scene, &players, args.zoom);
            for _ in 0..20 {
                split::advance(&mut scene, &mut views, None, wusel_game::game::BEAT.length());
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
            scene.draw_phone(&gpu, format, view, (w, h));
            let middle = (f64::from(w) / 2.0, f64::from(h) / 2.0);
            let looks = debug_view::Looks { may: scene.may_look(), at: scene.looks_at(), plays: true, speed: scene.speed_now(), aids: scene.session.can_try_things() };
            debug.draw(&gpu, format, view, (w, h), &scene.session, || debug_view::Under::of_scene(&scene, middle), looks, debug_view::Beside { top: scene.ui.peace_reaches() * scene.enlarged, left: ui::PANEL_WIDTH * scene.enlarged, names: &|word| scene.ui.called(word), ..debug_view::Beside::NOTHING });
            if cursor::painted() {
                let id = Some(cursor::choose(&scene, cursor::Input { scrolling: scene.scrolling, ..Default::default() }));
                let mut pointer = cursor::Cursors::default();
                pointer.choose(cursor::Look::new(id.and_then(cursor::in_scene), true));
                let at = (scene.cursor.0 * scene.enlarged, scene.cursor.1 * scene.enlarged);
                pointer.paint(&gpu, format, view, (w, h), at);
            }
        });
    }
    if let Some(wanted) = &args.play {
        return headless::play(&args.map, wanted);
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
            .then(|| {
                let header = replay::Header::of(session.running(), session.is_multiplayer(), texture_set, "headless", &[]);
                replay::Recorder::of_match(header, replay::matches::Whole::bare(session.shared(), texture_set, "headless"), session.is_host())
            })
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
            let speed = if session.is_multiplayer() { options::match_speed() } else { speed };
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
                if r.wants(session.running().tick()) {
                    r.whole(replay::matches::Whole::bare(session.shared(), texture_set, "headless"));
                }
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
    Ok(())
}

/// Open the game window and run until it closes.
pub fn run_window(el: EventLoop<()>, args: Args) -> Result<()> {
    wusel_view_s2::save_memory(memory::is_little());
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
    report::begin();
    let ran = el.run_app(&mut app);
    // (there are many ways out of a match)
    app.run.as_deref_mut().into_iter().for_each(home::saving::let_go);
    savegame::finish();
    filming::finish();
    ran?;
    platform::get().shutdown();
    report::crashed::all_well();
    app.error.or(app.run.and_then(|r| r.failed)).map_or(Ok(()), Err)
}

/// Escape in the game: leave the end screen, drop a pick or a selection,
/// else ask whether to go back to the menu; while it asks: stay. False when the scene is gone.
pub fn game_escape(r: &mut Running, el: &ActiveEventLoop) -> bool {
    if home::aside::back(r) {
        return true;
    }
    let sc = r.scene.as_mut().unwrap();
    // (a key has done that before it comes here: [`home::playback`])
    if sc.leave_things() {
        return true;
    }
    let ended = sc.flow.ended.is_some();
    if ended && !sc.session.shows_others() && (sc.session.is_replay() || !home::after::is_wanted()) {
        sc.flow.exit = true;
        return true;
    }
    if sc.on_phone() {
        // (what is in front goes first, then those who are selected; then there is the menu)
        let back = sc.phone_back() || r.building.take().is_some() || platform::get().escape(r, el) || ended && home::after::ask(r);
        if !back && let Some(sc) = r.scene.as_mut() {
            sc.open_phone_menu();
        }
        return true;
    }
    if sc.show_all() || sc.ui.answer_crush(false).is_some() || sc.close_large_map() || sc.ui.shrink_news() || sc.leave_modes() || r.building.take().is_some() || platform::get().escape(r, el) {
        return true;
    }
    if ended && home::after::ask(r) {
        return true;
    }
    // the side panel asks before a match ends, as in the original
    let sc = r.scene.as_mut().unwrap();
    let watching = matches!(sc.session, session::Session::Replay(_));
    if !watching && let Some(ev) = sc.ui.stay().or_else(|| sc.ui.ask_to_quit()) {
        ui_event(r, Some(ev));
        return true;
    }
    // (whoever shows a replay to others is asked)
    if watching && home::saving::ask(r) {
        return true;
    }
    leave_match(r, None);
    false
}

/// Quit. Whoever has not saved a match is asked first.
pub fn request_exit(r: &mut Running, el: &ActiveEventLoop) {
    if !home::saving::ask_closing(r) {
        exit_now(r, el);
    }
}

/// The platform may finish something first (it then closes the
/// window itself, `exit_now` again); a second close request quits at once.
pub fn exit_now(r: &mut Running, el: &ActiveEventLoop) {
    home::saving::let_go(r);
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
    let pages = over.or_else(|| home::aside::pointed(r));
    let covered = pages.is_some();
    let of_pages = cursor::on_pages(pages.or(r.home.as_ref()).and_then(|h| h.pointer()));
    let elsewhere = over.map_or_else(|| beside || table(), |h| h.hides_pointer()) || r.home.as_ref().is_some_and(|h| h.hides_pointer());
    let painted = !elsewhere && cursor::painted();
    let hidden = elsewhere || painted || r.hold.from().is_some();
    if hidden != r.pointer_hidden {
        r.pointer_hidden = hidden;
        r.window.set_cursor_visible(!hidden);
    }
    let raw = keys::held(r.shift, r.ctrl, r.alt);
    let held = if r.scene.is_some() { hands::keys(r).would_mean(keys::Hand::Order, raw) } else { Mods::default() };
    let scrolling = r.drag.is_some() && (r.right.is_none() || hands::has_moved(&r.begun));
    let id = r.scene.as_ref().filter(|_| !covered).map(|sc| {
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
        sc.scrolling = scrolling && !matches!(id, None | Some(cursor::res::PAUSED));
    }
    r.cursors.show(el, &r.window, cursor::Look::new(id.map_or(of_pages, cursor::in_scene), painted));
}

/// The pointer over the finished picture, if it is ours to paint.
fn paint_pointer(r: &mut Running, frame: &wgpu::TextureView) {
    let covered = home::over::is_open(r) || r.home.is_some() || r.video.is_some();
    if !covered {
        // those of the people at the screen of a game that leaves them to us
        let mut all = r.table.as_ref().map_or_else(Vec::new, |t| t.pointers());
        all.extend(r.beside.as_ref().map_or_else(Vec::new, |b| b.play.pointers()));
        all.iter_mut().for_each(|p| p.1.1 -= r.entering.up());
        r.cursors.paint_all(&r.gpu, r.format, frame, (r.config.width, r.config.height), &all);
    }
    if let Some((x, y)) = r.hold.from() {
        // (the tables of the other games paint what is theirs)
        let ours = r.scene.is_some() && !home::over::is_open(r) && r.beside.as_ref().is_none_or(|b| b.play.holds_pointer().is_none());
        let (screen, at) = ((r.config.width, r.config.height), (x as f32, y as f32));
        match options::dragging() {
            options::Dragging::Original if ours => r.cursors.paint_mark(&r.gpu, r.format, frame, screen, at),
            options::Dragging::Stays if ours => r.cursors.paint_held(&r.gpu, r.format, frame, screen, at),
            _ => {}
        }
        return;
    }
    let own = r.scene.is_some() && !r.is_split() && !home::over::is_open(r);
    // (a controller moves the one of the match, which the system need not follow)
    let at = if own { (r.cursor.0 * f64::from(r.scale), r.cursor.1 * f64::from(r.scale) - f64::from(r.entering.up())) } else { r.mouse };
    let here = r.pointer_in || own && r.mode.mode() == input::InputMode::Controller;
    if r.pointer_hidden && here && r.video.is_none() && r.mode.mode() != input::InputMode::Touch {
        r.cursors.paint(&r.gpu, r.format, frame, (r.config.width, r.config.height), (at.0 as f32, at.1 as f32));
    }
}

/// The menu in the place of a match that another one follows at once: nothing
/// is saved or told, see [`back_to_menu`].
pub fn drop_to_menu(r: &mut Running) -> Result<()> {
    home::saving::let_go(r);
    (r.scene, r.table, r.beside, r.mission) = (None, None, None, None);
    r.over = None;
    r.asides.clear();
    home::after::forget(&mut r.after, &mut r.choice);
    home::cheating::forget(&mut r.debug);
    home::window::open(r)
}

/// Leave the game for the main menu (also leaves a network game).
pub fn back_to_menu(r: &mut Running, el: &ActiveEventLoop) {
    back_to_menu_with(r, el, None);
}

/// Leave the game; with a result the end-of-game screen comes first.
pub fn back_to_menu_with(r: &mut Running, el: &ActiveEventLoop, result: Option<launch::GameResult>) {
    leave_match(r, result);
    home::leave::now(r, el);
}

/// The same for the player: the menu opens as soon as it is ready, and until then
/// something says so.
fn leave_match(r: &mut Running, result: Option<launch::GameResult>) {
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
    home::saving::let_go(r);
    let old = home::leave::Old {
        table: r.table.take(),
        scene: r.scene.take(),
        views: std::mem::take(&mut r.views),
        beside: r.beside.take(),
        waiting: Default::default(),
    };
    options::plays_four(false);
    home::leave::begin(r, old, result, outcome);
}

/// The window has another size.
fn resized(r: &mut Running, s: winit::dpi::PhysicalSize<u32>) {
    r.config.width = s.width.max(1);
    r.config.height = s.height.max(1);
    r.touch.set_screen(s.height);
    r.scale = panel_size::scale_of((s.width, s.height));
    if let Some(sf) = &r.surface {
        sf.configure(&r.gpu.device, &r.config);
    }
}

/// The menu, after a match (`result`: of Settlers IV). Some missions end with a film.
fn show_menu(r: &mut Running, el: &ActiveEventLoop, result: Option<launch::GameResult>, outcome: Option<wusel_menu::world::Outcome>) {
    let closing = result.as_ref().filter(|r| r.won).and_then(|r| r.campaign).and_then(|(c, i)| video::after(c, i));
    let mission = r.mission.as_ref().filter(|_| outcome.as_ref().is_some_and(|o| o.won == Some(true)));
    let closing = closing.or_else(|| mission.and_then(|(m, _)| video::after_mission(&m.campaign, &m.id)));
    if let Err(e) = home::window::back(r, outcome) {
        log::error!("{e:#}");
        return el.exit();
    }
    if let Some(files) = closing {
        show_films(r, files);
    }
    platform::get().menu_opened(r);
    r.window.request_redraw();
}

/// After the simulation advanced: autosave, end of the game. Returns true
/// if the game was left.
/// The on-screen keyboard / IME while a text field has the focus.
fn sync_ime(r: &mut Running) {
    // (there it is another one: `entering`)
    if wusel_input::entry::SYSTEM {
        return;
    }
    let wants = r.table.as_ref().is_some_and(|t| t.is_typing())
        || home::over::pages(r).is_some_and(|h| h.entry().is_some())
        || r.beside.as_ref().is_some_and(|b| b.play.is_typing())
        || r.home.as_ref().is_some_and(|h| h.entry().is_some())
        || r.scene.as_ref().is_some_and(|s| s.wants_text());
    if wants != r.ime {
        r.ime = wants;
        r.window.set_ime_allowed(wants);
    }
}

fn game_housekeeping(r: &mut Running, el: &ActiveEventLoop) -> bool {
    if again::follow(r, el) {
        return true;
    }
    let Some(sc) = r.scene.as_mut() else {
        return false;
    };
    if sc.wants_whole() {
        let desk = split::desk(sc, &r.views, r.beside.as_mut());
        sc.write_down(desk);
    }
    if sc.autosave_due() {
        // written in the background (that takes a moment)
        let path = savegame::path_of(&savegame::slot("autosave"), sc.session.running());
        let (kept, ts, by_itself) = (sc.session.kept(), sc.texture_set, sc.by_itself.clone());
        let local = sc.session.roster().is_none();
        let desk = split::desk(sc, &r.views, r.beside.as_mut());
        std::thread::spawn(move || {
            savegame::keep_older(&path);
            let done = kept.crew().and_then(|crew| savegame::save_with(&path, &kept.game, &crew, ts, &desk));
            savegame::autosaved(&path, &done);
            if done.is_ok() {
                by_itself.done(kept.game.seconds());
            }
            if done.is_ok() && local {
                platform::get().saved(&path);
            }
        });
    }
    if let Some(e) = &sc.flow.ended {
        let won = e.won;
        sc.session.report_ranked(won);
    }
    if let Some(way) = sc.goes_on(home::after::is_known(&r.after)) {
        platform::get().game_finished(false);
        r.onward = Some(way);
        leave_match(r, None);
        return true;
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
    let Some(sc) = r.scene.as_mut() else { return };
    if let Some(roster) = sc.session.roster() {
        // network game: a save any of its players can host again
        let path = savegame::network_path_of(&savegame::slot("quicksave"), sc.session.running());
        let desk = split::desk(sc, &r.views, r.beside.as_mut());
        match savegame::save_network_with(&path, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &desk, &roster) {
            Ok(()) => {
                sc.saved_at = sc.session.running().seconds();
                log::info!("saved {}", path.display());
            }
            Err(e) => log::warn!("save failed: {e:#}"),
        }
        return;
    }
    save_as(r, &savegame::slot("quicksave"));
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
            let p = savegame::network_path_of(name, sc.session.running());
            savegame::save_network_with(&p, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &desk, &roster)
        }
        None => savegame::save_with(&path, &sc.session.to_save(), &sc.session.crew_memory(), sc.texture_set, &desk),
    };
    let well = result.is_ok();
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
    if well { sc.ui.push_done(msg.clone()) } else { sc.ui.push_forced(msg.clone()) }
    sc.ui.refresh_saves();
    msg
}

/// The key for it: asks first if that would lose more than a moment of the match. The same key
/// once more is a yes.
pub fn quick_load(r: &mut Running, path: &std::path::Path) {
    let Some(sc) = r.scene.as_mut() else { return };
    let words = match sc.session.is_multiplayer() || sc.ui.asks_to_load() {
        true => None,
        false => savegame::question(path, sc.session.live(), sc.saved()),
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
    match savegame::load(path, rules).and_then(owned_here) {
        // with another game the match may need another screen
        Ok(saved) if saved.game.only_s4().is_none() || sc.session.running().mixed().is_some() => {
            let (seats, zoom, texture_set) = (table::seats_of(&saved), sc.zoom(), saved.texture_set);
            let me = seats[0].player.unwrap_or(1);
            log::info!("loaded {}", path.display());
            show_match(r, session::Session::loaded(saved, me), texture_set, &savegame::display_name(path), seats, zoom);
        }
        Ok(saved) => {
            // (the one before can be gone on with from here)
            let desk = split::desk(sc, &r.views, r.beside.as_mut());
            sc.write_down(desk);
            if sc.session.replace(saved) {
                sc.record_anew();
            }
            r.asides.clear();
            (sc.saved_at, sc.by_itself) = (sc.session.running().seconds(), Default::default());
            log::info!("loaded {}", path.display());
            sc.flow = Default::default();
            sc.ui.script = Default::default();
            sc.recall();
            r.views.iter_mut().for_each(|v| v.scene.ui.share_history(&sc.ui));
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
    if let Some(sc) = r.scene.as_mut().filter(|_| !matches!(ev, ui::UiEvent::Nothing)) {
        sc.audio.gui_click();
    }
    match ev {
        ui::UiEvent::PlaceBuilding(b) => {
            r.building = None;
            if let (Some(b), Some(sc)) = (b, r.scene.as_mut()) {
                sc.tell_script(News::Picked(b));
            }
        }
        ui::UiEvent::Clicked | ui::UiEvent::Nothing => {}
        // (they have been asked already, and it counts as played to the end)
        ui::UiEvent::QuitToMenu if r.scene.as_ref().is_some_and(|s| s.flow.ended.is_some() && !s.session.is_replay()) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.flow.exit = true;
            }
        }
        ui::UiEvent::QuitToMenu => {
            home::saving::keep(r);
            leave_match(r, None);
            return true;
        }
        ui::UiEvent::SaveAndQuit => {
            // (else the match says why it did not work, and goes on)
            if home::saving::save_now(r) {
                leave_match(r, None);
                return true;
            }
        }
        // (the match says how that went)
        ui::UiEvent::SaveNow => drop(home::saving::save_now(r)),
        ui::UiEvent::Saves { load } => home::saving::open(r, load),
        ui::UiEvent::GoTo(p) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.center_on(p);
            }
        }
        ui::UiEvent::Unit(id, p) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.show_unit(id, p);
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
                sc.tell_script(News::Button(lesson::NEXT));
            }
        }
        ui::UiEvent::Lesson(way) => {
            if let Some(sc) = r.scene.as_mut() {
                sc.leave_lesson(way);
            }
        }
        ui::UiEvent::TutorialReset => {
            if let Some(sc) = r.scene.as_mut() {
                sc.tell_script(News::Button(lesson::AGAIN));
            }
        }
        ui::UiEvent::Answer { question, choice } => {
            if let Some(sc) = r.scene.as_mut().filter(|sc| sc.looked.is_none()) {
                sc.session.command(sc.player, told::answer(question, choice));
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
        ui::UiEvent::SwitchLook => look_choice::turn(r, fade::Who::Scene, look_choice::Kind::Looks),
        ui::UiEvent::Display(action) => look_choice::act(r, fade::Who::Scene, action),
        ui::UiEvent::GiveUp => {
            let player = r.scene.as_ref().map_or(0, |sc| sc.player);
            home::over::ask_give_up(r, player);
        }
        ui::UiEvent::Settings => home::over::open(r, home::over::Goal::Settings),
        ui::UiEvent::Standing => home::aside::stand(r, home::aside::Who::View(r.view)),
        ui::UiEvent::TryThings => {
            if let Some(sc) = r.scene.as_mut() {
                sc.session.try_things(false);
            }
        }
        ui::UiEvent::Report => {
            let player = r.scene.as_ref().map(|sc| sc.player);
            home::reporting::from_match(r, player, r.part);
        }
        ui::UiEvent::Chains(house) => {
            let Some(sc) = r.scene.as_ref() else { return false };
            let house = house.and_then(ui::rule_name);
            // (at the panel of a building a small window beside it is enough)
            if let Some(house) = house.clone().filter(|_| sc.ui.house().is_some()) {
                r.asides.ask(home::aside::Who::View(r.view), sc.player, house);
            } else {
                let goal = home::over::chains(sc.session.running(), sc.player, house, r.part, [0.0; 4]);
                home::over::open(r, goal);
            }
        }
        ui::UiEvent::Help => {
            let Some(sc) = r.scene.as_ref() else { return false };
            let asked = sc.ui.asked(sc.game(), [0, 0, r.config.width, r.config.height], r.scale);
            // (what the map says is in the briefing, and that in what the view has told)
            let goal = home::over::help(&sc.session, asked, &sc.flow.info.title, "", r.part);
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
    match home::window::open(r) {
        Ok(()) => (r.notice, ok) = (None, true),
        Err(e) => {
            log::error!("menu: {e:#}");
            if let Some(n) = r.notice.as_mut() {
                n.lines = no_data_text();
            }
        }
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
            let view = frame.view.clone();
            if let Some(n) = r.notice.as_mut() {
                n.render(&r.gpu, &view, r.config.width, r.config.height);
            }
            show(r, frame);
        }
        _ => {}
    }
}

/// Window events while a video plays: whatever somebody presses ends it.
fn video_event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    match &event {
        WindowEvent::CloseRequested => return el.exit(),
        WindowEvent::Resized(s) => resized(r, *s),
        _ => {}
    }
    let (Some(player), Some(home)) = (r.video.as_mut(), r.home.as_mut()) else {
        r.video = None;
        return;
    };
    let skip = home.is_pressed(&event);
    if !player.step(home.audio_mut(), skip) {
        r.video = None;
        home.mute(false);
        if let Some(a) = home.audio_mut() {
            a.menu_music();
        }
        r.last_frame = std::time::Instant::now();
        r.window.request_redraw();
        return;
    }
    if let WindowEvent::RedrawRequested = event {
        let Some(frame) = next_frame(r) else { return };
        let Some(player) = r.video.as_mut() else { return };
        let view = frame.view.clone();
        player.render(&r.gpu, r.format, &view, r.config.width, r.config.height);
        show(r, frame);
        r.window.request_redraw();
    }
}

/// Switch from the menu to a running game.
fn start_scene(r: &mut Running, args: &Args, session: session::Session, texture_set: u32) {
    show_match(r, session, texture_set, &title_of(args), Vec::new(), args.zoom);
}

/// A match takes over the window, with the screen of the game that its (first)
/// player plays. No `seats`: as the session says.
fn show_match(r: &mut Running, session: session::Session, texture_set: u32, title: &str, seats: Vec<table::Seat>, zoom: f32) {
    home::forget_last();
    let begin = home::Begin { session, texture_set, title: title.to_owned(), map: None, seats, mission: None, trial: false };
    if let Err(e) = home::window::begin(r, zoom, begin) {
        log::warn!("{e:#}");
        not_started(r, &format!("{e:#}"));
    }
    // the screen before may have been in the middle of its last picture
    r.window.request_redraw();
}

/// UI events of scripted offscreen clicks (WUSEL_DEBUG_CLICKS).
fn debug_ui_event(scene: &mut Scene, ev: Option<ui::UiEvent>) {
    match ev {
        Some(ui::UiEvent::TutorialNext) => {
            scene.tell_script(News::Button(lesson::NEXT));
            scene.run_ticks(4);
        }
        Some(ui::UiEvent::TutorialReset) => scene.tell_script(News::Button(lesson::AGAIN)),
        Some(ui::UiEvent::GoTo(p)) => scene.center_on(p),
        Some(ui::UiEvent::SelectGroup(n)) => scene.press_group(n, false),
        Some(ui::UiEvent::Visit(p, house)) => scene.visit(p, house),
        Some(ui::UiEvent::Unit(id, p)) => scene.show_unit(id, p),
        Some(ui::UiEvent::Write) => scene.net.open_chat(&scene.session),
        Some(ui::UiEvent::Hearers) => scene.net.next_hearers(&scene.session),
        Some(ui::UiEvent::FindSettler(t, m)) => scene.find_settlers(t, m),
        Some(ev @ (ui::UiEvent::SaveAs(_) | ui::UiEvent::SaveNow)) => {
            let name = if let ui::UiEvent::SaveAs(name) = ev { name } else { savegame::suggest(&scene.flow.info.title) };
            let path = savegame::path_of(&name, scene.session.running());
            match scene.save(&path) {
                Ok(()) => scene.ui.push_done(tr!("game-saved", name = name.as_str())),
                Err(e) => log::warn!("{e:#}"),
            }
            scene.ui.refresh_saves();
        }
        Some(ui::UiEvent::SwitchLook) => {
            // (no window: nobody could choose)
            let games = scene.session.running().games();
            if let Some(all) = pictures::of_four(&games)
                && let Some(look) = all.after(home::into_3d::is_ready(&games))
            {
                pictures::show(look);
                scene.ui.push_state(tr!("look-now-other", game = &all.name(look)));
            }
        }
        Some(ui::UiEvent::DeleteSave(p)) => {
            let _ = std::fs::remove_file(p);
            scene.ui.refresh_saves();
        }
        _ => {}
    }
}
