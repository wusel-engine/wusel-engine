// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages in the window: their events and frames, from there into a match
//! and back.

use super::{Act, Begin, Home, Mission, won};
use crate::menu::MenuAction;
use crate::session::Session;
use crate::{Args, Running, computers, goal, launch, online, options, platform, replay, savegame, settings, split, table, upscale};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use wusel_match::{GameId, Match, chronicle::{Number, Work}, files, race::Team};
use wusel_menu::world::{Course, Line, Outcome, Score};

/// The folders of the games as the player has chosen them. Once, at start.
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
            home.render(&r.gpu, &frame.texture.create_view(&Default::default()), size);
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
}

pub(crate) fn act(r: &mut Running, args: &Args, el: &ActiveEventLoop, a: Act) {
    let since = std::time::Instant::now();
    let opens = matches!(a, Act::Begin(_) | Act::Watch(_) | Act::Load(_))
        || matches!(a, Act::Platform(MenuAction::Watch(_) | MenuAction::Load(_) | MenuAction::Launch(_)));
    #[cfg(target_os = "android")]
    let _busy = opens.then(crate::android::Busy::new);
    let done = match a {
        Act::Begin(b) => begin(r, args.zoom, *b),
        Act::Watch(path) | Act::Platform(MenuAction::Watch(path)) => watch(r, args, &path),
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
        Act::GiveUp(_) | Act::ToReplay | Act::Ended { .. } | Act::Cheats(_) | Act::Trick { .. } | Act::SaveMatch(_) | Act::Away(_) => Ok(()),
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
    replay::set_trial(trial);
    if mission.is_none() && !trial {
        crate::my_start::give(&mut session);
    }
    crate::pictures::begin(super::look::host(), &session.running().games());
    (r.bar, r.behind, r.people) = (None, None, seats.clone());
    r.waiting.clear();
    r.after = Default::default();
    super::cheating::forget(&mut r.debug);
    r.asides.clear();
    if table::wanted(&session, &seats) {
        let mut t = table::Play::new(&r.gpu, r.format, session, texture_set, &title, seats)?;
        t.mission = mission.as_ref().map(|m| (m.campaign.clone(), m.id.clone()));
        t.attach();
        r.views.clear();
        (r.table, r.scene, r.beside) = (Some(t), None, None);
        r.over = None;
    } else {
        let split::Screen { mut scene, views, mut beside, bar } =
            split::Screen::open(&r.gpu, r.format, session, texture_set, map.as_deref(), zoom, &seats, upscale::factor(r.config.height) > 1.0)?.named(&title);
        if let Some(b) = &mut beside {
            b.attach(&mut scene);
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

fn watch(r: &mut Running, args: &Args, path: &Path) -> Result<()> {
    let seats = r.home.as_ref().map(Home::watchers).unwrap_or_default();
    begin(r, args.zoom, watched(path, seats)?)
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
    let (seats, texture_set) = (table::seats_of(&saved), saved.texture_set);
    let session = Session::loaded(saved, seats[0].player.unwrap_or(1));
    Begin { session, texture_set, title: savegame::display_name(path), map: None, seats, mission: None, trial: false }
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

/// How everybody has done: tables, and the same in the course of the match. `seen`: whose
/// numbers the reader may know.
pub(crate) fn numbers(m: &Match, names: &BTreeMap<u8, String>, seen: impl Fn(u8) -> bool) -> (Vec<Score>, Vec<Course>) {
    let title = |n: Number| match n {
        Number::Land => tr!("flow-stat-land"),
        Number::Buildings => tr!("flow-stat-buildings"),
        Number::Settlers => tr!("flow-stat-settlers"),
        Number::Soldiers => tr!("flow-stat-soldiers"),
        Number::Goods => tr!("flow-stat-goods"),
        Number::Gold => tr!("flow-stat-gold"),
        Number::Beaten => tr!("flow-stat-beaten"),
    };
    let occupation = |w: Work| match w {
        Work::Carriers => tr!("flow-stat-carriers"),
        Work::Workers => tr!("flow-stat-workers"),
        Work::Specialists => tr!("flow-stat-specialists"),
        Work::Priests => tr!("flow-stat-priests"),
        Work::Swordsmen => tr!("flow-stat-swordsmen"),
        Work::Archers => tr!("flow-stat-archers"),
        Work::OtherSoldiers => tr!("flow-stat-other-soldiers"),
    };
    let name = |p: u8| {
        let own = || m.computer(p).map_or_else(|| tr!("net-player", player = u32::from(p)), |c| computers::name(&c));
        names.get(&p).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(own)
    };
    let mut who: Vec<(u8, String, u8)> = (1..=m.players()).filter(|p| m.plays(*p)).map(|p| (p, name(p), m.color(p))).collect();
    // (computer players of one kind are told apart by their number)
    let all: Vec<String> = who.iter().map(|w| w.1.clone()).collect();
    for w in who.iter_mut().filter(|w| all.iter().filter(|n| **n == w.1).count() > 1) {
        w.1 = format!("{} {}", w.1, w.0);
    }
    let playing = who.len();
    who.retain(|w| seen(w.0));
    let (now, end) = (m.samples(), m.seconds() as u32);
    let of = |p: u8, n: Number| now.get(usize::from(p) - 1).map_or(0, |s| s[n as usize]);
    let row = |(p, name, color): &(u8, String, u8)| (*p, name.clone(), *color, Number::ALL.map(|n| of(*p, n).to_string()).to_vec());
    let mut tables = vec![Score { name: tr!("flow-stat-all"), columns: Number::ALL.map(title).to_vec(), rows: who.iter().map(row).collect() }];
    // (players of the other games have none in a match of several)
    let people = m.people_by_work();
    // (two of them: the last columns of a wide one are left out where there is little room)
    for (name, works) in [(tr!("flow-stat-people"), 0..Work::Swordsmen as usize), (tr!("flow-stat-arms"), Work::Swordsmen as usize..Work::ALL.len())] {
        let row = |(p, name, color): &(u8, String, u8)| {
            let all = people.get(usize::from(*p) - 1).copied().flatten()?;
            Some((*p, name.clone(), *color, all[works.clone()].iter().map(u32::to_string).collect()))
        };
        let rows: Vec<_> = who.iter().filter_map(row).collect();
        if !rows.is_empty() {
            tables.push(Score { name, columns: Work::ALL[works].iter().map(|w| occupation(*w)).collect(), rows });
        }
    }
    let course = |n: Number| {
        let line = |who: &(u8, String, u8)| {
            let before = m.chronicle().curve(who.0, n).map(|(minute, v)| (minute * 60, v)).filter(|p| p.0 < end);
            Line { who: who.clone(), points: before.chain([(end, of(who.0, n))]).collect() }
        };
        Course { name: title(n), shares: false, lines: who.iter().map(line).collect() }
    };
    let mut courses = Vec::new();
    for n in Number::ALL {
        let c = course(n);
        let more = match n {
            // (a share tells how much the others have)
            Number::Land if who.len() == playing && playing > 1 => Some(Course { name: tr!("flow-stat-share"), shares: true, ..c.clone() }),
            Number::Goods => {
                let lines = c.lines.iter().map(|l| Line { who: l.who.clone(), points: per_minute(&l.points) }).collect();
                Some(Course { name: tr!("flow-stat-rate"), shares: false, lines })
            }
            _ => None,
        };
        courses.extend([Some(c), more].into_iter().flatten());
    }
    // (where nobody has any there is nothing to see)
    courses.retain(|c| c.lines.iter().flat_map(|l| &l.points).any(|p| p.1 > 0));
    (of_goal(m, &who, seen).into_iter().chain(tables).collect(), courses)
}

/// How far everybody was with the goal of the match, the best first, if it had one of its own.
/// (The number of a team tells something about everybody in it.)
fn of_goal(m: &Match, who: &[(u8, String, u8)], seen: impl Fn(u8) -> bool) -> Option<Score> {
    let race = m.race().filter(|r| !r.teams.is_empty())?;
    let of_team = |t: &Team| {
        let number = goal::number(race, t);
        let row = move |(p, name, color): &(u8, String, u8)| (*p, name.clone(), *color, vec![number.clone()]);
        let own = t.players.iter().filter_map(|p| who.iter().find(|w| w.0 == *p));
        own.map(row).collect::<Vec<_>>()
    };
    let rows = race.teams.iter().filter(|t| t.players.iter().all(|p| seen(*p))).flat_map(of_team).collect();
    Some(Score { name: goal::title(race.goal), columns: vec![goal::counted(race.goal)], rows })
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
    Some(Outcome { again: !t.session.is_multiplayer(), ..after(m, &table::names(&t.session, &t.seats), t.title().into(), won, seen) })
}

/// Whether somebody who leaves the match may know another player's numbers. The others of a network
/// match may play on, and some matches keep the numbers secret until the end.
fn may_know(m: &Match, network: bool, player: u8, other: u8) -> bool {
    !network || m.shows_statistics(player, other)
}

/// How a match has ended. `seen`: whose numbers the reader may know.
pub(super) fn after(m: &Match, names: &BTreeMap<u8, String>, title: String, won: bool, seen: impl Fn(u8) -> bool) -> Outcome {
    let (tables, courses) = numbers(m, names, seen);
    Outcome { won: Some(won), title, seconds: m.seconds(), tables, courses, cheated: m.cheats().used(), ..Outcome::default() }
}

/// The same from Settlers IV.
pub fn outcome_s4(r: &Running, res: &launch::GameResult) -> Outcome {
    let seen = |p| r.scene.as_ref().is_none_or(|s| may_know(s.session.running(), s.session.is_multiplayer(), s.player, p));
    outcome_s4_for(r, res, seen)
}

pub(super) fn outcome_s4_for(r: &Running, res: &launch::GameResult, seen: impl Fn(u8) -> bool) -> Outcome {
    let network = r.scene.as_ref().is_some_and(|s| s.session.is_multiplayer());
    let seconds = r.scene.as_ref().map_or(0, |s| crate::ui::script::game_seconds(s.game().clock()));
    let (tables, courses) = r.scene.as_ref().map_or_else(Default::default, |s| {
        let m = s.session.running();
        numbers(m, &table::names(&s.session, &table::people(&s.session)), seen)
    });
    // a script names a text of the game
    let said = res.message.as_deref().and_then(|name| Some(r.scene.as_ref()?.ui.texts_ref()?.by_name(name)?.to_owned()));
    Outcome {
        won: Some(res.won),
        title: res.title.clone(),
        text: said.unwrap_or_default(),
        seconds: seconds.max(0) as u64,
        tables,
        courses,
        cheated: r.scene.as_ref().is_some_and(|s| s.session.running().cheats().used()),
        again: !network,
        ..Outcome::default()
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
    let (bench, Some(home)) = (r.bench.take(), r.home.as_mut()) else { return Ok(()) };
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

    #[test]
    fn goods_per_minute() {
        // ten every minute, then nothing, and a last number in the middle of a minute
        let made = [(0, 0), (60, 10), (120, 20), (180, 30), (240, 30), (300, 30), (330, 40)];
        assert_eq!(per_minute(&made), [(0, 0), (60, 10), (120, 10), (180, 10), (240, 5), (300, 0), (330, 4)]);
        assert!(per_minute(&[]).is_empty());
        assert_eq!(per_minute(&[(17, 3)]), [(17, 0)]);
    }
}
