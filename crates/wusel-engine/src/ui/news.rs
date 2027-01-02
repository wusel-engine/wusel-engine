// SPDX-License-Identifier: GPL-3.0-or-later

//! What Settlers IV tells its player and what people say: a list by time that is drawn as one window
//! ([`window`]), all of it, only the chat, or only the messages. Of the messages those are there that somebody can
//! still do something about: one is done when its reason is gone, or when somebody puts it away. Large, the
//! window is an archive with what is done, too. The same message from several places is one line; every click
//! goes to the next of them.

mod window;

use super::script::{Msg, game_seconds, hms};
use super::signs::{self, Sign, Signs};
use super::{Ui, UiEvent};
use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};
use crate::text::TextRenderer;
use std::time::{Duration, Instant};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::idle::Idle;
use wusel_game::notices::Notice;

/// A line for a finger is at least so high.
const ROW_TOUCH: f32 = 28.0;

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
    /// With whom it was for, if not for everybody; so long is the name alone.
    pub who: String,
    pub named: usize,
    pub to: Audience,
    /// And whom it was for in the words that stand before it: "to allies".
    pub whom: Option<String>,
    /// Which player that is, from 1.
    pub by: Option<u8>,
    pub text: String,
}

/// Whom a line was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Audience {
    #[default]
    All,
    Allies,
    One,
    Some,
}

/// Whom one can write to: the choice now, and how all of them are called.
pub struct Hearing {
    pub to: Option<(String, Audience)>,
    pub all: Vec<String>,
}

/// A line that is new here.
pub struct Heard {
    pub who: String,
    /// How long the name in it is.
    pub named: usize,
    pub to: Audience,
    /// The same in words, if it was not for everybody.
    pub whom: Option<String>,
    /// Which player that is, from 1.
    pub by: Option<u8>,
    pub text: String,
    /// Somebody at this screen has said it.
    pub ours: bool,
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
    /// As the player left it: it is there until somebody closes it.
    fn kept() -> Size {
        match crate::settings::now().message_bar {
            2 => Size::Large,
            3 => Size::Folded,
            _ => Size::Open,
        }
    }

    /// How the settings keep it.
    fn number(self) -> u8 {
        match self {
            Size::Open => 1,
            Size::Large => 2,
            Size::Folded => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Tab(Tab),
    Size(Size),
    /// The message with this number: there, or away with it.
    Go(usize),
    Away(usize),
    /// Its place in the second view of the map.
    Look(usize),
    Write,
    /// Whom the line is for: the next ones.
    Hearers,
    /// What was said as the so-manieth: the right button copies it.
    Said(usize),
    /// The one window goes back to its usual place.
    PutBack,
    /// How far back its lines are.
    Rail,
    /// Its upper edge or its right one: it is drawn larger or smaller.
    Edge(window::Edge),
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
    /// Whom it was for, and so far to the right the words begin because of that.
    lead: String,
    begins: f32,
    text: String,
}

/// Kinds of messages: fights and losses, what is missing, all other messages.
const KINDS: usize = 3;
pub(super) const FIGHT: usize = 0;

pub(super) fn sort_of(kind: u32) -> usize {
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

pub struct News {
    size: Size,
    tab: Tab,
    /// So many lines back, and then the line that was the lowest at last: it stays where it is.
    back: usize,
    stood: Option<Stood>,
    pub(super) chat: Vec<Said>,
    /// So many of these lines somebody has cleared away.
    pub(super) cleared: usize,
    /// The one that was copied last, and when.
    copied: Option<(usize, Instant)>,
    /// So many of these lines are known: somebody saw them in the open box.
    pub(super) read: usize,
    /// The first lines nobody has said: for pictures.
    staged: usize,
    /// So many of the others were said in the lobby, where everybody has read them.
    before: usize,
    pub(super) typing: Option<String>,
    /// Where the statistics lie. The window makes room for them; somebody wants to have it nevertheless.
    over: Option<[f32; 4]>,
    yields: bool,
    wanted: bool,
    /// Somebody can write here, if only for the game, and is called that.
    pub(super) may_write: bool,
    writer: Option<String>,
    /// Whom the lines are for, if there is a choice, and how all of them are called.
    pub(super) to: Option<(String, Audience)>,
    hearers: Vec<String>,
    /// When the reasons were looked at last.
    looked: u32,
    drawn: Vec<([f32; 4], Press, Option<String>)>,
    area: Option<[f32; 4]>,
    signs: Signs,
    /// Of the one window: where somebody has put it, where everything in it is, what the pointer holds of it, and
    /// when and where its first line was pressed last.
    spot: Option<(f32, f32)>,
    /// How large they have drawn it, see [`window::lay`].
    drawn_to: Option<(f32, f32)>,
    laid: Option<window::Laid>,
    held: Option<window::Holds>,
    pressed: Option<(Instant, (f32, f32))>,
    /// It has had something to say in this match, and has so many lines.
    stands: bool,
    /// Messages up to then have been seen there, and how wide its names are (at this size).
    noted: u32,
    names: Option<(f32, f32)>,
    rows: usize,
    /// The key that begins a line.
    key: Option<String>,
    pictures: window::Pictures,
}

impl Default for News {
    fn default() -> Self {
        News {
            size: Size::kept(),
            tab: Tab::All,
            back: 0,
            stood: None,
            chat: Vec::new(),
            cleared: 0,
            copied: None,
            read: 0,
            staged: 0,
            before: 0,
            typing: None,
            over: None,
            yields: false,
            wanted: false,
            may_write: false,
            writer: None,
            to: None,
            hearers: Vec::new(),
            looked: 0,
            drawn: Vec::new(),
            area: None,
            signs: Signs::default(),
            spot: crate::settings::now().chat_spot,
            drawn_to: crate::settings::now().chat_size,
            laid: None,
            held: None,
            pressed: None,
            stands: false,
            noted: 0,
            names: None,
            rows: 0,
            key: crate::keys::to_write(),
            pictures: window::Pictures::default(),
        }
    }
}

impl News {
    fn hear(&mut self, tick: u32, Heard { who, named, to, whom, by, text, ours }: Heard) {
        self.chat.push(Said { tick, who, named, to, whom, by, text });
        let known = self.chat.len() <= self.staged + self.before;
        if known || ours {
            // (whoever answers has read what was there)
            self.read = self.chat.len();
        }
    }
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
        Notice::NoSoldiers => g.mil.towers.contains_key(&id) && g.inside_tower(id) == [0, 0],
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

/// Somebody reads older lines: what the lowest line to be seen is about. New ones come below it and
/// others go, so neither a number nor a distance says which it was.
#[derive(Debug, Clone, PartialEq)]
struct Stood {
    note: bool,
    tick: u32,
    text: String,
    /// So many lines of the same are further down, and so far back the list was.
    rest: usize,
    back: usize,
}

impl Stood {
    /// How many lines are below it now, if it is the one with these words, or the first older one
    /// where it has gone. `after`: the lines below that one; `lines`: what it takes itself.
    fn below(&self, (note, tick, text): (bool, u32, &str), after: usize, lines: usize) -> Option<usize> {
        if (note, tick) == (self.note, self.tick) && text == self.text {
            return Some(after + self.rest.min(lines.saturating_sub(1)));
        }
        (tick < self.tick).then_some(after)
    }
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

    /// Where the box is.
    pub(super) fn area(&self) -> Option<[f32; 4]> {
        self.area
    }

    pub(super) fn is_folded(&self) -> bool {
        self.size == Size::Folded
    }

    /// Where the box ends at the right, if it is there (and not somewhere over the land).
    pub(super) fn end(&self) -> Option<f32> {
        self.at_the_edge().map(|a| a[0] + a[2])
    }

    pub(super) fn top(&self) -> Option<f32> {
        self.at_the_edge().map(|a| a[1])
    }

    fn at_the_edge(&self) -> Option<[f32; 4]> {
        self.area.filter(|_| self.spot.is_none() || self.laid.is_none())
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

    /// What people have said (there are `all` lines, `new` are those not known yet) and who writes
    /// now. `chat`: that is possible, and whom it is for if there is a choice. `write`: there is a line to write
    /// on, if only for the game, and whoever writes is called that.
    pub fn hear(&mut self, all: usize, new: Vec<Heard>, typing: Option<&str>, chat: Option<Hearing>, write: Option<String>) {
        let tick = self.script.tick;
        let news = &mut self.news;
        news.chat.truncate(news.staged + all);
        news.cleared = news.cleared.min(news.chat.len());
        new.into_iter().for_each(|line| news.hear(tick, line));
        if typing.is_some() && news.typing.is_none() {
            (news.back, news.wanted) = (0, true);
            if news.tab == Tab::Notes {
                news.tab = Tab::Chat;
            }
            if news.opens_to_write() {
                crate::settings::update(|s| s.message_bar = Size::Open.number());
            }
        }
        if typing.is_none() && news.typing.is_some() {
            // (somebody may have chosen another one meanwhile)
            news.key = crate::keys::to_write();
        }
        (news.may_write, news.writer) = (write.is_some(), write);
        news.typing = typing.map(str::to_string);
        (news.to, news.hearers) = chat.map_or((None, Vec::new()), |c| (c.to, c.all));
    }

    /// For pictures: a line as if somebody had said it. In brackets behind the name: whom it was for.
    pub fn stage(&mut self, who: &str, by: u8, to: Audience, text: &str) {
        let named = who.find(" (").unwrap_or(who.len());
        let whom = who[named..].strip_prefix(" (").and_then(|w| w.strip_suffix(')')).map(str::to_string);
        self.news.chat.push(Said { tick: self.script.tick, who: who.into(), named, to, whom, by: Some(by), text: text.into() });
        (self.news.staged, self.news.may_write) = (self.news.chat.len(), true);
    }

    /// The chat is not drawn over the land, but here.
    pub fn has_chat(&self) -> bool {
        !self.script.tutorial_game
    }


    /// Once per frame: what is done.
    pub(super) fn news_frame(&mut self, g: &Game) {
        if !self.has_chat() {
            self.news.area = None;
            self.news.drawn.clear();
            return;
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

    /// What a list has, the oldest first. `past`: what is done, too.
    fn listed(&self, tab: Tab, past: bool) -> Vec<Entry> {
        let to_see = |m: &Msg| !m.hidden && (past || !m.done);
        let notes = self.script.messages.iter().enumerate().filter(|(_, m)| tab != Tab::Chat && to_see(m));
        let said = self.news.chat.iter().enumerate().skip(self.news.cleared).filter(|_| tab != Tab::Notes);
        by_time(notes.map(|(n, m)| (n, m.tick)), said.map(|(n, s)| (n, s.tick)))
    }

    /// The box gets this size, now and in the next match.
    fn size_news(&mut self, size: Size) {
        (self.news.size, self.news.back, self.news.wanted) = (size, 0, size != Size::Folded);
        crate::settings::update(|s| s.message_bar = size.number());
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
        if self.window_press(x, y) {
            return Some(UiEvent::Clicked);
        }
        let press = self.news.drawn.iter().rev().find(|d| inside(d.0, (x, y))).map(|d| d.1);
        match press {
            Some(Press::Tab(tab)) => (self.news.tab, self.news.back) = (tab, 0),
            Some(Press::Size(size)) => self.size_news(size),
            Some(Press::Go(n)) => return Some(self.follow_message(n)),
            Some(Press::Look(n)) => self.look_at_message(n),
            Some(Press::Away(n)) => {
                if let Some(m) = self.script.messages.get_mut(n) {
                    // (from the archive it goes for good)
                    (m.hidden, m.done) = (m.done, true);
                }
            }
            Some(Press::Write) => return Some(UiEvent::Write),
            Some(Press::Hearers) => return Some(UiEvent::Hearers),
            Some(Press::Said(_) | Press::PutBack | Press::Rail | Press::Edge(_)) | None => {}
        }
        Some(UiEvent::Clicked)
    }

    /// What was said goes from the page. False if there is nothing.
    pub fn clear_chat(&mut self) -> bool {
        let there = self.news.chat.len() > self.news.cleared;
        (self.news.cleared, self.news.back) = (self.news.chat.len(), 0);
        there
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

    /// The window, if there is one in this match.
    pub(super) fn draw_news(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch) {
        self.news.drawn.clear();
        self.news.area = None;
        if self.has_chat() {
            self.draw_window(gpu, cache, batch);
        }
    }

    /// How much room the eye of a message takes (with fewer pages in the panel: `in_land.rs`).
    fn eye_of(&self, entry: Entry, line: f32) -> f32 {
        let Entry::Note(n) = entry else { return 0.0 };
        let m = &self.script.messages[n];
        if self.is_modern() && (m.pos.is_some() || !m.spots.is_empty()) { line } else { 0.0 }
    }

    /// From where to where the line reaches down the screen that somebody writes; `None`: not here.
    pub fn writing_at(&self) -> Option<[f32; 2]> {
        let at = self.news.drawn.iter().find(|d| matches!(d.1, Press::Write))?.0;
        self.news.typing.is_some().then_some([at[1], at[1] + at[3]])
    }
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

    /// Otherwise the list moves on with every new message while somebody reads older ones.
    #[test]
    fn what_one_reads_stays() {
        // (from the newest up: how many lines each takes)
        let below = |stood: &Stood, list: &[(bool, u32, &str, usize)]| {
            let mut after = 0;
            list.iter().find_map(|&(note, tick, text, lines)| {
                let found = stood.below((note, tick, text), after, lines);
                after += lines;
                found
            })
        };
        let stood = Stood { note: false, tick: 50, text: "three lines".into(), rest: 1, back: 3 };
        let (last, read, old) = ((true, 70, "a house", 2), (false, 50, "three lines", 3), (true, 20, "a tool", 1));
        assert_eq!(below(&stood, &[last, read, old]), Some(3), "nothing new: nothing moves");
        assert_eq!(below(&stood, &[(false, 90, "new", 4), last, read, old]), Some(7));
        assert_eq!(below(&stood, &[read, old]), Some(1), "one below has gone");
        assert_eq!(below(&stood, &[last, (true, 50, "three lines", 1), old]), Some(3), "it has gone itself: the next older one");
        assert_eq!(below(&stood, &[last, (false, 50, "three lines", 1), old]), Some(2), "a wider window: it takes one line now");
    }

    /// What was said in the lobby is there to be read, but it is not new when the match begins.
    #[test]
    fn talk_of_the_lobby_is_known() {
        let mut news = News { before: 2, ..News::default() };
        let mut hear = |ours: bool, text: &str| {
            news.hear(0, Heard { who: "Anna".into(), named: 4, to: Audience::All, whom: None, by: Some(2), text: text.into(), ours });
            (news.chat.len(), news.read)
        };
        assert_eq!(hear(false, "hello"), (1, 1));
        assert_eq!(hear(false, "ready?"), (2, 2));
        assert_eq!(hear(false, "good luck"), (3, 2));
        assert_eq!(hear(true, "you, too"), (4, 4), "nobody has to be told what they have said");
        assert_eq!(hear(false, "thanks"), (5, 4));
    }

    /// What was only told is there to be read, but the number beside the sign does not count it.
    #[test]
    fn a_saved_match_waits_for_nobody() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.push_done("saved".into());
        ui.push_state("the look has changed".into());
        ui.script.tick = 1;
        assert_eq!((ui.script.messages.len(), ui.unseen().0), (2, 0));
        ui.push_forced("not saved".into());
        ui.push_message("somebody is gone".into(), None, false);
        ui.script.messages.iter_mut().for_each(|m| m.tick = 1);
        assert_eq!((ui.script.messages.len(), ui.unseen().0), (4, 2));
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
