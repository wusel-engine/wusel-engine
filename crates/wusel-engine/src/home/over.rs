// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages over a match that runs: the settings, where whoever changes something sees it at
//! once behind them, and how the match stands. On closing them people are back where they were.
//! A match alone waits meanwhile, one with others in the network goes on.

use super::{Act, Home, Prepared, window};
use crate::session::Session;
use crate::{Args, Running, options, signals};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use wusel_menu::world::Outcome;

/// What they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shows {
    Settings,
    /// Only at a table; Settlers IV has its own.
    Statistics,
}

impl Shows {
    pub(crate) fn coming(self) -> String {
        match self {
            Shows::Settings => tr!("settings-coming"),
            Shows::Statistics => tr!("statistics-coming"),
        }
    }
}

pub struct Over {
    shows: Shows,
    /// The second of the match its numbers are from.
    second: u64,
    /// Read in a thread: until it is there the match goes on.
    coming: Option<Receiver<Prepared>>,
    home: Option<Box<Home>>,
    /// The last movement of the mouse over them.
    mouse: Option<WindowEvent>,
    /// The keys like Shift that are held, if that changed.
    held: Option<WindowEvent>,
}

/// Somebody in the match asked for them.
pub(crate) fn open(r: &mut Running, shows: Shows) {
    if !ask(r, shows) {
        return;
    }
    let text = shows.coming();
    if let Some(t) = r.table.as_mut() {
        t.message(&text);
    } else if let Some(sc) = r.scene.as_mut() {
        sc.ui.push_state(text);
    }
}

/// They no longer come.
fn unsay(r: &mut Running, shows: Shows) {
    let text = shows.coming();
    for t in [r.table.as_mut(), r.beside.as_mut().map(|b| &mut b.play)].into_iter().flatten() {
        t.take_back(&text);
    }
    for sc in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)) {
        sc.ui.take_state(&text);
    }
}

/// The same for whoever says it themselves. False: they are open or will be soon.
pub(crate) fn ask(r: &mut Running, shows: Shows) -> bool {
    if r.over.is_some() {
        return false;
    }
    signals::set_people(r.table.as_ref().map(|t| t.mates()).or(r.scene.as_ref().map(|s| s.mates())).unwrap_or_default());
    let (to, from) = channel();
    let size = (r.config.width, r.config.height);
    std::thread::spawn(move || to.send(Home::prepare_settings(size)));
    r.over = Some(Over { shows, second: 0, coming: Some(from), home: None, mouse: None, held: None });
    true
}

/// They are there, and all events are theirs.
pub(crate) fn is_open(r: &Running) -> bool {
    (r.table.is_some() || r.scene.is_some()) && pages(r).is_some()
}

pub(crate) fn pages(r: &Running) -> Option<&Home> {
    r.over.as_ref()?.home.as_deref()
}

pub(crate) fn pages_mut(r: &mut Running) -> Option<&mut Home> {
    r.over.as_mut()?.home.as_deref_mut()
}

/// Before each frame of a match: what was read may be there now.
pub(crate) fn look(r: &mut Running) {
    let Some(o) = r.over.as_mut() else { return };
    if r.table.is_none() && r.scene.is_none() {
        r.over = None;
        return;
    }
    let shows = o.shows;
    let ready = match o.coming.as_ref().map(Receiver::try_recv) {
        Some(Ok(ready)) => ready,
        Some(Err(TryRecvError::Disconnected)) => {
            r.over = None;
            return unsay(r, shows);
        }
        _ => return,
    };
    o.coming = None;
    unsay(r, shows);
    let size = (r.config.width, r.config.height);
    match Home::with(&r.gpu, r.format, size, false, ready) {
        Ok(mut home) => {
            let standing = if shows == Shows::Statistics { standing(r) } else { None };
            if let Some(o) = r.over.as_mut() {
                o.second = standing.as_ref().map_or(0, |s| s.seconds);
                home.over_match(standing);
                o.home = Some(Box::new(home));
            }
            let_go(r);
        }
        Err(e) => {
            log::warn!("no pages over the match: {e:#}");
            r.over = None;
        }
    }
}

/// How the match at the table stands now.
fn standing(r: &Running) -> Option<Outcome> {
    let table = r.table.as_ref().or(r.beside.as_ref().map(|b| &b.play))?;
    Some(window::standing(session(r)?, &table.seats, table.title()))
}

/// Beside a scene the table has none of its own.
fn session(r: &Running) -> Option<&Session> {
    r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session))
}

/// The numbers go on with a match that does not wait.
fn follow(r: &mut Running) {
    let Some(o) = r.over.as_ref().filter(|o| o.shows == Shows::Statistics && o.home.is_some()) else { return };
    if session(r).is_none_or(|s| s.running().seconds() == o.second) {
        return;
    }
    let standing = standing(r);
    if let (Some(s), Some(o)) = (standing, r.over.as_mut()) {
        o.second = s.seconds;
        if let Some(home) = o.home.as_deref_mut() {
            home.stands(s);
        }
    }
}

/// Nothing in the match stays pressed, and it hears nothing until they close.
fn let_go(r: &mut Running) {
    let away = WindowEvent::Focused(false);
    if let Some(t) = r.table.as_mut() {
        t.window_event(&away);
    }
    if let Some(b) = r.beside.as_mut() {
        b.play.window_event(&away);
    }
    (r.drag, r.press, r.right) = (None, None, None);
    r.begun.clear();
    r.touch.let_go();
    if let Some(sc) = r.scene.as_mut() {
        sc.mil.drag_box = None;
    }
    for v in &mut r.views {
        (v.input.drag, v.input.press, v.input.right) = (None, None, None);
        v.input.begun.clear();
        v.scene.mil.drag_box = None;
    }
}

/// What the controllers did in the match until now was not for it.
fn drop_input(r: &mut Running) {
    let tables = [r.table.as_mut(), r.beside.as_mut().map(|b| &mut b.play)];
    for devices in tables.into_iter().flatten().filter_map(crate::table::Play::devices) {
        devices.poll();
    }
    #[cfg(not(target_os = "android"))]
    if r.scene.is_some() {
        r.pad.drop_input();
    }
}

/// The volumes of Settlers IV; a table reads them itself.
fn listen(r: &mut Running) {
    let Some(sc) = r.scene.as_mut() else { return };
    let levels = crate::settings::get().audio(sc.audio.settings);
    if levels != sc.audio.settings {
        sc.audio.set_settings(levels);
    }
}

/// What the match has to know of the time they were open.
fn close(r: &mut Running) -> Vec<WindowEvent> {
    drop_input(r);
    listen(r);
    let Some(over) = r.over.take() else { return Vec::new() };
    let back = WindowEvent::Focused(true);
    if let Some(t) = r.table.as_mut() {
        t.window_event(&back);
    }
    if let Some(b) = r.beside.as_mut() {
        b.play.window_event(&back);
    }
    // (the next click is where the mouse is now, not where it was before)
    over.held.into_iter().chain(over.mouse).collect()
}

/// What comes back is for the match: they are closed now.
pub(crate) fn event(r: &mut Running, args: &Args, el: &ActiveEventLoop, event: WindowEvent) -> Vec<WindowEvent> {
    match (&event, r.over.as_mut()) {
        (WindowEvent::CursorMoved { .. }, Some(o)) => o.mouse = Some(event.clone()),
        (WindowEvent::ModifiersChanged(_), Some(o)) => o.held = Some(event.clone()),
        _ => {}
    }
    let Some(home) = pages_mut(r) else { return Vec::new() };
    home.window_event(&event);
    match event {
        WindowEvent::CloseRequested => crate::request_exit(r, el),
        WindowEvent::Focused(true) => home.returned(),
        WindowEvent::ScaleFactorChanged { .. } => window::measure(&r.window),
        WindowEvent::Resized(s) => {
            if let Some(t) = r.table.as_mut() {
                t.window_event(&event);
            }
            crate::resized(r, s);
        }
        WindowEvent::KeyboardInput { event, .. }
            if event.physical_key == PhysicalKey::Code(KeyCode::F11)
                && event.state == ElementState::Pressed
                && !event.repeat
                && options::on("fullscreen_key") =>
        {
            crate::toggle_fullscreen(r);
        }
        WindowEvent::RedrawRequested => {
            let Some(frame) = crate::next_frame(r) else { return Vec::new() };
            let missed = step(r, args, el);
            r.window.request_redraw();
            if r.table.is_none() && r.scene.is_none() {
                return Vec::new(); // the match ended meanwhile
            }
            let size = (r.config.width, r.config.height);
            let view = frame.texture.create_view(&Default::default());
            crate::draw_match(r, &view);
            if let Some(home) = r.over.as_mut().and_then(|o| o.home.as_deref_mut()) {
                home.render(&r.gpu, &view, size);
            }
            crate::show(r, frame);
            return missed;
        }
        _ => r.window.request_redraw(),
    }
    Vec::new()
}

/// Without a picture nothing asks for the next step. What comes back: see [`event`].
pub(crate) fn step(r: &mut Running, args: &Args, el: &ActiveEventLoop) -> Vec<WindowEvent> {
    let now = Instant::now();
    let dt = (now - r.last_frame).as_secs_f32();
    r.last_frame = now;
    let size = (r.config.width, r.config.height);
    if let Some(t) = r.table.as_mut().filter(|t| t.session.is_multiplayer()) {
        t.advance(dt * 1000.0);
    }
    if r.scene.as_ref().is_some_and(|sc| sc.session.is_multiplayer()) {
        crate::advance_scene(r, dt * 1000.0);
        if crate::game_housekeeping(r, el) {
            r.over = None;
            return Vec::new();
        }
    }
    drop_input(r);
    window::follow(r);
    follow(r);
    let Some(mut home) = r.over.as_mut().and_then(|o| o.home.take()) else { return Vec::new() };
    let acts = home.frame(dt.min(1.0), size);
    let done = home.is_done();
    // the client does what they ask for in the place where it knows them
    let menu = r.home.replace(*home);
    for a in acts {
        match a {
            Act::Display | Act::Fullscreen | Act::ChooseFolder(_) | Act::Screenshot | Act::Pointer(..) | Act::Quit => window::act(r, args, el, a),
            // (into another match only from the menu)
            _ => {}
        }
    }
    let home = std::mem::replace(&mut r.home, menu);
    match (&mut r.over, home) {
        (Some(o), Some(home)) if !done => {
            o.home = Some(Box::new(home));
            listen(r);
            Vec::new()
        }
        _ => close(r),
    }
}
