// SPDX-License-Identifier: GPL-3.0-or-later

//! What Settlers IV tells its player and what people say (option `message_list`): a bar over the
//! lower edge beside the side panel. Open it has three lists: everything by time, the chat, and the
//! messages somebody can still do something about. A message is done when its reason is gone, or
//! when somebody puts it away; then it is in the archive, where one chooses what kinds to see. The
//! same message from several places is one line; every click goes to the next of them. Closed, one
//! line stays: an attack before anything else, and what is being said.

use super::edges::WIDTH as PANEL_WIDTH;
use super::script::{Msg, game_seconds, hms};
use super::signs::{self, Sign, Signs};
use super::{Ui, UiEvent};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use std::time::{Duration, Instant};
use wusel_formats::guidat::Control;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::idle::Idle;
use wusel_game::notices::Notice;

/// Values of the option.
const WITH_TIME: i32 = 1;
const APART: i32 = 2;
/// Letters: a line, one under the pointer, the time, a name.
const LINE: u8 = 9;
const LIT: u8 = 10;
const TIME: u8 = 12;
const NAME: u8 = 11;
/// From the edge of the box to what is in it.
const FRAME: f32 = 10.0;
/// The kinds to choose from, above the lines of the archive.
const HEAD: f32 = 24.0;
/// The signs of the lists stand above the box, and go so far into its frame.
const TAB: f32 = 38.0;
const INTO: f32 = 6.0;
/// The frame of a box: how wide it is on the left and above, and on the right, where it has a shadow.
const RIM: f32 = 8.0;
const RIGHT: f32 = 14.0;
/// What the ground gets behind lines and signs, so that they are easy to read.
const SHADE: [u8; 4] = [0, 0, 0, 96];
const DARK: [u8; 4] = [0, 0, 0, 150];
/// So large is the sign of a list, and so much room has the one before a line.
const SIGN: f32 = 22.0;
const BESIDE: f32 = 24.0;
/// So long what somebody says stands there if the box is closed.
const TALK: Duration = Duration::from_secs(15);
/// The window of the original with its buttons: older, newer, close.
const WINDOW: usize = 64;
const BUTTONS: [u16; 3] = [966, 967, 968];

/// The messages stand on solid ground, with the time.
pub(super) fn with_time() -> bool {
    crate::options::value("message_list") == WITH_TIME
}

pub(super) fn apart() -> bool {
    crate::options::value("message_list") == APART
}

/// The land shines through behind what people say, as behind the original's window.
pub(super) fn see_through() -> bool {
    crate::options::on("chat_see_through")
}

/// Where a message comes from: the place, the building there and since when (in ticks).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub at: Pos,
    pub house: Option<(u32, u32)>,
    pub what: About,
    pub tick: u32,
}

/// What it tells of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum About {
    Event(Notice),
    /// A building site that stands still, and how far it is.
    Site(crate::scene::stuck::Work),
}

/// What somebody said.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub tick: u32,
    pub who: String,
    /// Which player that is, from 1.
    pub by: Option<u8>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    All,
    Chat,
    /// What waits for somebody.
    Notes,
    /// The archive: what is done, too.
    Past,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Tab(Tab),
    Older,
    Newer,
    Open,
    Close,
    /// The message with this number: there, or away with it.
    Go(usize),
    Away(usize),
    /// All of the open ones.
    AllAway,
    /// Of the archive: this kind, or not.
    Kind(usize),
    Write,
    /// Whom the line is for: the next ones.
    Hearers,
    /// What was said as the so-manieth: the right button copies it.
    Said(usize),
    /// The chat begins anew here.
    Clear,
}

/// What a line is about: the message with this number, or what was said as the so-manieth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Note(usize),
    Talk(usize),
}

/// A line of a list. What somebody says may need several: the first one has the time.
struct Row {
    entry: Entry,
    first: bool,
    text: String,
    /// All of it if it had to be cut.
    full: Option<String>,
}

/// Kinds in the archive: fights and losses, what is missing, all other messages, the chat.
const KINDS: usize = 4;
const FIGHT: usize = 0;
const TALKS: usize = 3;

fn sort_of(kind: u32) -> usize {
    use crate::warnings::kind::*;
    match kind {
        BATTLE | LOSS => FIGHT,
        RESOURCES | TOOL | HOUSE | SITE => 1,
        _ => 2,
    }
}

/// Messages and chat in one list by time; of the same tick, messages come first.
fn by_time(notes: impl Iterator<Item = (usize, u32)>, talk: impl Iterator<Item = (usize, u32)>) -> Vec<Entry> {
    let mut all: Vec<(u32, Entry)> = notes.map(|(n, tick)| (tick, Entry::Note(n))).chain(talk.map(|(n, tick)| (tick, Entry::Talk(n)))).collect();
    all.sort_by_key(|e| e.0);
    all.into_iter().map(|e| e.1).collect()
}

/// A line as it is drawn, and what it says in full if it had to be cut.
type Cut = (String, Option<String>);

#[derive(Default)]
pub struct News {
    pub(super) open: bool,
    tab: Tab,
    /// So many lines back.
    back: usize,
    /// Kinds that are not to be seen in the archive.
    without: [bool; KINDS],
    chat: Vec<Said>,
    /// So many of these lines somebody has cleared away.
    cleared: usize,
    /// The one that was copied last, and when.
    copied: Option<(usize, Instant)>,
    /// So many of these lines are known: somebody saw them in the open box.
    read: usize,
    /// The first lines nobody has said: for pictures.
    staged: usize,
    /// When the last line came.
    talk: Option<Instant>,
    typing: Option<String>,
    may_chat: bool,
    /// Whom the lines are for, if there is a choice.
    to: Option<String>,
    /// When the reasons were looked at last.
    looked: u32,
    drawn: Vec<([f32; 4], Press, Option<String>)>,
    area: Option<[f32; 4]>,
    /// Where it begins, with the signs above the box.
    top: Option<f32>,
    signs: Signs,
}

/// What a box has within its frame.
fn within([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x + RIM, y + RIM, w - RIM - RIGHT, h - 2.0 * RIM]
}

/// Where lines stand in a box.
fn lines_in([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x + FRAME + 4.0, y + FRAME, w - FRAME - RIGHT - 8.0, h - 2.0 * FRAME]
}

fn inside([x, y, w, h]: [f32; 4], (px, py): (f32, f32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// Seconds of the match.
fn seconds(from: u32, to: u32) -> i64 {
    game_seconds(to) - game_seconds(from)
}

/// So many seconds of the match a message waits for somebody if nobody can see from the match
/// whether it is over.
fn waits(what: Notice) -> Option<i64> {
    match what {
        Notice::Captured | Notice::Destroyed | Notice::ShipSunk => Some(120),
        Notice::NoDonkey | Notice::CartLacks(_) | Notice::Vehicle { .. } | Notice::StorageReady => Some(60),
        Notice::Found(_) | Notice::Mine(_) => Some(300),
        _ => None,
    }
}

/// Is what a message tells still so?
fn lasts(g: &Game, me: u8, spot: &Spot) -> bool {
    let age = seconds(spot.tick, g.tick);
    let what = match spot.what {
        About::Event(what) => what,
        About::Site(work) => {
            let Some((id, uid)) = spot.house else { return false };
            let there = g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid && e.owner == me);
            let site = g.entities.building(id).filter(|_| there).and_then(|b| b.site.as_ref());
            return site.is_some_and(|s| crate::scene::stuck::Work::of(s) == work);
        }
    };
    if let Some(limit) = waits(what) {
        return age < limit;
    }
    // (nobody has done anything about it at once)
    if age < 3 {
        return true;
    }
    if matches!(what, Notice::Attacked | Notice::Alarm | Notice::Sabotaged) {
        return age < 10 || g.enemy_fighter_within(spot.at, me, 30);
    }
    let Some((id, uid)) = spot.house else { return age < 60 };
    if !g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid && e.owner == me) {
        return false;
    }
    let why = g.why_idle(id);
    match what {
        Notice::NoSoldiers => g.mil.towers.contains_key(&id) && g.tower_counts(id).0 == [0, 0],
        Notice::NoSettler => matches!(why, Some(Idle::NoCarrier | Idle::NoWorker | Idle::NoTool(_))),
        Notice::NoTool(_) => matches!(why, Some(Idle::NoTool(_) | Idle::NoCarrier)),
        _ => matches!(why, Some(Idle::NothingFound | Idle::Empty)),
    }
}

/// The lines of a list from the newest up, as many as there is room for: which ones, the oldest
/// first. `back`: so many are left out below.
fn window(n: usize, back: usize, room: usize) -> std::ops::Range<usize> {
    let end = n - back.min(n.saturating_sub(room));
    end.saturating_sub(room)..end
}

impl News {
    pub(super) fn covers(&self, x: f32, y: f32) -> bool {
        self.area.is_some_and(|a| inside(a, (x, y))) || self.drawn.iter().any(|d| inside(d.0, (x, y)))
    }

    /// What is under the pointer: a number for it, and what the label says.
    pub(super) fn tip(&self, x: f32, y: f32) -> Option<(u64, Option<String>)> {
        if !self.covers(x, y) {
            return None;
        }
        let at = self.drawn.iter().rposition(|d| inside(d.0, (x, y)));
        Some((at.map_or(0, |i| 1 + i as u64), at.and_then(|i| self.drawn[i].2.clone())))
    }

    /// The place of what is under the pointer, and that of all the messages.
    pub(super) fn pointed(&self, x: f32, y: f32) -> Option<([f32; 4], Option<[f32; 4]>)> {
        let thing = self.drawn.iter().rfind(|d| inside(d.0, (x, y)))?.0;
        // (the signs of the lists stand above the box)
        let all = self.area.map(|[x, y, w, h]| {
            let top = self.top.map_or(y, |top| top.min(y));
            [x, top, w, y + h - top]
        });
        Some((thing, Some(all.unwrap_or(thing))))
    }

    fn talks(&self) -> bool {
        self.talk.is_some_and(|t| t.elapsed() < TALK)
    }

    fn has_chat(&self) -> bool {
        self.may_chat || self.typing.is_some() || !self.chat.is_empty()
    }

    /// Where the box ends at the right, if it is there.
    pub(super) fn end(&self) -> Option<f32> {
        self.area.map(|a| a[0] + a[2])
    }

    pub(super) fn top(&self) -> Option<f32> {
        self.top
    }
}

impl Ui {
    /// How many lines of the chat are known.
    pub fn heard(&self) -> usize {
        self.news.chat.len() - self.news.staged
    }

    /// What people have said (there are `all` lines, `new` are those not known yet: who, which
    /// player that is, what) and who writes now. `chat`: that is possible, and whom it is for if
    /// there is a choice.
    pub fn hear(&mut self, all: usize, new: Vec<(String, Option<u8>, String)>, typing: Option<&str>, chat: Option<Option<String>>) {
        let tick = self.script.tick;
        let news = &mut self.news;
        news.chat.truncate(news.staged + all);
        news.cleared = news.cleared.min(news.chat.len());
        for (who, by, text) in new {
            news.chat.push(Said { tick, who, by, text });
            news.talk = Some(Instant::now());
        }
        if typing.is_some() && news.typing.is_none() {
            news.back = 0;
            if matches!(news.tab, Tab::Notes | Tab::Past) {
                news.tab = Tab::Chat;
            }
        }
        news.typing = typing.map(str::to_string);
        news.may_chat = chat.is_some();
        news.to = chat.flatten();
    }

    /// For pictures: a line as if somebody had said it.
    pub fn stage(&mut self, who: &str, by: u8, text: &str) {
        self.news.chat.push(Said { tick: self.script.tick, who: who.into(), by: Some(by), text: text.into() });
        (self.news.staged, self.news.may_chat, self.news.talk) = (self.news.chat.len(), true, Some(Instant::now()));
    }

    /// The chat is not drawn over the land, but here.
    pub fn has_chat(&self) -> bool {
        apart() && !self.script.tutorial_game
    }

    /// When a line was said.
    pub fn said_at(&self, n: usize) -> Option<String> {
        with_time().then(|| self.news.chat.get(n).map(|s| hms(game_seconds(s.tick))))?
    }

    /// Ground for lines over the land, if they are to have one.
    pub fn draw_talk_ground(&self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, area: [f32; 4]) {
        if with_time() && !see_through() {
            self.draw_ground(gpu, cache, sets, batch, area);
        }
    }

    /// Once per frame: what is done, and which window there is after a change of the options.
    pub(super) fn news_frame(&mut self, g: &Game) {
        if !self.has_chat() {
            self.news.open = false;
            (self.news.area, self.news.top) = (None, None);
            self.news.drawn.clear();
            return;
        }
        if self.message_window().is_some() {
            self.close_messages();
            self.open_messages();
        }
        if self.news.looked / 14 == g.tick / 14 {
            return;
        }
        self.news.looked = g.tick;
        let me = self.player;
        for m in self.script.messages.iter_mut().filter(|m| !m.done && !m.spots.is_empty()) {
            let left: Vec<Spot> = m.spots.iter().copied().filter(|s| lasts(g, me, s)).collect();
            if left.is_empty() {
                m.done = true;
            } else {
                m.spots = left;
            }
        }
    }

    /// What a list has, the oldest first.
    fn listed(&self, tab: Tab) -> Vec<Entry> {
        let without = &self.news.without;
        let notes = self.script.messages.iter().enumerate().filter(|(_, m)| match tab {
            Tab::All | Tab::Notes => !m.hidden && !m.done,
            Tab::Chat => false,
            Tab::Past => !m.hidden && !without[sort_of(m.kind)],
        });
        let talk = match tab {
            Tab::All | Tab::Chat => true,
            Tab::Notes => false,
            Tab::Past => !without[TALKS],
        };
        let said = self.news.chat.iter().enumerate().skip(self.news.cleared).filter(|_| talk);
        by_time(notes.map(|(n, m)| (n, m.tick)), said.map(|(n, s)| (n, s.tick)))
    }

    /// What the closed bar shows: the last attack, or else the last message, and what was said just
    /// now. And how many more there are.
    fn headline(&self) -> (Vec<Entry>, usize) {
        let waits = |(_, m): &(usize, &Msg)| !m.hidden && !m.done;
        let notes = || self.script.messages.iter().enumerate().filter(waits);
        // (who does not want them shown at once has the small picture for them)
        let shows = crate::settings::get().show_messages;
        let fight = notes().rfind(|(_, m)| sort_of(m.kind) == FIGHT);
        let said = self.news.chat.len().checked_sub(1).filter(|n| *n >= self.news.cleared && self.news.talks());
        let note = fight.or_else(|| notes().next_back().filter(|_| said.is_none())).filter(|_| shows).map(|(n, _)| Entry::Note(n));
        let shown: Vec<Entry> = note.into_iter().chain(said.map(Entry::Talk)).collect();
        let unread = self.news.chat.len().saturating_sub(self.news.read);
        let more = (notes().count() + unread).saturating_sub(shown.len());
        (shown, more)
    }

    /// How many messages wait for somebody.
    pub(super) fn waiting(&self) -> usize {
        self.script.messages.iter().filter(|m| !m.hidden && !m.done).count()
    }

    /// A click; `None` if it is not in the box.
    pub(super) fn news_click(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        if !self.news.covers(x, y) {
            return None;
        }
        let press = self.news.drawn.iter().rev().find(|d| inside(d.0, (x, y))).map(|d| d.1);
        match press {
            Some(Press::Tab(tab)) => {
                // (the button of the archive leads back, too)
                self.news.tab = if tab == Tab::Past && self.news.tab == tab { Tab::All } else { tab };
                self.news.back = 0;
            }
            Some(Press::Older) => self.news.back += 1,
            Some(Press::Newer) => self.news.back = self.news.back.saturating_sub(1),
            Some(Press::Kind(n)) => {
                self.news.without[n] = !self.news.without[n];
                self.news.back = 0;
            }
            Some(Press::Open) => self.open_messages(),
            Some(Press::Close) => self.close_messages(),
            Some(Press::Go(n)) => return Some(self.follow_message(n)),
            Some(Press::Away(n)) => {
                if let Some(m) = self.script.messages.get_mut(n) {
                    // (from the archive it goes for good)
                    (m.hidden, m.done) = (m.done, true);
                }
            }
            Some(Press::AllAway) => self.script.messages.iter_mut().for_each(|m| m.done = true),
            Some(Press::Write) => return Some(UiEvent::Write),
            Some(Press::Hearers) => return Some(UiEvent::Hearers),
            Some(Press::Clear) => (self.news.cleared, self.news.back) = (self.news.chat.len(), 0),
            Some(Press::Said(_)) | None => {}
        }
        Some(UiEvent::Clicked)
    }

    /// The right button on what somebody has said copies it. False: nothing of that kind is there.
    pub(super) fn copy_said(&mut self, x: f32, y: f32) -> bool {
        let at = self.news.drawn.iter().rfind(|d| inside(d.0, (x, y))).map(|d| d.1);
        let Some(Press::Said(n)) = at else { return false };
        let Some(said) = self.news.chat.get(n) else { return false };
        crate::outside::copy(&format!("{}: {}", said.who, said.text));
        self.news.copied = Some((n, Instant::now()));
        true
    }

    /// The wheel over the box: older or newer lines.
    pub(super) fn news_wheel(&mut self, (x, y): (f32, f32), up: bool, steps: u32) -> bool {
        if !self.news.covers(x, y) {
            return false;
        }
        let back = &mut self.news.back;
        *back = if up { *back + steps as usize } else { back.saturating_sub(steps as usize) };
        true
    }

    /// The box if it is open or somebody writes, or the line that stays.
    pub(super) fn draw_news(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        self.news.drawn.clear();
        (self.news.area, self.news.top) = (None, None);
        if !self.has_chat() {
            return;
        }
        let (width, height) = (self.screen.0 as f32, self.screen.1 as f32);
        let area_width = (width - PANEL_WIDTH).max(200.0).min(width);
        let left = width - area_width;
        let line = if self.touch { 28.0 } else { 18.0 };
        if !self.news.open && self.news.typing.is_none() {
            return self.draw_headline(gpu, cache, sets, batch, white, [left, height, area_width], line);
        }
        let has_chat = self.news.has_chat();
        if !has_chat && matches!(self.news.tab, Tab::All | Tab::Chat) {
            self.news.tab = Tab::Notes;
        }
        // (who writes while it is closed sees only what is said)
        let tab = if self.news.open { self.news.tab } else { Tab::Chat };
        let rows = if self.touch || height < 700.0 {
            3
        } else if height < 1000.0 {
            5
        } else {
            7
        };
        let past = tab == Tab::Past;
        let high = 2.0 * FRAME + if past { HEAD + (2 * rows) as f32 * line } else { rows as f32 * line };
        let area = [left, height - high, area_width, high];
        self.news.top = Some(if self.news.open { area[1] - TAB + INTO } else { area[1] });
        if self.news.open {
            self.draw_tabs(gpu, cache, sets, batch, white, area, false);
        }
        if see_through() {
            batch.push_rect(white, area, [0, 0, 0, 128]);
        } else {
            self.draw_box(gpu, cache, sets, batch, area);
            batch.push_rect(white, within(area), SHADE);
        }
        if self.news.open {
            self.draw_tabs(gpu, cache, sets, batch, white, area, true);
        }
        self.news.area = Some(area);
        let mut inner = lines_in(area);
        if past {
            self.draw_kinds(gpu, cache, sets, batch, white, inner);
            (inner[1], inner[3]) = (inner[1] + HEAD, inner[3] - HEAD);
        }
        if matches!(tab, Tab::All | Tab::Chat) {
            self.news.read = self.news.chat.len();
            if self.news.may_chat || self.news.typing.is_some() {
                inner[3] -= line;
                self.draw_writing(gpu, cache, batch, white, [inner[0], inner[1] + inner[3], inner[2], line]);
            }
        }
        self.draw_lines(gpu, cache, sets, batch, white, inner, line, tab);
    }

    /// The closed bar: one line, with a button to open it. Nothing to say: only the original's small
    /// picture is there.
    #[allow(clippy::too_many_arguments)]
    fn draw_headline(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [left, bottom, wide]: [f32; 3], line: f32) {
        const OPEN: f32 = 25.0;
        let (shown, more) = self.headline();
        if shown.is_empty() {
            return;
        }
        let high = 2.0 * FRAME + (shown.len() as f32 * line).max(18.0);
        let area = [left, bottom - high, wide, high];
        if see_through() {
            batch.push_rect(white, area, [0, 0, 0, 128]);
        } else {
            self.draw_box(gpu, cache, sets, batch, area);
            batch.push_rect(white, within(area), SHADE);
        }
        (self.news.area, self.news.top) = (Some(area), Some(area[1]));
        // (all of it opens the box but for a message with a place)
        self.news.drawn.push((area, Press::Open, None));
        let inner = lines_in(area);
        let mut end = inner[0] + inner[2] - OPEN;
        self.draw_window_button(gpu, cache, sets, batch, 0, [end, area[1], OPEN, area[3]]);
        self.news.drawn.push(([end - 4.0, area[1], OPEN + FRAME + 4.0, area[3]], Press::Open, Some(tr!("messages-unfold"))));
        if more > 0 {
            let text = tr!("messages-more", n = more as u32);
            let w = self.text.line_width(&text, TIME).ceil();
            end -= w + 12.0;
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &text, TIME, [end, inner[1], w + 4.0, inner[3]], Align::Left, true, false);
        }
        for (n, entry) in shown.into_iter().enumerate() {
            let at = [inner[0], inner[1] + n as f32 * line, end - inner[0] - 8.0, line];
            let room = at[2] - self.before();
            if let Some(row) = self.rows_of(entry, room, true).into_iter().next() {
                self.draw_row(gpu, cache, batch, white, &row, at, false);
            }
        }
    }

    /// One of the original window's buttons, in the middle of a place.
    fn draw_window_button(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, n: usize, at: [f32; 4]) {
        let is = |k: &&Control| k.id == BUTTONS[n];
        let Some(image) = self.container(WINDOW).and_then(|c| c.controls.iter().find(is)).map(|k| k.image) else { return };
        let lit = u8::from(inside(at, self.pointer));
        let Some(gfx) = sets.get(self.set) else { return };
        if let Some(s) = self.image(device, queue, cache, gfx, image, lit) {
            let place = [(at[0] + (at[2] - s.size[0]) / 2.0).round(), (at[1] + (at[3] - s.size[1]) / 2.0).round()];
            batch.push(&s, place, [255; 4]);
        }
    }

    /// The signs of the lists above the box, and the buttons at the right: first those that lie behind
    /// it, then (`front`) the one that is open. What a sign stands for is said at the pointer; how much
    /// is new, beside it.
    #[allow(clippy::too_many_arguments)]
    fn draw_tabs(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, _]: [f32; 4], front: bool) {
        let waiting = self.waiting();
        let mut lists = Vec::new();
        if self.news.has_chat() {
            lists.push((Tab::All, Sign::All, signs::GOLD, tr!("messages-all"), 0));
            lists.push((Tab::Chat, Sign::Talk, signs::PALE, tr!("messages-chat"), self.news.chat.len().saturating_sub(self.news.read)));
        }
        lists.push((Tab::Notes, Sign::Note, signs::ORANGE, tr!("messages-notes"), waiting));
        let (now, top) = (self.news.tab, y - TAB + INTO);
        let mut left = x;
        for (tab, sign, colour, name, new) in lists {
            let count = if new > 0 { new.to_string() } else { String::new() };
            let beside = if new > 0 { self.text.line_width(&count, NAME).ceil() + 4.0 } else { 0.0 };
            let at = [left, top, RIM + RIGHT + SIGN + 14.0 + beside, TAB];
            left += at[2];
            if front == (now == tab) {
                self.draw_tab(gpu, cache, sets, batch, white, at, "", now == tab);
                let place = [at[0] + RIM + 7.0, at[1] + ((TAB - SIGN) / 2.0).round(), SIGN, SIGN];
                self.news.signs.draw(gpu, cache, batch, sign, colour, place);
                let number = [place[0] + SIGN + 4.0, at[1], beside, TAB];
                self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &count, NAME, number, Align::Left, true, false);
                self.news.drawn.push((at, Press::Tab(tab), Some(name)));
            }
        }
        let wide = |ui: &mut Self, name: &str| (ui.text.line_width(name, NAME).ceil() + RIM + RIGHT + 16.0).max(70.0);
        let mut right = x + w - TAB - 8.0;
        if !front {
            let at = [right, top, TAB + 8.0, TAB];
            self.draw_tab(gpu, cache, sets, batch, white, at, "", false);
            self.draw_window_button(gpu, cache, sets, batch, 2, within(at));
            self.news.drawn.push((at, Press::Close, Some(tr!("messages-fold"))));
        }
        let mut others = vec![(Press::Tab(Tab::Past), tr!("messages-past"), now == Tab::Past)];
        if waiting > 1 && matches!(now, Tab::All | Tab::Notes) {
            others.push((Press::AllAway, tr!("messages-all-away"), false));
        }
        if now == Tab::Chat && self.news.chat.len() > self.news.cleared {
            others.push((Press::Clear, tr!("messages-clear"), false));
        }
        for (press, name, on) in others {
            right -= wide(self, &name);
            if right > left + 8.0 && front == on {
                let at = [right, top, wide(self, &name), TAB];
                self.draw_tab(gpu, cache, sets, batch, white, at, &name, on);
                self.news.drawn.push((at, press, None));
            }
        }
    }

    /// A small box that goes into the edge of the large one below it, with a name if it has one.
    #[allow(clippy::too_many_arguments)]
    fn draw_tab(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, at: [f32; 4], name: &str, on: bool) {
        self.draw_box(gpu, cache, sets, batch, at);
        let inner = within(at);
        // (dark behind all of them, or a sign of gold is lost on the moss; the open one has a line around it)
        batch.push_rect(white, inner, if inside(at, self.pointer) && !on { SHADE } else { DARK });
        if on {
            super::glance::outline(batch, white, inner, super::glance::CHOSEN);
        }
        self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, name, NAME, [inner[0], at[1], inner[2], at[3]], Align::Center, true, false);
    }

    /// Which kinds the archive shows.
    fn draw_kinds(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, _]: [f32; 4]) {
        let mut left = x;
        for (n, name) in [tr!("messages-fights"), tr!("messages-lacks"), tr!("messages-other"), tr!("messages-chat")].into_iter().enumerate() {
            let at = [left, y, self.text.line_width(&name, NAME).ceil() + 18.0, HEAD - 5.0];
            left += at[2] + 5.0;
            if left > x + w || n == TALKS && !self.news.has_chat() {
                break;
            }
            self.draw_button(gpu, cache, sets, batch, white, at, !self.news.without[n], inside(at, self.pointer));
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &name, NAME, at, Align::Center, true, false);
            self.news.drawn.push((at, Press::Kind(n), None));
        }
    }

    /// Two arrows at the right end of the rows if there is more than fits; what is left for them.
    #[allow(clippy::too_many_arguments)]
    fn draw_arrows(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4], more: bool) -> f32 {
        const SIDE: f32 = 25.0;
        for (n, top, press) in [(0, y, Press::Older), (1, y + h - SIDE, Press::Newer)] {
            let at = [x + w - SIDE, top, SIDE, SIDE];
            if more {
                self.draw_window_button(gpu, cache, sets, batch, n, at);
                self.news.drawn.push((at, press, None));
            }
        }
        w - SIDE - 4.0
    }

    /// As much of a line as fits, and all of it if that is not everything.
    fn cut(&mut self, text: &str, font: u8, room: f32) -> Cut {
        let short = self.shortened(text, font, room);
        let all = (short != text).then(|| text.to_string());
        (short, all)
    }

    /// What stands before the words of a line: the time and a small picture.
    fn before(&mut self) -> f32 {
        self.text.line_width("0:00:00", TIME).ceil() + 8.0 + BESIDE
    }

    /// The lines for one entry. `one`: no more than a line.
    fn rows_of(&mut self, entry: Entry, room: f32, one: bool) -> Vec<Row> {
        match entry {
            Entry::Note(n) => {
                let Msg { text, spots, .. } = &self.script.messages[n];
                let text = if spots.len() > 1 { format!("{text} (×{})", spots.len()) } else { text.clone() };
                let (text, full) = self.cut(&text, LINE, room);
                vec![Row { entry, first: true, text, full }]
            }
            Entry::Talk(n) => {
                let Said { who, text, .. } = &self.news.chat[n];
                let whole = format!("{who}: {text}");
                if one {
                    let (text, full) = self.cut(&whole, LINE, room);
                    return vec![Row { entry, first: true, text, full }];
                }
                let letters = &mut self.text;
                let lines = crate::painter::wrap(&whole, room, |s| letters.line_width(s, LINE));
                lines.into_iter().enumerate().map(|(i, text)| Row { entry, first: i == 0, text, full: None }).collect()
            }
        }
    }

    /// The lines of a list with the newest last, as in the original's window.
    #[allow(clippy::too_many_arguments)]
    fn draw_lines(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4], line: f32, tab: Tab) {
        let room = ((h / line) as usize).max(1);
        let all = self.listed(tab);
        if all.is_empty() {
            let text = match tab {
                Tab::Past => tr!("messages-none-done"),
                Tab::Chat => return,
                _ => tr!("messages-none"),
            };
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &text, LINE, [x + 4.0, y, w, line], Align::Left, true, false);
            return;
        }
        // every line from the last one up, until there are enough
        let wide = w - 29.0 - self.before() - line - 4.0;
        let wanted = room + self.news.back + 1;
        let mut rows: Vec<Row> = Vec::new();
        for &entry in all.iter().rev() {
            rows.extend(self.rows_of(entry, wide, false).into_iter().rev());
            if rows.len() >= wanted {
                break;
            }
        }
        rows.reverse();
        self.news.back = self.news.back.min(rows.len().saturating_sub(room));
        let w = self.draw_arrows(gpu, cache, sets, batch, [x, y, w, room as f32 * line], rows.len() > room);
        for (n, row) in rows[window(rows.len(), self.news.back, room)].iter().enumerate() {
            self.draw_row(gpu, cache, batch, white, row, [x, y + n as f32 * line, w, line], true);
        }
    }

    /// One line. `away`: messages have a button to put them away.
    #[allow(clippy::too_many_arguments)]
    fn draw_row(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef, row: &Row, at: [f32; 4], away: bool) {
        let (device, queue) = gpu;
        let [x, y, w, line] = at;
        let time = self.before() - BESIDE;
        let text = [x + time + BESIDE, y, w, line];
        let (tick, sign, colour, note) = match row.entry {
            Entry::Note(n) => {
                let m = &self.script.messages[n];
                if !m.done && sort_of(m.kind) == FIGHT {
                    batch.push_rect(white, at, [176, 18, 18, 110]);
                }
                let colour = match sort_of(m.kind) {
                    _ if m.done => signs::PALE,
                    FIGHT => signs::RED,
                    _ => signs::ORANGE,
                };
                (m.tick, Sign::Note, colour, Some((n, m.done, m.pos.is_some() || !m.spots.is_empty())))
            }
            Entry::Talk(n) => {
                let Said { tick, by, .. } = &self.news.chat[n];
                (*tick, Sign::Talk, by.map_or(signs::PALE, |by| self.worn.rgb(by.saturating_sub(1))), None)
            }
        };
        if row.first {
            self.text.draw(device, queue, &mut cache.atlas, batch, &hms(game_seconds(tick)), TIME, [x, y, time, line], Align::Left, true, false);
            let side = (line - 1.0).min(SIGN);
            self.news.signs.draw(gpu, cache, batch, sign, colour, [x + time, y, SIGN, side]);
        }
        let button = [x + w - line, y, line, line];
        let on_button = away && note.is_some() && inside(button, self.pointer);
        let over = note.is_some_and(|n| n.2) && inside(at, self.pointer) && !on_button;
        self.text.draw(device, queue, &mut cache.atlas, batch, &row.text, if over { LIT } else { LINE }, text, Align::Left, true, false);
        if let Entry::Talk(n) = row.entry
            && away
        {
            const SHOWN: Duration = Duration::from_secs(3);
            let copied = self.news.copied.is_some_and(|(c, when)| c == n && when.elapsed() < SHOWN);
            self.news.drawn.push((at, Press::Said(n), Some(if copied { tr!("messages-copied") } else { tr!("messages-copy") })));
        }
        let Some((n, done, place)) = note else { return };
        if place || away {
            self.news.drawn.push((at, Press::Go(n), row.full.clone()));
        }
        if away {
            self.text.draw(device, queue, &mut cache.atlas, batch, "×", if on_button { LIT } else { LINE }, button, Align::Center, true, false);
            self.news.drawn.push((button, Press::Away(n), Some(if done { tr!("messages-drop") } else { tr!("messages-away") })));
        }
    }

    /// From where to where the line reaches down the screen that somebody writes; `None`: not here.
    pub fn writing_at(&self) -> Option<[f32; 2]> {
        let at = self.news.drawn.iter().find(|d| matches!(d.1, Press::Write))?.0;
        self.news.typing.is_some().then_some([at[1], at[1] + at[3]])
    }

    /// The line somebody writes, or where to click for it.
    fn draw_writing(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef, [x, y, w, line]: [f32; 4]) {
        let mut at = [x, y, w, line];
        if let Some(to) = self.news.to.clone() {
            let wide = (self.text.line_width(&to, NAME).ceil() + 14.0).min(at[2] / 2.0);
            let button = [at[0], at[1], wide, line];
            super::glance::outline(batch, white, button, super::glance::UNDER);
            self.text.draw(device, queue, &mut cache.atlas, batch, &to, NAME, [button[0] + 5.0, button[1], wide - 8.0, line], Align::Left, true, false);
            self.news.drawn.push((button, Press::Hearers, Some(tr!("chat-to-hint"))));
            (at[0], at[2]) = (at[0] + wide + 4.0, at[2] - wide - 4.0);
        }
        super::glance::outline(batch, white, at, if self.news.typing.is_some() { super::glance::CHOSEN } else { super::glance::UNDER });
        let (text, font) = match &self.news.typing {
            Some(typed) => (tail(&mut self.text, &format!("{typed}_"), at[2] - 10.0), LINE),
            None => (tr!("messages-write"), TIME),
        };
        self.text.draw(device, queue, &mut cache.atlas, batch, &text, font, [at[0] + 5.0, at[1], at[2], line], Align::Left, true, false);
        self.news.drawn.push((at, Press::Write, None));
    }
}

/// The end of what is typed, as much as there is room for.
fn tail(text: &mut TextRenderer, typed: &str, room: f32) -> String {
    let mut from = 0;
    while text.line_width(&typed[from..], LINE) > room {
        let Some(c) = typed[from..].chars().next() else { break };
        from += c.len_utf8();
    }
    typed[from..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_lines_first() {
        assert_eq!(window(3, 0, 5), 0..3);
        assert_eq!(window(9, 0, 5), 4..9);
        assert_eq!(window(9, 2, 5), 2..7);
        assert_eq!(window(9, 90, 5), 0..5);
        assert_eq!(window(0, 3, 5), 0..0);
    }

    #[test]
    fn messages_and_chat_by_time() {
        use Entry::*;
        let all = |notes: &[u32], talk: &[u32]| by_time(notes.iter().copied().enumerate(), talk.iter().copied().enumerate());
        assert_eq!(all(&[5, 20, 30], &[10, 30, 40]), [Note(0), Talk(0), Note(1), Note(2), Talk(1), Talk(2)]);
        assert_eq!(all(&[], &[1, 1, 1]), [Talk(0), Talk(1), Talk(2)]);
        assert!(all(&[], &[]).is_empty());
    }

    /// The archive has a place for every kind of message.
    #[test]
    fn kinds_of_the_archive() {
        use crate::warnings::kind::*;
        assert_eq!([BATTLE, LOSS].map(sort_of), [FIGHT; 2]);
        assert_eq!([RESOURCES, TOOL, HOUSE, SITE].map(sort_of), [1; 4]);
        assert_eq!([FOUND, 0].map(sort_of), [2; 2]);
    }

    #[test]
    fn the_end_of_a_long_line() {
        let mut text = TextRenderer::new().unwrap();
        assert_eq!(tail(&mut text, "short_", 200.0), "short_");
        let long = tail(&mut text, "a line that is much too long for so little room äöü_", 100.0);
        assert!(long.ends_with("äöü_") && text.line_width(&long, LINE) <= 100.0, "{long}");
    }

    /// What nobody can see in the match goes after a while, all else with its reason.
    #[test]
    fn some_things_pass() {
        for what in [Notice::Captured, Notice::Mine(1), Notice::StorageReady] {
            assert!(waits(what).is_some_and(|s| (30..=600).contains(&s)), "{what:?}");
        }
        for what in [Notice::Attacked, Notice::NoSoldiers, Notice::NoTool(4), Notice::NoWood] {
            assert_eq!(waits(what), None, "{what:?}");
        }
    }
}
