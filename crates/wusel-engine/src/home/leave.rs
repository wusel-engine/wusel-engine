// SPDX-License-Identifier: GPL-3.0-or-later

//! The way from a match back to the pages. What they show is read and drawn in a
//! thread, which takes seconds on a phone; whoever has left sees at once that it
//! worked, and the window goes on to answer the system.

use super::{Home, Prepared, window};
use crate::notice::Notice;
use crate::split::{Beside, View};
use crate::{Running, scene::Scene, spmenu, table};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use wusel_menu::world::Outcome;

/// The match that was left. Nobody looks into it any more: it is only kept until the notice is there.
#[derive(Default)]
#[allow(dead_code)]
pub struct Old {
    pub table: Option<table::Play>,
    pub scene: Option<Scene>,
    pub views: Vec<View>,
    pub beside: Option<Beside>,
}

pub struct Leaving {
    /// Goes when the notice is there: to take it down takes a moment as well.
    old: Option<Old>,
    notice: Option<Notice>,
    shown: bool,
    pages: Option<Receiver<Prepared>>,
    result: Option<spmenu::GameResult>,
    outcome: Option<Outcome>,
    since: Instant,
    stepped: Instant,
}

/// Leave `old`; the menu opens as soon as it is ready.
pub(crate) fn begin(r: &mut Running, mut old: Old, result: Option<spmenu::GameResult>, outcome: Option<Outcome>) {
    if let Some(t) = &mut old.table {
        t.mute(true);
    }
    r.over = None;
    let pages = window::wanted().then(|| {
        let (to, from) = channel();
        let size = (r.config.width, r.config.height);
        std::thread::spawn(move || to.send(Home::prepare(size)));
        from
    });
    let notice = Notice::new(&r.gpu, r.format, vec![tr!("leaving-match")]);
    let notice = notice.inspect_err(|e| log::warn!("no notice: {e:#}")).ok();
    let now = Instant::now();
    r.leaving = Some(Leaving { old: Some(old), notice, shown: false, pages, result, outcome, since: now, stepped: now });
    r.window.request_redraw();
}

pub(crate) fn event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    match event {
        WindowEvent::CloseRequested => crate::request_exit(r, el),
        WindowEvent::Resized(s) => crate::resized(r, s),
        WindowEvent::RedrawRequested => {
            if let Some(frame) = crate::next_frame(r) {
                let size = (r.config.width, r.config.height);
                if let Some(n) = r.leaving.as_mut().and_then(|l| l.notice.as_mut()) {
                    n.render(&r.gpu, &frame.texture.create_view(&Default::default()), size.0, size.1);
                    r.gpu.queue.present(frame);
                }
            }
            step(r, el);
        }
        _ => {}
    }
}

/// Without a picture of the window nothing asks for the next step.
pub(crate) fn idle(r: &mut Running, el: &ActiveEventLoop) {
    if r.leaving.as_ref().is_some_and(|l| l.stepped.elapsed() > Duration::from_millis(100)) {
        step(r, el);
    }
}

fn step(r: &mut Running, el: &ActiveEventLoop) {
    let Some(l) = r.leaving.as_mut() else { return };
    l.stepped = Instant::now();
    if !std::mem::replace(&mut l.shown, true) {
        return r.window.request_redraw();
    }
    l.old = None;
    match l.pages.as_ref().map(Receiver::try_recv) {
        Some(Err(TryRecvError::Empty)) => {
            std::thread::sleep(Duration::from_millis(10));
            r.window.request_redraw();
        }
        Some(Ok(pages)) => finish(r, el, Some(pages)),
        // (the old menu, or the thread has failed: then here, with an error that is seen)
        Some(Err(TryRecvError::Disconnected)) | None => finish(r, el, None),
    }
}

/// The menu at once, for whoever cannot wait.
pub(crate) fn now(r: &mut Running, el: &ActiveEventLoop) {
    let pages = r.leaving.as_ref().and_then(|l| l.pages.as_ref()?.recv().ok());
    finish(r, el, pages);
}

fn finish(r: &mut Running, el: &ActiveEventLoop, pages: Option<Prepared>) {
    let Some(l) = r.leaving.take() else { return };
    let ready = l.since.elapsed();
    r.prepared = pages;
    crate::show_menu(r, el, l.result, l.outcome);
    r.prepared = None;
    log::info!("back in the menu after {:?}, {ready:?} of it for what it shows", l.since.elapsed());
}
