// SPDX-License-Identifier: GPL-3.0-or-later

//! The way to the pages, from a match or when the program starts. What they show is
//! read and drawn in a thread, which takes seconds on a phone, and the window goes on to answer the
//! system meanwhile. It is never black.
//!
//! Out of a match there is one step only: its last picture fades from the pages, which are there at
//! once with what was behind them before ([`super::shell`]). For that they are read as soon as the
//! match asks whether to leave ([`expect`]), and the match is taken down in the background. Only
//! who has to wait for longer than [`PATIENT`] is told so, before the land that will be behind the
//! pages. The program begins with a picture of its menu, or with that land.

use super::{Home, Prepared, window};
use crate::gpu::Gpu;
use crate::input::InputMode;
use crate::menu::LaunchIntent;
use crate::notice::Notice;
use crate::screens::Waiting;
use crate::split::{Beside, View};
use crate::upscale::Upscale;
use crate::{Running, launch, options, scene::Scene, table};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::event::{DeviceId, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use wusel_menu::world::Outcome;

/// The match that was left. Nobody looks into it any more.
#[derive(Default)]
pub struct Old {
    pub table: Option<table::Play>,
    pub scene: Option<Scene>,
    pub views: Vec<View>,
    pub beside: Option<Beside>,
    pub waiting: Waiting,
}

impl Old {
    /// To take a large match down takes a while: a thread does it.
    fn take_down(self) {
        let begun = Instant::now();
        let Self { table, scene, views, beside, waiting } = self;
        drop(waiting);
        beside.into_iter().map(|b| b.play).chain(table).for_each(table::Play::take_down);
        for scene in scene.into_iter().chain(views.into_iter().map(|v| v.scene)) {
            // (what belongs to the window, the sound first, goes here)
            match scene.into_parts() {
                Ok((session, parts)) => {
                    session.take_down();
                    in_background(parts);
                }
                Err(e) => log::warn!("{e:#}"),
            }
        }
        log::info!("the match is taken down, {:?} of it here", begun.elapsed());
    }
}

/// Its memory is given back there.
pub(crate) fn in_background<T: Send + 'static>(old: T) {
    // (without a thread it goes here)
    _ = std::thread::Builder::new().name("the old match".into()).spawn(move || drop(old));
}

/// What comes when the pages are ready.
enum To {
    /// The program has begun, maybe because a launcher asked for something.
    Begin(Option<LaunchIntent>),
    /// A match was left.
    Back(Option<launch::GameResult>, Option<Outcome>),
}

pub struct Leaving {
    /// Goes when the pages are there: to take it down takes a moment as well.
    old: Option<Old>,
    notice: Option<Notice>,
    shown: bool,
    /// Somebody has seen it.
    seen: bool,
    /// What it says after a while.
    patience: Option<String>,
    pages: Option<Receiver<Prepared>>,
    to: To,
    since: Instant,
    stepped: Instant,
}

/// What the pages of the menu show, read before anybody has left the match.
pub struct Ahead {
    pages: Receiver<Prepared>,
    /// For a window of this size, and with these options ([`options::version`]). (Savegames come
    /// along later, see `Home::look_saves`.)
    of: ((u32, u32), u32),
}

/// What lies over the picture behind a text.
const AT_FIRST: [u8; 4] = [10, 16, 21, 70];
/// So long nobody is told that the menu is still coming: they see the match as they left it.
const PATIENT: Duration = Duration::from_millis(400);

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
    first_picture_of(&r.gpu, r.format, (r.config.width, r.config.height))
}

/// Whether the first page is that of our own menu, with its own picture.
fn is_our_menu() -> bool {
    super::look::form() == super::look::VILLAGE && crate::settings::first_launch_done()
}

fn first_picture_of(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Option<Upscale> {
    if !is_our_menu() {
        return still_picture(gpu, format, size);
    }
    let (w, h, rgba) = wusel_skin_village::from_afar(size, super::folders::phone())?;
    let mut picture = Upscale::new(gpu, format);
    picture.show(gpu, (w, h), &rgba);
    Some(picture)
}

/// The land for [`still_picture`], read while the window opens: nobody waits for it then.
static LAND: Mutex<Option<JoinHandle<Option<(u32, u32, Vec<u8>)>>>> = Mutex::new(None);

/// The program begins with its pages.
pub(crate) fn read_ahead() {
    if options::on("menu_match") && !is_our_menu() && !super::look::drawn() && !crate::setup::wanted() {
        *LAND.lock().unwrap_or_else(PoisonError::into_inner) = Some(std::thread::spawn(wusel_menu::choice::land));
    }
}

/// What is behind the pages until there is a match: land that we have drawn. `None`: nobody wants one there.
pub(super) fn still_picture(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Option<Upscale> {
    // (our menus for the games have a dark ground there, in their own colour)
    if !options::on("menu_match") || super::look::form() == 0 && super::look::drawn() {
        return None;
    }
    let read = LAND.lock().unwrap_or_else(PoisonError::into_inner).take();
    let land = read.and_then(|t| t.join().ok()).unwrap_or_else(wusel_menu::choice::land)?;
    let (w, h, rgba) = wusel_ui::files::cut_pixels(&land, size);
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
    super::after::forget(&mut r.after, &mut r.choice);
    super::cheating::forget(&mut r.debug);
    let last = last_picture(r, &mut old).map(|p| (p, [0; 4]));
    wait(r, old, false, To::Back(result, outcome), last);
    let of = as_now(r);
    let ahead = r.ahead.take().filter(|a| a.of == of).map(|a| a.pages);
    // the host's shared options end with its game
    options::set_session_rules(None);
    options::set_campaign(None);
    options::lend(None);
    if let Some(l) = r.leaving.as_mut() {
        l.patience = Some(tr!("leaving-match"));
        // (from now on every moment counts)
        l.pages = Some(ahead.unwrap_or_else(|| prepare(of.0, None)));
    }
}

fn as_now(r: &Running) -> ((u32, u32), u32) {
    ((r.config.width, r.config.height), options::version())
}

/// Every frame of a match: when somebody is asked whether to leave it, the pages are read already
/// now. (Nothing is kept for whoever stays.)
pub(crate) fn expect(r: &mut Running) {
    let asked = r.scene.as_ref().is_some_and(|s| s.ui.asks_to_leave()) || super::over::asks_to_leave(r);
    if !asked {
        r.ahead = None;
        return;
    }
    let of = as_now(r);
    if r.leaving.is_none() && r.ahead.as_ref().is_none_or(|a| a.of != of) {
        r.ahead = Some(Ahead { pages: prepare(of.0, None), of });
    }
}

/// The program begins: its name, until the menu is ready.
pub(crate) fn start(r: &mut Running, intent: Option<LaunchIntent>) {
    let first = first_picture(r).map(|p| (p, AT_FIRST));
    wait(r, Old::default(), true, To::Begin(intent), first);
}

/// `named`: with the name of the program. `behind`: what is seen behind it, and what lies over that.
fn wait(r: &mut Running, old: Old, named: bool, to: To, behind: Option<(Upscale, [u8; 4])>) {
    // (what is drawn in the thread depends on it)
    window::measure(&r.window);
    let notice = Notice::new(&r.gpu, r.format, Vec::new()).map(|n| if named { n.with_name() } else { n });
    let mut notice = notice.inspect_err(|e| log::warn!("no notice: {e:#}")).ok();
    if let Some(n) = &mut notice {
        n.ground = super::BEHIND;
        n.behind = behind;
    }
    let now = Instant::now();
    r.leaving = Some(Leaving { old: Some(old), notice, shown: false, seen: false, patience: None, pages: None, to, since: now, stepped: now });
    r.window.request_redraw();
}

/// Read and draw what the pages show, beside the window. Not before it has its picture: a phone
/// is busy enough with that.
/// `begins`: the program does, on this card, and nobody has asked for something else.
fn prepare(size: (u32, u32), begins: Option<Gpu>) -> Receiver<Prepared> {
    let (to, from) = channel();
    std::thread::spawn(move || {
        to.send(match begins {
            Some(gpu) => Home::prepare_first(&gpu, size).with_newest(),
            None => Home::prepare(size),
        })
    });
    from
}

pub(crate) fn event(r: &mut Running, el: &ActiveEventLoop, event: WindowEvent) {
    match event {
        WindowEvent::CloseRequested => crate::request_exit(r, el),
        WindowEvent::Resized(s) => {
            crate::resized(r, s);
            cut_anew(r);
            r.window.request_redraw();
        }
        WindowEvent::RedrawRequested => {
            if let Some(frame) = crate::next_frame(r) {
                let size = (r.config.width, r.config.height);
                if let Some(n) = r.leaving.as_mut().and_then(|l| l.notice.as_mut()) {
                    n.render(&r.gpu, &frame.view, size.0, size.1);
                    crate::show(r, frame);
                    first_seen(r);
                }
            }
            step(r, el);
        }
        _ => {}
    }
}

/// The window has another shape than when its first picture was cut: that is what a desktop under Linux does with a window that
/// has just opened. The picture is cut once more, as it would only be stretched, and jump when the menu comes.
fn cut_anew(r: &mut Running) {
    let size = (r.config.width, r.config.height);
    let begins = r.leaving.as_ref().filter(|l| matches!(l.to, To::Begin(_))).and_then(|l| l.notice.as_ref()?.behind.as_ref()?.0.picture());
    if begins.is_none_or(|(_, own)| super::is_alike(own, size)) {
        return;
    }
    let behind = first_picture(r).map(|p| (p, AT_FIRST));
    if let Some(n) = r.leaving.as_mut().and_then(|l| l.notice.as_mut()) {
        n.behind = behind;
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
    if r.leaving.as_ref().is_some_and(|l| l.stepped.elapsed() > STEP) {
        step(r, el);
    }
}

/// So often somebody looks whether the pages are there.
pub(crate) const STEP: Duration = Duration::from_millis(8);

fn step(r: &mut Running, el: &ActiveEventLoop) {
    let Some(l) = r.leaving.as_mut() else { return };
    l.stepped = Instant::now();
    if l.pages.is_none() {
        if !std::mem::replace(&mut l.shown, true) {
            l.pages = Some(prepare((r.config.width, r.config.height), matches!(l.to, To::Begin(None)).then(|| r.gpu.clone())));
            return r.window.request_redraw();
        }
        return finish(r, el, None);
    }
    match l.pages.as_ref().map(Receiver::try_recv) {
        Some(Err(TryRecvError::Empty)) => be_patient(r),
        Some(Ok(pages)) => finish(r, el, Some(pages)),
        // (the thread has failed: then here, with an error that is seen)
        Some(Err(TryRecvError::Disconnected)) | None => finish(r, el, None),
    }
}

/// Whoever waits for longer is told so, before what will be behind the pages.
fn be_patient(r: &mut Running) {
    let size = (r.config.width, r.config.height);
    let Some(l) = r.leaving.as_mut().filter(|l| l.since.elapsed() > PATIENT) else { return };
    let Some(text) = l.patience.take() else { return };
    // (there is time now, and memory is needed)
    l.old.take().into_iter().for_each(Old::take_down);
    if let Some(n) = &mut l.notice {
        n.lines = vec![text];
        n.behind = first_picture_of(&r.gpu, r.format, size).map(|p| (p, AT_FIRST));
    }
    r.window.request_redraw();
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
            // (what was seen behind the name stays there until the match behind the pages has come)
            let behind = l.notice.as_mut().filter(|_| !is_our_menu()).and_then(|n| n.behind.take());
            if let (Some((picture, _)), Some(h)) = (behind, r.home.as_mut()) {
                h.begin_over(picture, (r.config.width, r.config.height));
            }
            log::info!("the menu is open after {:?}, {ready:?} of it for what it shows", l.since.elapsed());
            // (a mouse that rests since before does not say where it is, and the first click would go nowhere)
            if let (true, Some(h)) = (r.pointer_in && r.mode.mode() == InputMode::KeyboardMouse, r.home.as_mut()) {
                h.window_event(&WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: r.mouse.into() });
            }
        }
        To::Back(result, outcome) => {
            // (one device for the sound: that of the match is closed first)
            if let Some(sc) = l.old.as_mut().and_then(|o| o.scene.as_mut()) {
                sc.audio.close();
            }
            crate::show_menu(r, el, result, outcome);
            crate::updater::after_match();
            // (a film comes first: it is not followed by a picture of the match)
            if let Some(h) = r.home.as_mut().filter(|_| r.video.is_none()) {
                // (whoever has read that it takes a while has left the match behind them)
                let behind = l.notice.as_mut().filter(|_| l.patience.is_some()).and_then(|n| n.behind.take());
                behind.into_iter().for_each(|(picture, _)| h.come_from(picture));
            }
            log::info!("back in the menu after {:?}, {ready:?} of it for what it shows", l.since.elapsed());
            l.old.take().into_iter().for_each(Old::take_down);
            r.home.iter_mut().for_each(Home::read_again);
        }
    }
    r.prepared = None;
    // (the player went elsewhere in the meantime, see `suspended`)
    if let (None, Some(h)) = (&r.surface, r.home.as_mut()) {
        h.mute(true);
    }
}
