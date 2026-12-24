// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages with the settings over a match that runs: whoever changes something sees it at
//! once behind them, and on closing them is back where they were. A match alone waits
//! meanwhile, one with others in the network goes on.

use super::{Act, Home, Prepared, window};
use crate::session::Session;
use crate::table::Seat;
use crate::{Args, Running, options, signals};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};

pub struct Over {
    /// Read in a thread: until it is there the match goes on.
    coming: Option<Receiver<Prepared>>,
    home: Option<Box<Home>>,
    /// The last movement of the mouse over them.
    mouse: Option<WindowEvent>,
    /// The keys like Shift that are held, if that changed.
    held: Option<WindowEvent>,
    /// They only ask whether this player gives up.
    asks: Option<u8>,
}

/// Player `player` wants to give up: are they sure?
pub(crate) fn ask_give_up(r: &mut Running, player: u8) {
    open(r);
    if let Some(o) = r.over.as_mut().filter(|o| o.home.is_none()) {
        o.asks = Some(player);
    }
}

fn session(r: &mut Running) -> Option<&mut Session> {
    // (beside a scene the table has none of its own)
    match r.table.as_mut() {
        Some(t) => Some(&mut t.session),
        None => r.scene.as_mut().map(|sc| &mut sc.session),
    }
}

/// Who at this screen can give up, by name.
fn may_give_up(r: &mut Running) -> Vec<(u8, String)> {
    let tables = [r.table.as_ref(), r.beside.as_ref().map(|b| &b.play)];
    let seats: Vec<_> = tables.into_iter().flatten().flat_map(|t| t.seats.clone()).collect();
    session(r).map_or(Vec::new(), |s| givers(s, &seats))
}

/// Who at this screen can give up in this match, by name.
pub(super) fn givers(session: &Session, seats: &[Seat]) -> Vec<(u8, String)> {
    if session.is_replay() || options::campaign() {
        return Vec::new();
    }
    let mut names = crate::table::names(session, seats);
    let players = session.local_players();
    let able = players.into_iter().filter(|p| session.running().giving_up(*p).is_some());
    able.map(|p| (p, names.remove(&p).unwrap_or_else(|| tr!("player-number", n = u32::from(p))))).collect()
}

fn give_up(r: &mut Running, player: u8) {
    let Some(session) = session(r) else { return };
    if let Some(order) = session.running().giving_up(player) {
        session.command(player, order);
    }
}

/// Somebody in the match asked for them.
pub(crate) fn open(r: &mut Running) {
    if !ask(r) {
        return;
    }
    let text = tr!("settings-coming");
    if let Some(t) = r.table.as_mut() {
        t.message(&text);
    } else if let Some(sc) = r.scene.as_mut() {
        sc.ui.push_state(text);
    }
}

/// They no longer come.
fn unsay(r: &mut Running) {
    let text = tr!("settings-coming");
    for t in [r.table.as_mut(), r.beside.as_mut().map(|b| &mut b.play)].into_iter().flatten() {
        t.take_back(&text);
    }
    for sc in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)) {
        sc.ui.take_state(&text);
    }
}

/// The same for whoever says it themselves. False: they are open or will be soon.
pub(crate) fn ask(r: &mut Running) -> bool {
    if r.over.is_some() {
        return false;
    }
    signals::set_people(r.table.as_ref().map(|t| t.mates()).or(r.scene.as_ref().map(|s| s.mates())).unwrap_or_default());
    let (to, from) = channel();
    let size = (r.config.width, r.config.height);
    std::thread::spawn(move || to.send(Home::prepare_settings(size)));
    r.over = Some(Over { coming: Some(from), home: None, mouse: None, held: None, asks: None });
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
    let ready = match o.coming.as_ref().map(Receiver::try_recv) {
        Some(Ok(ready)) => ready,
        Some(Err(TryRecvError::Disconnected)) => {
            r.over = None;
            return unsay(r);
        }
        _ => return,
    };
    o.coming = None;
    unsay(r);
    let size = (r.config.width, r.config.height);
    let givers = may_give_up(r);
    match Home::with(&r.gpu, r.format, size, false, ready) {
        Ok(mut home) => {
            home.menu.world.may_give_up = givers;
            home.over_match();
            if let Some(o) = r.over.as_mut() {
                if let Some(player) = o.asks {
                    home.ask_give_up(player);
                }
                o.home = Some(Box::new(home));
            }
            let_go(r);
        }
        Err(e) => {
            log::warn!("no settings: {e:#}");
            r.over = None;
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
    let Some(mut home) = r.over.as_mut().and_then(|o| o.home.take()) else { return Vec::new() };
    let acts = home.frame(dt.min(1.0), size);
    // whoever came for the question has his answer
    let answered = r.over.as_ref().is_some_and(|o| o.asks.is_some()) && home.menu.asking().is_none();
    let done = home.is_done() || answered || acts.iter().any(|a| matches!(a, Act::GiveUp(_)));
    // the client does what they ask for in the place where it knows them
    let menu = r.home.replace(*home);
    for a in acts {
        match a {
            Act::Display | Act::Fullscreen | Act::ChooseFolder(_) | Act::Screenshot | Act::Pointer(..) | Act::Quit => window::act(r, args, el, a),
            Act::GiveUp(player) => give_up(r, player),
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
