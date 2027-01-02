// SPDX-License-Identifier: GPL-3.0-or-later

//! The page `report`: what goes along is taken when somebody presses ([`capture`]), made ready in a
//! thread, shown on the page and handed to [`crate::report`]. How it went is said on the page, or
//! wherever people are by then.

use super::{Act, Home, controls, over};
use crate::report::{self, Parts, Playing, Raw, Words, became, crashed, queue, rings};
use crate::scene::Scene;
use crate::session::Session;
use crate::{Running, options, replay, table};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use wusel_input::action::{Action, Context};
use wusel_input::bindings::Bindings;
use wusel_input::draw::Image;
use wusel_input::key::Mods;
use wusel_match::GameId;
use wusel_menu::{Ring, Written};
use wusel_menu::world::{MyReport, Report, ReportPart, ReportState, Reporting as State};
use wusel_ui::draw::Pic;
use winit::event::{ElementState, KeyEvent, WindowEvent};

/// The report that is being written.
#[derive(Default)]
pub(super) struct Reporting {
    coming: Option<Receiver<Parts>>,
    parts: Parts,
    /// What is circled on the picture.
    rings: Vec<Ring>,
    /// The page knows the picture under this name.
    pic: Option<Pic>,
    /// It is on its way.
    sent: Option<String>,
    /// What was to be seen before the help was opened.
    before: Option<Image>,
}

/// What the pages know before anybody presses.
pub(super) fn world() -> Report {
    Report { to_file: !report::can_send(), to: crate::platform::get().reports_go_to(), account: has_account(), crashed: crashed::last().is_some(), mine: mine(), ..Report::default() }
}

/// Whoever is known where the report goes is asked nothing about an answer.
fn has_account() -> bool {
    crate::platform::get().accounts().is_some_and(|a| !a.names.is_empty())
}

/// What somebody has reported from here: first what waits, then the newest.
fn mine() -> Vec<MyReport> {
    let (waiting, mut arrived) = (queue::waiting(), queue::arrived());
    arrived.reverse();
    let day = |at: i64| crate::dates::day(crate::dates::day_at(at));
    let not_there = waiting.iter().filter(|w| arrived.iter().all(|a| w.number.as_ref() != Some(&a.number)));
    let first = not_there.map(|w| MyReport {
        number: w.number.clone().unwrap_or_default(),
        title: w.title.clone(),
        idea: w.idea,
        day: w.id.split_once('-').and_then(|i| i.0.parse().ok()).map_or_else(String::new, day),
        version: w.version.clone(),
        state: if w.number.is_some() { ReportState::Arrived } else { ReportState::Waiting },
        waits: Some((w.id.clone(), w.bytes)),
    });
    let then = arrived.iter().map(|a| MyReport {
        state: became::of(&a.number),
        waits: waiting.iter().find(|w| w.number.as_ref() == Some(&a.number)).map(|w| (w.id.clone(), w.bytes)),
        number: a.number.clone(),
        title: a.title.clone(),
        idea: a.idea,
        day: day(a.at),
        version: a.version.clone(),
    });
    first.chain(then).collect()
}

/// The window as it is now, without the pages over a match, and all there is to know of the match.
/// `by`: the player who pressed, counted from 1; `home`: the menu, if there is no match.
pub(crate) fn capture(r: &mut Running, by: Option<u8>, mut home: Option<&mut Home>) -> Raw {
    let picture = window(r, home.as_deref_mut());
    let size = (r.config.width, r.config.height);
    let controllers = home.map_or_else(|| controllers(r), |h| h.input.devices.pads().count());
    Raw { picture, playing: playing(r, by), crashed: None, screen: (size, r.window.scale_factor()), controllers }
}

/// The picture of it. None while a code for another machine is shown: whoever has that signs in as
/// them.
fn window(r: &mut Running, mut home: Option<&mut Home>) -> Option<Image> {
    if home.as_deref().is_some_and(Home::shows_code) {
        return None;
    }
    let size = (r.config.width, r.config.height);
    let (gpu, format) = (r.gpu.clone(), r.format);
    let rgba = crate::shot::pixels(&gpu, format, size, |view, w, h| {
        crate::draw_match(r, view);
        if let Some(home) = home.as_deref_mut() {
            home.render(&gpu, view, (w, h));
        }
    });
    rgba.map(|rgba| Image { w: size.0, h: size.1, rgba }).map_err(|e| log::warn!("no picture for the report: {e:#}")).ok()
}

#[cfg(not(target_os = "android"))]
fn controllers(r: &mut Running) -> usize {
    match r.table.as_mut().and_then(table::Play::devices) {
        Some(d) => d.pads().count(),
        None => r.pad.connected(),
    }
}

#[cfg(target_os = "android")]
fn controllers(r: &mut Running) -> usize {
    r.table.as_mut().and_then(table::Play::devices).map_or(0, |d| d.pads().count())
}

fn playing(r: &Running, by: Option<u8>) -> Option<Playing> {
    match (&r.table, &r.scene) {
        (Some(t), _) => Some(of_table(t, by)),
        (None, Some(sc)) => Some(of_scene(sc, by)),
        _ => None,
    }
}

pub(super) fn of_table(t: &table::Play, by: Option<u8>) -> Playing {
    of_match(&t.session, t.recording(), t.texture_set, &t.title, &t.seats, by)
}

pub(super) fn of_scene(sc: &Scene, by: Option<u8>) -> Playing {
    let recording = sc.replay_rec.as_ref().map(|r| r.path.clone());
    of_match(&sc.session, recording, sc.texture_set, &sc.flow.info.title, &table::people(&sc.session), by)
}

fn of_match(session: &Session, replay: Option<PathBuf>, texture_set: u32, title: &str, seats: &[table::Seat], by: Option<u8>) -> Playing {
    let now = session.shared();
    let (header, film) = match session {
        Session::Replay(v) => (v.header.clone(), v.film()),
        _ => {
            let known = table::names(session, seats);
            let seat = |p: u8| (p, known.get(&p).cloned(), !known.contains_key(&p));
            let all: Vec<replay::SeatInfo> = (1..=now.players()).map(seat).collect();
            (replay::Header::of(&now, session.is_multiplayer(), texture_set, title, &all), None)
        }
    };
    let names = header.names();
    let player = by.or_else(|| session.local_players().first().copied()).filter(|_| !session.is_replay());
    // (the beaten look at it later, and the others still play)
    let secret = session.taking_part().unwrap_or(session).is_closed();
    Playing { now, header, replay, film, player, names, secret }
}

/// What becomes of a report, in one line.
fn said(news: &queue::News) -> String {
    match news {
        queue::News::Sent { number, later } => {
            let text = if *later { tr!("page-report-sent-later-text", number = number.as_str()) } else { tr!("page-report-sent-text", number = number.as_str()) };
            format!("{} {text}", tr!("page-report-sent"))
        }
        queue::News::Kept => tr!("page-report-kept-text"),
        queue::News::Refused(why) => tr!("page-report-refused-text", why = why.as_str()),
    }
}

/// For a match without pages over it: what there is to say about reports that somebody sent.
pub(super) fn tell_match(r: &mut Running) {
    if r.over.is_some() {
        return;
    }
    for news in queue::take_news(None) {
        let text = said(&news);
        if let Some(t) = r.table.as_mut() {
            t.message(&text);
        } else if let Some(sc) = r.scene.as_mut() {
            sc.ui.push_state(text);
        }
    }
}

/// Somebody wants the help on the pages of `r.home`: the menu, or (`over`) those over a match.
pub(super) fn help(r: &mut Running, over: bool) {
    let Some(mut home) = r.home.take() else { return };
    if !home.menu.is_on_way("help") {
        let picture = window(r, (!over).then_some(&mut home));
        home.keep_picture(picture);
    }
    home.menu.open_help(&mut home.ui);
    r.home = Some(home);
}

/// Somebody wants to write one on the same pages. `before`: about what was there before the help.
pub(super) fn from_pages(r: &mut Running, over: bool, before: bool) {
    let Some(mut home) = r.home.take() else { return };
    let kept = home.reporting.before.clone().filter(|_| before);
    let mut raw = match crashed::last().filter(|_| !over) {
        // (about the last time: the menu is nothing to look at then)
        Some(crash) => Raw { crashed: Some(crash), screen: ((r.config.width, r.config.height), r.window.scale_factor()), ..Raw::default() },
        None => capture(r, None, (!over).then_some(&mut home)),
    };
    if raw.crashed.is_none() && kept.is_some() {
        raw.picture = kept;
    }
    home.open_report(raw.begin());
    r.home = Some(home);
}

/// About the match, from somebody in it (`by`) whose part of the window this is.
pub(crate) fn from_match(r: &mut Running, by: Option<u8>, part: over::Share) {
    if r.over.is_none() {
        let coming = capture(r, by, None).begin();
        over::open(r, over::Goal::Report { coming, part });
    }
}

/// The key for it, the player's own if they have chosen another one: the same everywhere.
#[derive(Default)]
pub(crate) struct Keys(Option<(u32, Bindings)>);

impl Keys {
    /// `game`: of the match that hears it otherwise, where this key may do something of its own.
    fn has(&mut self, e: &KeyEvent, held: Mods, game: Option<GameId>) -> bool {
        let now = options::version();
        let known = self.0.take().filter(|k| k.0 == now);
        let (_, all) = self.0.insert(known.unwrap_or_else(|| (now, controls::of_pages(&controls::read()))));
        let inputs = wusel_input::window::key_inputs(e);
        let found = all.find(Context::Global, &inputs, held, &[]).into_iter().find(|a| a.0 == Action::Report);
        found.is_some_and(|(_, _, chord)| !game.is_some_and(|g| controls::is_for_match(g, &inputs, held, chord)))
    }
}

/// Before anybody else hears of a key: whoever writes in the chat, lets a minute pass, makes a map
/// or plays with the original's keys alone wants to tell of a mistake as well. True: it was that key.
pub(crate) fn heard(r: &mut Running, event: &WindowEvent) -> bool {
    let WindowEvent::KeyboardInput { event: e, .. } = event else { return false };
    let held = crate::keys::held(r.shift, r.ctrl, r.alt);
    // (there is nothing to tell of yet, or no more)
    let between = r.video.is_some() || r.leaving.is_some() || r.notice.is_some();
    let game = if r.over.is_none() { over::game_of(r) } else { None };
    if between || e.state != ElementState::Pressed || !r.report_keys.has(e, held, game) {
        return false;
    }
    if (r.table.is_some() || r.scene.is_some()) && r.over.is_some() {
        return over::report(r, e.repeat);
    }
    if let Some(home) = r.home.as_mut().filter(|_| r.table.is_none() && r.scene.is_none()) {
        return home.hears_report(e.repeat);
    }
    let by = match (&r.table, &r.scene) {
        // (whose keyboard it is, the match knows)
        (Some(t), _) if t.seats.len() > 1 => return false,
        (Some(t), _) => t.seats.first().and_then(|s| s.player),
        (None, Some(_)) if r.is_split() => return false,
        (None, Some(sc)) => Some(sc.player),
        (None, None) => return false,
    };
    if !e.repeat {
        from_match(r, by, over::WHOLE);
    }
    true
}

impl Home {
    /// Somebody has pressed the key for it. False: it is for somebody else.
    pub(super) fn hears_report(&mut self, again: bool) -> bool {
        // (a new key is chosen for something; the others wait until everybody has a place on the land)
        if self.menu.world.listening.is_some() || self.is_choosing() {
            return false;
        }
        if !again {
            self.ask_report();
        }
        true
    }

    pub(super) fn ask_report(&mut self) {
        // (what they write there stays)
        if self.menu.page() != "report" || self.at_bench() {
            self.acts.push(Act::Report { before: false });
        }
    }

    /// For a report that somebody writes from the help.
    pub(super) fn keep_picture(&mut self, picture: Option<Image>) {
        self.reporting.before = picture;
    }

    /// The page, while the parts are on their way.
    pub(crate) fn open_report(&mut self, coming: Receiver<Parts>) {
        crashed::told();
        self.menu.world.report = Report { crashed: false, collecting: true, ..world() };
        (self.reporting.parts, self.reporting.coming) = (Parts::default(), Some(coming));
        self.reporting.rings.clear();
        self.menu.new_report();
        self.call_from_bench("report");
        self.open("report");
    }

    /// The page wants to show it.
    pub(super) fn report_picture(&mut self, pic: Pic) {
        self.reporting.pic = Some(pic);
        if let Some(i) = &self.reporting.parts.picture {
            self.ui.lend(pic, i.w as f32, i.h as f32);
            self.fresh.push_back((pic, rings::on(i, &self.reporting.rings)));
        }
    }

    /// Somebody has drawn on it: wherever it is to be seen it has that now.
    pub(super) fn circle_report(&mut self, all: Vec<Ring>) {
        self.reporting.rings = all;
        if let Some(pic) = self.reporting.pic {
            self.report_picture(pic);
        }
    }

    pub(super) fn send_report(&mut self, w: Written) {
        let parts = self.reporting.parts.circled(&w.rings);
        let words = Words { idea: w.idea, text: w.text, answer: w.answer, parts: w.parts, rings: w.rings };
        let letter = report::letter(&words, &parts);
        let failed = |e: anyhow::Error| {
            log::warn!("the report is not written: {e:#}");
            State::Refused(e.to_string())
        };
        let mut leaves = false;
        self.menu.world.report.state = match report::can_send() {
            true => match queue::hand_in(&letter) {
                Ok(id) => {
                    self.reporting.sent = Some(id);
                    leaves = true;
                    State::Sending
                }
                Err(e) => failed(e),
            },
            false => queue::write(&letter).map_or_else(failed, |p| State::Written(p.display().to_string())),
        };
        self.menu.refresh(&mut self.ui);
        if leaves {
            self.menu.report_leaves(&mut self.ui);
        }
    }

    pub(super) fn drop_report(&mut self, id: &str) {
        queue::drop(id);
        self.menu.world.report.mine = mine();
        self.menu.refresh(&mut self.ui);
    }

    /// What is ready, and what has arrived. True: something on the page is new.
    pub(super) fn look_report(&mut self) -> bool {
        let mut changed = false;
        if self.reporting.before.is_some() && !self.menu.is_on_way("help") {
            self.reporting.before = None;
        }
        let ready = match self.reporting.coming.as_ref().map(Receiver::try_recv) {
            Some(Ok(parts)) => Some(parts),
            Some(Err(TryRecvError::Disconnected)) => Some(Parts::default()),
            _ => None,
        };
        if let Some(parts) = ready {
            let shown = |p: &report::Part| ReportPart { name: p.name, bytes: p.bytes(), text: p.text.clone() };
            let r = &mut self.menu.world.report;
            (r.parts, r.collecting) = (parts.all.iter().map(shown).collect(), false);
            r.ratio = parts.picture.as_ref().map_or(0.0, |i| i.w as f32 / i.h.max(1) as f32);
            (self.reporting.parts, self.reporting.coming) = (parts, None);
            if let Some(pic) = self.reporting.pic {
                self.report_picture(pic);
            }
            changed = true;
        }
        let of_ours = self.reporting.sent.as_deref().and_then(queue::take_news_of);
        if let Some(news) = of_ours {
            self.reporting.sent = None;
            self.menu.world.report.mine = mine();
            if self.menu.page() == "report" {
                self.menu.world.report.state = match news {
                    queue::News::Sent { number, later } => State::Sent { number, later },
                    queue::News::Kept => State::Kept,
                    queue::News::Refused(why) => State::Refused(why),
                };
            } else {
                self.menu.world.report.state = State::Writing;
                if !matches!(news, queue::News::Refused(_)) {
                    self.menu.report_arrived();
                }
                self.ui.notify(&said(&news), 6.0);
            }
            changed = true;
        }
        for news in queue::take_news(self.reporting.sent.as_deref()) {
            self.ui.notify(&said(&news), 6.0);
            self.menu.world.report.mine = mine();
            changed = true;
        }
        changed
    }
}
