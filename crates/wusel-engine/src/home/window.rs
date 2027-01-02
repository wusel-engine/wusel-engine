// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages in the window: their events and frames, from there into a match
//! and back.

use super::{Act, Begin, Home, Mission, after, forget_last, last_ground, won};
use crate::menu::MenuAction;
use crate::session::Session;
use crate::ui::lesson_window::Way;
use crate::{Args, Running, computers, goal, later, launch, map_words, online, options, platform, replay, savegame, settings, split, table, upscale};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use wusel_match::{GameId, Match, chronicle::{Number, Work}, files, race::Team};
use wusel_menu::world::{Contender, Course, Figure, Figures, Line, More, Outcome, Picture, Score};

/// The folders of the games as the player has chosen them, or as they are found. At start, and
/// after each new search.
pub fn use_folders() {
    for (tag, folder) in settings::get().folders {
        match super::gather::game_of(&tag) {
            // whoever starts the program with another folder means it
            Some(game) if std::env::var_os(game.variable()).is_some_and(|v| !v.is_empty()) => {}
            Some(game) if game.is_in(&folder) => files::choose(game, folder),
            None if super::sources::is_other(&tag) => files::add_folders([folder]),
            _ => log::warn!("{tag} is not in {} any more", folder.display()),
        }
    }
    // one search decides for everybody: a match of Settlers IV reads the folder that the pages show
    wusel_formats::install::choose(files::folder(GameId::S4));
}

/// Show the pages, from the beginning.
pub fn open(r: &mut Running) -> Result<()> {
    options::set_campaign(None);
    measure(&r.window);
    let size = (r.config.width, r.config.height);
    // (the platform gets its state after the first window is there)
    let hidden = platform::get().hidden(r) || (r.ext.is_none() && platform::get().start_hidden());
    let ready = r.prepared.take().unwrap_or_else(|| Home::prepare(size));
    r.home = Some(Home::with(&r.gpu, r.format, size, !hidden, ready)?);
    r.last_frame = std::time::Instant::now();
    Ok(())
}

/// How large things are on the screen of a phone, and what the system says about that of a computer.
pub(super) fn measure(window: &winit::window::Window) {
    if cfg!(target_os = "android") {
        // (Android counts in dots, 160 to the inch)
        super::folders::set_density(window.scale_factor() as f32 * 160.0 / 25.4);
    } else {
        // (Steam's pages for televisions say so to the games they start)
        let far = std::env::var_os("SteamTenfoot").is_some_and(|v| v != "0");
        super::folders::set_scale(if far { 0.0 } else { window.scale_factor() as f32 });
    }
}

pub fn event(r: &mut Running, args: &Args, el: &ActiveEventLoop, event: WindowEvent) {
    let Some(home) = r.home.as_mut() else { return };
    home.window_event(&event);
    match event {
        WindowEvent::CloseRequested => {
            home.rescue();
            crate::request_exit(r, el);
        }
        WindowEvent::DroppedFile(path) => home.add_file(path),
        // (a computer's window; a phone's is made anew, too, see `lib.rs`)
        WindowEvent::Focused(true) => home.returned(),
        WindowEvent::ScaleFactorChanged { .. } => measure(&r.window),
        WindowEvent::Resized(s) => {
            r.config.width = s.width.max(1);
            r.config.height = s.height.max(1);
            r.touch.set_screen(s.height);
            r.scale = crate::panel_size::scale_of((s.width, s.height));
            if let Some(sf) = &r.surface {
                sf.configure(&r.gpu.device, &r.config);
            }
        }
        WindowEvent::KeyboardInput { event, .. }
            if event.physical_key == PhysicalKey::Code(KeyCode::F11)
                && event.state == ElementState::Pressed
                && !event.repeat
                && options::on("fullscreen_key")
                // (the map editor and the land have it among their own keys)
                && !home.at_bench()
                && !home.is_choosing() =>
        {
            crate::toggle_fullscreen(r);
        }
        WindowEvent::RedrawRequested => {
            let Some(frame) = crate::next_frame(r) else { return };
            let size = (r.config.width, r.config.height);
            advance(r, args, el);
            // (a match has begun: the next frame is its own)
            let Some(home) = r.home.as_mut() else { return r.window.request_redraw() };
            home.render(&r.gpu, &frame.view, size);
            let opened = home.opened.take();
            crate::show(r, frame);
            if let Some(since) = opened {
                log::info!("the first page is seen {:?} after that", since.elapsed());
            }
            draw_soon(r);
        }
        _ => r.window.request_redraw(),
    }
}

/// Ask for the next picture if it is another one. (The pages rest most of the time: that is what
/// makes a battery last.)
fn draw_soon(r: &mut Running) {
    let seen = !r.unseen && r.window.is_minimized() != Some(true);
    if seen && r.home.as_ref().is_some_and(|h| h.due() <= 0.0) {
        r.window.request_redraw();
    }
}

/// Between the pictures: go on with everything else. The answer: how long the program may sleep.
pub fn idle(r: &mut Running, args: &Args, el: &ActiveEventLoop) -> std::time::Duration {
    let rest = |r: &Running| r.home.as_ref().map_or(0.05, Home::rest);
    let least = std::time::Duration::from_secs_f64(rest(r));
    if r.last_frame.elapsed() >= least {
        // (while pictures are drawn, each makes this step; it is due if they fail to come)
        advance(r, args, el);
        draw_soon(r);
    }
    let due = r.home.as_ref().map_or(0.0, Home::due);
    std::time::Duration::from_secs_f64(if due > 0.0 { due.min(rest(r)) } else { rest(r) })
}

/// One step of the pages; also without a picture of them (a hidden window
/// must not leave others in a lobby waiting).
pub fn advance(r: &mut Running, args: &Args, el: &ActiveEventLoop) {
    let now = std::time::Instant::now();
    let dt = (now - r.last_frame).as_secs_f32().min(1.0);
    r.last_frame = now;
    let Some(home) = r.home.as_mut() else { return };
    for a in home.frame(dt, (r.config.width, r.config.height)) {
        act(r, args, el, a);
    }
    if let Some(files) = r.home.as_mut().and_then(|h| h.film.take()) {
        crate::show_films(r, files);
    }
}

pub(crate) fn act(r: &mut Running, args: &Args, el: &ActiveEventLoop, a: Act) {
    let since = std::time::Instant::now();
    let opens = matches!(a, Act::Begin(_) | Act::Watch(_) | Act::WatchFrom(..) | Act::Earlier(_) | Act::Load(_))
        || matches!(a, Act::Platform(MenuAction::Watch(_) | MenuAction::Load(_) | MenuAction::Launch(_)));
    if opens && !matches!(&a, Act::Begin(b) if !b.trial && !b.session.is_replay()) {
        forget_last();
    }
    #[cfg(target_os = "android")]
    let _busy = opens.then(crate::android::Busy::new);
    let done = match a {
        Act::Begin(b) => begin(r, args.zoom, *b),
        Act::Watch(path) | Act::Platform(MenuAction::Watch(path)) => watch(r, args, &path, None),
        Act::WatchFrom(path, second) => watch(r, args, &path, Some(second)),
        Act::Earlier(path) => earlier(r, args, &path),
        Act::Load(path) | Act::Platform(MenuAction::Load(path)) => load(r, args, &path),
        Act::Platform(MenuAction::Launch(l)) => launch(r, args, &l),
        Act::Display => {
            crate::apply_display(r, settings::get().fullscreen);
            Ok(())
        }
        Act::Fullscreen => {
            crate::toggle_fullscreen(r);
            Ok(())
        }
        Act::Front => {
            r.window.set_minimized(false);
            r.window.focus_window();
            Ok(())
        }
        Act::Choose(what) => {
            if let Some(h) = r.home.as_mut() {
                h.ask_player(&r.window, what);
            }
            Ok(())
        }
        Act::Screenshot => {
            screenshot(r);
            Ok(())
        }
        Act::Help => {
            super::reporting::help(r, false);
            Ok(())
        }
        Act::Report { before } => {
            super::reporting::from_pages(r, false, before);
            Ok(())
        }
        Act::Pointer(x, y) => {
            crate::hold::put(r, (x.into(), y.into()));
            Ok(())
        }
        Act::Intro(game) => crate::show_intro(r, game),
        Act::Quit | Act::Platform(MenuAction::Exit) => {
            crate::request_exit(r, el);
            Ok(())
        }
        // a savegame of the player's from another machine: load it once here
        Act::Platform(MenuAction::Download(name)) => {
            let status = platform::get().download_save(r, &name);
            if let Some(h) = r.home.as_mut() {
                h.notify(&status);
            }
            Ok(())
        }
        // (asked only on the pages over a running match, which see to it: `over`)
        Act::GiveUp(_) | Act::ToReplay | Act::Rewatch(_) | Act::Ended { .. } | Act::Again | Act::Cheats(_) | Act::Type(_) | Act::Vote(_) | Act::Secret(_) | Act::Solid(_) | Act::WindowSmall(_) | Act::WindowBack | Act::WindowAlways(_) | Act::Trick { .. } | Act::SaveMatch(_) | Act::Away(_) => Ok(()),
    };
    if opens {
        log::info!("the match is open after {:?}", since.elapsed());
    }
    if let Err(e) = done {
        log::warn!("{e:#}");
        options::set_campaign(None);
        if let Some(h) = r.home.as_mut() {
            h.error(&format!("{e:#}"));
        }
    }
}

/// Into a match, from the pages or from another one.
pub(crate) fn begin(r: &mut Running, zoom: f32, b: Begin) -> Result<()> {
    let Begin { mut session, texture_set, title, map, seats, mission, trial } = b;
    crate::owned::check_session(&session)?;
    // (missions have a briefing, and what goes on has been begun before)
    let fresh = map.as_deref().filter(|_| mission.is_none() && !trial && !session.is_replay());
    let words = match (fresh, &r.home) {
        (Some(map), Some(h)) => map_words::of(&h.menu.world.maps, map),
        _ => String::new(),
    };
    // (what was behind the pages is there again after the match)
    r.home.iter_mut().for_each(|h| h.shell.rest(0.0, true));
    replay::set_trial(trial);
    if mission.is_none() && !trial {
        crate::my_start::give(&mut session);
    }
    // (what comes now may take a minute on a slow phone, and the others are to know that)
    let loading = session.load();
    crate::pictures::begin(super::look::host(), &session.running().games());
    (r.bar, r.behind, r.people) = (None, None, seats.clone());
    r.waiting.clear();
    super::after::forget(&mut r.after, &mut r.choice);
    super::cheating::forget(&mut r.debug);
    r.asides.clear();
    if table::wanted(&session, &seats) {
        let mut t = table::Play::new(&r.gpu, r.format, session, texture_set, &title, seats)?;
        t.session.has_loaded(loading);
        t.mission = mission.as_ref().map(|m| (m.campaign.clone(), m.id.clone()));
        t.attach();
        if fresh.is_some() {
            t.words = words;
            map_words::news(&title, &t.words, false).iter().for_each(|line| t.message(line));
        }
        super::saving::let_go(r);
        r.views.clear();
        (r.table, r.scene, r.beside) = (Some(t), None, None);
        r.over = None;
    } else {
        let split::Screen { mut scene, mut views, mut beside, bar } =
            split::Screen::open(&r.gpu, r.format, session, texture_set, map.as_deref(), zoom, &seats, upscale::factor(r.config.height) > 1.0)?.named(&title);
        // (so the others of a network match wait for that as well)
        split::ready(&r.gpu, (r.config.width, r.config.height), &mut scene, &mut views, beside.as_ref());
        scene.session.has_loaded(loading);
        if let Some(b) = &mut beside {
            b.attach(&mut scene);
        }
        if fresh.is_some() {
            let news: Vec<String> = views.iter_mut().map(|v| &mut v.scene).chain([&mut scene]).filter_map(|s| {
                s.set_map_words(&words);
                let line = map_words::news(&s.flow.info.title, s.map_words(), true)?;
                s.ui.push_message(line.clone(), None, false);
                Some(line)
            }).collect();
            if let (Some(line), Some(b)) = (news.first(), &mut beside) {
                b.play.message(line);
            }
        }
        if platform::get().hidden(r) {
            scene.hold = true;
        } else {
            scene.audio.start();
        }
        #[cfg(not(target_os = "android"))]
        {
            // those who have a view first, as in the window
            let device = |player: Option<u8>| seats.iter().find(|s| s.player == player).map(|s| s.device.clone()).unwrap_or_default();
            let mut devices = vec![device(Some(scene.player))];
            devices.extend(views.iter().map(|v| device(Some(v.scene.player))));
            devices.extend(beside.iter().flat_map(|b| &b.play.seats).map(|s| s.device.clone()));
            // (whoever watches has no player)
            if scene.session.is_replay() {
                devices = seats.iter().map(|s| s.device.clone()).collect();
            }
            r.pad.seat(devices);
        }
        super::saving::let_go(r);
        (r.scene, r.views, r.beside, r.table) = (Some(scene), views, beside, None);
        r.bar = bar;
        r.over = None;
    }
    // a map somebody works on waits until the match is over
    if let Some(b) = r.home.as_mut().and_then(Home::take_bench) {
        r.bench = Some(b);
    }
    (r.mission, r.home) = (mission.map(|m| (m, false)), None);
    r.last_frame = std::time::Instant::now();
    // (each picture of a match asks for the next one, and the pages may have been resting)
    r.window.request_redraw();
    Ok(())
}

fn watch(r: &mut Running, args: &Args, path: &Path, from: Option<u32>) -> Result<()> {
    let seats = r.home.as_ref().map(Home::watchers).unwrap_or_default();
    begin(r, args.zoom, watched(path, seats)?)?;
    if let (Some(second), Some(Session::Replay(v))) = (from, super::over::session(r)) {
        v.show_second(second);
    }
    Ok(())
}

/// Whoever wants to play on from an earlier point looks for it from the end on.
fn earlier(r: &mut Running, args: &Args, path: &Path) -> Result<()> {
    watch(r, args, path, None)?;
    if let Some(Session::Replay(v)) = super::over::session(r) {
        let (_, end) = v.time();
        v.go_to(end.saturating_sub(savegame::SHORT));
        v.set_paused(true);
    }
    Ok(())
}

/// The people here see the match again that has ended for them, from this second on; in a replay
/// they only go there.
pub(super) fn rewatch(r: &mut Running, args: &Args, second: u32) -> Result<()> {
    if let Some(Session::Replay(v)) = super::over::session(r) {
        v.show_second(second);
        return Ok(());
    }
    if super::over::session(r).is_some_and(|s| s.is_closed()) {
        return look_on(r, args);
    }
    super::saving::write_down(r);
    let recorder = r.table.as_mut().and_then(table::Play::take_recorder).or_else(|| r.scene.as_mut().and_then(|s| s.replay_rec.take()));
    let mut recorder = recorder.context("this match has not been recorded")?;
    recorder.finish();
    if let Some(s) = super::over::session(r) {
        s.leave_ranked();
    }
    let seats = r.people.iter().map(|s| table::Seat { player: None, ..s.clone() }).collect();
    begin(r, args.zoom, watched(&recorder.path, seats)?)?;
    if let Some(Session::Replay(v)) = super::over::session(r) {
        v.show_second(second);
    }
    Ok(())
}

/// The team of the people here is beaten, and the others play on in secret: they see everything as it was 15 minutes
/// ago. The match itself goes on behind that ([`later`]).
fn look_on(r: &mut Running, args: &Args) -> Result<()> {
    super::saving::write_down(r);
    super::saving::settle(r);
    let (file, texture_set, desk, title) = match (&mut r.table, &mut r.scene) {
        (Some(t), _) => {
            let (_, texture_set, desk) = t.kept();
            (t.recording(), texture_set, desk, t.title().to_string())
        }
        (None, Some(sc)) => {
            let desk = split::desk(sc, &r.views, r.beside.as_mut());
            (sc.replay_rec.as_ref().map(|r| r.path.clone()), sc.texture_set, desk, sc.flow.info.title.clone())
        }
        _ => return Ok(()),
    };
    let file = file.context("this match has not been recorded")?;
    let Some(s) = super::over::session(r) else { return Ok(()) };
    // (reading it may take a while, and the others are to know that)
    let loading = s.load();
    let begun = match later::begin(s, &file) {
        Ok(begun) => begun,
        Err(e) => {
            s.has_loaded(loading);
            return Err(e);
        }
    };
    // (until the new picture is there nothing stands in the old one's place that is newer than they may see)
    let session = std::mem::replace(s, Session::local(begun.first.clone(), 1));
    let recorder = r.table.as_mut().and_then(table::Play::take_recorder).or_else(|| r.scene.as_mut()?.replay_rec.take());
    let header = begun.header.clone();
    let beaten = later::Beaten::new(session, loading, recorder, begun, texture_set, desk);
    let v = replay::Viewer::live(Box::new(beaten), &header)?;
    let seats = r.people.iter().map(|s| table::Seat { player: None, ..s.clone() }).collect();
    begin(r, args.zoom, Begin { session: Session::Replay(Box::new(v)), texture_set, title, map: None, seats, mission: None, trial: false })
}

/// A replay that nobody else watches yet.
pub(super) fn watched(path: &Path, seats: Vec<table::Seat>) -> Result<Begin> {
    let mut v = replay::Viewer::open(path)?;
    v.as_last_time();
    let texture_set = v.texture_set;
    let title = savegame::display_name(path);
    Ok(Begin { session: Session::Replay(Box::new(v)), texture_set, title, map: None, seats, mission: None, trial: false })
}

fn load(r: &mut Running, args: &Args, path: &Path) -> Result<()> {
    let saved = match savegame::load(path, online::rulebook(false)?) {
        Ok(s) => s,
        // a game the platform resumes: start anew instead
        Err(e) => match platform::get().resume_failed() {
            Some(l) => {
                log::warn!("resuming: {e:#}; starting anew");
                return launch(r, args, &l);
            }
            None => return Err(e),
        },
    };
    let mission = r.home.as_ref().and_then(|h| mission_of(h, &saved));
    if saved.desk.mission.is_some() || saved.game.s2().is_some_and(|g| g.mission.is_some()) || saved.game.s4().is_some_and(|g| g.script.setup.campaign) {
        options::set_campaign(Some(settings::get().campaign_preset.min(2).into()));
    }
    begin(r, args.zoom, Begin { mission, ..self::saved(saved, path) })
}

/// A savegame goes on, with the people who played it.
pub(super) fn saved(saved: savegame::Loaded, path: &Path) -> Begin {
    let (seats, texture_set, title) = (table::seats_of(&saved), saved.texture_set, saved.title(path));
    let session = Session::loaded(saved, seats[0].player.unwrap_or(1));
    Begin { session, texture_set, title, map: None, seats, mission: None, trial: false }
}

/// A match the platform wants, of Settlers IV.
fn launch(r: &mut Running, args: &Args, l: &launch::Launch) -> Result<()> {
    let folder = files::folder(GameId::S4).context("the files of Settlers IV are missing")?;
    let rules = Arc::new(wusel_game::rules::Rules::load(&folder, false)?);
    let (session, texture_set) = crate::launch_game(l, rules)?;
    platform::get().game_started(Some(l));
    let first = session.player();
    let seat = |player: u8| table::Seat { player: Some(player), name: platform::own_name(), device: String::new() };
    let seats = std::iter::once(first).chain(l.views.iter().copied()).map(seat).collect();
    begin(r, args.zoom, Begin { session, texture_set, title: savegame::display_name(&l.map), map: Some(l.map.clone()), seats, mission: None, trial: false })
}

/// Which mission a saved match is.
fn mission_of(h: &Home, saved: &savegame::Loaded) -> Option<Mission> {
    let m = &saved.game;
    // (one that goes on from a replay cannot be won for the campaign)
    if saved.desk.again {
        return None;
    }
    let all = || h.menu.world.campaigns.iter().flat_map(|c| c.missions.iter().map(move |m| (c, m)));
    let (c, m) = if let Some((campaign, id)) = &saved.desk.mission {
        all().find(|(c, m)| c.id == *campaign && m.id == *id)?
    } else if let Some(g) = m.s2() {
        let id = g.mission.as_ref()?.id;
        all().find(|(c, m)| wusel_s2::campaign::find(&c.id, &m.id).is_some_and(|f| f.id == id))?
    } else {
        let setup = &m.s4()?.script.setup;
        if !setup.campaign && !setup.tutorial {
            return None;
        }
        // their scripts are named after the maps
        let name = Path::new(&setup.script_name).file_stem()?;
        all().find(|(c, m)| c.game == GameId::S4 && m.path().and_then(Path::file_stem).is_some_and(|s| s.eq_ignore_ascii_case(name)))?
    };
    let difficulty = h.menu.world.progress.campaigns.get(&c.id).and_then(|p| p.difficulty);
    Some(Mission { campaign: c.id.clone(), id: m.id.clone(), difficulty })
}

/// How the match has ended for a player, if it has.
pub(super) fn ended(m: &Match, player: u8) -> Option<bool> {
    use wusel_s2::campaign::Outcome as O;
    match m.s2().and_then(|g| g.mission.as_ref()).map(|m| m.outcome) {
        Some(O::Won) => return Some(true),
        Some(O::Lost) => return Some(false),
        Some(O::Open) => return m.defeated(player).then_some(false),
        None => {}
    }
    if m.won(player) {
        return Some(true);
    }
    // (where pacts come and go, a neighbour of today is no ally who wins as well)
    let pacts = m.s2().is_some_and(|g| !g.settings.locked_teams);
    let ally = |p: &u8| !pacts && m.are_allies(player, *p);
    if m.defeated(player) || (1..=m.players()).any(|p| p != player && m.won(p) && !ally(&p)) {
        return Some(false);
    }
    // (its win condition decides, and some matches never end)
    if m.wl().is_some_and(|g| g.script.is_some()) {
        return None;
    }
    // (the others: those who had something to lose at all)
    let mut others = (1..=m.players()).filter(|p| *p != player && m.plays(*p) && !ally(p)).peekable();
    (others.peek().is_some() && others.all(|p| m.defeated(p))).then_some(true)
}

/// Goods per minute from what was made until then: by the number at least two minutes before,
/// so that a single good does not make a peak.
fn per_minute(made: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let one = |(at, &(time, n)): (usize, &(u32, u32))| {
        let before = made[..at].iter().rev().find(|p| p.0 + 120 <= time).or(made.first());
        let (since, had) = before.copied().unwrap_or((time, n));
        let minute = 60 * u64::from(n.saturating_sub(had));
        (time, (minute as f64 / f64::from((time - since).max(1))).round() as u32)
    };
    made.iter().enumerate().map(one).collect()
}

/// The name of a number, what stands behind it, and how soon the table can do without it.
fn told(m: &Match, n: Number) -> (String, &'static str, u8) {
    let percent = m.games()[..] == [GameId::S3] || m.games()[..] == [GameId::S4];
    match n {
        Number::Army => (tr!("flow-stat-army"), "", 0),
        Number::Settlers => (tr!("flow-stat-settlers"), "", 1),
        Number::Soldiers => (tr!("flow-stat-soldiers"), "", 2),
        Number::Strength => (tr!("flow-stat-strength"), if percent { "%" } else { "" }, 7),
        Number::Land => (tr!("flow-stat-land"), "", 3),
        Number::Buildings => (tr!("flow-stat-buildings"), "", 11),
        Number::Goods => (tr!("flow-stat-goods"), "", 4),
        Number::Gold => (tr!("flow-stat-gold"), "", 9),
        Number::Weapons => (tr!("flow-stat-weapons"), "", 10),
        Number::Beaten => (tr!("flow-stat-beaten"), "", 5),
        Number::Lost => (tr!("flow-stat-lost"), "", 6),
    }
}

/// In the order in which people ask for them: the first is the one whose curves are there at once.
const ORDER: [Number; Number::ALL.len()] = [
    Number::Army,
    Number::Soldiers,
    Number::Settlers,
    Number::Strength,
    Number::Land,
    Number::Buildings,
    Number::Goods,
    Number::Gold,
    Number::Weapons,
    Number::Beaten,
    Number::Lost,
];

/// Those who play together one after another; the winners first, then who has lasted longest, then
/// who has the most land. While it goes on: by number.
fn contenders(m: &Match, names: &BTreeMap<u8, String>, here: &[u8], running: bool) -> Vec<Contender> {
    let name = |p: u8| {
        let own = || m.computer(p).map_or_else(|| tr!("net-player", player = u32::from(p)), |c| computers::name(&c));
        names.get(&p).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(own)
    };
    let ends = m.chronicle().ends();
    let one = |p: u8| {
        let won = ended(m, p) == Some(true);
        let out = || m.defeated(p).then(|| ends.iter().find(|e| e.player == p && !e.won).map_or(0, |e| e.second));
        let out = if won { None } else { out() };
        Contender { number: p, name: name(p), color: m.color(p), tribe: Some(m.tribe(p)), team: 0, won, out, here: here.contains(&p) }
    };
    let mut all: Vec<Contender> = (1..=m.players()).filter(|p| m.plays(*p)).map(one).collect();
    // (computer players of one kind are told apart by their number)
    let same: Vec<String> = all.iter().map(|w| w.name.clone()).collect();
    for w in all.iter_mut().filter(|w| same.iter().filter(|n| **n == w.name).count() > 1) {
        w.name = format!("{} {}", w.name, w.number);
    }
    // (a pact that may end is no team)
    let pacts = m.s2().is_some_and(|g| !g.settings.locked_teams);
    let mut teams: Vec<Vec<Contender>> = Vec::new();
    for c in all {
        match teams.iter_mut().find(|t| !pacts && m.are_allies(t[0].number, c.number)) {
            Some(t) => t.push(c),
            None => teams.push(vec![c]),
        }
    }
    for (n, t) in (1..).zip(teams.iter_mut().filter(|t| t.len() > 1)) {
        t.iter_mut().for_each(|c| c.team = n);
    }
    if !running {
        let now = m.samples();
        let land = |c: &Contender| now.get(usize::from(c.number) - 1).map_or(0, |s| s[Number::Land as usize]);
        // (0: nobody knows when, but it was before the others)
        let lasted = |c: &Contender| (c.won, c.out.unwrap_or(u32::MAX), land(c));
        for t in &mut teams {
            t.sort_by_key(|c| std::cmp::Reverse(lasted(c)));
        }
        let best = |t: &Vec<Contender>| (t.iter().any(|c| c.won), t.iter().map(|c| c.out.unwrap_or(u32::MAX)).max(), t.iter().map(land).sum::<u32>());
        teams.sort_by_key(|t| std::cmp::Reverse(best(t)));
    }
    teams.into_iter().flatten().collect()
}

/// How everybody does or has done: who they are, their numbers, and the same in the course of the
/// match. `here`: the players of the people at this screen.
pub(crate) fn standing(m: &Match, names: &BTreeMap<u8, String>, here: &[u8], running: bool) -> Outcome {
    let players = contenders(m, names, here, running);
    let (now, end) = (m.samples(), m.seconds() as u32);
    let of = |p: u8, n: Number| now.get(usize::from(p) - 1).map_or(0, |s| s[n as usize]);
    let course = |n: Number| {
        let line = |c: &Contender| {
            let before = m.chronicle().curve(c.number, n).map(|(minute, v)| (minute * 60, v)).filter(|p| p.0 < end);
            Line { who: (c.number, c.name.clone(), c.color), points: before.chain([(end, of(c.number, n))]).collect() }
        };
        let (name, unit, spare) = told(m, n);
        let short = if n == Number::Goods { tr!("flow-stat-goods-short") } else { String::new() };
        Course { name, short, unit, sums: unit.is_empty(), spare, shares: false, more: More::Nothing, lines: players.iter().map(line).collect() }
    };
    let work = |w: Work| match w {
        Work::Carriers => tr!("flow-stat-carriers"),
        Work::Workers => tr!("flow-stat-workers"),
        Work::Specialists => tr!("flow-stat-specialists"),
        Work::Priests => tr!("flow-stat-priests"),
        Work::Swordsmen => tr!("flow-stat-swordsmen"),
        Work::Archers => tr!("flow-stat-archers"),
        Work::OtherSoldiers => tr!("flow-stat-other-soldiers"),
    };
    // (players of the other games have none in a match of several)
    let people = m.people_by_work();
    let table = |name: String, works: std::ops::Range<usize>| {
        let row = |c: &Contender| {
            let all = people.get(usize::from(c.number) - 1).copied().flatten()?;
            Some((c.number, c.name.clone(), c.color, all[works.clone()].to_vec()))
        };
        let rows: Vec<_> = players.iter().filter_map(row).collect();
        let columns = Work::ALL[works.clone()].iter().map(|w| work(*w)).collect();
        if rows.is_empty() { More::Nothing } else { More::Table(Score { name, columns, rows }) }
    };
    let more = |n: Number, c: &Course| match n {
        Number::Settlers => table(tr!("flow-stat-people"), 0..Work::Swordsmen as usize),
        Number::Army => {
            let levels = m.soldiers_by_level();
            let row = |c: &Contender| Some((c.number, c.name.clone(), c.color, levels.get(usize::from(c.number) - 1).copied().flatten()?.to_vec()));
            let columns = (1..=3).map(|n| tr!("flow-stat-level", n = n)).collect();
            let rows: Vec<_> = players.iter().filter_map(row).collect();
            if rows.is_empty() { More::Nothing } else { More::Table(Score { name: tr!("flow-stat-levels"), columns, rows }) }
        }
        Number::Soldiers => table(tr!("flow-stat-arms"), Work::Swordsmen as usize..Work::ALL.len()),
        Number::Land if players.len() > 1 => {
            More::Course(Box::new(Course { name: tr!("flow-stat-share"), unit: "%", shares: true, lines: c.lines.clone(), ..Course::default() }))
        }
        Number::Goods => {
            let lines = c.lines.iter().map(|l| Line { who: l.who.clone(), points: per_minute(&l.points) }).collect();
            More::Course(Box::new(Course { name: tr!("flow-stat-rate"), sums: true, lines, ..Course::default() }))
        }
        _ => More::Nothing,
    };
    // (where nobody has any there is nothing to see)
    let some = |c: &Course| c.lines.iter().flat_map(|l| &l.points).any(|p| p.1 > 0);
    let courses = ORDER.map(|n| (n, course(n))).into_iter().filter(|(_, c)| some(c)).map(|(n, c)| Course { more: more(n, &c), ..c }).collect();
    let decided = players.iter().any(|p| p.won).then(|| m.chronicle().decided()).flatten();
    Outcome { running, players, decided, goal: of_goal(m), courses, seconds: m.seconds(), cheated: m.cheats().used(), ..Outcome::default() }
}

/// With everything that the match counts ([`wusel_match::figures`]), in groups.
pub(crate) fn with_figures(m: &Match, o: Outcome) -> Outcome {
    let (now, end) = (m.figures(), m.seconds() as u32);
    let one = |f: &'static wusel_match::figures::Figure, now: &[Option<u32>]| {
        let line = |c: &Contender| {
            let last = now.get(usize::from(c.number).checked_sub(1)?).copied()??;
            // (a number stays until the minute in which it is another one: from there the curve goes there)
            let known = m.chronicle().changes(c.number, f).into_iter().map(|(minute, v)| (minute * 60, v)).filter(|p| p.0 < end);
            Some((c.number, known.chain([(end, last)]).collect()))
        };
        let lines: Vec<_> = o.players.iter().filter_map(line).collect();
        (!lines.is_empty()).then(|| Figure { key: f.key, name: crate::tr::text(&format!("figure-{}", f.key)), part: f.part, counts: f.counts, percent: f.percent, lines, teams: Vec::new() })
    };
    let group = |g: wusel_match::figures::Group| {
        let all: Vec<Figure> = now.iter().filter(|(f, _)| f.group == Some(g)).filter_map(|(f, now)| one(f, now)).collect();
        (!all.is_empty()).then(|| Figures { name: crate::tr::text(&format!("figures-{}", g.key())), all, folded: false })
    };
    let groups = wusel_match::figures::Group::ALL.into_iter().filter_map(group).collect();
    Outcome { groups, ..o }
}

/// How far everybody was with the goal of the match, if it had one of its own.
fn of_goal(m: &Match) -> Option<(String, Vec<(u8, String)>)> {
    let race = m.race().filter(|r| !r.teams.is_empty())?;
    let of_team = |t: &Team| {
        let number = goal::number(race, t);
        t.players.iter().map(|p| (*p, number.clone())).collect::<Vec<_>>()
    };
    Some((goal::counted(race.goal), race.teams.iter().flat_map(of_team).collect()))
}

/// While a match runs: a won mission is written down at once, whoever plays on or how it is left.
pub fn follow(r: &mut Running) {
    let Some((mission, written @ false)) = &mut r.mission else { return };
    let (m, seconds) = match (&r.table, &r.scene) {
        (Some(t), _) => {
            let m = t.session.running();
            let player = t.seats.first().and_then(|s| s.player).unwrap_or(1);
            if ended(m, player) != Some(true) {
                return;
            }
            (m, m.seconds() as u32)
        }
        (None, Some(sc)) if !sc.session.is_replay() && sc.flow.ended.as_ref().is_some_and(|e| e.won) => {
            (sc.session.running(), crate::ui::script::game_seconds(sc.game().clock()).max(0) as u32)
        }
        _ => return,
    };
    *written = true;
    won(mission, (!m.cheats().used()).then_some(seconds));
}

/// What the pages tell about the match that is left: nothing, if it has not
/// come to an end.
pub fn outcome(r: &Running) -> Option<Outcome> {
    let t = r.table.as_ref()?;
    let player = t.seats.first().and_then(|s| s.player)?;
    outcome_for(r, |p| may_know(t.session.live(), t.session.is_multiplayer(), player, p))
}

/// The same for a reader who may know the numbers of these.
pub(super) fn outcome_for(r: &Running, seen: impl Fn(u8) -> bool) -> Option<Outcome> {
    let t = r.table.as_ref()?;
    let m = t.session.live();
    let player = t.seats.first().and_then(|s| s.player)?;
    let won = ended(m, player).filter(|_| !t.session.is_replay())?;
    let here: Vec<u8> = t.seats.iter().filter_map(|s| s.player).collect();
    let known = after::known_of(with_figures(m, standing(m, &table::names(&t.session, &t.seats), &here, false)), seen);
    let replay = after::recording(r);
    // (whoever has lost need not wait for the others)
    let own = m.chronicle().ends().iter().filter(|e| e.second > 0 && here.contains(&e.player)).map(|e| e.second).max();
    let known = Outcome { decided: known.decided.or(own), ..known };
    Some(Outcome { won: Some(won), title: t.title().into(), again: !t.session.is_multiplayer() && can_again(r), rewatch: replay.is_some(), replay, picture: picture(r), ..known })
}

/// It can be begun anew: it is a mission, or it began on the pages.
fn can_again(r: &Running) -> bool {
    r.mission.is_some() || last_ground().is_some()
}

/// The map of a match that began on the pages here.
fn picture(r: &Running) -> Option<Picture> {
    last_ground().filter(|_| r.mission.is_none()).map(Picture::Map)
}

/// Whether somebody who leaves the match may know another player's numbers. The others of a network
/// match may play on, and some matches keep the numbers secret until the end.
fn may_know(m: &Match, network: bool, player: u8, other: u8) -> bool {
    !network || m.may_compare(player, other, false)
}

/// The same from Settlers IV.
pub fn outcome_s4(r: &Running, res: &launch::GameResult) -> Outcome {
    let seen = |p| r.scene.as_ref().is_none_or(|s| may_know(s.session.running(), s.session.is_multiplayer(), s.player, p));
    outcome_s4_for(r, res, seen)
}

pub(super) fn outcome_s4_for(r: &Running, res: &launch::GameResult, seen: impl Fn(u8) -> bool) -> Outcome {
    let network = r.scene.as_ref().is_some_and(|s| s.session.is_multiplayer());
    let seconds = r.scene.as_ref().map_or(0, |s| crate::ui::script::game_seconds(s.game().clock()));
    let mut known = r.scene.as_ref().map_or_else(Default::default, |s| {
        let people = table::people(&s.session);
        let here: Vec<u8> = people.iter().filter_map(|p| p.player).collect();
        {
            let m = s.session.running();
            after::known_of_s4(with_figures(m, standing(m, &table::names(&s.session, &people), &here, false)), seen)
        }
    });
    // (a map's own script decides without anybody being out)
    for c in known.players.iter_mut().filter(|c| c.here) {
        c.won = res.won;
    }
    let replay = after::recording(r);
    // a script names a text of the game
    let said = res.message.as_deref().and_then(|name| Some(r.scene.as_ref()?.ui.texts_ref()?.by_name(name)?.to_owned()));
    Outcome {
        won: Some(res.won),
        title: res.title.clone(),
        text: said.unwrap_or_default(),
        seconds: seconds.max(0) as u64,
        again: !network && can_again(r),
        picture: picture(r),
        rewatch: replay.is_some(),
        replay,
        // (a script decides without the rules of the match, and whoever has lost need not wait for the others)
        decided: known.decided.or(res.decided),
        ..known
    }
}

/// From a match back to the pages.
pub fn back(r: &mut Running, outcome: Option<Outcome>) -> Result<()> {
    let mission = r.mission.take();
    if let (Some((m, false)), Some(o)) = (&mission, &outcome)
        && o.won == Some(true)
    {
        won(m, Some(o.seconds as u32));
    }
    open(r)?;
    let onward = r.onward.take();
    let (bench, Some(home)) = (r.bench.take(), r.home.as_mut()) else { return Ok(()) };
    if let (Some(way @ (Way::Next | Way::Again)), Some((m, _))) = (onward, &mission) {
        home.after_lesson(m.clone(), way == Way::Next);
        return Ok(());
    }
    if onward == Some(Way::Again) && bench.is_none() {
        home.again();
        return Ok(());
    }
    match (bench, outcome) {
        // its map was tried
        (Some(b), _) => home.put_bench(b),
        (None, Some(o)) => home.result(o, mission.map(|m| m.0)),
        _ => {}
    }
    Ok(())
}

fn screenshot(r: &mut Running) {
    let Some(mut h) = r.home.take() else { return };
    let path = crate::paths::screenshot();
    let size = (r.config.width, r.config.height);
    let (gpu, format) = (r.gpu.clone(), r.format);
    let done = crate::shot::render_to_png(&gpu, format, size, &path, |view, w, x| {
        crate::draw_match(r, view);
        h.render(&gpu, view, (w, x));
    });
    h.notify(&match done {
        Ok(()) => tr!("screenshot-saved", file = path.display().to_string().as_str()),
        Err(e) => tr!("screenshot-failed", error = format!("{e:#}").as_str()),
    });
    r.home = Some(h);
}

#[cfg(test)]
mod tests {
    use super::per_minute;

    /// Two searches once had two answers: the pages showed Settlers IV, and a match read Settlers III.
    #[test]
    fn a_match_reads_the_folder_that_is_shown() {
        super::use_folders();
        assert_eq!(wusel_formats::install::find(), wusel_match::files::folder(wusel_match::GameId::S4));
    }

    #[test]
    fn goods_per_minute() {
        // ten every minute, then nothing, and a last number in the middle of a minute
        let made = [(0, 0), (60, 10), (120, 20), (180, 30), (240, 30), (300, 30), (330, 40)];
        assert_eq!(per_minute(&made), [(0, 0), (60, 10), (120, 10), (180, 10), (240, 5), (300, 0), (330, 4)]);
        assert!(per_minute(&[]).is_empty());
        assert_eq!(per_minute(&[(17, 3)]), [(17, 0)]);
    }
}
