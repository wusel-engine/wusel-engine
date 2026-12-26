// SPDX-License-Identifier: GPL-3.0-or-later

//! What Settlers IV tells its player and what people say (option `message_list`): a bar over the
//! lower edge beside the side panel, the same box in three sizes. Its first line always has the
//! signs of the three lists: everything by time, the chat, and the messages. Folded up, that line is
//! all: beside the signs stands the last attack, or else the last message, and what is being said;
//! with nothing to say the box is only as wide as the signs. Open, there are a few lines, of the
//! messages those somebody can still do something about: one is done when its reason is gone, or when
//! somebody puts it away. Large, the box is half as high as the screen and an archive: what is done
//! is there, too, and one chooses what kinds to see. The same message from several places is one
//! line; every click goes to the next of them.

use super::edges::{LINE, WIDTH as PANEL_WIDTH};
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
const TEXT: u8 = 9;
const LIT: u8 = 10;
const TIME: u8 = 12;
const NAME: u8 = 11;
/// From the edge of the box to what is in it.
const FRAME: f32 = 10.0;
/// The first line of the box, with the signs of the lists and the buttons.
const HEAD: f32 = 38.0;
/// So high is what is said there, and a button with words.
const WORDS: f32 = 26.0;
/// A line below it, and with a finger.
const ROW: f32 = 18.0;
const ROW_TOUCH: f32 = 28.0;
/// From there to the lines.
const GAP: f32 = 6.0;
/// With so much room, the folded bar has a message and what is being said beside each other.
const BOTH: f32 = 700.0;
/// The frame of a box: how wide it is on the left and above, and on the right, where it has a shadow.
const RIM: f32 = 8.0;
const RIGHT: f32 = 14.0;
/// What the ground gets behind lines and signs, so that they are easy to read.
const SHADE: [u8; 4] = [0, 0, 0, 96];
/// The ground of a sign, that of one under the pointer, and the light behind that of the open list.
const DARK: [u8; 4] = [0, 0, 0, 130];
const LESS: [u8; 4] = [0, 0, 0, 50];
const LIGHT: [u8; 4] = [255, 206, 70, 120];
/// So large are the sign of a list, an arrow and the sign before a line, and so much room has that.
const SIGN: f32 = 32.0;
const ARROW: f32 = 24.0;
/// What a sign has around it on both sides together, with its frame.
const AROUND: f32 = 14.0;
const MARK: f32 = 22.0;
const BESIDE: f32 = 24.0;
/// So long what somebody says stands there if the box is closed.
const TALK: Duration = Duration::from_secs(15);
/// The window of the original with its buttons (older, newer), and the small picture that opens it.
const WINDOW: usize = 64;
const ICON: usize = 59;
const BUTTONS: [u16; 2] = [966, 967];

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
    Notes,
}

/// How much of the box is to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Size {
    #[default]
    Folded,
    Open,
    /// The archive.
    Large,
}

impl Size {
    /// As the player left it.
    fn kept() -> Size {
        match crate::settings::get().message_bar {
            1 => Size::Open,
            2 => Size::Large,
            _ => Size::Folded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Tab(Tab),
    Older,
    Newer,
    Size(Size),
    /// The message with this number: there, or away with it.
    Go(usize),
    Away(usize),
    /// Its place in the second view of the map.
    Look(usize),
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

/// Kinds in the archive: fights and losses, what is missing, all other messages.
const KINDS: usize = 3;
const FIGHT: usize = 0;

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

pub struct News {
    size: Size,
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
    /// So many of the others were said in the lobby, where everybody has read them.
    before: usize,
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
    signs: Signs,
}

impl Default for News {
    fn default() -> Self {
        News {
            size: Size::kept(),
            tab: Tab::All,
            back: 0,
            without: [false; KINDS],
            chat: Vec::new(),
            cleared: 0,
            copied: None,
            read: 0,
            staged: 0,
            before: 0,
            talk: None,
            typing: None,
            may_chat: false,
            to: None,
            looked: 0,
            drawn: Vec::new(),
            area: None,
            signs: Signs::default(),
        }
    }
}

impl News {
    fn say(&mut self, line: Said) {
        self.chat.push(line);
        if self.chat.len() <= self.staged + self.before {
            self.read = self.chat.len();
        } else {
            self.talk = Some(Instant::now());
        }
    }
}

/// So high is a line.
fn line_of(touch: bool) -> f32 {
    if touch { ROW_TOUCH } else { ROW }
}

/// How high the box is on a screen of this height: the same for all lists.
fn high(size: Size, touch: bool, screen: f32) -> f32 {
    let few = if touch || screen < 700.0 {
        3
    } else if screen < 1000.0 {
        5
    } else {
        7
    };
    let (line, edges) = (line_of(touch), 2.0 * FRAME + HEAD);
    let lines = match size {
        Size::Folded => return edges,
        Size::Open => few,
        Size::Large => (((screen / 2.0 - edges - GAP) / line) as usize).max(few + 2),
    };
    edges + GAP + lines as f32 * line
}

/// The first line of the box: the places of the signs and of the buttons at the right end, both as
/// high as a finger needs, and what is free between them.
struct Head {
    tabs: [[f32; 4]; 3],
    /// Larger or smaller; `None`: it is folded up.
    size: Option<[f32; 4]>,
    fold: [f32; 4],
    free: [f32; 4],
}

/// `counts`: how wide the numbers beside the signs are. `wide`: the whole width; otherwise the box is
/// only as wide as the signs and the button, and that is given back with it.
fn head([x, y, w, _]: [f32; 4], counts: [f32; 3], size: Size, wide: bool) -> (Head, f32) {
    let button = SIGN + AROUND;
    let high = FRAME + HEAD + if size == Size::Folded { FRAME } else { GAP / 2.0 };
    let mut left = x + FRAME;
    let tabs = counts.map(|count| {
        let at = [left, y, button + count, high];
        left += at[2];
        at
    });
    let end = if wide { x + w } else { left + button + RIGHT };
    let mut right = end - RIGHT;
    let mut place = || {
        right -= button;
        [right, y, button, high]
    };
    let fold = place();
    let size = (size != Size::Folded).then(place);
    let free = [left + 8.0, y + FRAME, (right - left - 16.0).max(0.0), HEAD];
    (Head { tabs, size, fold, free }, end - x)
}

/// What the folded bar says of the message and the line of the chat it could show, each with its
/// time: both, or with room for one the newer one.
fn said_folded(note: Option<(Entry, u32)>, talk: Option<(Entry, u32)>, both: bool) -> Vec<Entry> {
    match (note, talk) {
        (Some(note), Some(talk)) if !both => vec![if talk.1 > note.1 { talk.0 } else { note.0 }],
        _ => note.into_iter().chain(talk).map(|e| e.0).collect(),
    }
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
        Some((thing, Some(self.area.unwrap_or(thing))))
    }

    fn talks(&self) -> bool {
        self.talk.is_some_and(|t| t.elapsed() < TALK)
    }

    /// Where the box is.
    pub(super) fn area(&self) -> Option<[f32; 4]> {
        self.area
    }

    pub(super) fn is_folded(&self) -> bool {
        self.size == Size::Folded
    }

    /// How much is to be seen now, and of which list: who writes while it is folded up sees what is
    /// said.
    fn shown(&self) -> (Size, Tab) {
        if self.is_folded() && self.typing.is_some() { (Size::Open, Tab::Chat) } else { (self.size, self.tab) }
    }

    /// Where the box ends at the right, if it is there.
    pub(super) fn end(&self) -> Option<f32> {
        self.area.map(|a| a[0] + a[2])
    }

    pub(super) fn top(&self) -> Option<f32> {
        self.area.map(|a| a[1])
    }
}

impl Ui {
    /// How many lines of the chat are known.
    pub fn heard(&self) -> usize {
        self.news.chat.len() - self.news.staged
    }

    /// So many lines were said before the match began: they are there, but not new.
    pub fn known_talk(&mut self, lines: usize) {
        self.news.before = lines;
    }

    /// What people have said (there are `all` lines, `new` are those not known yet: who, which
    /// player that is, what) and who writes now. `chat`: that is possible, and whom it is for if
    /// there is a choice.
    pub fn hear(&mut self, all: usize, new: Vec<(String, Option<u8>, String)>, typing: Option<&str>, chat: Option<Option<String>>) {
        let tick = self.script.tick;
        let news = &mut self.news;
        news.chat.truncate(news.staged + all);
        news.cleared = news.cleared.min(news.chat.len());
        new.into_iter().for_each(|(who, by, text)| news.say(Said { tick, who, by, text }));
        if typing.is_some() && news.typing.is_none() {
            news.back = 0;
            if news.tab == Tab::Notes {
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
            self.news.area = None;
            self.news.drawn.clear();
            return;
        }
        // (the original's window, and what opens it)
        let window = self.message_window();
        self.open.retain(|d| d.container != ICON && Some(d.container) != window);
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

    /// What a list has, the oldest first. `past`: what is done, too, but only of the chosen kinds.
    fn listed(&self, tab: Tab, past: bool) -> Vec<Entry> {
        let without = &self.news.without;
        let to_see = |m: &Msg| !m.hidden && if past { !without[sort_of(m.kind)] } else { !m.done };
        let notes = self.script.messages.iter().enumerate().filter(|(_, m)| tab != Tab::Chat && to_see(m));
        let said = self.news.chat.iter().enumerate().skip(self.news.cleared).filter(|_| tab != Tab::Notes);
        by_time(notes.map(|(n, m)| (n, m.tick)), said.map(|(n, s)| (n, s.tick)))
    }

    /// What the folded bar says: the last attack or what must be seen, or else the last message, and
    /// what was said just now. `both`: there is room for the two.
    fn headline(&self, both: bool) -> Vec<Entry> {
        let notes = || self.script.messages.iter().enumerate().filter(|(_, m)| !m.hidden && !m.done);
        // (who does not want them shown at once has the number beside the sign)
        let shows = crate::settings::get().show_messages;
        let first = notes().rfind(|(_, m)| m.forced || shows && sort_of(m.kind) == FIGHT);
        let note = first.or_else(|| notes().next_back().filter(|_| shows)).map(|(n, m)| (Entry::Note(n), m.tick));
        let talk = self.news.chat.len().checked_sub(1).filter(|n| *n >= self.news.cleared && self.news.talks()).map(|n| (Entry::Talk(n), self.news.chat[n].tick));
        said_folded(note, talk, both)
    }

    /// How many messages wait for somebody.
    pub(super) fn waiting(&self) -> usize {
        self.script.messages.iter().filter(|m| !m.hidden && !m.done).count()
    }

    /// The box gets this size, now and in the next match.
    fn size_news(&mut self, size: Size) {
        (self.news.size, self.news.back) = (size, 0);
        self.script.blink &= size == Size::Folded;
        crate::settings::update(|s| s.message_bar = size as u8);
    }

    /// The way back from the large box; `false` if it is not large.
    pub fn shrink_news(&mut self) -> bool {
        let large = self.has_chat() && self.news.size == Size::Large;
        if large {
            self.size_news(Size::Open);
        }
        large
    }

    /// A click; `None` if it is not in the box.
    pub(super) fn news_click(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        if !self.news.covers(x, y) {
            return None;
        }
        let press = self.news.drawn.iter().rev().find(|d| inside(d.0, (x, y))).map(|d| d.1);
        match press {
            Some(Press::Tab(tab)) => {
                (self.news.tab, self.news.back) = (tab, 0);
                if self.news.is_folded() {
                    self.size_news(Size::Open);
                }
            }
            Some(Press::Older) => self.news.back += 1,
            Some(Press::Newer) => self.news.back = self.news.back.saturating_sub(1),
            Some(Press::Kind(n)) => {
                self.news.without[n] = !self.news.without[n];
                self.news.back = 0;
            }
            Some(Press::Size(size)) => self.size_news(size),
            Some(Press::Go(n)) => return Some(self.follow_message(n)),
            Some(Press::Look(n)) => self.look_at_message(n),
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

    /// The box: its first line, and what there is below it.
    pub(super) fn draw_news(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        self.news.drawn.clear();
        self.news.area = None;
        if !self.has_chat() {
            return;
        }
        let (width, height) = (self.screen.0 as f32, self.screen.1 as f32);
        let (size, tab) = self.news.shown();
        let wide = (width - self.beside_pages(high(size, self.touch, height))).max(200.0).min(width);
        let folded = size == Size::Folded;
        let talks = matches!(tab, Tab::All | Tab::Chat);
        if !folded && talks {
            self.news.read = self.news.chat.len();
        }
        let says = if folded { self.headline(true) } else { Vec::new() };
        let new = [0, self.news.chat.len().saturating_sub(self.news.read), self.waiting()];
        let numbers = new.map(|n| if n > 0 { n.to_string() } else { String::new() });
        // (with room for the thicker frame of the open list)
        let counts = [0, 1, 2].map(|n| if new[n] > 0 { self.text.line_width(&numbers[n], NAME).ceil() + 8.0 } else { 0.0 });
        let high = high(size, self.touch, height);
        let area = [width - wide, height - high, wide, high];
        let (head, wide) = head(area, counts, size, !folded || !says.is_empty());
        let area = [area[0], area[1], wide, high];
        if see_through() {
            batch.push_rect(white, area, [0, 0, 0, 128]);
        } else {
            self.draw_box(gpu, cache, sets, batch, area);
            batch.push_rect(white, within(area), SHADE);
        }
        self.news.area = Some(area);
        if folded {
            // (all of it opens the box but for a message with a place)
            self.news.drawn.push((area, Press::Size(Size::Open), None));
        }
        self.draw_signs(gpu, cache, sets, batch, white, &head, &numbers, (size, tab));
        if folded {
            return self.draw_headline(gpu, cache, batch, white, head.free);
        }
        self.draw_choices(gpu, cache, sets, batch, white, head.free, tab, size == Size::Large);
        let line = line_of(self.touch);
        let mut inner = lines_in(area);
        (inner[1], inner[3]) = (inner[1] + HEAD + GAP, inner[3] - HEAD - GAP);
        if talks && (self.news.may_chat || self.news.typing.is_some()) {
            inner[3] -= line;
            self.draw_writing(gpu, cache, batch, white, [inner[0], inner[1] + inner[3], inner[2], line]);
        }
        self.draw_lines(gpu, cache, sets, batch, white, inner, line, tab, size == Size::Large);
    }

    /// The signs of the lists, and the buttons at the right end, each in a thin golden frame. That of
    /// the open list is twice as thick, and full of light. What a sign stands for is said at the
    /// pointer; how much is new, beside it.
    #[allow(clippy::too_many_arguments)]
    fn draw_signs(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, head: &Head, numbers: &[String; 3], (size, now): (Size, Tab)) {
        // (a finger does not stay where it has pressed)
        let (folded, touch, pointer) = (size == Size::Folded, self.touch, self.pointer);
        let over = |at: [f32; 4]| !touch && inside(at, pointer);
        // (who does not want messages shown at once is called by the sign)
        let calls = folded && self.script.blink && !crate::settings::get().show_messages;
        let lists = [(Tab::All, Sign::All, tr!("messages-all")), (Tab::Chat, Sign::Talk, tr!("messages-chat")), (Tab::Notes, Sign::Note, tr!("messages-notes"))];
        for (((tab, sign, name), at), count) in lists.into_iter().zip(head.tabs).zip(numbers) {
            let open = !folded && tab == now;
            let lit = over(at) || calls && tab == Tab::Notes;
            self.draw_place(gpu, cache, sets, batch, white, at, open, lit);
            let colour = if open || lit { signs::BRIGHT } else { signs::GOLD };
            let (left, top, beside) = (at[0] + AROUND / 2.0, at[1] + FRAME, at[2] - SIGN - AROUND);
            self.news.signs.draw(gpu, cache, batch, sign, colour, [left, top, SIGN, HEAD]);
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, count, NAME, [left + SIGN + 2.0, top, beside, HEAD], Align::Left, true, false);
            self.news.drawn.push((at, Press::Tab(tab), Some(name)));
        }
        let fold = if folded { (Sign::Up, Size::Open, tr!("messages-unfold")) } else { (Sign::Down, Size::Folded, tr!("messages-fold")) };
        let other = if size == Size::Large { (Sign::Smaller, Size::Open, tr!("messages-smaller")) } else { (Sign::Larger, Size::Large, tr!("messages-larger")) };
        for (at, (sign, to, name)) in [(Some(head.fold), fold), (head.size, other)] {
            let Some(at) = at else { continue };
            let colour = if over(at) { signs::BRIGHT } else { signs::GOLD };
            self.draw_place(gpu, cache, sets, batch, white, at, false, over(at));
            let place = [at[0] + (at[2] - ARROW) / 2.0, at[1] + FRAME + (HEAD - ARROW) / 2.0, ARROW, ARROW];
            self.news.signs.draw(gpu, cache, batch, sign, colour, place.map(f32::round));
            self.news.drawn.push((at, Press::Size(to), Some(name)));
        }
    }

    /// Where a sign stands.
    #[allow(clippy::too_many_arguments)]
    fn draw_place(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, _]: [f32; 4], open: bool, lit: bool) {
        let smaller = |[x, y, w, h]: [f32; 4], by: f32| [x + by, y + by, w - 2.0 * by, h - 2.0 * by];
        let mut at = [x + 2.0, y + FRAME, w - 4.0, HEAD];
        self.draw_golden(gpu, cache, sets, batch, at);
        if open {
            at = smaller(at, LINE);
            self.draw_golden(gpu, cache, sets, batch, at);
        }
        let ground = if open { LIGHT } else if lit { LESS } else { DARK };
        batch.push_rect(white, smaller(at, LINE), ground);
    }

    /// What the folded bar says, beside its signs.
    fn draw_headline(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4]) {
        let says = self.headline(w >= BOTH);
        let each = w / says.len().max(1) as f32;
        for (n, entry) in says.into_iter().enumerate() {
            let at = [(x + n as f32 * each).round(), y + (h - WORDS) / 2.0, (each - 8.0).round(), WORDS];
            let room = at[2] - self.before() - self.eye_of(entry, WORDS);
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

    /// In the first line of the open box: all messages are done, and in the archive the kinds to see;
    /// the chat can begin anew.
    #[allow(clippy::too_many_arguments)]
    fn draw_choices(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4], tab: Tab, past: bool) {
        let mut choices = Vec::new();
        let mut left = x;
        if past && tab != Tab::Chat {
            for (n, name) in [tr!("messages-fights"), tr!("messages-lacks"), tr!("messages-other")].into_iter().enumerate() {
                let wide = self.text.line_width(&name, NAME).ceil() + 18.0;
                choices.push((left, wide, Press::Kind(n), name, !self.news.without[n]));
                left += wide + 5.0;
            }
        }
        let last = if tab == Tab::Chat {
            (self.news.chat.len() > self.news.cleared).then(|| (Press::Clear, tr!("messages-clear")))
        } else {
            (self.waiting() > 1).then(|| (Press::AllAway, tr!("messages-all-away")))
        };
        if let Some((press, name)) = last {
            let wide = self.text.line_width(&name, NAME).ceil() + 18.0;
            choices.push(((x + w - wide).max(left + 8.0), wide, press, name, false));
        }
        for (left, wide, press, name, on) in choices {
            if left + wide > x + w {
                break;
            }
            let tall = if self.touch { h } else { WORDS };
            let at = [left, y + ((h - tall) / 2.0).round(), wide, tall];
            self.draw_button(gpu, cache, sets, batch, white, at, on, inside(at, self.pointer));
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &name, NAME, at, Align::Center, true, false);
            self.news.drawn.push((at, press, None));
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

    /// How much room the eye of a message takes (with fewer pages in the panel: `in_land.rs`).
    fn eye_of(&self, entry: Entry, line: f32) -> f32 {
        let Entry::Note(n) = entry else { return 0.0 };
        let m = &self.script.messages[n];
        if self.is_modern() && (m.pos.is_some() || !m.spots.is_empty()) { line } else { 0.0 }
    }

    /// The lines for one entry. `one`: no more than a line.
    fn rows_of(&mut self, entry: Entry, room: f32, one: bool) -> Vec<Row> {
        match entry {
            Entry::Note(n) => {
                let Msg { text, spots, .. } = &self.script.messages[n];
                let text = if spots.len() > 1 { format!("{text} (×{})", spots.len()) } else { text.clone() };
                let (text, full) = self.cut(&text, TEXT, room);
                vec![Row { entry, first: true, text, full }]
            }
            Entry::Talk(n) => {
                let Said { who, text, .. } = &self.news.chat[n];
                let whole = format!("{who}: {text}");
                if one {
                    let (text, full) = self.cut(&whole, TEXT, room);
                    return vec![Row { entry, first: true, text, full }];
                }
                let letters = &mut self.text;
                let lines = crate::painter::wrap(&whole, room, |s| letters.line_width(s, TEXT));
                lines.into_iter().enumerate().map(|(i, text)| Row { entry, first: i == 0, text, full: None }).collect()
            }
        }
    }

    /// The lines of a list with the newest last, as in the original's window.
    #[allow(clippy::too_many_arguments)]
    fn draw_lines(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4], line: f32, tab: Tab, past: bool) {
        let room = ((h / line) as usize).max(1);
        let all = self.listed(tab, past);
        if all.is_empty() {
            let text = match tab {
                Tab::Chat => tr!("messages-none-said"),
                _ if past => tr!("messages-none-done"),
                _ => tr!("messages-none"),
            };
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &text, TEXT, [x + 4.0, y, w, line], Align::Left, true, false);
            return;
        }
        // every line from the last one up, until there are enough
        let wide = w - 29.0 - self.before() - line - 4.0;
        let wanted = room + self.news.back + 1;
        let mut rows: Vec<Row> = Vec::new();
        for &entry in all.iter().rev() {
            let wide = wide - self.eye_of(entry, line);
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
            let side = (line - 1.0).min(MARK);
            self.news.signs.draw(gpu, cache, batch, sign, colour, [x + time, y + ((line - side) / 2.0).floor(), MARK, side]);
        }
        let button = [x + w - line, y, line, line];
        let eye = self.eye_of(row.entry, line);
        let look = [x + w - if away { 2.0 * line } else { line }, y, line, line];
        let on_eye = eye > 0.0 && inside(look, self.pointer);
        let on_button = away && note.is_some() && inside(button, self.pointer) || on_eye;
        let over = note.is_some_and(|n| n.2) && inside(at, self.pointer) && !on_button;
        self.text.draw(device, queue, &mut cache.atlas, batch, &row.text, if over { LIT } else { TEXT }, text, Align::Left, true, false);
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
        if eye > 0.0 {
            let side = (line - 2.0).min(MARK);
            let place = [look[0] + ((line - side) / 2.0).floor(), y + ((line - side) / 2.0).floor(), side, side];
            self.news.signs.draw(gpu, cache, batch, Sign::Eye, if on_eye { signs::BRIGHT } else { signs::GOLD }, place);
            self.news.drawn.push((look, Press::Look(n), Some(tr!("ui-view-look"))));
        }
        if away {
            self.text.draw(device, queue, &mut cache.atlas, batch, "×", if on_button && !on_eye { LIT } else { TEXT }, button, Align::Center, true, false);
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
            Some(typed) => (tail(&mut self.text, &format!("{typed}_"), at[2] - 10.0), TEXT),
            None => (tr!("messages-write"), TIME),
        };
        self.text.draw(device, queue, &mut cache.atlas, batch, &text, font, [at[0] + 5.0, at[1], at[2], line], Align::Left, true, false);
        self.news.drawn.push((at, Press::Write, None));
    }
}

/// The end of what is typed, as much as there is room for.
fn tail(text: &mut TextRenderer, typed: &str, room: f32) -> String {
    let mut from = 0;
    while text.line_width(&typed[from..], TEXT) > room {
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

    /// What was said in the lobby is there to be read, but it is not new when the match begins.
    #[test]
    fn talk_of_the_lobby_is_known() {
        let mut news = News { before: 2, ..News::default() };
        let line = |text: &str| Said { tick: 0, who: "Anna".into(), by: Some(2), text: text.into() };
        news.say(line("hello"));
        news.say(line("ready?"));
        assert_eq!((news.chat.len(), news.read, news.talk), (2, 2, None));
        news.say(line("good luck"));
        assert_eq!((news.chat.len(), news.read, news.talk.is_some()), (3, 2, true));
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
        assert!(long.ends_with("äöü_") && text.line_width(&long, TEXT) <= 100.0, "{long}");
    }

    /// So wide and high is a place for a finger at least.
    const FINGER: f32 = 44.0;

    /// The screens as the interface sees them: windows, and phones with larger pixels.
    const SCREENS: [([f32; 2], bool); 7] = [([800.0, 600.0], false), ([1280.0, 720.0], false), ([1920.0, 1080.0], false), ([3840.0, 2160.0], false), ([1200.0, 540.0], true), ([1024.0, 460.0], true), ([1920.0, 1080.0], true)];

    fn meet(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    /// One box in three sizes: each larger than the one before, and there is land above it.
    #[test]
    fn folded_open_and_large() {
        for ([_, screen], touch) in SCREENS {
            let [folded, open, large] = [Size::Folded, Size::Open, Size::Large].map(|s| high(s, touch, screen));
            assert!(folded <= 60.0 && folded + 3.0 * line_of(touch) <= open, "{screen} {touch}: {folded} {open}");
            assert!(open + 2.0 * line_of(touch) <= large && large <= screen * 0.55, "{screen} {touch}: {open} {large}");
        }
    }

    /// The signs of all three lists are there in every size and stay where they are; nothing in the
    /// first line covers anything else, and a finger has enough room.
    #[test]
    fn three_signs_in_every_size() {
        for ([width, screen], touch) in SCREENS {
            for counts in [[0.0; 3], [0.0, 12.0, 26.0]] {
                let mut places = Vec::new();
                for (size, wide) in [(Size::Folded, false), (Size::Folded, true), (Size::Open, true), (Size::Large, true)] {
                    let tall = high(size, touch, screen);
                    let area = [PANEL_WIDTH, screen - tall, width - PANEL_WIDTH, tall];
                    let (head, long) = head(area, counts, size, wide);
                    assert_eq!(long == area[2], wide);
                    assert_eq!(head.size.is_some(), size != Size::Folded);
                    let mut all: Vec<[f32; 4]> = head.tabs.into_iter().chain(head.size).chain([head.fold]).collect();
                    assert!(all.iter().all(|r| r[2] >= FINGER && r[3] >= FINGER), "{all:?}");
                    if head.free[2] > 0.0 {
                        all.push(head.free);
                    }
                    for (n, a) in all.iter().enumerate() {
                        assert!(a[0] >= area[0] && a[0] + a[2] <= area[0] + long && a[1] >= area[1] && a[1] + a[3] <= screen, "{a:?} {area:?}");
                        assert!(all[..n].iter().all(|b| !meet(*a, *b)), "{all:?}");
                    }
                    places.push(head.tabs.map(|t| [t[0], t[1] - area[1], t[2]]));
                }
                assert!(places.iter().all(|p| *p == places[0]), "{places:?}");
            }
        }
    }

    /// The folded bar has room for a message and a line of the chat, or shows what is newer.
    #[test]
    fn what_the_folded_bar_says() {
        let (note, talk) = (|tick| Some((Entry::Note(3), tick)), |tick| Some((Entry::Talk(1), tick)));
        assert_eq!(said_folded(note(5), talk(9), true), [Entry::Note(3), Entry::Talk(1)]);
        assert_eq!(said_folded(note(5), talk(9), false), [Entry::Talk(1)]);
        assert_eq!(said_folded(note(9), talk(9), false), [Entry::Note(3)]);
        assert_eq!(said_folded(None, talk(1), false), [Entry::Talk(1)]);
        assert!(said_folded(None, None, true).is_empty());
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
