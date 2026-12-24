// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages with the settings over a match that runs: whoever changes something sees it at
//! once behind them, and on closing them is back where they were. A match alone waits
//! meanwhile, one with others goes on. Only for the games that have a table; the
//! scene of Settlers IV has its own pages.

use super::{Act, Home, Prepared, window};
use crate::{Args, Running, options};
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
}

/// Somebody at the table asked for them.
pub(crate) fn open(r: &mut Running) {
    if r.over.is_some() {
        return;
    }
    let (to, from) = channel();
    let size = (r.config.width, r.config.height);
    std::thread::spawn(move || to.send(Home::prepare_settings(size)));
    r.over = Some(Over { coming: Some(from), home: None, mouse: None });
    if let Some(t) = r.table.as_mut() {
        t.message(&tr!("settings-coming"));
    }
}

/// They are there, and all events are theirs.
pub(crate) fn is_open(r: &Running) -> bool {
    r.table.is_some() && pages(r).is_some()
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
    let Some(t) = r.table.as_mut() else {
        r.over = None;
        return;
    };
    let ready = match o.coming.as_ref().map(Receiver::try_recv) {
        Some(Ok(ready)) => ready,
        Some(Err(TryRecvError::Disconnected)) => {
            r.over = None;
            return;
        }
        _ => return,
    };
    o.coming = None;
    let size = (r.config.width, r.config.height);
    match Home::with(&r.gpu, r.format, size, false, ready) {
        Ok(mut home) => {
            home.over_match();
            // nothing stays pressed, and nothing is heard until they close
            t.window_event(&WindowEvent::Focused(false));
            o.home = Some(Box::new(home));
        }
        Err(e) => {
            log::warn!("no settings: {e:#}");
            r.over = None;
        }
    }
}

fn close(r: &mut Running) {
    let mouse = r.over.take().and_then(|o| o.mouse);
    if let Some(t) = r.table.as_mut() {
        t.window_event(&WindowEvent::Focused(true));
        // (the next click is where the mouse is now, not where it was before)
        if let Some(moved) = mouse {
            t.window_event(&moved);
        }
    }
}

pub(crate) fn event(r: &mut Running, args: &Args, el: &ActiveEventLoop, event: WindowEvent) {
    if let (WindowEvent::CursorMoved { .. }, Some(o)) = (&event, r.over.as_mut()) {
        o.mouse = Some(event.clone());
    }
    let Some(home) = pages_mut(r) else { return };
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
            let Some(frame) = crate::next_frame(r) else { return };
            step(r, args, el);
            let size = (r.config.width, r.config.height);
            let view = frame.texture.create_view(&Default::default());
            if let Some(t) = r.table.as_mut() {
                t.render(&r.gpu, &view, size);
            }
            if let Some(home) = r.over.as_mut().and_then(|o| o.home.as_deref_mut()) {
                home.render(&r.gpu, &view, size);
            }
            r.gpu.queue.present(frame);
            r.window.request_redraw();
        }
        _ => r.window.request_redraw(),
    }
}

/// Without a picture nothing asks for the next step.
pub(crate) fn step(r: &mut Running, args: &Args, el: &ActiveEventLoop) {
    let now = Instant::now();
    let dt = (now - r.last_frame).as_secs_f32();
    r.last_frame = now;
    let size = (r.config.width, r.config.height);
    if let Some(t) = r.table.as_mut() {
        if t.session.is_multiplayer() {
            t.advance(dt * 1000.0);
        }
        // (what the controllers of the table did meanwhile was not for it)
        if let Some(devices) = t.devices() {
            devices.poll();
        }
    }
    window::follow(r);
    let Some(mut home) = r.over.as_mut().and_then(|o| o.home.take()) else { return };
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
        (Some(o), Some(home)) if !done => o.home = Some(Box::new(home)),
        _ => close(r),
    }
}
