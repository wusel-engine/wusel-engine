// SPDX-License-Identifier: GPL-3.0-or-later

//! The way to the pages, from a match or when the program starts. What they show is
//! read and drawn in a thread, which takes seconds on a phone; whoever waits sees at
//! once that it worked, and the window goes on to answer the system. It is never black: the last
//! picture of the match stays behind the text and then behind the pages, darkened, until there is
//! something else; the program begins with a blurred picture of its menu, and a menu with a match
//! behind it has a blurred one of some land until that match is there.

use super::{Home, Prepared, window};
use crate::gpu::Gpu;
use crate::menu::LaunchIntent;
use crate::notice::Notice;
use crate::screens::Waiting;
use crate::split::{Beside, View};
use crate::upscale::Upscale;
use crate::{Running, launch, options, scene::Scene, table};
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
    pub waiting: Waiting,
}

/// What comes when the pages are ready.
enum To {
    /// The program has begun, maybe because a launcher asked for something.
    Begin(Option<LaunchIntent>),
    /// A match was left.
    Back(Option<launch::GameResult>, Option<Outcome>),
}

pub struct Leaving {
    /// Goes when the notice is there: to take it down takes a moment as well.
    old: Option<Old>,
    notice: Option<Notice>,
    shown: bool,
    /// Somebody has seen it.
    seen: bool,
    pages: Option<Receiver<Prepared>>,
    to: To,
    since: Instant,
    stepped: Instant,
}

/// What lies over the last picture of a match, and over that of the menu to come.
pub(super) const DARKER: [u8; 4] = [10, 16, 21, 140];
const AT_FIRST: [u8; 4] = [10, 16, 21, 70];

/// The match once more, without the pages that were over it.
fn last_picture(r: &mut Running, old: &mut Old) -> Option<Upscale> {
    r.surface.as_ref()?;
    let mut picture = Upscale::new(&r.gpu, r.format);
    let view = picture.target(&r.gpu, (r.config.width, r.config.height));
    // (it is drawn where it was)
    let swap = |r: &mut Running, old: &mut Old| {
        std::mem::swap(&mut r.table, &mut old.table);
        std::mem::swap(&mut r.scene, &mut old.scene);
        std::mem::swap(&mut r.views, &mut old.views);
        std::mem::swap(&mut r.beside, &mut old.beside);
    };
    swap(r, old);
    let there = r.table.is_some() || r.scene.is_some();
    if there {
        crate::draw_match(r, &view);
    }
    swap(r, old);
    there.then_some(picture)
}

/// The first page of our menu from far away, for the start.
fn first_picture(r: &Running) -> Option<Upscale> {
    if crate::setup::wanted() {
        return None;
    }
    let size = (r.config.width, r.config.height);
    if options::value("menu") != super::look::VILLAGE || !crate::settings::first_launch_done() {
        return still_picture(&r.gpu, r.format, size);
    }
    let (w, h, rgba) = wusel_skin_village::from_afar(size, super::folders::phone())?;
    let mut picture = Upscale::new(&r.gpu, r.format);
    picture.show(&r.gpu, (w, h), &rgba);
    Some(picture)
}

/// What is behind the pages until there is a match: land, blurred. `None`: nobody wants one there.
pub(super) fn still_picture(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Option<Upscale> {
    let (w, h, rgba) = options::on("menu_match").then(|| wusel_menu::choice::from_afar(size))??;
    let mut picture = Upscale::new(gpu, format);
    picture.show(gpu, (w, h), &rgba);
    Some(picture)
}

/// Leave `old`; the menu opens as soon as it is ready.
pub(crate) fn begin(r: &mut Running, mut old: Old, result: Option<launch::GameResult>, outcome: Option<Outcome>) {
    if let Some(t) = &mut old.table {
        t.mute(true);
    }
    r.over = None;
    r.asides.clear();
    old.waiting = std::mem::take(&mut r.waiting);
    r.after = Default::default();
    super::cheating::forget(&mut r.debug);
    let last = last_picture(r, &mut old).map(|p| (p, DARKER));
    wait(r, old, tr!("leaving-match"), To::Back(result, outcome), last);
}

/// The program begins: its name, until the menu is ready.
pub(crate) fn start(r: &mut Running, intent: Option<LaunchIntent>) {
    let first = first_picture(r).map(|p| (p, AT_FIRST));
    wait(r, Old::default(), "Wusel Engine".into(), To::Begin(intent), first);
}

/// `behind`: what is seen behind the text, and what lies over that.
fn wait(r: &mut Running, old: Old, text: String, to: To, behind: Option<(Upscale, [u8; 4])>) {
    // (what is drawn in the thread depends on it)
    window::measure(&r.window);
    let notice = Notice::new(&r.gpu, r.format, vec![text]);
    let mut notice = notice.inspect_err(|e| log::warn!("no notice: {e:#}")).ok();
    if let Some(n) = &mut notice {
        n.ground = super::BEHIND;
        n.behind = behind;
    }
    let now = Instant::now();
    r.leaving = Some(Leaving { old: Some(old), notice, shown: false, seen: false, pages: None, to, since: now, stepped: now });
    r.window.request_redraw();
}

/// Read and draw what the pages show, beside the window. Not before it has its picture: a phone
/// is busy enough with that.
/// `begins`: the program does, and nobody has asked for something else.
fn prepare(size: (u32, u32), begins: bool) -> Receiver<Prepared> {
    let (to, from) = channel();
    std::thread::spawn(move || {
        let pages = Home::prepare(size);
        to.send(if begins { pages.with_newest() } else { pages })
    });
    from
}

pub(crate) fn event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    match event {
        WindowEvent::CloseRequested => crate::request_exit(r, el),
        WindowEvent::Resized(s) => {
            crate::resized(r, s);
            r.window.request_redraw();
        }
        WindowEvent::RedrawRequested => {
            if let Some(frame) = crate::next_frame(r) {
                let size = (r.config.width, r.config.height);
                if let Some(n) = r.leaving.as_mut().and_then(|l| l.notice.as_mut()) {
                    n.render(&r.gpu, &frame.texture.create_view(&Default::default()), size.0, size.1);
                    crate::show(r, frame);
                    first_seen(r);
                }
            }
            step(r, el);
        }
        _ => {}
    }
}

fn first_seen(r: &mut Running) {
    if let Some(l) = r.leaving.as_mut().filter(|l| !l.seen) {
        l.seen = true;
        log::info!("the first picture after {:?}", l.since.elapsed());
    }
}

/// The picture stays as it is, so nothing else asks for the next step.
pub(crate) fn idle(r: &mut Running, el: &ActiveEventLoop) {
    if r.leaving.as_ref().is_some_and(|l| l.stepped.elapsed() > Duration::from_millis(40)) {
        step(r, el);
    }
}

fn step(r: &mut Running, el: &ActiveEventLoop) {
    let Some(l) = r.leaving.as_mut() else { return };
    l.stepped = Instant::now();
    if !std::mem::replace(&mut l.shown, true) {
        l.pages = Some(prepare((r.config.width, r.config.height), matches!(l.to, To::Begin(None))));
        return r.window.request_redraw();
    }
    l.old = None;
    match l.pages.as_ref().map(Receiver::try_recv) {
        Some(Err(TryRecvError::Empty)) => {}
        Some(Ok(pages)) => finish(r, el, Some(pages)),
        // (the thread has failed: then here, with an error that is seen)
        Some(Err(TryRecvError::Disconnected)) | None => finish(r, el, None),
    }
}

/// The menu at once, for whoever cannot wait.
pub(crate) fn now(r: &mut Running, el: &ActiveEventLoop) {
    let pages = r.leaving.as_ref().and_then(|l| l.pages.as_ref()?.recv().ok());
    finish(r, el, pages);
}

fn finish(r: &mut Running, el: &ActiveEventLoop, pages: Option<Prepared>) {
    let Some(mut l) = r.leaving.take() else { return };
    let ready = l.since.elapsed();
    r.prepared = pages;
    match l.to {
        To::Begin(intent) => {
            if let Err(e) = crate::first_pages(r, intent.as_ref()) {
                r.failed = Some(e);
                return el.exit();
            }
            log::info!("the menu is open after {:?}, {ready:?} of it for what it shows", l.since.elapsed());
        }
        To::Back(result, outcome) => {
            crate::show_menu(r, el, result, outcome);
            if let (Some(h), Some((picture, _))) = (r.home.as_mut(), l.notice.as_mut().and_then(|n| n.behind.take())) {
                h.come_from(picture, DARKER);
            }
            log::info!("back in the menu after {:?}, {ready:?} of it for what it shows", l.since.elapsed());
        }
    }
    r.prepared = None;
    // (the player went elsewhere in the meantime, see `suspended`)
    if let (None, Some(h)) = (&r.surface, r.home.as_mut()) {
        h.mute(true);
    }
}
